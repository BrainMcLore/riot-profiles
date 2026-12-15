//! Native egui primitives. All dimensions are logical points; the OS handles display scaling.
use eframe::egui::*;

pub const BG: Color32 = Color32::from_rgb(15, 17, 23);
pub const RAIL: Color32 = Color32::from_rgb(21, 24, 31);
pub const PANEL: Color32 = Color32::from_rgb(28, 32, 41);
pub const EDGE: Color32 = Color32::from_rgb(49, 55, 67);
pub const INK: Color32 = Color32::from_rgb(245, 246, 250);
pub const MUTED: Color32 = Color32::from_rgb(169, 178, 195);
pub const RED: Color32 = Color32::from_rgb(220, 49, 70);
pub const CORAL: Color32 = Color32::from_rgb(255, 110, 125);
pub const MINT: Color32 = Color32::from_rgb(99, 222, 179);
pub const GOLD: Color32 = Color32::from_rgb(248, 192, 107);

pub fn configure(ctx: &Context) {
    // Use Windows' own typefaces when available. Never redistribute OS fonts.
    let mut fonts = FontDefinitions::default();
    let mut heading = fonts.families[&FontFamily::Proportional].clone();
    if let Some(dir) = std::env::var_os("WINDIR") {
        let dir = std::path::PathBuf::from(dir).join("Fonts");
        for (file, family) in [("segoeui.ttf", "regular"), ("seguisb.ttf", "heading")] {
            if let Ok(bytes) = std::fs::read(dir.join(file)) {
                fonts
                    .font_data
                    .insert(family.into(), FontData::from_owned(bytes).into());
                let priority = if family == "regular" {
                    fonts.families.get_mut(&FontFamily::Proportional).unwrap()
                } else {
                    &mut heading
                };
                priority.insert(0, family.into());
            }
        }
    }
    fonts
        .families
        .insert(FontFamily::Name("heading".into()), heading);
    ctx.set_fonts(fonts);
    let mut style = (*ctx.style()).clone();
    style.visuals = Visuals::dark();
    style.visuals.override_text_color = Some(INK);
    style.visuals.selection.bg_fill = RED;
    style.visuals.selection.stroke = Stroke::new(1_f32, INK);
    style.visuals.widgets.hovered.bg_fill = EDGE;
    style.visuals.widgets.active.bg_fill = RED;
    style.visuals.widgets.inactive.bg_fill = PANEL;
    style.visuals.extreme_bg_color = BG;
    style.visuals.window_fill = RAIL;
    style.spacing.item_spacing = vec2(8.0, 10.0);
    style.spacing.interact_size.y = 25.0;
    style
        .text_styles
        .insert(TextStyle::Body, FontId::proportional(15.0));
    style.text_styles.insert(TextStyle::Button, head(14.0));
    ctx.set_style(style);
}

pub fn head(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("heading".into()))
}

pub fn box_at(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect::from_min_size(pos2(x, y), vec2(w, h))
}

pub fn surface(p: &Painter, r: Rect, rad: u8, color: Color32, border: Color32) {
    p.rect(
        r,
        rad,
        color,
        Stroke::new(1_f32, border),
        StrokeKind::Inside,
    );
}

/// Lay out text in a bounded slot. Never let a long name push action controls away.
pub fn copy(p: &Painter, r: Rect, text: &str, font: FontId, color: Color32, rows: usize) -> bool {
    let mut job = text::LayoutJob::simple(text.to_owned(), font, color, r.width().max(1.0));
    job.wrap.max_rows = rows;
    job.wrap.break_anywhere = rows == 1;
    let galley = p.layout_job(job);
    let clipped = galley.elided || galley.size().y > r.height() + 1.0;
    let at = pos2(
        r.left(),
        (r.center().y - galley.size().y * 0.5).max(r.top()),
    );
    p.with_clip_rect(r).galley(at, galley, color);
    clipped
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Glyph {
    Plus,
    Play,
    Phone,
    Import,
    Gear,
    Rename,
    Trash,
    Close,
    Reset,
    Shortcut,
    Check,
    Arrow,
    Alert,
    Stop,
    None,
}

pub fn glyph(p: &Painter, g: Glyph, c: Pos2, s: f32, color: Color32) {
    let q = |x: f32, y: f32| c + vec2(x, y) * (s / 20.);
    let pen = Stroke::new((s / 12.).max(1.35), color);
    let line = |x, y, u, v| {
        p.line_segment([q(x, y), q(u, v)], pen);
    };
    let square = |x, y, u, v, r: u8| {
        p.rect_stroke(
            Rect::from_two_pos(q(x, y), q(u, v)),
            r,
            pen,
            StrokeKind::Middle,
        );
    };
    match g {
        Glyph::Plus => {
            line(-7., 0., 7., 0.);
            line(0., -7., 0., 7.);
        }
        Glyph::Play => {
            p.add(Shape::convex_polygon(
                vec![q(-5., -7.), q(7., 0.), q(-5., 7.)],
                color,
                Stroke::NONE,
            ));
        }
        Glyph::Phone => {
            square(-5.5, -8.5, 5.5, 8.5, 3);
            line(-1.7, 5.4, 1.7, 5.4);
        }
        Glyph::Import => {
            line(0., -8., 0., 3.);
            line(-4.5, -1., 0., 3.5);
            line(0., 3.5, 4.5, -1.);
            line(-7., 3., -7., 7.);
            line(-7., 7., 7., 7.);
            line(7., 7., 7., 3.);
        }
        Glyph::Gear => {
            for (y, x) in [(-5., 3.), (0., -3.), (5., 2.)] {
                line(-8., y, x - 2., y);
                line(x + 2., y, 8., y);
                p.circle_stroke(q(x, y), s * 0.1, pen);
            }
        }
        Glyph::Rename => {
            p.line(
                vec![
                    q(-7., 7.),
                    q(-6., 2.),
                    q(4., -8.),
                    q(8., -4.),
                    q(-2., 6.),
                    q(-7., 7.),
                ],
                pen,
            );
            line(1., -5., 5., -1.);
        }
        Glyph::Trash => {
            line(-8., -5., 8., -5.);
            line(-3., -8., 3., -8.);
            p.line(vec![q(-6., -3.), q(-5., 7.), q(5., 7.), q(6., -3.)], pen);
            line(-2., -1., -2., 4.);
            line(2., -1., 2., 4.);
        }
        Glyph::Close => {
            line(-5.5, -5.5, 5.5, 5.5);
            line(-5.5, 5.5, 5.5, -5.5);
        }
        Glyph::Reset => {
            p.line(
                (0..=23)
                    .map(|i| {
                        let a = 3.7 - i as f32 * 0.226;
                        q(7. * a.cos(), 7. * a.sin())
                    })
                    .collect(),
                pen,
            );
            line(-7., -8., -7., -2.);
            line(-7., -2., -1., -2.);
        }
        Glyph::Shortcut => {
            p.line(
                vec![q(0., -6.), q(-7., -6.), q(-7., 7.), q(6., 7.), q(6., 0.)],
                pen,
            );
            line(-1., 1., 7., -7.);
            line(1., -7., 7., -7.);
            line(7., -7., 7., -1.);
        }
        Glyph::Check => {
            line(-7., 0., -2., 5.);
            line(-2., 5., 7., -5.);
        }
        Glyph::Arrow => {
            line(-2.5, -5., 2.5, 0.);
            line(2.5, 0., -2.5, 5.);
        }
        Glyph::Alert => {
            p.circle_stroke(c, s * 0.4, pen);
            line(0., -4., 0., 1.);
            p.circle_filled(q(0., 4.), s * 0.055, color);
        }
        Glyph::Stop => {
            square(-6., -6., 6., 6., 2);
        }
        Glyph::None => {}
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Tone {
    Solid,
    Soft,
    Quiet,
    Danger,
    Card,
}

pub fn control(ui: &Ui, r: Rect, label: &str, icon: Glyph, tone: Tone, enabled: bool) -> Response {
    let active = enabled && ui.is_enabled();
    let id = ui.make_persistent_id((
        label,
        icon as u8,
        r.left().round() as i32,
        r.top().round() as i32,
    ));
    let response = ui.interact(
        r,
        id,
        if active {
            Sense::click()
        } else {
            Sense::hover()
        },
    );
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, active, label));
    let hover = active && (response.hovered() || response.has_focus());
    let p = ui.painter();
    let fill = match tone {
        Tone::Solid => {
            if hover {
                Color32::from_rgb(236, 58, 79)
            } else {
                RED
            }
        }
        Tone::Danger => {
            if hover {
                RED
            } else {
                Color32::from_rgb(179, 39, 56)
            }
        }
        Tone::Quiet if !hover => Color32::TRANSPARENT,
        _ => {
            if hover {
                Color32::from_rgb(47, 53, 65)
            } else {
                PANEL
            }
        }
    };
    let fill = if !active {
        fill.gamma_multiply(0.6)
    } else if response.is_pointer_button_down_on() {
        fill.gamma_multiply(0.78)
    } else {
        fill
    };
    let border = if active && response.has_focus() {
        INK
    } else if matches!(tone, Tone::Soft | Tone::Card) {
        EDGE
    } else {
        Color32::TRANSPARENT
    };
    surface(p, r, if tone == Tone::Card { 13 } else { 9 }, fill, border);
    let fg = if !active {
        MUTED.gamma_multiply(0.8)
    } else if icon == Glyph::Trash {
        CORAL
    } else {
        INK
    };
    let icon_only = r.width() <= 44.0;
    let clipped = if tone == Tone::Card {
        glyph(
            p,
            icon,
            r.left_top() + vec2(23., 23.),
            21.,
            if active { CORAL } else { MUTED },
        );
        copy(
            p,
            r.shrink2(vec2(13., 2.)).intersect(box_at(
                r.left(),
                r.top() + 37.,
                r.width(),
                r.height() - 39.,
            )),
            label,
            head(14.),
            fg,
            2,
        )
    } else if icon_only {
        glyph(p, icon, r.center(), 18., fg);
        true
    } else {
        let gap = if icon == Glyph::None { 0. } else { 25. };
        let space = (r.width() - gap - 18.).max(10.);
        let mut size = 14.5;
        let mut width = p.layout_no_wrap(label.to_owned(), head(size), fg).size().x;
        if width > space {
            size = (size * space / width).max(12.);
            width = p.layout_no_wrap(label.to_owned(), head(size), fg).size().x;
        }
        let x = r.center().x - (width.min(space) + gap) * 0.5;
        glyph(p, icon, pos2(x + 8., r.center().y), 18., fg);
        copy(
            p,
            box_at(x + gap, r.top(), space, r.height()),
            label,
            head(size),
            fg,
            1,
        )
    };
    let response = if clipped {
        response.on_hover_text(label)
    } else {
        response
    };
    if active {
        response.on_hover_cursor(CursorIcon::PointingHand)
    } else {
        response
    }
}

/// An original folded-ribbon mark, reused on the illustrated phone screen.
pub fn mark(p: &Painter, c: Pos2, size: f32, color: Color32) {
    let at = |x: f32, y: f32| c + vec2(x, y) * size;
    for vertices in [
        vec![
            at(-0.45, -0.39),
            at(0.05, -0.39),
            at(-0.14, -0.15),
            at(-0.45, -0.15),
        ],
        vec![
            at(-0.45, -0.03),
            at(-0.2, -0.03),
            at(-0.2, 0.17),
            at(-0.45, 0.41),
        ],
        vec![
            at(0.21, -0.39),
            at(0.46, -0.39),
            at(-0.07, 0.41),
            at(-0.07, 0.04),
        ],
    ] {
        p.add(Shape::convex_polygon(vertices, color, Stroke::NONE));
    }
}

/// Scalable, dependency-free hero illustration. The copy and controls own the left area.
pub fn hero(p: &Painter, r: Rect) {
    surface(
        p,
        r,
        18,
        Color32::from_rgb(43, 27, 37),
        Color32::from_rgb(73, 40, 52),
    );
    let p = p.with_clip_rect(r.shrink(1.));
    let span = (r.width() * 0.43).min(395.);
    let map = |x: f32, y: f32| pos2(r.right() - span + x * span, r.top() + y * r.height());
    let poly = |xs: &[(f32, f32)], col| {
        p.add(Shape::convex_polygon(
            xs.iter().map(|&(x, y)| map(x, y)).collect(),
            col,
            Stroke::NONE,
        ));
    };
    poly(
        &[(-0.3, 1.), (0.15, 0.), (0.52, 0.), (0.08, 1.)],
        Color32::from_rgb(55, 28, 40),
    );
    poly(
        &[(-0.08, 1.), (0.36, 0.), (0.91, 0.), (0.47, 1.)],
        Color32::from_rgb(104, 34, 52),
    );
    poly(
        &[(0.17, 1.), (0.62, 0.), (0.88, 0.), (0.43, 1.)],
        Color32::from_rgb(202, 48, 70),
    );
    poly(
        &[(0.55, 1.), (1., 0.12), (1., 0.78), (0.89, 1.)],
        Color32::from_rgb(137, 34, 54),
    );
    poly(
        &[(0.054, 1.), (0.50, 0.), (0.52, 0.), (0.074, 1.)],
        Color32::from_rgb(238, 76, 94),
    );
    let c = map(0.56, 0.49);
    let h = (r.height() * 0.76).min(span * 0.75);
    let w = h * 0.54;
    let phone = Rect::from_center_size(c, vec2(w, h));
    p.rect_filled(
        phone.translate(vec2(9., 10.)),
        16,
        Color32::from_black_alpha(65),
    );
    surface(
        &p,
        phone,
        15,
        Color32::from_rgb(15, 17, 25),
        Color32::from_rgb(255, 164, 170),
    );
    let screen = phone.shrink(6.);
    p.rect_filled(screen, 11, Color32::from_rgb(79, 24, 41));
    p.rect_filled(
        Rect::from_center_size(screen.center_top() + vec2(0., 6.), vec2(w * 0.32, 6.)),
        4,
        BG,
    );
    p.circle_stroke(
        c,
        w * 0.34,
        Stroke::new(1_f32, Color32::from_rgb(151, 47, 63)),
    );
    p.circle_filled(c, w * 0.27, RED);
    mark(&p, c, w * 0.32, INK);
    p.rect_filled(
        Rect::from_center_size(screen.center_bottom() - vec2(0., 6.), vec2(w * 0.33, 2.)),
        2,
        INK,
    );
    for y in 0..5 {
        for x in 0..4 {
            p.circle_filled(
                map(0.84, 0.15) + vec2(x as f32 * 7., y as f32 * 7.),
                1.,
                Color32::from_white_alpha(110),
            );
        }
    }
}
