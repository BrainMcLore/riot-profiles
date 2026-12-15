//! Disposable process stand-ins. They model tool *output*, not APK cryptography.
//! Built with rustc only from tests/qa_preload.rs and never linked into the app.
use std::env;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::Path;

const APP: &str = "com.riotgames.mobile.leagueconnect";
const SPLIT: &str = "split_config.x86_64.apk";

fn trace(root: &Path, message: &str) {
    let mut log = OpenOptions::new()
        .append(true)
        .create(true)
        .open(root.join("trace"))
        .unwrap();
    log.write_all(format!("{message}\n").as_bytes()).unwrap();
}

fn verifier(root: &Path, tool: &str, args: &[&str], case: &str) {
    let file = Path::new(args.last().unwrap());
    assert!(
        file.starts_with(root.join("RiotProfiles/data")),
        "not in private staging"
    );
    let bytes = fs::read(file).unwrap();
    let label = if bytes == fs::read(root.join("base.apk")).unwrap() {
        "base"
    } else if bytes == fs::read(root.join(SPLIT)).unwrap() {
        "split"
    } else {
        ["arm64_v8a", "en", "hdpi", "xhdpi"]
            .into_iter()
            .find(|name| {
                fs::read(root.join(format!("split_config.{name}.apk")))
                    .is_ok_and(|control| control == bytes)
            })
            .expect("unexpected staging bytes")
    };
    let split = label != "base";
    trace(root, &format!("{tool} {label}"));
    let applies = |fault| split && case == fault;
    if tool == "java.exe" {
        assert!(
            args.contains(&"verify")
                && args.contains(&"--print-certs")
                && args.contains(&"--verbose")
        );
        let signer = if applies("other-signer") || (case == "bad-arm" && label == "arm64_v8a") {
            "ef".repeat(32)
        } else {
            env::var("RP_QA_SIGNER").unwrap()
        };
        println!("Verifies");
        println!(
            "Verified using v2 scheme (APK Signature Scheme v2): {}",
            !applies("v1-only")
        );
        println!("Verified using v3 scheme (APK Signature Scheme v3): false");
        println!(
            "Number of signers: {}",
            if applies("two-signers") { 2 } else { 1 }
        );
        println!("Signer #1 certificate SHA-256 digest: {signer}");
        if applies("two-signers") {
            println!("Signer #2 certificate SHA-256 digest: {}", "ef".repeat(32));
        }
        if applies("verification-failed") {
            std::process::exit(1);
        }
    } else {
        assert_eq!(tool, "aapt2.exe");
        assert!(args.contains(&"badging"));
        let package = if applies("other-package") {
            format!("{APP}.other")
        } else {
            APP.to_owned()
        };
        let mut code: u64 = env::var("RP_QA_VERSION").unwrap().parse().unwrap();
        if applies("mixed-version") || case == "old-version" {
            code -= 1;
        }
        if applies("zero-version") {
            code = 0;
        }
        if case == "install-refused" {
            code += 1;
        }
        let extra = format!(" split='config.{label}'");
        let suffix = if split && label != "split" {
            &extra
        } else if applies("wrong-split") {
            " split='config.arm64_v8a'"
        } else if split && case != "two-bases" {
            " split='config.x86_64'"
        } else {
            ""
        };
        println!("package: name='{package}' versionCode='{code}' versionName='5.9.2'{suffix}");
        if !split {
            println!("sdkVersion:'23'");
        }
        if label == "split" || case == "single" {
            println!("native-code: 'x86_64'");
        }
        if label == "arm64_v8a" {
            println!("native-code: 'arm64-v8a'");
        }
    }
}

fn adb(root: &Path, args: &[&str], case: &str) {
    let args = args.strip_prefix(&["-P", "5041"]).unwrap();
    trace(root, &args.join(" "));
    if args == ["start-server"] {
        return;
    }
    let fixture = root.join("qa-fixture");
    let expected = fs::read_to_string(fixture.join("expected")).unwrap();
    let port: u16 = fs::read_to_string(fixture.join("port"))
        .unwrap()
        .parse()
        .unwrap();
    let serial = format!("127.0.0.1:{}", port + 1);
    if args == ["connect", &serial] {
        println!("connected to {serial}");
        return;
    }
    let cmd = args.strip_prefix(&["-s", &serial]).expect("wrong device");
    let data = root.join("RiotProfiles/data");
    let avd = data.join("avd").join(format!("{expected}.avd"));
    let installed = fixture.join("installed");
    let active = fixture.join("active");
    match cmd {
        ["shell", "getprop", "sys.boot_completed"] => println!("1"),
        ["shell", "getprop", "ro.boot.qemu.avd_name"] => println!("{expected}"),
        ["shell", "getprop", "ro.product.cpu.abilist"] => println!(
            "{}",
            if case == "incompatible" {
                "arm64-v8a,x86"
            } else {
                "x86_64,x86,arm64-v8a"
            }
        ),
        [
            "shell",
            "pm",
            "list",
            "packages",
            "-i",
            "--show-versioncode",
            APP,
        ] => {
            println!("package:{APP}.other versionCode:14 installer=com.android.shell");
            if installed.is_file() {
                let mut code: u64 = env::var("RP_QA_VERSION").unwrap().parse().unwrap();
                if case == "rollback" {
                    code -= 1;
                }
                if case == "newer" {
                    code += 1;
                }
                println!("package:{APP} versionCode:{code} installer=com.android.shell");
            }
        }
        ["shell", "pm", "get-app-links", APP] if installed.is_file() => {
            let hash = if case == "re-signed" {
                "bc".repeat(32)
            } else {
                env::var("RP_QA_SIGNER").unwrap()
            };
            let parts: Vec<_> = (0..64).step_by(2).map(|i| &hash[i..i + 2]).collect();
            println!("{APP}:\n  Signatures: [{}]", parts.join(":").to_uppercase());
        }
        ["install" | "install-multiple", files @ ..] if !installed.is_file() => {
            assert!(
                avd.join("owner-mobile.json").is_file(),
                "no pre-dispatch proof"
            );
            let expected: &[&str] = if case == "single" {
                &["base.apk"]
            } else if case == "multi" {
                &[
                    "base.apk",
                    "split_config.en.apk",
                    SPLIT,
                    "split_config.xhdpi.apk",
                ]
            } else {
                &["base.apk", SPLIT]
            };
            assert_eq!(files.len(), expected.len());
            for (file, name) in files.iter().zip(expected) {
                assert!(Path::new(file).starts_with(&data));
                assert_eq!(fs::read(file).unwrap(), fs::read(root.join(name)).unwrap());
            }
            if case == "install-refused" {
                eprintln!("Failure [INSTALL_FAILED_INVALID_APK]");
                std::process::exit(1);
            }
            fs::write(installed, b"").unwrap();
            println!("Success");
        }
        ["shell", "am", "start", ..]
            if installed.is_file()
                && cmd.contains(&APP)
                && cmd.contains(&"android.intent.action.MAIN") =>
        {
            fs::write(active, b"").unwrap();
            println!("Status: ok");
        }
        ["shell", "dumpsys", "activity", ..] => {
            let pkg = if active.is_file() {
                APP
            } else {
                "com.android.launcher"
            };
            println!("topResumedActivity=ActivityRecord{{fed123 u0 {pkg}/.MainActivity t12}}");
        }
        _ => {
            trace(root, "unexpected-command");
            panic!("unexpected command: {cmd:?}");
        }
    }
}

fn main() {
    let root = env::var_os("RP_QA_PRELOAD_HOME").unwrap();
    let root = Path::new(&root);
    let me = env::current_exe().unwrap();
    assert!(
        me.starts_with(root) && root.join("qa-fixture/expected").is_file(),
        "outside QA"
    );
    let argv: Vec<_> = env::args().skip(1).collect();
    let args: Vec<_> = argv.iter().map(String::as_str).collect();
    let case = env::var("RP_QA_CASE").unwrap();
    match me.file_name().unwrap().to_str().unwrap() {
        "adb.exe" => adb(root, &args, &case),
        tool => verifier(root, tool, &args, &case),
    }
}
