//! Windows acceptance through the real --import-local and --profile entry points.
//! The APK payloads, SDK, verifier reports and Android responses are inert fixtures.
//! This checks enforcement of reports, not a real package's signature or device.
//! Windows DPAPI, disk persistence, child process handling and ZIP parsing are real.
//! Run: cargo test --release --offline --locked --test qa_preload
#![cfg(windows)]

use riot_profiles::core::{self, Action, IMAGE, Paths, Profile};
use std::fs;
use std::io::{Cursor, Write};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::AtomicBool;
use std::thread;
use std::time::{Duration, Instant};
use zip::{CompressionMethod, ZipWriter, write::SimpleFileOptions};

const SIGNER: &str = "3188f4e648b14a3108cca38e0f57bd3d1a5d656d59f0bb3b1e4df53b8a93bed0";
const VERSION: &str = "509002003";
// Only one guest mock may compete for the same first free console port.
static GUEST: std::sync::Mutex<()> = std::sync::Mutex::new(());
const BASE: &str = "base.apk";
const SPLIT: &str = "split_config.x86_64.apk";

fn bundle(entries: &[(&str, &[u8])]) -> Vec<u8> {
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    let opt = SimpleFileOptions::default().compression_method(CompressionMethod::Stored);
    for &(name, data) in entries {
        zip.start_file(name, opt).unwrap();
        zip.write_all(data).unwrap();
    }
    zip.finish().unwrap().into_inner()
}

fn build(helper: &str, output: &Path) {
    let src = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/qa_support")
        .join(helper);
    fs::create_dir_all(output.parent().unwrap()).unwrap();
    assert!(
        Command::new("rustc")
            .arg("--edition=2024")
            .arg(src)
            .arg("-o")
            .arg(output)
            .status()
            .unwrap()
            .success()
    );
}

struct Lab {
    dir: tempfile::TempDir,
    paths: Paths,
    selected: Profile,
    other: Profile,
}

impl Lab {
    fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let home = dir.path();
        let paths = Paths {
            root: home.join("RiotProfiles"),
        };
        let sdk = paths.root.join("sdk");
        let adb = sdk.join("platform-tools/adb.exe");
        let tools = sdk.join("build-tools/35.0.0");
        build("mock_preload.rs", &adb);
        build("mock_android.rs", &sdk.join("emulator/emulator.exe"));
        for tool in [home.join("jdk/bin/java.exe"), tools.join("aapt2.exe")] {
            fs::create_dir_all(tool.parent().unwrap()).unwrap();
            fs::copy(&adb, tool).unwrap();
        }
        for f in [
            tools.join("lib/apksigner.jar"),
            sdk.join(IMAGE).join("system.img"),
            sdk.join(IMAGE).join("vendor.img"),
        ] {
            fs::create_dir_all(f.parent().unwrap()).unwrap();
            fs::write(f, b"inert").unwrap();
        }
        assert_eq!(paths.sdk(), sdk, "never default to an external SDK");
        for name in ["Selected", "Untouched"] {
            core::execute(
                &paths,
                Action::Create(name.into()),
                &|_| {},
                &AtomicBool::new(false),
            )
            .unwrap();
        }
        let [selected, other]: [Profile; 2] = paths.profiles().unwrap().try_into().unwrap();
        fs::write(
            paths.avd(&other).join("userdata-qemu.img"),
            b"private state",
        )
        .unwrap();
        // A prior, unrelated transfer is never an implicit destination or fallback.
        fs::write(
            paths.data().join("owner-mobile.zip"),
            b"unrelated shared cache",
        )
        .unwrap();
        let state = home.join("qa-fixture");
        fs::create_dir(&state).unwrap();
        fs::write(state.join("expected"), format!("rp_{}", selected.id)).unwrap();
        let manifest: &[u8] = &[3, 0, 8, 0, 8, 0, 0, 0];
        let base = bundle(&[
            ("AndroidManifest.xml", manifest),
            ("classes.dex", b"test only; not executable"),
        ]);
        let split = bundle(&[
            ("AndroidManifest.xml", manifest),
            ("lib/x86_64/test.so", b"not machine code"),
        ]);
        fs::write(home.join(BASE), &base).unwrap();
        fs::write(home.join(SPLIT), &split).unwrap();
        fs::write(
            home.join("sample.apkm"),
            bundle(&[(BASE, &base), (SPLIT, &split)]),
        )
        .unwrap();
        Self {
            dir,
            paths,
            selected,
            other,
        }
    }
    fn home(&self) -> &Path {
        self.dir.path()
    }
    fn trace(&self) -> String {
        fs::read_to_string(self.home().join("trace")).unwrap_or_default()
    }
    fn state(&self, name: &str) -> PathBuf {
        self.home().join("qa-fixture").join(name)
    }
    fn run(&self, args: &[&str], case: &str) -> bool {
        let exe = std::env::var_os("RIOT_QA_LAUNCHER")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from(env!("CARGO_BIN_EXE_RiotProfiles")))
            .canonicalize()
            .unwrap();
        let home = self.home();
        let mut child = Command::new(exe)
            .current_dir(home)
            .envs(
                [
                    "USERPROFILE",
                    "HOME",
                    "APPDATA",
                    "LOCALAPPDATA",
                    "RP_QA_PRELOAD_HOME",
                ]
                .map(|k| (k, home)),
            )
            .env("JAVA_HOME", home.join("jdk"))
            .env("RP_QA_CASE", case)
            .env("RP_QA_VERSION", VERSION)
            .env("RP_QA_SIGNER", SIGNER)
            .env_remove("RIOT_PROFILES_BUILD_TOOLS")
            .env_remove("RIOT_PROFILES_SDK")
            .env_remove("ADB_SERVER_SOCKET")
            .args(args)
            .arg("--quiet")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .creation_flags(0x0800_0000)
            .spawn()
            .unwrap();
        let deadline = Instant::now() + Duration::from_secs(20);
        loop {
            if let Some(status) = child.try_wait().unwrap() {
                assert!(
                    matches!(status.code(), Some(0 | 1)),
                    "abnormal exit {status} {case}"
                );
                let trace = self.trace();
                for deny in [
                    "market://",
                    "android.intent.action.VIEW",
                    "com.android.vending",
                    "get-serialno",
                    " pull ",
                    "unexpected-command",
                    self.other.id.as_str(),
                ] {
                    assert!(!trace.contains(deny), "{trace}");
                }
                return status.success();
            }
            if Instant::now() >= deadline {
                let _ = child.kill();
                let _ = child.wait();
                panic!("hung CLI {args:?}/{case}: {}", self.trace());
            }
            thread::sleep(Duration::from_millis(20));
        }
    }
    fn import(&self, name: &str, case: &str) -> bool {
        self.run(
            &[
                "--profile",
                &self.selected.id,
                "--import-local",
                self.home().join(name).to_str().unwrap(),
            ],
            case,
        )
    }
    fn launch(&self, case: &str) -> bool {
        self.run(&["--profile", &self.selected.id], case)
    }
    fn unchanged(&self) {
        let other = self.paths.avd(&self.other);
        assert_eq!(
            fs::read(other.join("userdata-qemu.img")).unwrap(),
            b"private state"
        );
        assert!(other.join("install-mobile.pending").is_file());
        for name in ["owner-mobile.json", "launcher-runtime.json", "emulator.log"] {
            assert!(!other.join(name).exists());
        }
        assert_eq!(
            fs::read(self.paths.data().join("owner-mobile.zip")).unwrap(),
            b"unrelated shared cache"
        );
        assert!(!self.paths.cache_ready());
        assert!(
            !fs::read_dir(self.paths.data())
                .unwrap()
                .flatten()
                .any(|e| e.path().is_dir() && e.file_name() != "avd" && e.file_name() != "android"),
            "staging leaked"
        );
    }
    fn no_boot(&self) {
        assert!(
            !self.state("calls").exists(),
            "invalid files must not boot Android"
        );
        assert!(!self.trace().contains("start-server") && !self.trace().contains("-s "));
        let avd = self.paths.avd(&self.selected);
        assert!(!avd.join("launcher-runtime.json").exists());
        assert!(avd.join("install-mobile.pending").is_file());
        assert!(!avd.join("owner-mobile.json").exists());
        self.unchanged();
    }
}
impl Drop for Lab {
    fn drop(&mut self) {
        let _ = fs::write(self.state("quit"), b"");
        let deadline = Instant::now() + Duration::from_secs(3);
        while self.state("port").exists() && Instant::now() < deadline {
            thread::sleep(Duration::from_millis(20));
        }
    }
}

#[test]
fn broken_or_incomplete_archives_never_boot_android_or_publish_code() {
    let lab = Lab::new();
    let base = fs::read(lab.home().join(BASE)).unwrap();
    let split = fs::read(lab.home().join(SPLIT)).unwrap();
    for (name, bytes) in [
        ("broken", b"not a zip".to_vec()),
        ("missing-base", bundle(&[(SPLIT, &split)])),
        ("missing-abi", bundle(&[(BASE, &base)])),
        (
            "corrupt-split",
            bundle(&[(BASE, &base), (SPLIT, b"broken")]),
        ),
        (
            "nested",
            bundle(&[("nested/base.apk", &base), (SPLIT, &split)]),
        ),
        (
            "unsafe-path",
            bundle(&[(BASE, &base), (SPLIT, &split), ("../outside.apk", b"inert")]),
        ),
    ] {
        fs::write(lab.home().join("bad.apkm"), bytes).unwrap();
        assert!(
            !lab.import("bad.apkm", "ok"),
            "unexpectedly accepted {name}"
        );
        lab.no_boot();
    }
    assert!(!lab.paths.data().join("outside.apk").exists());
    // Verifier prerequisites may not trigger a network installation from CLI.
    let jar = lab.paths.sdk().join("build-tools/35.0.0/lib/apksigner.jar");
    fs::remove_file(&jar).unwrap();
    assert!(!lab.import("sample.apkm", "ok"));
    lab.no_boot();
    fs::write(jar, b"inert").unwrap();
    // A drop is tied to an explicit profile and must not interrupt another operation.
    assert!(!lab.run(
        &[
            "--import-local",
            lab.home().join("sample.apkm").to_str().unwrap()
        ],
        "ok"
    ));
    lab.no_boot();
    let _guard = core::lock(
        &lab.paths
            .data()
            .join(format!("open-{}.lock", lab.selected.id)),
    )
    .unwrap();
    assert!(
        !lab.import("sample.apkm", "ok"),
        "concurrent drop bypassed profile lock"
    );
    lab.no_boot();
}

#[test]
fn every_split_must_have_the_expected_package_version_abi_and_verified_signer() {
    let lab = Lab::new();
    for case in [
        "other-signer",
        "two-signers",
        "v1-only",
        "verification-failed",
        "other-package",
        "mixed-version",
        "zero-version",
        "two-bases",
        "wrong-split",
    ] {
        fs::write(lab.home().join("trace"), b"").unwrap();
        assert!(
            !lab.import("sample.apkm", case),
            "accepted {case}: {}",
            lab.trace()
        );
        assert!(
            lab.trace().contains(" split"),
            "did not reach tested report {case}"
        );
        lab.no_boot();
    }
}

#[test]
fn blank_shortcut_preloads_once_checks_receipt_and_never_touches_another_profile() {
    let _exclusive = GUEST.lock().unwrap_or_else(|e| e.into_inner());
    let lab = Lab::new();
    let avd = lab.paths.avd(&lab.selected);
    let pending = avd.join("install-mobile.pending");
    let proof = avd.join("owner-mobile.json");
    assert!(!avd.join("userdata-qemu.img").exists());
    assert!(
        !lab.import("sample.apkm", "incompatible"),
        "wrong ABI dispatched: {}",
        lab.trace()
    );
    assert!(pending.is_file() && !proof.exists());
    assert!(
        lab.trace().contains("ro.product.cpu.abilist"),
        "{}",
        lab.trace()
    );
    assert!(!lab.trace().contains(" install"));
    assert!(lab.import("sample.apkm", "ok"), "{}", lab.trace());
    let trace = lab.trace();
    for check in [
        "java.exe base",
        "java.exe split",
        "aapt2.exe base",
        "aapt2.exe split",
    ] {
        assert!(trace.contains(check), "{trace}");
    }
    assert_eq!(trace.matches(" install-multiple ").count(), 1, "{trace}");
    let (_, after) = trace.split_once(" install-multiple ").unwrap();
    let (before_open, after_open) = after.split_once("am start").unwrap();
    assert!(
        before_open.contains("pm get-app-links") && after_open.contains("dumpsys activity"),
        "{trace}"
    );
    assert!(lab.state("active").is_file() && !pending.exists());
    let evidence = fs::read(&proof).unwrap();
    assert!(!evidence.is_empty());
    lab.unchanged();
    // Re-import must not reinstall or replace an incompatible/newer installed copy.
    for case in ["re-signed", "newer", "old-version"] {
        assert!(
            !lab.import("sample.apkm", case),
            "accepted {case} on-device identity"
        );
        assert_eq!(fs::read(&proof).unwrap(), evidence);
    }
    assert!(
        lab.import("sample.apkm", "ok"),
        "reselecting the same build: {}",
        lab.trace()
    );
    assert_eq!(lab.trace().matches(" install-multiple ").count(), 1);
    let evidence = fs::read(&proof).unwrap();
    // Subsequent shortcuts must use the installed app, not the original local bundle.
    fs::remove_file(lab.home().join("sample.apkm")).unwrap();
    assert!(lab.launch("ok"), "warm launch");
    fs::remove_file(lab.state("active")).unwrap();
    for case in ["re-signed", "rollback"] {
        assert!(!lab.launch(case), "{case} launched");
        assert_eq!(fs::read(&proof).unwrap(), evidence);
        assert!(!lab.state("active").exists());
    }
    assert_eq!(lab.trace().matches(" install-multiple ").count(), 1);
    assert_eq!(lab.trace().matches("am start").count(), 1);
    // Even after a successful install, a bad follow-up may never displace its proof.
    fs::write(lab.home().join("bad.apkm"), b"broken").unwrap();
    assert!(!lab.import("bad.apkm", "ok"));
    assert_eq!(fs::read(&proof).unwrap(), evidence);
    assert!(!lab.state("active").exists());
    // The app may have been removed from Android. A definitive failure to
    // install another version must not permanently advance the receipt.
    fs::remove_file(lab.state("installed")).unwrap();
    let sample = bundle(&[
        (BASE, &fs::read(lab.home().join(BASE)).unwrap()),
        (SPLIT, &fs::read(lab.home().join(SPLIT)).unwrap()),
    ]);
    fs::write(lab.home().join("retry.apkm"), sample).unwrap();
    assert!(!lab.import("retry.apkm", "install-refused"));
    assert_eq!(lab.trace().matches(" install-multiple ").count(), 2);
    assert_eq!(
        fs::read(&proof).unwrap(),
        evidence,
        "prior receipt was displaced"
    );
    lab.unchanged();
}

#[test]
fn single_apk_is_supported_only_with_native_code_for_this_guest() {
    let _exclusive = GUEST.lock().unwrap_or_else(|e| e.into_inner());
    let lab = Lab::new();
    let source = lab.home().join(BASE);
    assert!(
        !lab.import(BASE, "ok"),
        "incomplete base supplied separately"
    );
    lab.no_boot();
    let standalone = bundle(&[
        ("AndroidManifest.xml", &[3, 0, 8, 0, 8, 0, 0, 0]),
        ("classes.dex", b"fixture only"),
        ("lib/x86_64/test.so", b"not machine code"),
    ]);
    fs::write(&source, &standalone).unwrap();
    let filename = "Test pack 1.apk";
    fs::write(lab.home().join(filename), &standalone).unwrap();
    assert!(lab.import(filename, "single"), "{}", lab.trace());
    assert_eq!(fs::read(lab.home().join(filename)).unwrap(), standalone);
    assert!(lab.state("active").is_file());
    assert_eq!(lab.trace().matches(" install ").count(), 1);
    assert!(
        lab.paths
            .avd(&lab.selected)
            .join("owner-mobile.json")
            .is_file()
    );
    lab.unchanged();
}

#[test]
fn all_abis_and_densities_are_verified_but_only_compatible_ones_are_installed() {
    let _exclusive = GUEST.lock().unwrap_or_else(|e| e.into_inner());
    let lab = Lab::new();
    let base = fs::read(lab.home().join(BASE)).unwrap();
    let native = fs::read(lab.home().join(SPLIT)).unwrap();
    let extra = |name: &str| {
        let mut files = vec![
            ("AndroidManifest.xml", &[3u8, 0, 8, 0, 8, 0, 0, 0][..]),
            ("fixture", name.as_bytes()),
        ];
        if name == "arm64_v8a" {
            files.push(("lib/arm64-v8a/test.so", b"other ABI"));
        }
        let data = bundle(&files);
        fs::write(lab.home().join(format!("split_config.{name}.apk")), &data).unwrap();
        data
    };
    let (arm, en, hdpi, xhdpi) = (
        extra("arm64_v8a"),
        extra("en"),
        extra("hdpi"),
        extra("xhdpi"),
    );
    // Source names are arbitrary. Dispatch must follow signed manifest identities.
    let mut files = vec![
        ("main.apk", base.as_slice()),
        ("a.apk", &native),
        ("b.apk", &arm),
        ("c.apk", &en),
        ("d.apk", &hdpi),
    ];
    fs::write(lab.home().join("density.apks"), bundle(&files)).unwrap();
    assert!(
        !lab.import("density.apks", "multi"),
        "320 dpi selector absent"
    );
    lab.no_boot();
    files.push(("e.apk", &xhdpi));
    let name = "mixed.xapk";
    fs::write(lab.home().join(name), bundle(&files)).unwrap();
    assert!(
        !lab.import(name, "bad-arm"),
        "an unselected split bypassed signature verification"
    );
    lab.no_boot();
    fs::write(lab.home().join("trace"), b"").unwrap();
    assert!(lab.import(name, "multi"), "{}", lab.trace());
    let trace = lab.trace();
    for tool in ["java.exe ", "aapt2.exe "] {
        assert_eq!(trace.matches(tool).count(), 6, "{trace}");
    }
    let install = trace
        .lines()
        .find(|line| line.contains(" install-multiple "))
        .unwrap();
    for selected in [BASE, SPLIT, "split_config.en.apk", "split_config.xhdpi.apk"] {
        assert!(install.contains(selected), "{install}");
    }
    assert!(!install.contains("arm64_v8a") && !install.contains("config.hdpi"));
    assert!(lab.state("active").is_file());
    lab.unchanged();
}
