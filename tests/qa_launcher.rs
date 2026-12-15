//! Windows acceptance through the production EXE. The SDK is an inert local stand-in.
//! Set RIOT_QA_LAUNCHER to the staged EXE to exercise the exact release bytes.
//! Run: cargo test --release --locked --offline --test qa_launcher --test qa_profiles
//! This is an ordering/identity check, not a measure of Android boot time.
#![cfg(windows)]

use riot_profiles::core::{self, Action, Paths};
use std::fs;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::AtomicBool;
use std::thread;
use std::time::{Duration, Instant};

fn binary() -> PathBuf {
    std::env::var_os("RIOT_QA_LAUNCHER")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_BIN_EXE_RiotProfiles")))
        .canonicalize()
        .unwrap()
}

fn run(exe: &Path, home: &Path, args: &[&str]) -> bool {
    let mut child = Command::new(exe)
        .current_dir(home)
        .env_remove("RIOT_PROFILES_SDK")
        .env_remove("ADB_SERVER_SOCKET")
        .envs(["USERPROFILE", "APPDATA", "LOCALAPPDATA", "HOME"].map(|k| (k, home)))
        .args(args)
        .arg("--quiet")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .creation_flags(0x0800_0000) // CREATE_NO_WINDOW
        .spawn()
        .unwrap();
    let deadline = Instant::now() + Duration::from_secs(20);
    loop {
        if let Some(status) = child.try_wait().unwrap() {
            return status.success();
        }
        if Instant::now() >= deadline {
            let _ = child.kill();
            let _ = child.wait();
            panic!("CLI hung: {args:?}");
        }
        thread::sleep(Duration::from_millis(20));
    }
}

#[test]
fn native_portable_smoke_does_not_initialize_profiles_or_sdk() {
    let dir = tempfile::tempdir().unwrap();
    let exe = binary();
    let pe = fs::read(&exe).unwrap();
    assert_eq!(&pe[..2], b"MZ");
    let offset = u32::from_le_bytes(pe[60..64].try_into().unwrap()) as usize;
    assert_eq!(
        &pe[offset..offset + 6],
        b"PE\0\0\x64\x86",
        "Expected an x64 PE"
    );
    if !cfg!(debug_assertions) {
        assert_eq!(
            &pe[offset + 92..offset + 94],
            &[2, 0],
            "Not a GUI subsystem binary"
        );
    }
    assert!(run(&exe, dir.path(), &["--smoke-test"]));
    assert!(!dir.path().join("RiotProfiles").exists());
}

struct Guest {
    state: PathBuf,
}

impl Guest {
    fn new(home: &Path, id: &str) -> Self {
        let state = home.join("qa-fixture");
        fs::create_dir(&state).unwrap();
        fs::write(state.join("expected"), format!("rp_{id}")).unwrap();
        let sdk = home.join("RiotProfiles/sdk");
        let adb = sdk.join("platform-tools/adb.exe");
        let emulator = sdk.join("emulator/emulator.exe");
        let image = sdk.join("system-images/android-33/google_apis_playstore/x86_64");
        for folder in [adb.parent().unwrap(), emulator.parent().unwrap(), &image] {
            fs::create_dir_all(folder).unwrap();
        }
        for file in ["system.img", "vendor.img"] {
            fs::write(image.join(file), b"stub").unwrap();
        }
        let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/qa_support/mock_android.rs");
        let status = Command::new("rustc")
            .arg("--edition=2024")
            .arg(src)
            .arg("-o")
            .arg(&adb)
            .status()
            .unwrap();
        assert!(status.success(), "Could not build the isolated SDK mock");
        fs::copy(&adb, &emulator).unwrap();
        Self { state }
    }

    fn trace(&self) -> String {
        fs::read_to_string(self.state.join("calls")).unwrap_or_default()
    }

    fn marker(&self, name: &str, present: bool) {
        let path = self.state.join(name);
        if present {
            fs::write(path, b"").unwrap();
        } else if path.exists() {
            fs::remove_file(path).unwrap();
        }
    }

    fn close(&self) {
        self.marker("quit", true);
        let deadline = Instant::now() + Duration::from_secs(3);
        while self.state.join("port").exists() && Instant::now() < deadline {
            thread::sleep(Duration::from_millis(20));
        }
    }
}

impl Drop for Guest {
    fn drop(&mut self) {
        self.close();
    }
}

#[test]
fn shortcut_uses_only_the_chosen_guest_and_never_implicitly_opens_play() {
    let exe = binary();
    let dir = tempfile::tempdir().unwrap();
    let home = dir.path();
    let paths = Paths {
        root: home.join("RiotProfiles"),
    };
    for name in ["Selected", "Untouched"] {
        core::execute(
            &paths,
            Action::Create(name.into()),
            &|_| {},
            &AtomicBool::new(false),
        )
        .unwrap();
    }
    let profiles = paths.profiles().unwrap();
    let selected = profiles.iter().find(|p| p.name == "Selected").unwrap();
    let other = paths.avd(profiles.iter().find(|p| p.name == "Untouched").unwrap());
    let avd = paths.avd(selected);
    let guest = Guest::new(home, &selected.id);
    assert!(paths.sdk_ready());
    fs::write(other.join("userdata-qemu.img"), b"not ours").unwrap();
    let shortcut = ["--profile", selected.id.as_str()];

    // A completely untouched shortcut with no app source needs neither Android nor Play.
    assert!(!run(&exe, home, &shortcut));
    assert!(guest.trace().is_empty(), "{}", guest.trace());

    let local_config = b"hw.ramSize=2560\ncustom.flag=preserve\n";
    fs::write(avd.join("config.ini"), local_config).unwrap();
    fs::write(avd.join("userdata-qemu.img"), b"selected profile").unwrap();
    guest.marker("installed", true);
    assert!(
        run(&exe, home, &["--profile", &selected.id, "--cold"]),
        "{}",
        guest.trace()
    );
    let cold = guest.trace();
    assert!(cold.contains("-no-snapshot-load"), "{cold}");
    assert!(guest.state.join("active").is_file(), "{cold}");
    let (_, after_start) = cold.split_once("am start").expect("No foreground request");
    assert!(after_start.contains("dumpsys activity"), "{cold}");

    // Already foreground: no duplicate process, new activity, cache pull or install.
    assert!(run(&exe, home, &shortcut), "{}", guest.trace());
    let warm = guest.trace();
    assert_eq!(warm.matches("guest ").count(), 1, "{warm}");
    assert_eq!(warm.matches("am start").count(), 1, "{warm}");
    assert!(!warm.contains("unexpected-"), "{warm}");
    let action = |a| core::execute(&paths, a, &|_| {}, &AtomicBool::new(false));
    assert_eq!(
        action(Action::Delete(selected.id.clone())).unwrap_err(),
        "already_running"
    );

    // If the user navigated home, restore the app without starting a second VM.
    guest.marker("active", false);
    guest.marker("calls", true);
    assert!(run(&exe, home, &shortcut), "{}", guest.trace());
    let resumed = guest.trace();
    assert_eq!(resumed.matches("am start").count(), 1, "{resumed}");
    assert!(
        !resumed.lines().any(|line| line.starts_with("connect ")),
        "{resumed}"
    );
    for forbidden in ["guest ", " install", " pull", "unexpected-"] {
        assert!(!resumed.contains(forbidden), "{resumed}");
    }
    assert!(!run(&exe, home, &["--profile", &selected.id, "--cold"]));
    assert!(!guest.trace().contains("guest "));

    // Recycle the transport *after* initial lookup. The next check must fail closed.
    guest.marker("active", false);
    guest.marker("swap-next", true);
    assert!(!run(&exe, home, &shortcut));
    assert!(guest.state.join("swapped").is_file());
    assert_eq!(guest.trace().matches("am start").count(), 1);
    assert!(!guest.state.join("active").exists());
    guest.marker("swap-next", false);
    guest.marker("swapped", false);

    // File existence, a look-alike package and invalid receipts cannot authorize install.
    guest.marker("installed", false);
    guest.marker("calls", true);
    fs::write(avd.join("install-mobile.pending"), b"").unwrap();
    for file in ["owner-mobile.zip", "riot-mobile.zip", "riot-mobile.proof"] {
        fs::write(paths.root.join("data").join(file), b"not a trusted source").unwrap();
    }
    assert!(!run(&exe, home, &shortcut));
    assert!(avd.join("install-mobile.pending").exists());
    let rejected = guest.trace();
    for forbidden in ["am start", "market://", " install", " pull", "unexpected-"] {
        assert!(!rejected.contains(forbidden), "{rejected}");
    }
    assert!(!guest.state.join("active").exists());

    // The Android-only action never enters the app installer.
    guest.marker("calls", true);
    action(Action::Launch {
        id: selected.id.clone(),
        cold: false,
        android_only: true,
        allow_play: false,
    })
    .unwrap();
    let android = guest.trace();
    assert!(
        !android.contains("pm list") && !android.contains("am start"),
        "{android}"
    );

    // Stop only after checking the canonical transport. Resume the same AVD.
    action(Action::Stop(selected.id.clone())).unwrap();
    let trace = guest.trace();
    let console = trace
        .lines()
        .filter(|l| l.contains("-s emulator-"))
        .collect::<Vec<_>>();
    assert_eq!(console.len(), 2, "{trace}");
    assert!(console[0].ends_with("getprop ro.boot.qemu.avd_name"));
    assert!(console[1].ends_with("emu kill"));
    guest.close();
    assert!(!guest.state.join("port").exists());
    let snapshot = avd.join("snapshots/default_boot");
    fs::create_dir_all(&snapshot).unwrap();
    fs::write(snapshot.join("snapshot.pb"), b"fixture").unwrap();
    guest.marker("installed", true);
    guest.marker("quit", false);
    guest.marker("calls", true);
    assert!(run(&exe, home, &shortcut), "{}", guest.trace());
    let quick = guest.trace();
    assert_eq!(quick.matches("guest ").count(), 1, "{quick}");
    assert!(!quick.contains("-no-snapshot-load"), "{quick}");
    assert!(guest.state.join("active").is_file());
    assert_eq!(fs::read(avd.join("config.ini")).unwrap(), local_config);
    assert_eq!(
        fs::read(avd.join("userdata-qemu.img")).unwrap(),
        b"selected profile"
    );
    assert_eq!(
        fs::read(other.join("userdata-qemu.img")).unwrap(),
        b"not ours"
    );
    assert!(!other.join("launcher-runtime.json").exists());
}
