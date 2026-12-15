//! Launch exactly the target package; an emulator boot alone is never success.
use crate::core::{Event, PACKAGE, Paths, Profile, Response, adb, verify_profile};
use crate::phone;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, Instant};
const PLAY: &str = "com.android.vending";
pub use crate::phone::{cache_ready, import_phone};
pub(crate) fn shell(paths: &Paths, serial: &str, cmd: &[&str], timeout: u64) -> Response<String> {
    let mut args = vec!["-s", serial, "shell"];
    args.extend_from_slice(cmd);
    let response = adb(paths, &args, timeout)?;
    if !response.status.success() {
        return Err("adb_failed".into());
    }
    let output = String::from_utf8_lossy(&response.stdout);
    let err = String::from_utf8_lossy(&response.stderr);
    if err.contains("Error:")
        || err.contains("Exception")
        || output.contains("Error:")
        || output.contains("Exception")
        || output.contains("Status: timeout")
    {
        return Err("adb_failed".into());
    }
    Ok(output.trim().to_owned())
}
pub(crate) fn package(paths: &Paths, serial: &str) -> Response<Option<String>> {
    let output = shell(
        paths,
        serial,
        &[
            "pm",
            "list",
            "packages",
            "-i",
            "--show-versioncode",
            PACKAGE,
        ],
        6,
    )?;
    let target = format!("package:{PACKAGE}");
    for line in output.lines() {
        if !line.starts_with("package:") {
            return Err("adb_failed".into());
        }
        if line.split_whitespace().next() == Some(&target) {
            return Ok(Some(line.into()));
        }
    }
    Ok(None)
}
fn listing(paths: &Paths, p: &Profile, s: &str) -> Response<Option<String>> {
    for attempt in 0..3 {
        if attempt > 0 {
            thread::sleep(Duration::from_millis(300 * attempt));
            verify_profile(paths, p, s)?;
        }
        if let Ok(result) = package(paths, s) {
            return Ok(result);
        }
    }
    Err("adb_failed".into())
}
fn resumed(text: &str) -> bool {
    for field in ["topResumedActivity", "mResumedActivity", "ResumedActivity"] {
        for line in text.lines() {
            let Some(info) = line.trim().strip_prefix(field) else {
                continue;
            };
            let Some(record) = info
                .trim_start()
                .strip_prefix([':', '='])
                .and_then(|v| v.trim_start().strip_prefix("ActivityRecord{"))
            else {
                continue;
            };
            let mut words = record.split_whitespace();
            while let Some(item) = words.next() {
                if item
                    .strip_prefix('u')
                    .is_some_and(|s| !s.is_empty() && s.bytes().all(|c| c.is_ascii_digit()))
                {
                    return words
                        .next()
                        .and_then(|t| t.split_once('/'))
                        .is_some_and(|(pkg, _)| pkg == PACKAGE);
                }
            }
        }
    }
    false
}
fn visible(paths: &Paths, serial: &str) -> bool {
    shell(
        paths,
        serial,
        &[
            "dumpsys",
            "activity",
            "activities",
            "|",
            "grep",
            "-E",
            "'topResumedActivity|mResumedActivity|ResumedActivity:'",
        ],
        4,
    )
    .is_ok_and(|s| resumed(&s))
}
fn active(cancel: &AtomicBool) -> Response<()> {
    if cancel.load(Ordering::Acquire) {
        Err("canceled".into())
    } else {
        Ok(())
    }
}
pub fn launch(
    paths: &Paths,
    p: &Profile,
    s: &str,
    allow_play: bool,
    progress: &dyn Fn(Event),
    cancel: &AtomicBool,
) -> Response<()> {
    let marker = paths.avd(p).join("install-mobile.pending");
    let mut installed = listing(paths, p, s)?;
    if installed.is_none() && marker.is_file() && cache_ready(paths) {
        active(cancel)?;
        progress(Event::Progress("installing_app".into()));
        phone::install(paths, p, s, cancel)?;
        verify_profile(paths, p, s)?;
        installed = listing(paths, p, s)?;
    }
    if installed.is_none() {
        if !allow_play {
            return Err("needs_play".into());
        }
        verify_profile(paths, p, s)?;
        shell(
            paths,
            s,
            &[
                "am",
                "start",
                "-a",
                "android.intent.action.VIEW",
                "-d",
                &format!("market://details?id={PACKAGE}"),
                "-p",
                PLAY,
            ],
            12,
        )?;
        progress(Event::Progress("waiting_play".into()));
        let deadline = Instant::now() + Duration::from_secs(300);
        while Instant::now() < deadline {
            active(cancel)?;
            verify_profile(paths, p, s)?;
            installed = listing(paths, p, s)?;
            if installed.is_some() {
                break;
            }
            for _ in 0..10 {
                active(cancel)?;
                thread::sleep(Duration::from_millis(120));
            }
        }
    }
    let installed = installed.ok_or("play_timeout")?;
    open_installed(paths, p, s, installed, true, progress, cancel)
}

pub(crate) fn open_installed(
    paths: &Paths,
    p: &Profile,
    s: &str,
    installed: String,
    capture: bool,
    progress: &dyn Fn(Event),
    cancel: &AtomicBool,
) -> Response<()> {
    let marker = paths.avd(p).join("install-mobile.pending");
    active(cancel)?;
    phone::verify_target(paths, p, s, &installed)?;
    let foreground = visible(paths, s);
    verify_profile(paths, p, s)?;
    if !foreground {
        shell(
            paths,
            s,
            &[
                "am",
                "start",
                "-W",
                "-a",
                "android.intent.action.MAIN",
                "-c",
                "android.intent.category.LAUNCHER",
                "-p",
                PACKAGE,
                "-f",
                "0x10200000",
            ],
            20,
        )
        .map_err(|_| "open_failed")?;
        let deadline = Instant::now() + Duration::from_secs(9);
        while !visible(paths, s) {
            active(cancel)?;
            if Instant::now() > deadline {
                return Err("open_failed".into());
            }
            thread::sleep(Duration::from_millis(200));
        }
        verify_profile(paths, p, s)?;
    }
    if marker.is_file() {
        std::fs::remove_file(marker).map_err(|_| "io")?;
    }
    if capture
        && installed
            .split_whitespace()
            .any(|field| field == "installer=com.android.vending")
    {
        let _ = phone::save_play(paths, p, s, &installed, progress, cancel);
    }
    Ok(())
}
pub fn save_installed(paths: &Paths, p: &Profile, s: &str) {
    if let Ok(Some(installed)) = package(paths, s) {
        let _ = phone::save_play(paths, p, s, &installed, &|_| {}, &AtomicBool::new(false));
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn foreground_is_exact() {
        assert!(resumed(&format!(
            "topResumedActivity=ActivityRecord{{fed123 u0 {PACKAGE}/.MainActivity t12}}"
        )));
        assert!(!resumed(&format!(
            "topResumedActivity=ActivityRecord{{fed123 u0 {PACKAGE}.other/.MainActivity t12}}"
        )));
        assert!(!resumed(&format!(
            "hist=ActivityRecord{{fed123 u0 {PACKAGE}/.MainActivity t12}}"
        )));
    }
}
