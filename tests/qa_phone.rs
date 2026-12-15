//! Synthetic owner transfer through the real launcher library and a separately executed
//! CLI stub. No emulator, real ADB binary, network, phone, package or account is used.
//! The program below is compiled with rustc without --test into a disposable SDK.
#![cfg(windows)]

#[cfg(not(test))]
const PACKAGE: &str = "com.riotgames.mobile.leagueconnect";
const SPLIT: &str = "split_config.arm64_v8a.apk";
const PHONE: &str = "OWNER123";
const TARGET: &str = "qa-emulator";
#[cfg(test)]
const SIGNER: &str = "AB";

#[cfg(not(test))]
fn main() {
    use std::fs;
    use std::io::Write;
    use std::path::Path;
    let exe = std::env::current_exe().unwrap();
    let home = exe.ancestors().nth(3).unwrap();
    assert!(home.join("sample").is_file(), "not the test SDK");
    let file = |name: &str| home.join(name);
    let read = |name: &str| fs::read_to_string(file(name)).unwrap();
    let argv: Vec<_> = std::env::args().skip(1).collect();
    let args: Vec<_> = argv.iter().map(String::as_str).collect();
    let cmd = args.strip_prefix(&["-P", "5041"]).unwrap();
    let mut trace = fs::OpenOptions::new()
        .append(true)
        .create(true)
        .open(file("trace"))
        .unwrap();
    writeln!(trace, "{}", cmd.join(" ")).unwrap();
    if cmd == ["-d", "get-serialno"] {
        println!("{}", read("usb"));
        return;
    }
    let from_phone = cmd.starts_with(&["-s", PHONE]);
    assert!(from_phone || cmd.starts_with(&["-s", TARGET]));
    let cmd = &cmd[2..];
    let code = |name: &str| format!("/data/app/~~tmp==/{PACKAGE}-sample==/{name}");
    let leaf = |remote: &str| {
        if remote == code("base.apk") {
            "base.apk"
        } else {
            assert_eq!(remote, code(SPLIT));
            SPLIT
        }
    };
    let marker = |name: &str| fs::write(file(name), b"").unwrap();
    let installed = file("installed").is_file();
    match cmd {
        ["shell", "getprop", "ro.build.version.sdk"] if from_phone => println!("33"),
        ["shell", "getprop", "ro.build.type"] if from_phone => println!("user"),
        ["shell", "getprop", "ro.boot.verifiedbootstate"] if from_phone => println!("green"),
        ["shell", "getprop", "ro.kernel.qemu"] if from_phone => println!("0"),
        [
            "shell",
            "pm",
            "list",
            "packages",
            "-i",
            "--show-versioncode",
            PACKAGE,
        ] => {
            if from_phone {
                println!("package:{PACKAGE} versionCode:14 installer=com.android.vending");
            } else if installed {
                println!(
                    "package:{PACKAGE} versionCode:{} installer=com.android.shell",
                    read("version")
                );
            }
        }
        ["shell", "pm", "get-app-links", PACKAGE] => {
            let signer = read(if from_phone {
                "source-cert"
            } else {
                "target-cert"
            });
            println!("  {PACKAGE}:");
            if !signer.is_empty() {
                println!("    Signatures: [{}]", vec![signer; 32].join(":"));
            }
        }
        ["shell", "pm", "path", PACKAGE] if from_phone => {
            for name in ["base.apk", SPLIT] {
                println!("package:{}", code(name));
            }
        }
        ["shell", "stat", "-c", "%s", remote] if from_phone => {
            println!("{}", file(leaf(remote)).metadata().unwrap().len())
        }
        ["shell", "sha256sum", remote] if from_phone => {
            println!("{}  {remote}", read(&format!("{}.sha256", leaf(remote))))
        }
        ["pull", remote, local] if from_phone => {
            assert!(Path::new(local).starts_with(file("data")));
            fs::copy(file(leaf(remote)), local).unwrap();
        }
        ["shell", "getprop", "ro.boot.qemu.avd_name"] if !from_phone => {
            println!("rp_{}", read("id"))
        }
        ["shell", "getprop", "ro.product.cpu.abilist"] if !from_phone => {
            println!("{}", read("abis"))
        }
        ["install-multiple", base, split] if !from_phone => {
            let avd = file("data/avd").join(format!("rp_{}.avd", read("id")));
            assert!(
                avd.join("owner-mobile.json").is_file(),
                "missing pre-dispatch proof"
            );
            for (path, name) in [(base, "base.apk"), (split, SPLIT)] {
                assert!(Path::new(path).starts_with(file("data")));
                assert_eq!(fs::read(path).unwrap(), fs::read(file(name)).unwrap());
            }
            marker("dispatched");
            if file("disconnect").exists() {
                eprintln!("transport closed before installer response");
                std::process::exit(1);
            }
            marker("installed");
            println!("Success");
        }
        ["shell", "am", "start", ..]
            if !from_phone
                && installed
                && cmd.contains(&PACKAGE)
                && cmd.contains(&"android.intent.action.MAIN") =>
        {
            marker("opened");
            println!("Status: ok");
        }
        ["shell", "dumpsys", "activity", ..] if !from_phone => {
            if file("opened").exists() {
                println!(
                    "topResumedActivity=ActivityRecord{{fed123 u0 {PACKAGE}/.MainActivity t12}}"
                );
            }
        }
        _ => {
            marker("unexpected");
            panic!("unexpected: {cmd:?}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use riot_profiles::{
        core::{self, Action, IMAGE, Paths, Profile},
        mobile, phone,
    };
    use sha2::{Digest, Sha256};
    use std::fs;
    use std::io::{Cursor, Write};
    use std::path::Path;
    use std::process::Command;
    use std::sync::atomic::AtomicBool;
    use zip::write::{SimpleFileOptions, ZipWriter};

    struct Lab {
        _dir: tempfile::TempDir,
        paths: Paths,
        profile: Profile,
    }
    impl Lab {
        fn new() -> Self {
            let dir = tempfile::tempdir().unwrap();
            let paths = Paths {
                root: dir.path().to_owned(),
            };
            let sdk = paths.root.join("sdk");
            for file in [
                "emulator/emulator.exe",
                &format!("{IMAGE}/system.img"),
                &format!("{IMAGE}/vendor.img"),
            ] {
                let stub = sdk.join(file);
                fs::create_dir_all(stub.parent().unwrap()).unwrap();
                fs::write(stub, b"test only").unwrap();
            }
            let adb = sdk.join("platform-tools/adb.exe");
            fs::create_dir_all(adb.parent().unwrap()).unwrap();
            let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/qa_phone.rs");
            assert!(
                Command::new("rustc")
                    .arg("--edition=2024")
                    .arg(source)
                    .arg("-o")
                    .arg(&adb)
                    .status()
                    .unwrap()
                    .success()
            );
            // Never use an inherited external SDK, even when one exists.
            assert_eq!(paths.sdk(), sdk);
            assert!(paths.sdk_ready());
            core::execute(
                &paths,
                Action::Create("Sample".into()),
                &|_| {},
                &AtomicBool::new(false),
            )
            .unwrap();
            let profile = paths.profiles().unwrap().remove(0);
            let lab = Self {
                _dir: dir,
                paths,
                profile,
            };
            for (key, value) in [
                ("sample", "1"),
                ("usb", PHONE),
                ("source-cert", SIGNER),
                ("target-cert", SIGNER),
                ("abis", "x86_64,arm64-v8a"),
                ("version", "14"),
                ("id", lab.profile.id.as_str()),
            ] {
                lab.write(key, value);
            }
            for name in ["base.apk", SPLIT] {
                let mut apk = ZipWriter::new(Cursor::new(Vec::new()));
                let options = SimpleFileOptions::default();
                apk.start_file("AndroidManifest.xml", options).unwrap();
                apk.write_all(b"fixture only").unwrap();
                if name == SPLIT {
                    apk.start_file("lib/arm64-v8a/test.so", options).unwrap();
                    apk.write_all(b"no machine code").unwrap();
                }
                let bytes = apk.finish().unwrap().into_inner();
                lab.write(
                    &format!("{name}.sha256"),
                    &format!("{:x}", Sha256::digest(&bytes)),
                );
                fs::write(lab.paths.root.join(name), bytes).unwrap();
            }
            lab
        }
        fn write(&self, file: &str, value: &str) {
            fs::write(self.paths.root.join(file), value).unwrap();
        }
        fn has(&self, file: &str) -> bool {
            self.paths.root.join(file).is_file()
        }
        fn proof(&self) -> Vec<u8> {
            fs::read(self.paths.avd(&self.profile).join("owner-mobile.json")).unwrap()
        }
        fn import(&self) -> Result<(), String> {
            phone::import_phone(&self.paths, &|_| {}, &AtomicBool::new(false))
        }
        fn launch(&self) -> Result<(), String> {
            let result = mobile::launch(
                &self.paths,
                &self.profile,
                TARGET,
                false,
                &|_| {},
                &AtomicBool::new(false),
            );
            assert!(!self.has("unexpected"));
            let trace = fs::read_to_string(self.paths.root.join("trace")).unwrap();
            assert!(!trace.contains("market://"));
            result
        }
    }

    #[test]
    fn phone_copy_uses_real_dpapi_and_installs_only_compatible_split_set() {
        let lab = Lab::new();
        lab.import().unwrap();
        assert!(phone::cache_ready(&lab.paths));
        let cached = fs::read(lab.paths.data().join("owner-mobile.zip")).unwrap();
        assert!(
            !cached
                .windows(PHONE.len())
                .any(|seq| seq == PHONE.as_bytes())
        );
        lab.write("trace", "");
        lab.write("abis", "x86_64,x86");
        assert_eq!(lab.launch().unwrap_err(), "needs_play");
        assert!(!lab.has("dispatched"));
        lab.write("abis", "x86_64,arm64-v8a");
        lab.launch().unwrap();
        assert!(lab.has("opened") && lab.has("dispatched") && !lab.proof().is_empty());
        assert!(
            !lab.paths
                .avd(&lab.profile)
                .join("install-mobile.pending")
                .exists()
        );
        let trace = fs::read_to_string(lab.paths.root.join("trace")).unwrap();
        assert!(!trace.contains(PHONE) && !trace.contains("get-serialno"));
        assert_eq!(trace.matches("install-multiple").count(), 1);
    }

    #[test]
    fn missing_source_signature_never_creates_a_trusted_cache() {
        let lab = Lab::new();
        lab.write("source-cert", "");
        assert_eq!(lab.import().unwrap_err(), "untrusted");
        assert!(!phone::cache_ready(&lab.paths));
        assert!(!lab.has("unexpected"));
        let trace = fs::read_to_string(lab.paths.root.join("trace")).unwrap();
        assert!(!trace.contains(" pull "));
    }

    #[test]
    fn interrupted_dispatch_keeps_expected_signer_and_version_until_verified() {
        let lab = Lab::new();
        lab.import().unwrap();
        lab.write("disconnect", "1");
        assert_eq!(lab.launch().unwrap_err(), "needs_play");
        assert!(lab.has("dispatched") && !lab.has("opened"));
        let proof = lab.proof();
        // The asynchronous installer completes after the failed client response.
        lab.write("installed", "1");
        for (fingerprint, version) in [("CD", "14"), ("", "14"), (SIGNER, "15")] {
            lab.write("target-cert", fingerprint);
            lab.write("version", version);
            assert_eq!(lab.launch().unwrap_err(), "mismatch");
            assert_eq!(lab.proof(), proof);
            assert!(!lab.has("opened"));
        }
        lab.write("version", "14");
        lab.launch().unwrap();
        assert!(lab.has("opened"));
    }
}
