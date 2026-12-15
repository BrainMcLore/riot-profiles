//! Stable on-disk schema shared with Riot Profiles 0.x. Never migrate device data.
pub use crate::runtime::{adb, verify_profile};
use crate::{desktop, mobile, runtime, sdk};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::HashSet;
use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::os::windows::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
pub const IMAGE: &str = "system-images/android-33/google_apis_playstore/x86_64";
pub const PACKAGE: &str = "com.riotgames.mobile.leagueconnect";
pub const MODES: [&str; 5] = ["auto", "smooth", "host", "eco", "software"];
pub const LANGUAGES: [&str; 4] = ["en", "ru", "uk", "pt-PT"];
pub type Response<T> = Result<T, String>;

#[derive(Debug, Clone)]
pub struct Paths {
    pub root: PathBuf,
}

#[derive(Clone, Debug, Serialize, Deserialize, Eq, PartialEq)]
pub struct Profile {
    pub id: String,
    pub name: String,
}

#[derive(Debug, Clone)]
pub enum Event {
    Progress(String),
    Licenses(String),
}

#[derive(Debug, Clone)]
pub enum Action {
    Create(String),
    Rename(String, String),
    Delete(String),
    Launch {
        id: String,
        cold: bool,
        android_only: bool,
        allow_play: bool,
    },
    Stop(String),
    Shortcut(String),
    ImportPhone,
    ImportLocal(String, PathBuf),
    ToolsPlan,
    InstallTools(String),
    Mode(String),
    Language(String, bool),
    SetupPlan,
    InstallSdk(String),
}

impl Default for Paths {
    fn default() -> Self {
        let local = std::env::var_os("LOCALAPPDATA")
            .map(PathBuf::from)
            .or_else(|| {
                std::env::var_os("USERPROFILE").map(|p| PathBuf::from(p).join("AppData/Local"))
            })
            .expect("A local Windows user directory is required");
        Self {
            root: local.join("RiotProfiles"),
        }
    }
}

fn complete_sdk(sdk: &Path) -> bool {
    sdk.join("platform-tools/adb.exe").is_file()
        && sdk.join("emulator/emulator.exe").is_file()
        && sdk.join(IMAGE).join("system.img").is_file()
        && sdk.join(IMAGE).join("vendor.img").is_file()
}

pub fn valid_id(id: &str) -> bool {
    id.len() == 32
        && id
            .bytes()
            .all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c))
}

fn name(raw: &str) -> Response<String> {
    let clean = raw.trim();
    if clean.is_empty() || clean.chars().count() > 64 || raw.chars().any(|c| c < ' ') {
        return Err("invalid_name".into());
    }
    Ok(clean.to_string())
}

fn new_id() -> Response<String> {
    let mut bytes = [0u8; 16];
    getrandom::getrandom(&mut bytes).map_err(|_| "io")?;
    bytes[6] = (bytes[6] & 15) | 0x40;
    bytes[8] = (bytes[8] & 63) | 0x80;
    Ok(format!("{:032x}", u128::from_be_bytes(bytes)))
}

pub(crate) fn io<T>(r: std::io::Result<T>) -> Response<T> {
    r.map_err(|_| "io".to_owned())
}

// Junctions and other reparse points can redirect profile operations off disk.
pub(crate) fn local(path: &Path) -> Response<()> {
    match fs::symlink_metadata(path) {
        Ok(m) if m.file_attributes() & 0x400 != 0 => Err("invalid_data".into()),
        Ok(_) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(_) => Err("io".into()),
    }
}

pub fn lock(path: &Path) -> Response<File> {
    local(path)?;
    io(fs::create_dir_all(path.parent().ok_or("io")?))?;
    let file = io(OpenOptions::new()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .open(path))?;
    file.try_lock().map_err(|_| "busy")?;
    Ok(file)
}

pub(crate) fn atomic_write(path: &Path, contents: &[u8]) -> Response<()> {
    local(path)?;
    let parent = path.parent().ok_or("io")?;
    io(fs::create_dir_all(parent))?;
    let mut tmp = io(tempfile::NamedTempFile::new_in(parent))?;
    io(tmp.write_all(contents))?;
    io(tmp.as_file().sync_all())?;
    tmp.persist(path).map_err(|_| "save_failed")?;
    Ok(())
}

pub fn write_json(path: &Path, value: &impl Serialize) -> Response<()> {
    let bytes = serde_json::to_vec_pretty(value).map_err(|_| "invalid_data")?;
    atomic_write(path, &bytes)
}

pub(crate) fn read_json(path: &Path) -> Response<Value> {
    local(path)?;
    let metadata = io(fs::metadata(path))?;
    if !metadata.is_file() || metadata.len() > 16 * 1024 * 1024 {
        return Err("invalid_data".into());
    }
    serde_json::from_slice(&io(fs::read(path))?).map_err(|_| "invalid_data".into())
}

impl Paths {
    pub fn sdk(&self) -> PathBuf {
        let local = self.root.join("sdk");
        if !complete_sdk(&local) {
            if let Some(external) = std::env::var_os("RIOT_PROFILES_SDK")
                .map(PathBuf::from)
                .filter(|p| p.is_absolute() && complete_sdk(p))
            {
                return external;
            }
        }
        local
    }

    pub fn sdk_ready(&self) -> bool {
        complete_sdk(&self.sdk())
    }
    pub fn data(&self) -> PathBuf {
        self.root.join("data")
    }
    pub fn avds(&self) -> PathBuf {
        self.data().join("avd")
    }
    pub fn avd(&self, profile: &Profile) -> PathBuf {
        self.avds().join(format!("rp_{}.avd", profile.id))
    }
    pub fn index(&self) -> PathBuf {
        self.data().join("profiles.json")
    }
    pub fn preferences(&self) -> Value {
        read_json(&self.data().join("settings.json"))
            .ok()
            .filter(Value::is_object)
            .unwrap_or_else(|| json!({}))
    }
    pub fn mode(&self) -> String {
        read_json(&self.root.join("performance.json"))
            .ok()
            .and_then(|v| {
                v["mode"]
                    .as_str()
                    .filter(|s| MODES.contains(s))
                    .map(str::to_owned)
            })
            .unwrap_or_else(|| "auto".into())
    }
    pub fn local_supported(&self) -> bool {
        crate::preload::SIGNER.len() == 64
    }
    pub fn java_ready(&self) -> bool {
        crate::preload::java().is_some()
    }
    pub fn local_tools(&self) -> bool {
        crate::preload::tools(self).is_some()
    }
    pub fn cache_ready(&self) -> bool {
        mobile::cache_ready(self)
    }
    pub fn profile_running(&self, profile: &Profile) -> bool {
        valid_id(&profile.id) && runtime::live_hint(self, profile)
    }

    pub(crate) fn validate(&self) -> Response<()> {
        for p in [&self.root, &self.data(), &self.avds()] {
            local(p)?;
        }
        Ok(())
    }

    fn document(&self) -> Response<(Value, Vec<Profile>)> {
        self.validate()?;
        let path = self.index();
        local(&path)?;
        if !io(path.try_exists())? {
            return Ok((json!({"schema":1,"profiles":[]}), vec![]));
        }
        let doc = read_json(&path)?;
        if doc["schema"].as_i64() != Some(1) {
            return Err("invalid_data".into());
        }
        let profiles: Vec<Profile> =
            serde_json::from_value(doc["profiles"].clone()).map_err(|_| "invalid_data")?;
        let mut ids = HashSet::new();
        for p in &profiles {
            if !valid_id(&p.id) || !ids.insert(&p.id) || name(&p.name).is_err() {
                return Err("invalid_data".into());
            }
        }
        Ok((doc, profiles))
    }

    pub fn profiles(&self) -> Response<Vec<Profile>> {
        self.document().map(|(_, p)| p)
    }

    pub fn get(&self, id: &str) -> Response<Profile> {
        if !valid_id(id) {
            return Err("invalid_profile".into());
        }
        let p = self
            .profiles()?
            .into_iter()
            .find(|p| p.id == id)
            .ok_or("not_found")?;
        local(&self.avd(&p))?;
        Ok(p)
    }

    fn descriptor(&self, p: &Profile) -> PathBuf {
        self.avds().join(format!("rp_{}.ini", p.id))
    }

    pub(crate) fn initialize(&self, p: &Profile) -> Response<()> {
        if !valid_id(&p.id) {
            return Err("invalid_profile".into());
        }
        self.validate()?;
        let avd = self.avd(p);
        local(&avd)?;
        io(fs::create_dir_all(&avd))?;
        let descriptor = self.descriptor(p);
        local(&descriptor)?;
        let text = format!(
            "avd.ini.encoding=UTF-8\npath={}\ntarget=android-33\n",
            avd.display()
        );
        if fs::read_to_string(&descriptor)
            .unwrap_or_default()
            .replace("\r\n", "\n")
            != text
        {
            atomic_write(&descriptor, text.as_bytes())?;
        }
        let config = avd.join("config.ini");
        local(&config)?;
        if !io(config.try_exists())? {
            let text = include_str!("avd.ini")
                .replace("{id}", &p.id)
                .replace("{image}", &self.sdk().join(IMAGE).to_string_lossy());
            atomic_write(&config, text.as_bytes())?;
        }
        Ok(())
    }

    fn update(&self, id: Option<&str>, raw_name: &str) -> Response<()> {
        let name = name(raw_name)?;
        let _lock = lock(&self.data().join("profiles.lock"))?;
        let (mut doc, profiles) = self.document()?;
        if profiles
            .iter()
            .any(|p| Some(p.id.as_str()) != id && p.name.to_lowercase() == name.to_lowercase())
        {
            return Err("duplicate_name".into());
        }
        let entries = doc["profiles"].as_array_mut().ok_or("invalid_data")?;
        if let Some(id) = id {
            let i = profiles
                .iter()
                .position(|p| p.id == id)
                .ok_or("not_found")?;
            entries[i]["name"] = json!(name);
        } else {
            let p = Profile {
                name,
                id: new_id()?,
            };
            if self.avd(&p).exists() || self.descriptor(&p).exists() {
                return Err("busy".into());
            }
            self.initialize(&p)?;
            atomic_write(&self.avd(&p).join("install-mobile.pending"), b"")?;
            entries.push(json!(p));
        }
        write_json(&self.index(), &doc)
    }

    fn delete(&self, id: &str) -> Response<()> {
        let _lock = lock(&self.data().join("profiles.lock"))?;
        let _launch = lock(&self.data().join("launch.lock"))?;
        let (mut doc, profiles) = self.document()?;
        let i = profiles
            .iter()
            .position(|p| p.id == id)
            .ok_or("not_found")?;
        let p = &profiles[i];
        let avd = self.avd(p);
        local(&avd)?;
        local(&self.descriptor(p))?;
        if runtime::live_hint(self, p) || runtime::running_port(self, p)?.is_some() {
            return Err("already_running".into());
        }
        doc["profiles"]
            .as_array_mut()
            .ok_or("invalid_data")?
            .remove(i);
        // Detach, then commit the index; restore the directory on write failure.
        let trash = self.avds().join(format!(".removed-{}", new_id()?));
        let present = io(avd.try_exists())?;
        if present {
            io(fs::rename(&avd, &trash))?;
        }
        if let Err(err) = write_json(&self.index(), &doc) {
            if present {
                io(fs::rename(&trash, &avd))?;
            }
            return Err(err);
        }
        if self.descriptor(p).is_file() {
            io(fs::remove_file(self.descriptor(p)))?;
        }
        if present {
            io(fs::remove_dir_all(&trash))?;
        }
        Ok(())
    }
}

pub fn execute(
    paths: &Paths,
    action: Action,
    progress: &dyn Fn(Event),
    cancel: &AtomicBool,
) -> Response<String> {
    if cancel.load(Ordering::Acquire) {
        return Err("canceled".into());
    }
    paths.validate()?;
    let status = match action {
        Action::Create(name) => {
            paths.update(None, &name)?;
            "created"
        }
        Action::Rename(id, name) => {
            paths.update(Some(&id), &name)?;
            "renamed"
        }
        Action::Delete(id) => {
            paths.delete(&id)?;
            "deleted"
        }
        Action::Launch {
            id,
            cold,
            android_only,
            allow_play,
        } => {
            runtime::launch(
                paths,
                &paths.get(&id)?,
                cold,
                android_only,
                allow_play,
                progress,
                cancel,
            )?;
            if android_only {
                "android_ready"
            } else {
                "launched"
            }
        }
        Action::Stop(id) => {
            runtime::stop(paths, &paths.get(&id)?, progress)?;
            "stopped"
        }
        Action::Shortcut(id) => {
            desktop::shortcut(&paths.get(&id)?)?;
            "shortcut"
        }
        Action::ImportLocal(id, file) => {
            let profile = paths.get(&id)?;
            crate::preload::import(paths, &profile, &file, progress, cancel)?;
            "local_imported"
        }
        Action::ToolsPlan => {
            progress(Event::Licenses(sdk::tools_plan(paths)?));
            "licenses"
        }
        Action::InstallTools(accepted) => {
            sdk::install_tools(paths, &accepted, progress, cancel)?;
            "tools_ready"
        }
        Action::ImportPhone => {
            if !paths.sdk_ready() {
                return Err("needs_sdk".into());
            }
            mobile::import_phone(paths, progress, cancel)?;
            "imported"
        }
        Action::Mode(mode) => {
            if !MODES.contains(&mode.as_str()) {
                return Err("invalid_data".into());
            }
            write_json(&paths.root.join("performance.json"), &json!({"mode":mode}))?;
            "saved"
        }
        Action::Language(language, show) => {
            if !LANGUAGES.contains(&language.as_str()) {
                return Err("invalid_data".into());
            }
            let mut prefs = paths.preferences();
            prefs["language"] = json!(language);
            prefs["show_language_picker"] = json!(show);
            write_json(&paths.data().join("settings.json"), &prefs)?;
            "saved"
        }
        Action::SetupPlan => {
            progress(Event::Licenses(sdk::plan()?));
            "licenses"
        }
        Action::InstallSdk(accepted) => {
            sdk::install(paths, &accepted, progress, cancel)?;
            "sdk_ready"
        }
    };
    Ok(status.into())
}
