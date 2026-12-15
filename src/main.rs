#![windows_subsystem = "windows"]
mod i18n;
mod theme;
mod ui;
use riot_profiles::core::{Action, Paths, execute};
use std::sync::atomic::AtomicBool;

fn run(args: &[String]) -> Result<(), String> {
    let mut profile = None;
    let mut import_file = None;
    let (mut setup, mut cold) = (false, false);
    let mut it = args.iter();
    while let Some(arg) = it.next() {
        match arg.as_str() {
            "--profile" if profile.is_none() => {
                profile = Some(it.next().ok_or("invalid_profile")?.to_owned())
            }
            "--import-local" if import_file.is_none() => {
                import_file = Some(std::path::PathBuf::from(it.next().ok_or("local_rejected")?))
            }
            "--cold" => cold = true,
            "--setup" => setup = true,
            "--quiet" | "--ui-smoke" => {}
            "--smoke-test" => {
                let icon = include_bytes!("../assets/phone.ico");
                image::load_from_memory_with_format(icon, image::ImageFormat::Ico)
                    .map_err(|_| "invalid_data")?;
                for lang in riot_profiles::core::LANGUAGES {
                    if i18n::tr(lang, "launched").is_empty() {
                        return Err("invalid_data".into());
                    }
                }
                return Ok(());
            }
            _ => return Err("invalid_data".into()),
        }
    }
    if let Some(id) = profile {
        if setup {
            return Err("invalid_data".into());
        }
        if let Some(file) = import_file {
            if cold {
                return Err("invalid_profile".into());
            }
            execute(
                &Paths::default(),
                Action::ImportLocal(id, file),
                &|_| {},
                &AtomicBool::new(false),
            )?;
            return Ok(());
        }
        // Shortcuts never open Play, probe USB or wait for an account prompt.
        execute(
            &Paths::default(),
            Action::Launch {
                id,
                cold,
                android_only: false,
                allow_play: false,
            },
            &|_| {},
            &AtomicBool::new(false),
        )?;
        return Ok(());
    }
    if cold || import_file.is_some() {
        return Err("invalid_profile".into());
    }
    ui::run(setup).map_err(|_| "failed".to_owned())
}

fn main() {
    let args: Vec<_> = std::env::args().skip(1).collect();
    if let Err(key) = run(&args) {
        let quiet = args
            .iter()
            .any(|a| matches!(a.as_str(), "--quiet" | "--smoke-test" | "--ui-smoke"));
        if !quiet {
            let prefs = Paths::default().preferences();
            let lang = prefs["language"].as_str().unwrap_or("en");
            let message = i18n::tr(
                lang,
                if key == "needs_play" {
                    "play_note"
                } else {
                    &key
                },
            );
            rfd::MessageDialog::new()
                .set_title("Riot Profiles")
                .set_description(&message)
                .set_level(rfd::MessageLevel::Error)
                .show();
        }
        std::process::exit(1);
    }
}
