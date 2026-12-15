//! Native Windows GUI. All potentially slow SDK, emulator and USB actions use the core worker.
use crate::i18n::{LANGUAGES, tr};
use crate::theme::*;
use eframe::egui::*;
use riot_profiles::core::{Action, Event as CoreEvent, MODES, Paths, Profile, execute};
use std::path::{Path, PathBuf};
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
    mpsc,
};
use std::time::{Duration, Instant};

pub fn run(setup: bool) -> eframe::Result<()> {
    let smoke = std::env::args_os().any(|arg| arg == "--ui-smoke");
    let mut viewport = ViewportBuilder::default()
        .with_inner_size([1100., 720.])
        .with_min_inner_size([910., 610.]);
    if let Ok(image) = image::load_from_memory(include_bytes!("../assets/phone.ico")) {
        let rgba = image.into_rgba8();
        let (width, height) = rgba.dimensions();
        viewport = viewport.with_icon(IconData {
            rgba: rgba.into_raw(),
            width,
            height,
        });
    }
    if smoke {
        viewport = viewport.with_position([-5000., -5000.]).with_active(false);
    }
    let options = eframe::NativeOptions {
        viewport,
        centered: !smoke,
        ..Default::default()
    };
    eframe::run_native(
        "Riot Profiles",
        options,
        Box::new(move |cc| {
            configure(&cc.egui_ctx);
            Ok(Box::new(if smoke {
                Launcher::sample()
            } else {
                Launcher::new(Paths::default(), setup)
            }))
        }),
    )
}

enum Dialog {
    Language(usize, bool),
    Graphics(usize),
    Name {
        rename: bool,
        name: String,
        focus: bool,
    },
    Remove,
    Phone(bool),
    Local(LocalStep),
    Play(bool),
    Terms(String, bool, LicenceFor),
    Error,
}

const FILE_TYPES: &[&str] = &["apk", "apkm"];
struct LocalDraft {
    target: Profile,
    file: Option<PathBuf>,
}

fn candidate(path: &Path) -> bool {
    use std::path::{Component, Prefix};
    path.is_absolute()
        && matches!(path.components().next(), Some(Component::Prefix(prefix)) if matches!(prefix.kind(), Prefix::Disk(_) | Prefix::VerbatimDisk(_)))
        && path
            .extension()
            .and_then(|v| v.to_str())
            .is_some_and(|ext| FILE_TYPES.iter().any(|e| ext.eq_ignore_ascii_case(e)))
        && path.file_name().and_then(|v| v.to_str()).is_some_and(|s| {
            !s.contains([
                ':', '\u{202a}', '\u{202b}', '\u{202c}', '\u{202d}', '\u{202e}', '\u{2066}',
                '\u{2067}', '\u{2068}', '\u{2069}',
            ])
        })
}

#[derive(Clone, Copy)]
enum LicenceFor {
    Android,
    Tools,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum LocalStep {
    Unsupported,
    NeedJava,
    NeedTools,
    ChooseFile,
}
impl LocalStep {
    fn next(supported: bool, java: bool, tools: bool) -> Self {
        match (supported, java, tools) {
            (false, _, _) => Self::Unsupported,
            (_, false, _) => Self::NeedJava,
            (_, _, false) => Self::NeedTools,
            _ => Self::ChooseFile,
        }
    }
}

enum Message {
    Update(CoreEvent),
    Done(Result<String, String>),
}
struct Worker {
    inbox: mpsc::Receiver<Message>,
    cancel: Arc<AtomicBool>,
    can_cancel: bool,
    tools: bool,
    next_name: Option<String>,
}

struct Launcher {
    paths: Paths,
    profiles: Vec<Profile>,
    chosen: usize,
    language: usize,
    show_picker: bool,
    mode: usize,
    sdk: bool,
    cache: bool,
    staged: Option<LocalDraft>,
    running: bool,
    next_refresh: Instant,
    worker: Option<Worker>,
    dialog: Option<Dialog>,
    status: String,
    failed: bool,
    resume_import: bool,
    reveal_selection: bool,
    smoke: bool,
    frames: u32,
}

impl Launcher {
    fn new(paths: Paths, setup: bool) -> Self {
        let prefs = paths.preferences();
        let saved = prefs["language"].as_str();
        let language = LANGUAGES
            .iter()
            .position(|(id, _)| Some(*id) == saved)
            .unwrap_or_default();
        let show_picker = prefs["show_language_picker"]
            .as_bool()
            .unwrap_or(saved.is_none());
        let mut app = Self {
            paths,
            profiles: vec![],
            chosen: 0,
            language,
            show_picker,
            mode: 0,
            sdk: false,
            cache: false,
            staged: None,
            running: false,
            next_refresh: Instant::now(),
            worker: None,
            dialog: None,
            status: "ready".into(),
            failed: false,
            resume_import: false,
            reveal_selection: true,
            smoke: false,
            frames: 0,
        };
        app.refresh();
        if app.failed {
            app.dialog = Some(Dialog::Error);
        } else if show_picker {
            app.dialog = Some(Dialog::Language(language, show_picker));
        }
        if setup && app.sdk && !app.failed {
            app.status = "sdk_ready".into();
        }
        app
    }

    fn refresh(&mut self) {
        let selected = self.profile().map(|p| p.id.clone());
        match self.paths.profiles() {
            Ok(profiles) => {
                self.profiles = profiles;
                self.chosen = self
                    .profiles
                    .iter()
                    .position(|p| Some(&p.id) == selected.as_ref())
                    .unwrap_or(self.chosen.min(self.profiles.len().saturating_sub(1)));
            }
            Err(error) => {
                self.failed = true;
                self.status = error;
                self.profiles.clear();
            }
        }
        let mode = self.paths.mode();
        self.mode = MODES.iter().position(|m| *m == mode).unwrap_or_default();
        self.sdk = self.paths.sdk_ready();
        self.cache = self.paths.cache_ready();
        self.next_refresh = Instant::now();
    }

    fn local_step(&self) -> LocalStep {
        if self.smoke {
            LocalStep::ChooseFile
        } else {
            LocalStep::next(
                self.paths.local_supported(),
                self.paths.java_ready(),
                self.paths.local_tools(),
            )
        }
    }

    fn local_error(&mut self, reason: &str) -> Dialog {
        self.staged = None;
        self.status = reason.into();
        self.failed = true;
        Dialog::Error
    }

    fn local_dialog(&mut self, file: Option<PathBuf>) -> Dialog {
        let Some(target) = self.profile().filter(|_| self.sdk).cloned() else {
            return self.local_error("local_profile");
        };
        if file.as_deref().is_some_and(|path| !candidate(path)) {
            return self.local_error("local_format");
        }
        self.staged = Some(LocalDraft { target, file });
        Dialog::Local(self.local_step())
    }

    fn receive_files(&mut self, ctx: &Context) {
        let files = ctx.input_mut(|input| std::mem::take(&mut input.raw.dropped_files));
        let accepts_drop = match &self.dialog {
            None | Some(Dialog::Play(_)) => true,
            Some(Dialog::Local(LocalStep::ChooseFile)) => {
                self.staged.as_ref().is_some_and(|d| d.file.is_none())
            }
            _ => false,
        };
        if files.is_empty() || self.worker.is_some() || !accepts_drop {
            return;
        }
        // A drop never reads the file, accepts licences, boots Android or launches a worker.
        self.dialog = Some(match files.as_slice() {
            [
                DroppedFile {
                    path: Some(path), ..
                },
            ] => self.local_dialog(Some(path.clone())),
            _ => self.local_error("local_format"),
        });
    }

    fn matches_target(&self) -> bool {
        self.sdk
            && self.staged.as_ref().is_some_and(|draft| {
                self.profile()
                    .is_some_and(|p| p.id == draft.target.id && p.name == draft.target.name)
            })
    }

    fn confirmed_local(&mut self) -> Option<Action> {
        if !self.matches_target() {
            self.staged = None;
            return None;
        }
        let draft = self.staged.take()?;
        let file = draft.file.filter(|p| candidate(p))?;
        Some(Action::ImportLocal(draft.target.id, file))
    }

    fn profile(&self) -> Option<&Profile> {
        self.profiles.get(self.chosen)
    }
    fn lang(&self) -> &'static str {
        LANGUAGES[self.language].0
    }
    fn select(&mut self, n: usize) {
        if n != self.chosen && n < self.profiles.len() {
            self.chosen = n;
            self.next_refresh = Instant::now();
            self.failed = false;
            self.status = "ready".into();
            self.reveal_selection = true;
        }
    }

    fn start(&mut self, ctx: &Context, action: Action) {
        if self.smoke || self.worker.is_some() {
            return;
        }
        self.failed = false;
        let next_name = if let Action::Create(name) = &action {
            Some(name.trim().to_owned())
        } else {
            None
        };
        let tools = matches!(&action, Action::ToolsPlan | Action::InstallTools(_));
        let can_cancel = matches!(
            &action,
            Action::Launch { .. }
                | Action::InstallSdk(_)
                | Action::ImportPhone
                | Action::ImportLocal(..)
                | Action::InstallTools(_)
        );
        self.status = match &action {
            Action::SetupPlan | Action::InstallSdk(_) => "checking_sdk",
            Action::ToolsPlan | Action::InstallTools(_) => "checking_tools",
            Action::Launch { .. } => "starting",
            Action::Stop(_) => "closing",
            Action::ImportPhone => "importing",
            Action::ImportLocal(..) => "validating_local",
            _ => "working",
        }
        .into();
        let (sender, inbox) = mpsc::channel();
        let stop = Arc::new(AtomicBool::new(false));
        let cancel = Arc::clone(&stop);
        let paths = self.paths.clone();
        let repaint = ctx.clone();
        let worker = std::thread::Builder::new()
            .name("riot-profile-action".into())
            .spawn(move || {
                let result = execute(
                    &paths,
                    action,
                    &|event| {
                        let _ = sender.send(Message::Update(event));
                        repaint.request_repaint();
                    },
                    &cancel,
                );
                let _ = sender.send(Message::Done(result));
                repaint.request_repaint();
            });
        if worker.is_ok() {
            self.worker = Some(Worker {
                inbox,
                cancel: stop,
                can_cancel,
                tools,
                next_name,
            });
        } else {
            self.failed = true;
            self.status = "io".into();
            self.dialog = Some(Dialog::Error);
        }
    }

    fn launch(&mut self, ctx: &Context, cold: bool, android_only: bool, allow_play: bool) {
        if let Some(profile) = self.profile() {
            self.start(
                ctx,
                Action::Launch {
                    id: profile.id.clone(),
                    cold,
                    android_only,
                    allow_play,
                },
            );
        }
    }

    fn poll(&mut self, ctx: &Context) {
        while let Some(worker) = &self.worker {
            let message = match worker.inbox.try_recv() {
                Ok(msg) => msg,
                Err(mpsc::TryRecvError::Empty) => break,
                Err(mpsc::TryRecvError::Disconnected) => Message::Done(Err("failed".into())),
            };
            match message {
                Message::Update(CoreEvent::Progress(text)) => {
                    self.status = if worker.tools && text == "checking_sdk" {
                        "checking_tools".into()
                    } else {
                        text
                    };
                }
                Message::Update(CoreEvent::Licenses(terms)) => {
                    let for_product = if worker.tools {
                        LicenceFor::Tools
                    } else {
                        LicenceFor::Android
                    };
                    self.dialog = Some(Dialog::Terms(terms, false, for_product))
                }
                Message::Done(result) => {
                    let worker = self.worker.take().unwrap();
                    let resume = std::mem::take(&mut self.resume_import);
                    self.failed = false;
                    self.refresh();
                    if self.failed {
                        self.dialog = Some(Dialog::Error);
                        break;
                    }
                    match result {
                        Err(e) if e == "needs_play" => {
                            let can_import = self.profile().is_some_and(|p| {
                                self.paths.avd(p).join("install-mobile.pending").is_file()
                            });
                            self.dialog = Some(Dialog::Play(can_import));
                            self.status = "ready".into();
                        }
                        Err(e) if e == "canceled" => self.status = e,
                        Err(e) => {
                            self.failed = true;
                            self.dialog = Some(Dialog::Error);
                            self.status = e;
                        }
                        Ok(done) => {
                            self.status = done.clone();
                            if done == "tools_ready" && worker.tools {
                                self.dialog = Some(if self.matches_target() {
                                    Dialog::Local(self.local_step())
                                } else {
                                    self.local_error("local_profile")
                                });
                            }
                            if done == "saved" {
                                let prefs = self.paths.preferences();
                                if let Some(lang) = LANGUAGES
                                    .iter()
                                    .position(|(id, _)| Some(*id) == prefs["language"].as_str())
                                {
                                    self.language = lang;
                                    self.show_picker =
                                        prefs["show_language_picker"].as_bool().unwrap_or(false);
                                }
                            }
                            if let Some(name) = worker.next_name {
                                if let Some(index) =
                                    self.profiles.iter().position(|p| p.name == name)
                                {
                                    self.chosen = index;
                                    self.reveal_selection = true;
                                    if self.sdk {
                                        self.launch(ctx, false, false, false);
                                    }
                                }
                            } else if done == "imported" && resume {
                                self.launch(ctx, false, false, false);
                            }
                        }
                    }
                    break;
                }
            }
        }
        if self.next_refresh <= Instant::now() && self.worker.is_none() {
            self.running = self
                .profile()
                .is_some_and(|p| self.paths.profile_running(p));
            self.next_refresh = Instant::now() + Duration::from_secs(2);
        }
        ctx.request_repaint_after(if self.worker.is_some() {
            Duration::from_millis(80)
        } else {
            Duration::from_secs(2)
        });
    }

    fn naming(&mut self, rename: bool) {
        let name = if rename {
            self.profile().map(|p| p.name.clone()).unwrap_or_default()
        } else {
            String::new()
        };
        self.dialog = Some(Dialog::Name {
            rename,
            name,
            focus: true,
        });
    }

    fn keyboard(&mut self, ctx: &Context) {
        if self.dialog.is_some() || self.worker.is_some() {
            return;
        }
        if ctx.input_mut(|i| i.consume_key(Modifiers::CTRL, Key::N)) {
            self.naming(false);
            return;
        }
        if ctx.input_mut(|i| i.consume_key(Modifiers::CTRL, Key::Comma)) {
            self.dialog = Some(Dialog::Graphics(self.mode));
            return;
        }
        if self.profile().is_none() {
            return;
        }
        if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::F2)) {
            self.naming(true);
        } else if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::ArrowDown)) {
            self.select(self.chosen + 1);
        } else if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::ArrowUp)) {
            self.select(self.chosen.saturating_sub(1));
        } else if self.sdk
            && ctx.memory(|m| m.focused().is_none())
            && ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Enter))
        {
            self.launch(ctx, false, false, false);
        }
    }

    fn rail(&mut self, ui: &mut Ui, r: Rect, enabled: bool) {
        let lang = self.lang();
        let text = |key: &str| tr(lang, key);
        let p = ui.painter().clone();
        p.rect_filled(r, 0, RAIL);
        p.vline(r.right(), r.y_range(), Stroke::new(1_f32, EDGE));
        let x = r.left() + 18.;
        let y = r.top();
        let w = r.width() - 36.;
        let brand = box_at(x, y + 24., 38., 38.);
        p.rect_filled(brand, 11, RED);
        mark(&p, brand.center(), 25., INK);
        p.text(
            pos2(x + 50., y + 42.),
            Align2::LEFT_CENTER,
            "Riot Profiles",
            head(21.),
            INK,
        );
        let section = text("profiles").to_uppercase();
        p.text(
            pos2(x + 2., y + 99.),
            Align2::LEFT_CENTER,
            section,
            head(12.),
            MUTED,
        );
        p.text(
            pos2(x + w - 4., y + 99.),
            Align2::RIGHT_CENTER,
            self.profiles.len(),
            FontId::monospace(13.),
            MUTED,
        );
        let list = box_at(x, y + 119., w, r.height() - 311.);
        let mut child = ui.new_child(UiBuilder::new().id_salt("profiles").max_rect(list));
        child.set_clip_rect(list);
        if self.profiles.is_empty() {
            copy(
                &p,
                box_at(x + 4., list.top() + 6., w - 8., 36.),
                &text("empty"),
                FontId::proportional(14.),
                MUTED,
                2,
            );
        }
        let mut selection = None;
        let mut launch = false;
        ScrollArea::vertical()
            .id_salt("list")
            .auto_shrink([false, false])
            .show(&mut child, |ui| {
                ui.spacing_mut().item_spacing.y = 6.;
                for (index, profile) in self.profiles.iter().enumerate() {
                    let (card, resp) = ui.allocate_exact_size(
                        vec2(ui.available_width() - 5., 58.),
                        if enabled {
                            Sense::click()
                        } else {
                            Sense::hover()
                        },
                    );
                    let selected = index == self.chosen;
                    resp.widget_info(|| {
                        WidgetInfo::selected(
                            WidgetType::SelectableLabel,
                            enabled,
                            selected,
                            &profile.name,
                        )
                    });
                    if selected && self.reveal_selection {
                        resp.scroll_to_me(Some(Align::Center));
                    }
                    if selected || resp.hovered() || resp.has_focus() {
                        surface(
                            ui.painter(),
                            card,
                            10,
                            if selected {
                                Color32::from_rgb(55, 34, 45)
                            } else {
                                PANEL
                            },
                            if resp.has_focus() {
                                INK
                            } else if selected {
                                Color32::from_rgb(121, 48, 68)
                            } else {
                                EDGE
                            },
                        );
                    }
                    let c = pos2(card.left() + 28., card.center().y);
                    let shade = match index % 4 {
                        0 => Color32::from_rgb(138, 48, 72),
                        1 => Color32::from_rgb(57, 78, 129),
                        2 => Color32::from_rgb(38, 99, 94),
                        _ => Color32::from_rgb(100, 67, 130),
                    };
                    ui.painter()
                        .rect_filled(Rect::from_center_size(c, vec2(34., 34.)), 10, shade);
                    let initial = profile
                        .name
                        .chars()
                        .next()
                        .unwrap_or('?')
                        .to_uppercase()
                        .next()
                        .unwrap_or('?');
                    ui.painter()
                        .text(c, Align2::CENTER_CENTER, initial, head(17.), INK);
                    let slot = box_at(
                        card.left() + 56.,
                        card.top(),
                        card.width() - 81.,
                        card.height(),
                    );
                    let clipped = copy(ui.painter(), slot, &profile.name, head(15.), INK, 1);
                    if selected {
                        ui.painter().circle_filled(
                            pos2(card.right() - 15., c.y),
                            3.5,
                            if self.running { MINT } else { CORAL },
                        );
                    }
                    if resp.clicked() && enabled {
                        selection = Some(index);
                    }
                    if resp.double_clicked() && enabled {
                        launch = true;
                    }
                    let resp = if enabled {
                        resp.on_hover_cursor(CursorIcon::PointingHand)
                    } else {
                        resp
                    };
                    if clipped {
                        resp.on_hover_text(&profile.name);
                    }
                }
            });
        self.reveal_selection = false;
        if let Some(n) = selection {
            self.select(n);
        }
        if launch && self.sdk {
            self.launch(ui.ctx(), false, false, false);
        }
        let b = r.bottom();
        if control(
            ui,
            box_at(x, b - 179., w, 44.),
            &text("new"),
            Glyph::Plus,
            Tone::Soft,
            enabled,
        )
        .on_hover_text("Ctrl + N")
        .clicked()
        {
            self.naming(false);
        }
        p.hline(x..=x + w, b - 117., Stroke::new(1_f32, EDGE));
        if control(
            ui,
            box_at(x, b - 106., w, 36.),
            &text("settings"),
            Glyph::Gear,
            Tone::Quiet,
            enabled,
        )
        .on_hover_text("Ctrl + ,")
        .clicked()
        {
            self.dialog = Some(Dialog::Graphics(self.mode));
        }
        if control(
            ui,
            box_at(x, b - 65., w, 34.),
            LANGUAGES[self.language].1,
            Glyph::None,
            Tone::Quiet,
            enabled,
        )
        .clicked()
        {
            self.dialog = Some(Dialog::Language(self.language, self.show_picker));
        }
        let foot = format!("{}   ·   {}", text("notice"), env!("CARGO_PKG_VERSION"));
        p.text(
            pos2(r.center().x, b - 17.),
            Align2::CENTER_CENTER,
            foot,
            FontId::proportional(11.),
            MUTED,
        );
    }

    fn main_area(&mut self, ui: &mut Ui, r: Rect, enabled: bool) {
        let lang = self.lang();
        let text = |key: &str| tr(lang, key);
        let p = ui.painter().clone();
        let x = r.left() + 30.;
        let y = r.top();
        let w = r.width() - 60.;
        let ready = self.sdk && self.profile().is_some();
        let id = self.profile().map(|p| p.id.clone()).unwrap_or_default();
        let name = self
            .profile()
            .map(|p| p.name.clone())
            .unwrap_or_else(|| text("workspace"));
        let header = box_at(x, y + 15., w - 110., 48.);
        if copy(&p, header, &name, head(29.), INK, 1) {
            ui.interact(
                header,
                ui.make_persistent_id("full-profile-name"),
                Sense::hover(),
            )
            .on_hover_text(&name);
        }
        let status = if !self.sdk {
            "needs_sdk"
        } else if ready && self.running {
            "online"
        } else if ready {
            "offline"
        } else {
            "android_ready"
        };
        p.circle_filled(
            pos2(x + 5., y + 70.),
            3.8,
            if self.running || self.sdk && !ready {
                MINT
            } else {
                MUTED
            },
        );
        let detail = format!("{}    /    {}", text(status), text(MODES[self.mode]));
        p.text(
            pos2(x + 17., y + 69.),
            Align2::LEFT_CENTER,
            detail,
            FontId::proportional(13.),
            MUTED,
        );
        if self.profile().is_some() {
            if control(
                ui,
                box_at(x + w - 86., y + 23., 38., 38.),
                &text("rename"),
                Glyph::Rename,
                Tone::Soft,
                enabled,
            )
            .clicked()
            {
                self.naming(true);
            }
            if control(
                ui,
                box_at(x + w - 38., y + 23., 38., 38.),
                &text("delete"),
                Glyph::Trash,
                Tone::Quiet,
                enabled,
            )
            .clicked()
            {
                self.dialog = Some(Dialog::Remove);
            }
        }

        let hero_box = box_at(x, y + 95., w, (r.height() - 398.).clamp(207., 350.));
        hero(&p, hero_box);
        let left = x + 26.;
        let info_w = 0.61 * w;
        let (heading, subtitle, cta, icon) = if !self.sdk {
            (
                text("setup"),
                text("setup_note"),
                text("install"),
                Glyph::Import,
            )
        } else if !ready {
            (text("first"), text("separate"), text("create"), Glyph::Plus)
        } else {
            (
                "Riot Mobile".into(),
                text(if self.cache || self.running {
                    "open_note"
                } else {
                    "setup_mobile"
                }),
                text("open"),
                Glyph::Play,
            )
        };
        let text_top = hero_box.top() + 17. + (hero_box.height() - 207.) * 0.22;
        p.text(
            pos2(left, text_top),
            Align2::LEFT_TOP,
            "ANDROID  13",
            FontId::monospace(12.),
            CORAL,
        );
        copy(
            &p,
            box_at(left, text_top + 20., info_w, 46.),
            &heading,
            head(if w < 670. { 30. } else { 36. }),
            INK,
            1,
        );
        copy(
            &p,
            box_at(left, text_top + 66., info_w - 9., 55.),
            &subtitle,
            FontId::proportional(14.5),
            Color32::from_rgb(223, 204, 217),
            3,
        );
        let by = hero_box.bottom() - 68. - (hero_box.height() - 207.) * 0.16;
        let primary = (w * 0.325).clamp(190., 230.);
        if control(
            ui,
            box_at(left, by, primary, 45.),
            &cta,
            icon,
            Tone::Solid,
            enabled,
        )
        .clicked()
        {
            if !self.sdk {
                self.start(ui.ctx(), Action::SetupPlan);
            } else if !ready {
                self.naming(false);
            } else {
                self.launch(ui.ctx(), false, false, false);
            }
        }
        if ready
            && control(
                ui,
                box_at(left + primary + 10., by, 150., 45.),
                &text("android"),
                Glyph::Phone,
                Tone::Soft,
                enabled,
            )
            .clicked()
        {
            self.launch(ui.ctx(), false, true, false);
        }

        let row_y = hero_box.bottom() + 18.;
        if ready {
            p.text(
                pos2(x, row_y),
                Align2::LEFT_TOP,
                text("tools"),
                head(15.),
                MUTED,
            );
            let card_w = (w - 24.) / 3.;
            let actions = [
                ("shortcut_action", Glyph::Shortcut),
                ("cold", Glyph::Reset),
                ("stop", Glyph::Stop),
            ];
            for (i, (key, glyph)) in actions.into_iter().enumerate() {
                let card = box_at(x + i as f32 * (card_w + 12.), row_y + 29., card_w, 82.);
                let active = enabled
                    && match key {
                        "stop" => self.running,
                        "cold" => !self.running,
                        _ => true,
                    };
                if control(ui, card, &text(key), glyph, Tone::Card, active).clicked() {
                    match key {
                        "shortcut_action" => self.start(ui.ctx(), Action::Shortcut(id.clone())),
                        "cold" => self.launch(ui.ctx(), true, false, false),
                        _ => self.start(ui.ctx(), Action::Stop(id.clone())),
                    }
                }
            }
        } else {
            let panel = box_at(x, row_y + 12., w, 94.);
            surface(&p, panel, 13, RAIL, EDGE);
            let at = panel.left_center() + vec2(32., 0.);
            p.circle_filled(at, 18., PANEL);
            glyph(&p, Glyph::Phone, at, 19., MUTED);
            let body = if !self.sdk {
                "setup_size"
            } else if self.cache {
                "setup_cached"
            } else {
                "setup_mobile"
            };
            copy(
                &p,
                box_at(x + 63., panel.top() + 5., w - 85., 84.),
                &text(body),
                FontId::proportional(14.),
                MUTED,
                4,
            );
        }
        self.sources(ui, box_at(x, row_y + 125., w, 84.), enabled);
        self.status_bar(ui, box_at(x, r.bottom() - 61., w, 54.));
    }

    fn sources(&mut self, ui: &Ui, r: Rect, enabled: bool) {
        let lang = self.lang();
        let p = ui.painter();
        let ready = enabled && self.sdk && self.profile().is_some();
        let hovering = ready && ui.ctx().input(|i| !i.raw.hovered_files.is_empty());
        let (heading, detail, icon, accent) = if hovering {
            ("drop_now", "drop_consent", Glyph::Import, GOLD)
        } else if !self.sdk || self.profile().is_none() {
            ("local_file", "local_profile", Glyph::Import, MUTED)
        } else if self.status == "validating_local" {
            ("copy_checking", "copy_checks", Glyph::Import, GOLD)
        } else if self.failed
            && matches!(
                self.status.as_str(),
                "local_rejected" | "local_format" | "local_tools"
            )
        {
            ("copy_rejected", "copy_retry", Glyph::Alert, CORAL)
        } else if self.status == "local_imported" && !self.failed {
            ("copy_verified", "local_imported", Glyph::Check, MINT)
        } else {
            (
                "drop_here",
                if self.cache {
                    "phone_copy"
                } else {
                    "drop_consent"
                },
                Glyph::Import,
                INK,
            )
        };
        surface(p, r, 13, RAIL, if hovering { GOLD } else { EDGE });
        let at = r.left_center() + vec2(30., 0.);
        p.circle_filled(at, 18., PANEL);
        glyph(p, icon, at, 19., accent);

        let usb = box_at(r.right() - 153., r.center().y - 20., 139., 40.);
        let file = box_at(usb.left() - 132., usb.top(), 124., 40.);
        let left = r.left() + 58.;
        let width = file.left() - left - 12.;
        let title_slot = box_at(left, r.top() + 9., width, 23.);
        let sub_slot = box_at(left, r.top() + 33., width, 42.);
        let title = tr(lang, heading);
        let sub = tr(lang, detail);
        let clipped_title = copy(p, title_slot, &title, head(14.5), accent, 1);
        let clipped_sub = copy(p, sub_slot, &sub, FontId::proportional(13.5), MUTED, 2);
        if clipped_title || clipped_sub {
            ui.interact(
                title_slot.union(sub_slot),
                ui.make_persistent_id("source_info"),
                Sense::hover(),
            )
            .on_hover_text(format!("{title}\n{sub}"));
        }
        if control(
            ui,
            file,
            &tr(lang, "local_file"),
            Glyph::None,
            Tone::Soft,
            ready,
        )
        .on_hover_text(tr(
            lang,
            if ready {
                "local_title"
            } else {
                "local_profile"
            },
        ))
        .clicked()
        {
            self.dialog = Some(self.local_dialog(None));
        }
        if control(
            ui,
            usb,
            &tr(lang, "phone_short"),
            Glyph::None,
            Tone::Soft,
            enabled && self.sdk,
        )
        .on_hover_text(tr(lang, if self.sdk { "phone" } else { "needs_sdk" }))
        .clicked()
        {
            self.dialog = Some(Dialog::Phone(false));
        }
    }

    fn status_bar(&mut self, ui: &mut Ui, r: Rect) {
        let p = ui.painter();
        p.hline(r.x_range(), r.top(), Stroke::new(1_f32, EDGE));
        let busy = self.worker.is_some();
        let can_cancel = self.worker.as_ref().is_some_and(|job| job.can_cancel);
        let accent = if self.failed {
            CORAL
        } else if busy {
            GOLD
        } else {
            MINT
        };
        let mut fields = self.status.split('|');
        let key = fields.next().unwrap_or_default();
        let tools = self.worker.as_ref().is_some_and(|job| job.tools);
        let mut line = tr(
            self.lang(),
            match (tools, key) {
                (true, "downloading") => "downloading_tools",
                (true, "extracting") => "extracting_tools",
                _ => key,
            },
        );
        let mut progress = None;
        if key == "downloading"
            && let (Some(bytes), Some(total)) = (
                fields.next().and_then(|v| v.parse::<u64>().ok()),
                fields.next().and_then(|v| v.parse::<u64>().ok()),
            )
            && total > 0
        {
            let percent = (bytes as f32 / total as f32).clamp(0., 1.);
            line.push_str(&format!(
                "   {:.0}%   ·   {} / {} MB",
                percent * 100.,
                bytes / 1_048_576,
                total / 1_048_576
            ));
            progress = Some(percent);
        }
        let c = r.left_center() + vec2(10., 0.);
        if busy {
            let angle = ui.input(|i| i.time) as f32 * 4.;
            p.line(
                (0..=18)
                    .map(|i| c + Vec2::angled(angle + i as f32 * 0.25) * 8.)
                    .collect(),
                Stroke::new(2_f32, accent),
            );
            if let Some(ratio) = progress {
                p.hline(
                    r.left()..=r.left() + r.width() * ratio,
                    r.top(),
                    Stroke::new(2_f32, accent),
                );
            }
        } else {
            glyph(
                p,
                if self.failed {
                    Glyph::Alert
                } else {
                    Glyph::Check
                },
                c,
                20.,
                accent,
            );
        }
        let slot = box_at(
            r.left() + 30.,
            r.top(),
            r.width() - if can_cancel || self.failed { 193. } else { 32. },
            r.height(),
        );
        if copy(
            p,
            slot,
            &line,
            FontId::proportional(14.),
            if self.failed { CORAL } else { INK },
            2,
        ) {
            ui.interact(slot, ui.make_persistent_id("status-full"), Sense::hover())
                .on_hover_text(&line);
        }
        let button = box_at(r.right() - 149., r.center().y - 18., 149., 36.);
        if let Some(job) = self.worker.as_ref().filter(|w| w.can_cancel) {
            let caption = tr(
                self.lang(),
                if key == "waiting_play" {
                    "cancel_wait"
                } else {
                    "cancel"
                },
            );
            if control(
                ui,
                button,
                &caption,
                Glyph::Close,
                Tone::Soft,
                !job.cancel.load(Ordering::Acquire),
            )
            .clicked()
            {
                job.cancel.store(true, Ordering::Release);
            }
        } else if self.failed
            && control(
                ui,
                button,
                &tr(self.lang(), "details"),
                Glyph::Arrow,
                Tone::Soft,
                true,
            )
            .clicked()
        {
            self.dialog = Some(Dialog::Error);
        }
    }

    fn modal(&mut self, ctx: &Context) {
        let Some(mut page) = self.dialog.take() else {
            return;
        };
        let lang = match &page {
            Dialog::Language(idx, _) => LANGUAGES[*idx].0,
            _ => self.lang(),
        };
        let t = |key: &str| tr(lang, key);
        let mut submit = None;
        let mut choose_file = false;
        let mut replace = None;
        let mut dismiss = false;
        let title = match &page {
            Dialog::Name { rename: true, .. } => "rename",
            Dialog::Name { .. } => "new",
            Dialog::Remove => "delete",
            Dialog::Language(..) => "language_prompt",
            Dialog::Graphics(_) => "graphics",
            Dialog::Phone(_) => "phone",
            Dialog::Local(..) => "local_title",
            Dialog::Terms(..) => "licenses",
            Dialog::Play(_) => "needs_play",
            Dialog::Error => "details",
        };
        let frame = Frame::new()
            .fill(RAIL)
            .stroke(Stroke::new(1_f32, EDGE))
            .corner_radius(17)
            .inner_margin(26);
        let response = Modal::new(Id::new(title))
            .frame(frame)
            .backdrop_color(Color32::from_black_alpha(170))
            .show(ctx, |ui| {
                ui.set_width(if matches!(page, Dialog::Terms(..) | Dialog::Local(..)) {
                    620.
                } else {
                    490.
                });
                ui.label(RichText::new(t(title)).font(head(23.)));
                ui.add_space(4.);
                let mut ok = true;
                let mut accept = "save";
                let mut enter = false;
                match &mut page {
                    Dialog::Language(selected, ask) => {
                        for (n, (_, label)) in LANGUAGES.iter().enumerate() {
                            ui.radio_value(selected, n, *label);
                        }
                        ui.separator();
                        ui.checkbox(ask, t("ask_language"));
                        accept = "continue";
                    }
                    Dialog::Graphics(mode) => {
                        for (n, value) in MODES.iter().enumerate() {
                            ui.radio_value(mode, n, t(value));
                        }
                        ui.label(RichText::new(t("graphics_note")).color(MUTED));
                    }
                    Dialog::Name {
                        rename,
                        name,
                        focus,
                    } => {
                        let input = TextEdit::singleline(name)
                            .hint_text(t("name"))
                            .desired_width(f32::INFINITY)
                            .font(head(17.))
                            .margin(Margin::symmetric(12, 11))
                            .char_limit(64);
                        let edit = ui.add(input);
                        if *focus {
                            edit.request_focus();
                            *focus = false;
                        }
                        enter = edit.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
                        let duplicate = self.profiles.iter().enumerate().any(|(idx, p)| {
                            (!*rename || idx != self.chosen)
                                && p.name.to_lowercase() == name.trim().to_lowercase()
                        });
                        ok =
                            !name.trim().is_empty() && !name.chars().any(|c| c < ' ') && !duplicate;
                        if duplicate {
                            ui.colored_label(CORAL, t("duplicate_name"));
                        } else {
                            ui.label(RichText::new(t("separate")).color(MUTED));
                        }
                        if !*rename {
                            accept = if self.sdk { "create_open" } else { "create" };
                        }
                    }
                    Dialog::Remove => {
                        if let Some(p) = self.profile() {
                            ui.label(RichText::new(&p.name).font(head(18.)).color(CORAL));
                        }
                        ui.label(t("delete_note"));
                        accept = "delete";
                    }
                    Dialog::Phone(_) => {
                        ui.label(t("phone_consent"));
                        accept = "phone_short";
                    }
                    Dialog::Local(step) => {
                        let file = self.staged.as_ref().and_then(|d| d.file.as_deref());
                        if let Some(target) = &self.staged {
                            ui.label(
                                RichText::new(format!(
                                    "{}: {}",
                                    t("local_target"),
                                    target.target.name
                                ))
                                .font(head(18.))
                                .color(CORAL),
                            );
                        }
                        if let Some(name) = file.and_then(Path::file_name) {
                            ui.label(RichText::new(name.to_string_lossy()).monospace());
                        }
                        ui.label(t("local_note"));
                        ui.label(RichText::new(t("local_requirements")).color(MUTED));
                        accept = match step {
                            LocalStep::Unsupported => {
                                ui.colored_label(CORAL, t("local_disabled"));
                                "close"
                            }
                            LocalStep::NeedJava => {
                                ui.colored_label(GOLD, t("java_required"));
                                "close"
                            }
                            LocalStep::NeedTools => {
                                ui.colored_label(GOLD, t("tools_required"));
                                "review_tools"
                            }
                            LocalStep::ChooseFile => {
                                ui.colored_label(GOLD, t("local_scope"));
                                if file.is_some() {
                                    "local_confirm"
                                } else {
                                    "local_choose"
                                }
                            }
                        };
                        if !self.matches_target() {
                            ui.colored_label(CORAL, t("local_profile"));
                            accept = "close";
                        }
                    }
                    Dialog::Play(can_import) => {
                        ui.label(t(if *can_import {
                            "play_note"
                        } else {
                            "reinstall_note"
                        }));
                        let (_, file) = ui.allocate_space(vec2(ui.available_width(), 40.));
                        if control(ui, file, &t("local_title"), Glyph::Import, Tone::Soft, true)
                            .clicked()
                        {
                            replace = Some(self.local_dialog(None));
                        }
                        if *can_import {
                            let (_, r) = ui.allocate_space(vec2(ui.available_width(), 40.));
                            if control(ui, r, &t("phone"), Glyph::Phone, Tone::Soft, true).clicked()
                            {
                                replace = Some(Dialog::Phone(true));
                            }
                        }
                        accept = "play";
                    }
                    Dialog::Terms(body, agreed, for_product) => {
                        let tools = matches!(for_product, LicenceFor::Tools);
                        ui.label(t(if tools { "tools_notice" } else { "setup_size" }));
                        ScrollArea::vertical()
                            .id_salt("licenses")
                            .max_height((ctx.screen_rect().height() - 343.).clamp(140., 365.))
                            .show(ui, |ui| {
                                ui.add(
                                    Label::new(
                                        RichText::new(body.as_str())
                                            .font(FontId::monospace(12.))
                                            .color(MUTED),
                                    )
                                    .wrap()
                                    .selectable(true),
                                );
                            });
                        ui.checkbox(agreed, t("accept"));
                        ok = *agreed && self.worker.is_none();
                        accept = if tools { "install_tools" } else { "install" };
                    }
                    Dialog::Error => {
                        ui.label(t(&self.status));
                        accept = "close";
                    }
                }
                ui.add_space(6.);
                let (_, bar) = ui.allocate_space(vec2(ui.available_width(), 44.));
                if accept != "close"
                    && control(
                        ui,
                        box_at(bar.left(), bar.top(), 145., 44.),
                        &t("cancel"),
                        Glyph::None,
                        Tone::Quiet,
                        true,
                    )
                    .clicked()
                {
                    dismiss = true;
                }
                let tone = if matches!(page, Dialog::Remove) {
                    Tone::Danger
                } else {
                    Tone::Solid
                };
                let yes = control(
                    ui,
                    box_at(bar.right() - 216., bar.top(), 216., 44.),
                    &t(accept),
                    Glyph::None,
                    tone,
                    ok,
                );
                if yes.clicked() && accept == "close" {
                    dismiss = true;
                } else if (yes.clicked() || enter) && ok {
                    dismiss = true;
                    submit = match &mut page {
                        Dialog::Language(n, ask) => {
                            Some(Action::Language(LANGUAGES[*n].0.to_owned(), *ask))
                        }
                        Dialog::Graphics(n) => Some(Action::Mode(MODES[*n].to_owned())),
                        Dialog::Name { rename, name, .. } => {
                            if *rename {
                                self.profile()
                                    .map(|p| Action::Rename(p.id.clone(), name.clone()))
                            } else {
                                Some(Action::Create(name.clone()))
                            }
                        }
                        Dialog::Remove => self.profile().map(|p| Action::Delete(p.id.clone())),
                        Dialog::Phone(resume) => {
                            self.resume_import = *resume;
                            Some(Action::ImportPhone)
                        }
                        Dialog::Local(step) => match step {
                            LocalStep::ChooseFile
                                if self.staged.as_ref().is_some_and(|d| d.file.is_some()) =>
                            {
                                self.confirmed_local()
                            }
                            LocalStep::ChooseFile => {
                                choose_file = true;
                                None
                            }
                            LocalStep::NeedTools => Some(Action::ToolsPlan),
                            _ => None,
                        },
                        Dialog::Terms(body, _, for_product) => {
                            let approved = std::mem::take(body);
                            Some(match for_product {
                                LicenceFor::Android => Action::InstallSdk(approved),
                                LicenceFor::Tools => Action::InstallTools(approved),
                            })
                        }
                        Dialog::Play(_) => self.profile().map(|p| Action::Launch {
                            id: p.id.clone(),
                            cold: false,
                            android_only: false,
                            allow_play: true,
                        }),
                        Dialog::Error => None,
                    };
                }
            });
        if response.should_close() {
            return;
        }
        if choose_file {
            // File picker and drag/drop share the same explicit confirmation step.
            if !self.smoke
                && let Some(file) = rfd::FileDialog::new()
                    .set_title(t("local_choose"))
                    .add_filter("Riot Mobile", FILE_TYPES)
                    .pick_file()
            {
                self.dialog = Some(self.local_dialog(Some(file)));
            }
        } else if let Some(next) = replace {
            self.dialog = Some(next);
        } else if let Some(action) = submit {
            self.start(ctx, action);
        } else if !dismiss {
            self.dialog = Some(page);
        }
    }

    fn draw(&mut self, ctx: &Context) {
        self.receive_files(ctx);
        if !self.smoke {
            self.keyboard(ctx);
        }
        CentralPanel::default()
            .frame(Frame::new().fill(BG))
            .show(ctx, |ui| {
                ScrollArea::both()
                    .id_salt("workspace")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        let size = ui.available_size().max(vec2(900., 600.));
                        let (_, r) = ui.allocate_space(size);
                        let left = (size.x * 0.25).clamp(242., 296.);
                        let enabled = self.worker.is_none() && self.dialog.is_none();
                        self.rail(ui, box_at(r.left(), r.top(), left, size.y), enabled);
                        self.main_area(
                            ui,
                            box_at(r.left() + left, r.top(), size.x - left, size.y),
                            enabled,
                        );
                    });
            });
        self.modal(ctx);
        // Keep only an explicitly chosen draft while displaying the separate tools licences.
        if !matches!(
            self.dialog,
            Some(Dialog::Local(_) | Dialog::Terms(.., LicenceFor::Tools))
        ) && !self.worker.as_ref().is_some_and(|w| w.tools)
        {
            self.staged = None;
        }
    }

    fn sample() -> Self {
        // A self-contained, offscreen verification fixture, not a loaded user directory.
        let profiles = ["Main", "Practice", "Tournament"]
            .iter()
            .enumerate()
            .map(|(i, name)| Profile {
                id: format!("{:032x}", i + 1),
                name: name.to_string(),
            })
            .collect();
        Self {
            paths: Paths {
                root: Default::default(),
            },
            profiles,
            chosen: 0,
            language: 1,
            show_picker: false,
            mode: 0,
            sdk: true,
            cache: true,
            staged: None,
            running: false,
            next_refresh: Instant::now(),
            worker: None,
            dialog: None,
            status: "ready".into(),
            failed: false,
            resume_import: false,
            reveal_selection: true,
            smoke: true,
            frames: 0,
        }
    }
}

impl eframe::App for Launcher {
    fn update(&mut self, ctx: &Context, _frame: &mut eframe::Frame) {
        if !self.smoke {
            self.poll(ctx);
        }
        self.draw(ctx);
        if self.smoke {
            self.frames += 1;
            if self.frames >= 4 {
                ctx.send_viewport_cmd(ViewportCommand::Close);
            } else {
                ctx.request_repaint();
            }
        }
    }
}

impl Drop for Launcher {
    fn drop(&mut self) {
        if let Some(job) = &self.worker {
            job.cancel.store(true, Ordering::Release);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn tools_are_never_offered_in_place_of_a_missing_java_or_trust_pin() {
        assert_eq!(LocalStep::next(false, true, true), LocalStep::Unsupported);
        assert_eq!(LocalStep::next(true, false, false), LocalStep::NeedJava);
        assert_eq!(LocalStep::next(true, true, false), LocalStep::NeedTools);
        assert_eq!(LocalStep::next(true, true, true), LocalStep::ChooseFile);
    }

    #[test]
    fn dropped_file_is_a_draft_until_confirmed_and_cannot_retarget() {
        let mut demo = Launcher::sample();
        demo.select(1);
        demo.dialog = Some(Dialog::Play(true));
        let target = demo.profile().unwrap().id.clone();
        let file = PathBuf::from(r"C:\Demo\Riot Mobile.APKM");
        let ctx = Context::default();
        configure(&ctx);
        let input = RawInput {
            dropped_files: vec![DroppedFile {
                path: Some(file.clone()),
                ..Default::default()
            }],
            ..Default::default()
        };
        let _ = ctx.run(input, |ctx| demo.draw(ctx));
        assert!(demo.worker.is_none());
        assert!(matches!(
            demo.dialog,
            Some(Dialog::Local(LocalStep::ChooseFile))
        ));
        assert_eq!(demo.staged.as_ref().unwrap().target.id, target);
        // A second drag cannot silently swap a pending choice under an active consent dialog.
        let second = RawInput {
            dropped_files: vec![DroppedFile {
                path: Some(PathBuf::from(r"C:\Demo\Replacement.apk")),
                ..Default::default()
            }],
            ..Default::default()
        };
        let _ = ctx.run(second, |ctx| demo.draw(ctx));
        assert_eq!(demo.staged.as_ref().unwrap().file.as_ref(), Some(&file));
        demo.select(2);
        assert!(demo.confirmed_local().is_none());
        demo.select(1);
        demo.dialog = Some(demo.local_dialog(Some(file.clone())));
        assert!(
            matches!(demo.confirmed_local(),Some(Action::ImportLocal(id,path)) if id == target && path == file)
        );
        assert!(demo.confirmed_local().is_none());
    }

    #[test]
    fn escape_discards_a_drop_and_does_not_start_a_worker() {
        let ctx = Context::default();
        configure(&ctx);
        let mut demo = Launcher::sample();
        demo.dialog = Some(demo.local_dialog(Some(PathBuf::from(r"C:\Demo\Example.apk"))));
        let _ = ctx.run(Default::default(), |ctx| demo.draw(ctx));
        let input = RawInput {
            events: vec![Event::Key {
                key: Key::Escape,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: Modifiers::NONE,
            }],
            ..Default::default()
        };
        let _ = ctx.run(input, |ctx| demo.draw(ctx));
        assert!(demo.dialog.is_none() && demo.staged.is_none() && demo.worker.is_none());
        assert!(demo.confirmed_local().is_none());
    }

    #[test]
    fn drop_rejects_bad_formats_missing_targets_and_multiple_files() {
        let ctx = Context::default();
        configure(&ctx);
        let mut demo = Launcher::sample();
        for path in [
            r"C:\Demo\setup.exe",
            r"\\server\share\game.apk",
            "relative.apk",
            "bad.apk.exe",
        ] {
            assert!(matches!(
                demo.local_dialog(Some(PathBuf::from(path))),
                Dialog::Error
            ));
        }
        let file = DroppedFile {
            path: Some(PathBuf::from(r"C:\Demo\Example.apk")),
            ..Default::default()
        };
        let input = RawInput {
            dropped_files: vec![file.clone(), file.clone()],
            ..Default::default()
        };
        let _ = ctx.run(input, |ctx| demo.draw(ctx));
        assert!(matches!(demo.dialog, Some(Dialog::Error)));
        assert_eq!(demo.status, "local_format");
        demo.profiles.clear();
        assert!(matches!(demo.local_dialog(file.path), Dialog::Error));
        assert_eq!(demo.status, "local_profile");
        assert!(demo.worker.is_none() && demo.staged.is_none());
    }

    #[test]
    fn cancelling_the_file_picker_does_not_dispatch_an_action() {
        let mut demo = Launcher::sample();
        demo.dialog = Some(demo.local_dialog(None));
        assert!(demo.matches_target());
        assert!(demo.confirmed_local().is_none());
        assert!(demo.staged.is_none() && demo.worker.is_none());
    }

    #[test]
    fn native_surfaces_render_without_app_data_or_device_access() {
        let ctx = Context::default();
        configure(&ctx);
        for n in 0..LANGUAGES.len() {
            let mut demo = Launcher::sample();
            demo.language = n;
            for (w, h) in [(910., 610.), (1100., 720.)] {
                for state in 0..21 {
                    demo.cache = !matches!(state, 11..=14 | 16);
                    demo.staged = Some(LocalDraft {
                        target: demo.profiles[0].clone(),
                        file: (state != 11).then(|| PathBuf::from(r"C:\Demo\Example.apk")),
                    });
                    demo.failed = state == 14;
                    demo.status = match state {
                        13 => "validating_local",
                        15 => "local_imported",
                        14 => "local_rejected",
                        _ => "ready",
                    }
                    .into();
                    demo.sdk = state != 0;
                    demo.dialog = match state {
                        2 => Some(Dialog::Language(n, false)),
                        3 => Some(Dialog::Graphics(1)),
                        4 => Some(Dialog::Play(true)),
                        10 => Some(Dialog::Play(false)),
                        11 => Some(Dialog::Local(LocalStep::ChooseFile)),
                        12 => Some(Dialog::Local(LocalStep::ChooseFile)),
                        18 => Some(Dialog::Local(LocalStep::NeedJava)),
                        19 => Some(Dialog::Local(LocalStep::NeedTools)),
                        20 => Some(Dialog::Local(LocalStep::Unsupported)),
                        5 => Some(Dialog::Phone(false)),
                        6 => Some(Dialog::Name {
                            rename: false,
                            name: "Збірна".into(),
                            focus: true,
                        }),
                        7 => Some(Dialog::Terms(
                            "Licence check".into(),
                            false,
                            LicenceFor::Android,
                        )),
                        17 => Some(Dialog::Terms(
                            "Tool licence".into(),
                            false,
                            LicenceFor::Tools,
                        )),
                        8 => Some(Dialog::Remove),
                        9 => Some(Dialog::Error),
                        _ => None,
                    };
                    demo.profiles[0].name = "Éї Ж".repeat(16);
                    let input = RawInput {
                        screen_rect: Some(box_at(0., 0., w, h)),
                        ..Default::default()
                    };
                    let frame = ctx.run(input, |ctx| demo.draw(ctx));
                    assert!(!frame.shapes.is_empty());
                    assert!(demo.worker.is_none());
                }
            }
        }
    }
}
