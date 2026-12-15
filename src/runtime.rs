//! Windows/AVD runtime. Never infer permission to act on a device from a port or PID.
use crate::core::{Event, Paths, Profile, Response, io, local, lock, read_json, write_json};
use crate::{desktop, mobile};
use serde_json::{Value, json};
use std::fs::{self, OpenOptions};
use std::io::Read;
use std::net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream};
use std::os::windows::{io::AsRawHandle, process::CommandExt};
use std::path::PathBuf;
use std::process::{Command, Output, Stdio};
use std::sync::{
    atomic::{AtomicBool, Ordering},
    mpsc,
};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use windows_sys::Win32::{
    Foundation::{CloseHandle, WAIT_OBJECT_0},
    System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX},
    System::Threading::{
        CREATE_NO_WINDOW, GetExitCodeProcess, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION,
        WaitForSingleObject,
    },
    UI::WindowsAndMessaging::{GetSystemMetrics, SM_REMOTESESSION},
};

fn seconds() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs_f64()
}

fn adb_port() -> u16 {
    #[cfg(test)]
    if let Some(port) = std::env::var("RP_LIVE_TEST_PORT")
        .ok()
        .and_then(|v| v.parse::<u16>().ok())
        .filter(|p| *p >= 6000)
    {
        return port;
    }
    5041
}

fn command(paths: &Paths, binary: &str) -> Command {
    let sdk = paths.sdk();
    let mut cmd = Command::new(sdk.join(binary));
    cmd.creation_flags(CREATE_NO_WINDOW)
        .env("ANDROID_HOME", &sdk)
        .env("ANDROID_SDK_ROOT", &sdk)
        .env("ANDROID_AVD_HOME", paths.avds())
        .env("ANDROID_USER_HOME", paths.data().join("android"))
        .env("ANDROID_EMULATOR_HOME", paths.data().join("android"))
        .env("ANDROID_ADB_SERVER_PORT", adb_port().to_string())
        .env_remove("ADB_SERVER_SOCKET")
        .env_remove("ANDROID_ADB_SERVER_ADDRESS")
        .stdin(Stdio::null());
    #[cfg(test)]
    if std::env::var_os("RP_LIVE_TEST_PORT").is_some() {
        cmd.env("USERPROFILE", &paths.root)
            .env("HOME", &paths.root)
            .env_remove("ADB_VENDOR_KEYS");
    }
    cmd
}

fn drain(stream: impl Read + Send + 'static) -> mpsc::Receiver<Response<Vec<u8>>> {
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        let mut bytes = vec![];
        let result = stream
            .take(4 * 1024 * 1024)
            .read_to_end(&mut bytes)
            .map(|_| bytes)
            .map_err(|_| "adb_failed".to_owned());
        let _ = tx.send(result);
    });
    rx
}

pub fn adb(paths: &Paths, args: &[&str], timeout_secs: u64) -> Response<Output> {
    let mut child = command(paths, "platform-tools/adb.exe")
        .arg("-P")
        .arg(adb_port().to_string())
        .args(args)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|_| "adb_failed")?;
    let out = drain(child.stdout.take().ok_or("adb_failed")?);
    let err = drain(child.stderr.take().ok_or("adb_failed")?);
    let millis = timeout_secs.saturating_mul(1000).min(300_000) as u32;
    // Wait only on the owned ADB client. Never terminate the server or an emulator.
    let ready = unsafe { WaitForSingleObject(child.as_raw_handle(), millis) == WAIT_OBJECT_0 };
    if !ready {
        let _ = child.kill();
        let _ = child.wait();
        return Err("adb_failed".into());
    }
    let status = child.wait().map_err(|_| "adb_failed")?;
    let stdout = out
        .recv_timeout(Duration::from_secs(2))
        .map_err(|_| "adb_failed")??;
    let stderr = err
        .recv_timeout(Duration::from_secs(2))
        .map_err(|_| "adb_failed")??;
    Ok(Output {
        status,
        stdout,
        stderr,
    })
}

fn property(paths: &Paths, serial: &str, key: &str) -> Response<String> {
    let result = adb(paths, &["-s", serial, "shell", "getprop", key], 4)?;
    if !result.status.success() {
        return Err("adb_failed".into());
    }
    Ok(String::from_utf8_lossy(&result.stdout).trim().to_owned())
}

pub fn verify_profile(paths: &Paths, profile: &Profile, serial: &str) -> Response<()> {
    let name = property(paths, serial, "ro.boot.qemu.avd_name")?;
    if name.is_empty() {
        return Err("adb_failed".into());
    }
    if name != format!("rp_{}", profile.id) {
        return Err("wrong_device".into());
    }
    Ok(())
}

fn record_path(paths: &Paths, p: &Profile) -> PathBuf {
    paths.avd(p).join("launcher-runtime.json")
}
fn record(paths: &Paths, p: &Profile) -> Value {
    read_json(&record_path(paths, p)).unwrap_or(Value::Null)
}
fn port_of(runtime: &Value) -> Option<u16> {
    runtime["port"]
        .as_u64()
        .filter(|n| (5554..=5682).contains(n) && n % 2 == 0)
        .map(|p| p as u16)
}
fn serial(port: u16) -> String {
    format!("127.0.0.1:{}", port + 1)
}
fn port_open(port: u16) -> bool {
    TcpStream::connect_timeout(
        &SocketAddr::from((Ipv4Addr::LOCALHOST, port)),
        Duration::from_millis(100),
    )
    .is_ok()
}
fn free_port() -> Response<u16> {
    for port in (5554..=5682).step_by(2) {
        if let Ok(_console) = TcpListener::bind((Ipv4Addr::LOCALHOST, port)) {
            if TcpListener::bind((Ipv4Addr::LOCALHOST, port + 1)).is_ok() {
                return Ok(port);
            }
        }
    }
    Err("no_ports".into())
}
fn alive(runtime: &Value) -> bool {
    let Some(pid) = runtime["pid"]
        .as_u64()
        .and_then(|n| u32::try_from(n).ok())
        .filter(|n| *n > 0)
    else {
        return false;
    };
    // Runtime files can outlive processes. A live PID is a hint, not an AVD identity.
    unsafe {
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if handle.is_null() {
            return false;
        }
        let mut code = 0;
        let running = GetExitCodeProcess(handle, &mut code) != 0 && code == 259;
        CloseHandle(handle);
        running
    }
}
fn recent(runtime: &Value, key: &str, span: f64) -> bool {
    runtime[key]
        .as_f64()
        .is_some_and(|ts| (0.0..span).contains(&(seconds() - ts)))
}

pub(crate) fn live_hint(paths: &Paths, p: &Profile) -> bool {
    if local(&paths.avd(p)).is_err() {
        return false;
    }
    let state = record(paths, p);
    port_of(&state).is_some() && alive(&state)
}

pub(crate) fn running_port(paths: &Paths, p: &Profile) -> Response<Option<u16>> {
    let state = record(paths, p);
    let Some(port) = port_of(&state) else {
        return Ok(None);
    };
    let address = serial(port);
    if port_open(port) {
        for attempt in 0..2 {
            if attempt == 1 {
                let _ = adb(paths, &["connect", &address], 3);
            }
            match verify_profile(paths, p, &address) {
                Ok(()) => return Ok(Some(port)),
                Err(e) if e == "wrong_device" => {
                    // A recycled port is normal once the old process has exited.
                    if alive(&state) {
                        return Err(e);
                    }
                    return Ok(None);
                }
                Err(_) => {}
            }
        }
        if alive(&state) {
            return Ok(Some(port));
        }
    }
    if recent(&state, "started", 240.0) && alive(&state) {
        return Ok(Some(port));
    }
    Ok(None)
}

fn check_cancel(cancel: &AtomicBool) -> Response<()> {
    if cancel.load(Ordering::Acquire) {
        Err("canceled".into())
    } else {
        Ok(())
    }
}

fn wait_ready(
    paths: &Paths,
    p: &Profile,
    port: u16,
    mut connected: bool,
    timeout: u64,
    cancel: &AtomicBool,
) -> Response<String> {
    let address = serial(port);
    let deadline = Instant::now() + Duration::from_secs(timeout);
    let mut delay = 150;
    while Instant::now() < deadline {
        check_cancel(cancel)?;
        if !connected {
            let _ = adb(paths, &["connect", &address], 4);
        }
        match property(paths, &address, "sys.boot_completed") {
            Ok(boot) if boot == "1" => match verify_profile(paths, p, &address) {
                Ok(()) => return Ok(address),
                Err(e) if e == "wrong_device" => return Err(e),
                Err(_) => connected = false,
            },
            Ok(_) => connected = true,
            Err(_) => connected = false,
        }
        thread::sleep(Duration::from_millis(delay));
        delay = (delay * 3 / 2).min(1000);
    }
    Err("android_timeout".into())
}

fn resources(mode: &str, active: usize) -> (String, u64, u64) {
    if mode == "software" {
        return ("software".into(), 2, 3072);
    }
    let mut info = MEMORYSTATUSEX {
        dwLength: std::mem::size_of::<MEMORYSTATUSEX>() as u32,
        ..Default::default()
    };
    let (total, free) = if unsafe { GlobalMemoryStatusEx(&mut info) } != 0 {
        (info.ullTotalPhys >> 20, info.ullAvailPhys >> 20)
    } else {
        (8192, 4096)
    };
    let remote = unsafe { GetSystemMetrics(SM_REMOTESESSION) } != 0;
    let gpu = if mode == "eco" || (mode != "host" && remote) {
        "auto"
    } else {
        "host"
    };
    if mode == "eco" || total < 10000 || free < 4096 || active >= 2 {
        return (gpu.into(), 2, 2048);
    }
    let cores = thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(4)
        / (2 * (active + 1));
    (
        gpu.into(),
        cores.clamp(2, 4) as u64,
        if total >= 14000 && free >= 5500 {
            3072
        } else {
            2560
        },
    )
}

fn spec(
    mode: &str,
    old: &Value,
    mut plan: (String, u64, u64),
    cold: bool,
    snapshot: bool,
) -> (String, u64, u64) {
    let prev_mode = old["mode"].as_str().unwrap_or("auto");
    let automatic = |s: &str| matches!(s, "auto" | "smooth");
    if cold || !(mode == prev_mode || automatic(mode) && automatic(prev_mode)) {
        return plan;
    }
    let prev = &old["spec"];
    if let (Some(renderer), Some(cpu @ 2..=4), Some(ram @ (2048 | 2560 | 3072))) =
        (prev[0].as_str(), prev[1].as_u64(), prev[2].as_u64())
    {
        if renderer == "software" && automatic(mode) && snapshot {
            plan.0 = renderer.to_owned();
        }
        if renderer == plan.0 {
            return (plan.0, cpu, ram);
        }
    }
    plan
}

fn wait_for_save(paths: &Paths, p: &Profile, cancel: &AtomicBool) -> Response<()> {
    let state = record(paths, p);
    if !recent(&state, "closing", 60.0) {
        return Ok(());
    }
    let deadline = Instant::now() + Duration::from_secs(30);
    while alive(&state) {
        check_cancel(cancel)?;
        if Instant::now() > deadline {
            return Err("busy".into());
        }
        thread::sleep(Duration::from_millis(150));
    }
    Ok(())
}

fn start(
    paths: &Paths,
    p: &Profile,
    cold: bool,
    progress: &dyn Fn(Event),
    cancel: &AtomicBool,
) -> Response<(u16, bool)> {
    wait_for_save(paths, p, cancel)?;
    let _guard = lock(&paths.data().join("launch.lock"))?;
    // Re-check the index under the same lock as profile deletion.
    paths.get(&p.id)?;
    if let Some(port) = running_port(paths, p)? {
        return if cold {
            Err("already_running".into())
        } else {
            Ok((port, false))
        };
    }
    check_cancel(cancel)?;
    paths.initialize(p)?;
    io(fs::create_dir_all(paths.data().join("android")))?;
    let folder = paths.avd(p);
    let snapshot = folder.join("snapshots/default_boot/snapshot.pb").is_file();
    let old = record(paths, p);
    let mode = paths.mode();
    let active = paths
        .profiles()?
        .iter()
        .filter(|other| other.id != p.id && live_hint(paths, other))
        .count();
    let (gpu, cpu, ram) = spec(&mode, &old, resources(&mode, active), cold, snapshot);
    let port = free_port()?;
    // Start the server in parallel with CPU / graphics initialization.
    let server_paths = paths.clone();
    thread::spawn(move || {
        let _ = adb(&server_paths, &["start-server"], 8);
    });
    let mut renderers = vec![gpu.as_str()];
    if matches!(mode.as_str(), "auto" | "smooth") && gpu != "software" {
        renderers.push("software");
    }
    for (index, renderer) in renderers.iter().enumerate() {
        let hardware = json!([renderer, cpu, ram]);
        let force_cold = cold || index > 0 || (!old["spec"].is_null() && old["spec"] != hardware);
        progress(Event::Progress(
            if !force_cold && snapshot {
                "restoring"
            } else {
                "starting"
            }
            .into(),
        ));
        let mut cmd = command(paths, "emulator/emulator.exe");
        cmd.args([
            "-avd",
            &format!("rp_{}", p.id),
            "-port",
            &port.to_string(),
            "-gpu",
            renderer,
            "-cores",
            &cpu.to_string(),
            "-memory",
            &ram.to_string(),
            "-feature",
            "-Vulkan",
            "-no-metrics",
            "-no-boot-anim",
            "-netdelay",
            "none",
            "-netspeed",
            "full",
        ]);
        if force_cold {
            cmd.arg("-no-snapshot-load");
        }
        #[cfg(test)]
        if std::env::var_os("RP_LIVE_TEST_PORT").is_some() {
            cmd.args([
                "-no-window",
                "-no-audio",
                "-camera-back",
                "none",
                "-camera-front",
                "none",
            ]);
        }
        let log = folder.join("emulator.log");
        local(&log)?;
        let log = io(OpenOptions::new().create(true).append(true).open(log))?;
        cmd.stdout(io(log.try_clone())?).stderr(log);
        #[cfg(test)]
        if std::env::var_os("RP_LIVE_TEST_PORT").is_some() {
            cmd.stdout(Stdio::null()).stderr(Stdio::null());
        }
        let mut guest = cmd.spawn().map_err(|_| "emulator_failed")?;
        write_json(
            &record_path(paths, p),
            &json!({"port":port,"pid":guest.id(),"started":seconds(),
            "spec":hardware,"mode":mode}),
        )?;
        let deadline = Instant::now() + Duration::from_secs(15);
        loop {
            if port_open(port) {
                return Ok((port, true));
            }
            if io(guest.try_wait())?.is_some() {
                if index + 1 < renderers.len() && !port_open(port + 1) {
                    break;
                }
                return Err("emulator_failed".into());
            }
            if Instant::now() > deadline {
                return Err("android_timeout".into());
            }
            check_cancel(cancel)?;
            thread::sleep(Duration::from_millis(90));
        }
    }
    Err("emulator_failed".into())
}

fn shell(paths: &Paths, address: &str, args: &[&str]) -> Response<String> {
    let mut command = vec!["-s", address, "shell"];
    command.extend_from_slice(args);
    let response = adb(paths, &command, 8)?;
    if !response.status.success() || !response.stderr.is_empty() {
        return Err("adb_failed".into());
    }
    Ok(String::from_utf8_lossy(&response.stdout).trim().to_owned())
}

fn display(paths: &Paths, p: &Profile, address: &str) -> Response<()> {
    let saved = paths.avd(p).join("display-original.json");
    let smooth = paths.mode() == "smooth";
    if !smooth && !saved.exists() {
        return Ok(());
    }
    let keys = [
        "window_animation_scale",
        "transition_animation_scale",
        "animator_duration_scale",
    ];
    let mut original = if saved.exists() {
        read_json(&saved)?
    } else {
        json!({})
    };
    if !saved.exists() {
        for key in ["size", "density"] {
            let text = shell(paths, address, &["wm", key])?;
            if !text.contains("Physical") {
                return Err("adb_failed".into());
            }
            let prior = text
                .lines()
                .find(|line| line.contains("Override"))
                .and_then(|line| line.split_once(':'))
                .map(|(_, value)| value.trim())
                .unwrap_or("reset");
            original[key] = json!(prior);
        }
        for key in keys {
            original[key] = json!(shell(paths, address, &["settings", "get", "global", key])?);
        }
        write_json(&saved, &original)?;
    }
    let number = |s: &str| !s.is_empty() && s.len() <= 6 && s.bytes().all(|c| c.is_ascii_digit());
    for key in ["size", "density"] {
        let target = if smooth {
            if key == "size" { "540x960" } else { "240" }
        } else {
            original[key].as_str().ok_or("invalid_data")?
        };
        let valid = if key == "size" {
            target
                .split_once('x')
                .is_some_and(|(x, y)| number(x) && number(y))
        } else {
            number(target)
        };
        if !valid && target != "reset" {
            return Err("invalid_data".into());
        }
        if !smooth || !shell(paths, address, &["wm", key])?.ends_with(target) {
            shell(paths, address, &["wm", key, target])?;
        }
    }
    for key in keys {
        let scale = if smooth {
            "0.5"
        } else {
            original[key].as_str().ok_or("invalid_data")?
        };
        if scale == "null" {
            shell(paths, address, &["settings", "delete", "global", key])?;
        } else if number(scale)
            || scale
                .split_once('.')
                .is_some_and(|(a, b)| number(a) && number(b))
        {
            shell(paths, address, &["settings", "put", "global", key, scale])?;
        } else {
            return Err("invalid_data".into());
        }
    }
    if !smooth {
        io(fs::remove_file(saved))?;
    }
    Ok(())
}

pub(crate) fn launch(
    paths: &Paths,
    p: &Profile,
    cold: bool,
    android_only: bool,
    allow_play: bool,
    progress: &dyn Fn(Event),
    cancel: &AtomicBool,
) -> Response<()> {
    if !paths.sdk_ready() {
        return Err("needs_sdk".into());
    }
    let avd = paths.avd(p);
    if !android_only
        && !allow_play
        && avd.join("install-mobile.pending").is_file()
        && !record_path(paths, p).exists()
        && !paths.cache_ready()
        && !io(fs::read_dir(&avd))?
            .flatten()
            .any(|e| e.file_name().to_string_lossy().starts_with("userdata"))
    {
        return Err("needs_play".into());
    }
    let _launch = lock(&paths.data().join(format!("open-{}.lock", p.id)))?;
    let address = ready_session(paths, p, cold, progress, cancel)?;
    if !android_only {
        mobile::launch(paths, p, &address, allow_play, progress, cancel)?;
    }
    Ok(())
}

pub(crate) fn install_local(
    paths: &Paths,
    p: &Profile,
    set: &crate::preload::VerifiedSet,
    progress: &dyn Fn(Event),
    cancel: &AtomicBool,
) -> Response<()> {
    // No implicit cache or store fallback. The same lock protects the entire
    // target-specific dispatch, identity confirmation and foreground check.
    let _launch = lock(&paths.data().join(format!("open-{}.lock", p.id)))?;
    let address = ready_session(paths, p, false, progress, cancel)?;
    progress(Event::Progress("installing_app".into()));
    let listing = crate::phone::install_local(paths, p, &address, set, cancel)?;
    mobile::open_installed(paths, p, &address, listing, false, progress, cancel)
}

fn ready_session(
    paths: &Paths,
    p: &Profile,
    cold: bool,
    progress: &dyn Fn(Event),
    cancel: &AtomicBool,
) -> Response<String> {
    let (port, started) = start(paths, p, cold, progress, cancel)?;
    desktop::focus(p);
    if started {
        progress(Event::Progress("waiting_android".into()));
    }
    let address = wait_ready(paths, p, port, !started, 240, cancel)?;
    if started {
        display(paths, p, &address)?;
        desktop::focus(p);
    }
    check_cancel(cancel)?;
    Ok(address)
}

pub(crate) fn stop(paths: &Paths, p: &Profile, progress: &dyn Fn(Event)) -> Response<()> {
    let _open = lock(&paths.data().join(format!("open-{}.lock", p.id)))?;
    let Some(port) = running_port(paths, p)? else {
        return Err("not_found".into());
    };
    progress(Event::Progress("closing".into()));
    let address = wait_ready(paths, p, port, true, 15, &AtomicBool::new(false))?;
    mobile::save_installed(paths, p, &address);
    let _guard = lock(&paths.data().join("launch.lock"))?;
    let mut state = record(paths, p);
    if port_of(&state) != Some(port) {
        return Err("wrong_device".into());
    }
    verify_profile(paths, p, &address)?;
    // The emulator command uses the canonical transport, not a TCP shell alias.
    let console = format!("emulator-{port}");
    verify_profile(paths, p, &console)?;
    let result = adb(paths, &["-s", &console, "emu", "kill"], 30)?;
    if !result.status.success() || result.stdout.starts_with(b"KO") {
        return Err("adb_failed".into());
    }
    state["closing"] = json!(seconds());
    write_json(&record_path(paths, p), &state)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stable_hardware_preserves_quick_boot_without_copying_guests() {
        let old = json!({"mode":"auto","spec":["host",4,3072]});
        let low = ("host".to_owned(), 2, 2048);
        assert_eq!(
            spec("smooth", &old, low.clone(), false, true),
            ("host".into(), 4, 3072)
        );
        assert_eq!(spec("auto", &old, low.clone(), true, true), low);
        let fallback = json!({"mode":"auto","spec":["software",2,2560]});
        assert_eq!(
            spec("auto", &fallback, low.clone(), false, true),
            ("software".into(), 2, 2560)
        );
        assert_eq!(spec("auto", &fallback, low.clone(), false, false), low);
    }
    #[test]
    fn invalid_runtime_ports_cannot_be_used() {
        for value in [1, 5555, 6000, 999999] {
            assert_eq!(port_of(&json!({"port":value})), None);
        }
        assert_eq!(port_of(&json!({"port":5554})), Some(5554));
    }
}
