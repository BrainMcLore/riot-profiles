//! Synthetic SDK for the Windows CLI tests. No real ADB, USB, emulator or APKs.
use std::env;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::net::TcpListener;
use std::path::Path;
use std::thread;
use std::time::{Duration, Instant};

const RIOT: &str = "com.riotgames.mobile.leagueconnect";

fn record(dir: &Path, line: &str) {
    let mut log = OpenOptions::new()
        .append(true)
        .create(true)
        .open(dir.join("calls"))
        .unwrap();
    log.write_all(format!("{line}\n").as_bytes()).unwrap();
}

fn emulator(dir: &Path, args: &[&str]) {
    let value = |key| args[args.iter().position(|a| *a == key).unwrap() + 1];
    let name = value("-avd");
    assert_eq!(name, fs::read_to_string(dir.join("expected")).unwrap());
    assert!(!args.contains(&"-wipe-data"));
    let port: u16 = value("-port").parse().unwrap();
    let console = TcpListener::bind(("127.0.0.1", port)).unwrap();
    let transport = TcpListener::bind(("127.0.0.1", port + 1)).unwrap();
    record(dir, &format!("guest {}", args.join(" ")));
    fs::write(dir.join("port"), port.to_string()).unwrap();
    let end = Instant::now() + Duration::from_secs(30);
    while !dir.join("quit").exists() && Instant::now() < end {
        thread::sleep(Duration::from_millis(20));
    }
    drop((console, transport));
    let _ = fs::remove_file(dir.join("port"));
}

fn adb(dir: &Path, raw: &[&str]) -> bool {
    let args = raw.strip_prefix(&["-P", "5041"]).unwrap_or(raw);
    record(dir, &args.join(" "));
    if args == ["start-server"] {
        return true;
    }
    let Ok(port) = fs::read_to_string(dir.join("port")) else {
        return false;
    };
    let serial = format!("127.0.0.1:{}", port.parse::<u16>().unwrap() + 1);
    if args == ["connect", &serial] {
        println!("connected to {serial}");
        return true;
    }
    let console = format!("emulator-{port}");
    if let Some(cmd) = args.strip_prefix(&["-s", &console]) {
        if cmd == ["shell", "getprop", "ro.boot.qemu.avd_name"] {
            println!("{}", fs::read_to_string(dir.join("expected")).unwrap());
            return true;
        }
        if cmd == ["emu", "kill"] {
            fs::write(dir.join("quit"), b"").unwrap();
            println!("OK");
            return true;
        }
    }
    let Some(cmd) = args.strip_prefix(&["-s", &serial]) else {
        record(dir, "unexpected-transport");
        return false;
    };
    let installed = dir.join("installed").is_file();
    match cmd {
        ["shell", "getprop", "sys.boot_completed"] => println!("1"),
        ["shell", "getprop", "ro.boot.qemu.avd_name"] => {
            if dir.join("swapped").is_file() {
                println!("rp_another");
            } else {
                println!("{}", fs::read_to_string(dir.join("expected")).unwrap());
                if dir.join("swap-next").is_file() {
                    fs::write(dir.join("swapped"), b"").unwrap();
                }
            }
        }
        ["shell", "pm", "list", "packages", ..] => {
            // Android's filter also returns similar package IDs.
            println!("package:{RIOT}.other versionCode:14 installer=com.android.shell");
            if installed {
                println!("package:{RIOT} versionCode:14 installer=com.android.shell");
            }
        }
        ["shell", "pm", "path", RIOT] if installed => {
            println!("package:/data/app/{RIOT}-xyz==/base.apk")
        }
        ["shell", "am", "start", ..]
            if installed && cmd.contains(&RIOT) && cmd.contains(&"android.intent.action.MAIN") =>
        {
            fs::write(dir.join("active"), b"").unwrap();
            println!("Status: ok");
        }
        ["shell", "dumpsys", "activity", ..] => {
            let foreground = if dir.join("active").is_file() {
                RIOT
            } else {
                "com.android.launcher"
            };
            println!(
                "  topResumedActivity=ActivityRecord{{fed123 u0 {foreground}/.MainActivity t12}}"
            );
        }
        _ => {
            record(dir, "unexpected-command");
            return false;
        }
    }
    true
}

fn main() {
    let me = env::current_exe().unwrap();
    let dir = me.ancestors().nth(4).unwrap().join("qa-fixture");
    assert!(dir.join("expected").is_file(), "Not inside the QA fixture");
    let argv: Vec<_> = env::args().skip(1).collect();
    let args: Vec<_> = argv.iter().map(String::as_str).collect();
    if me.file_name().unwrap() == "emulator.exe" {
        emulator(&dir, &args);
    } else if !adb(&dir, &args) {
        std::process::exit(1);
    }
}
