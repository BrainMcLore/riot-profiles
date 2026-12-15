//! Opt-in smoke test for an installed SDK. Never uses the operator's AVD,
//! app, profile index, ADB server or credentials.
use crate::core::{self, Action, Paths, Profile, execute};
use crate::runtime;
use std::sync::atomic::AtomicBool;
use std::time::{Duration, Instant};

#[test]
#[ignore = "requires an installed, licensed Play image and explicit isolated ADB port"]
fn disposable_avd() {
    let own_port = std::env::var("RP_LIVE_TEST_PORT")
        .unwrap()
        .parse::<u16>()
        .unwrap();
    assert!(own_port >= 6000 && std::net::TcpListener::bind(("127.0.0.1", own_port)).is_ok());
    let scratch = tempfile::Builder::new()
        .prefix("rp-rust-smoke-")
        .tempdir()
        .unwrap();
    let paths = Paths {
        root: scratch.path().join("RiotProfiles"),
    };
    assert!(paths.sdk_ready() && !paths.sdk().starts_with(scratch.path()));
    let cancel = AtomicBool::new(false);
    let invoke = |action| execute(&paths, action, &|ev| eprintln!("{ev:?}"), &cancel);
    invoke(Action::Create("Disposable".into())).unwrap();
    let profile = paths.profiles().unwrap().remove(0);
    let launch = |android_only| Action::Launch {
        id: profile.id.clone(),
        cold: false,
        android_only,
        allow_play: false,
    };
    assert_eq!(invoke(launch(false)).unwrap_err(), "needs_play");
    let runtime_file = paths.avd(&profile).join("launcher-runtime.json");
    assert!(!runtime_file.is_file());
    struct Session<'a>(&'a Paths, &'a Profile);
    impl Drop for Session<'_> {
        fn drop(&mut self) {
            if self.0.profile_running(self.1) {
                if runtime::stop(self.0, self.1, &|_| {}).is_err() {
                    let state = core::read_json(&self.0.avd(self.1).join("launcher-runtime.json"))
                        .unwrap_or_default();
                    if let Some(port) = state["port"].as_u64() {
                        let transport = format!("emulator-{port}");
                        if let Ok(out) =
                            core::adb(self.0, &["-s", &transport, "emu", "avd", "name"], 5)
                        {
                            if String::from_utf8_lossy(&out.stdout).lines().next()
                                == Some(&format!("rp_{}", self.1.id))
                            {
                                let _ = core::adb(self.0, &["-s", &transport, "emu", "kill"], 15);
                            }
                        }
                    }
                }
            }
            let _ = core::adb(self.0, &["kill-server"], 8);
        }
    }
    let session = Session(&paths, &profile);
    for pass in 0..2 {
        let start = Instant::now();
        assert_eq!(invoke(launch(true)).unwrap(), "android_ready");
        eprintln!("Verified Android pass {pass} in {:?}", start.elapsed());
        let data = core::read_json(&runtime_file).unwrap();
        let port = data["port"].as_u64().unwrap() as u16;
        let address = format!("127.0.0.1:{}", port + 1);
        core::verify_profile(&paths, &profile, &address).unwrap();
        let response = core::adb(
            &paths,
            &["-s", &address, "shell", "pm", "path", "com.android.vending"],
            20,
        )
        .unwrap();
        assert!(response.status.success() && response.stdout.starts_with(b"package:"));
        let hot = Instant::now();
        assert_eq!(invoke(launch(true)).unwrap(), "android_ready");
        assert_eq!(core::read_json(&runtime_file).unwrap()["pid"], data["pid"]);
        eprintln!("Hot same-process Android in {:?}", hot.elapsed());
        assert_eq!(invoke(launch(false)).unwrap_err(), "needs_play");
        if pass == 0 {
            std::thread::sleep(Duration::from_secs(8));
        }
        invoke(Action::Stop(profile.id.clone())).unwrap();
        let stop = Instant::now();
        while paths.profile_running(&profile) && stop.elapsed() < Duration::from_secs(45) {
            std::thread::sleep(Duration::from_millis(250));
        }
        assert!(!paths.profile_running(&profile));
        assert!(
            paths
                .avd(&profile)
                .join("snapshots/default_boot/snapshot.pb")
                .is_file()
        );
        assert!(
            std::net::TcpStream::connect_timeout(
                &([127, 0, 0, 1], port).into(),
                Duration::from_millis(100)
            )
            .is_err()
        );
    }
    drop(session);
    invoke(Action::Delete(profile.id.clone())).unwrap();
    assert!(paths.profiles().unwrap().is_empty());
    assert!(
        std::net::TcpStream::connect_timeout(
            &([127, 0, 0, 1], own_port).into(),
            Duration::from_millis(100)
        )
        .is_err()
    );
}
