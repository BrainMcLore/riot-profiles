//! Tests use only temporary launcher roots. No host SDK, account or emulator is required.
#![cfg(windows)]

use riot_profiles::core::{self, Action, Paths};
use serde_json::{Value, json};
use std::fs;
use std::sync::atomic::AtomicBool;

fn run(paths: &Paths, action: Action) -> Result<String, String> {
    core::execute(paths, action, &|_| {}, &AtomicBool::new(false))
}

#[test]
fn legacy_profile_remains_in_place_through_preference_changes_and_rename() {
    let dir = tempfile::tempdir().unwrap();
    let paths = Paths {
        root: dir.path().join("RiotProfiles"),
    };
    let id = "a".repeat(32);
    let data = paths.root.join("data");
    let avd = data.join(format!("avd/rp_{id}.avd"));
    fs::create_dir_all(&avd).unwrap();
    let index =
        json!({"schema":1,"legacy":1,"profiles":[{"id":id,"name":"Старый профиль","tag":"old"}]})
            .to_string();
    fs::write(data.join("profiles.json"), &index).unwrap();
    fs::write(
        data.join("settings.json"),
        r#"{"language":"uk","show_language_picker":false,"existing_setting":123}"#,
    )
    .unwrap();
    fs::write(paths.root.join("performance.json"), r#"{"mode":"smooth"}"#).unwrap();
    let files = [
        ("config.ini", "hw.ramSize=2560\ncustom.setting=keep"),
        ("userdata-qemu.img", "profile-only sentinel"),
        (
            "launcher-runtime.json",
            r#"{"spec":["host",2,2560],"mode":"smooth"}"#,
        ),
    ];
    for (name, contents) in files {
        fs::write(avd.join(name), contents).unwrap();
    }
    let old = paths.profiles().unwrap().remove(0);
    assert_eq!(paths.avd(&old), avd);
    assert_eq!(old.name, "Старый профиль");
    assert_eq!(paths.preferences()["language"], "uk");
    assert_eq!(paths.mode(), "smooth");
    for locale in ["ru", "uk", "pt-PT", "en"] {
        run(&paths, Action::Language(locale.into(), false)).unwrap();
        let settings = paths.preferences();
        assert_eq!(settings["language"], locale);
        assert_eq!(settings["show_language_picker"], false);
    }
    let saved: Value =
        serde_json::from_slice(&fs::read(data.join("settings.json")).unwrap()).unwrap();
    assert_eq!(saved["existing_setting"], 123);
    run(&paths, Action::Mode("auto".into())).unwrap();
    assert_eq!(paths.mode(), "auto");
    assert_eq!(
        fs::read_to_string(data.join("profiles.json")).unwrap(),
        index
    );
    run(&paths, Action::Rename(id.clone(), "Renamed".into())).unwrap();
    let renamed = paths.profiles().unwrap().remove(0);
    assert_eq!(renamed.id, id);
    assert_eq!(renamed.name, "Renamed");
    let doc: Value = serde_json::from_slice(&fs::read(paths.index()).unwrap()).unwrap();
    assert_eq!(doc["legacy"], 1);
    assert_eq!(doc["profiles"][0]["tag"], "old");
    assert_eq!(paths.avd(&renamed), avd);
    for (name, contents) in files {
        assert_eq!(fs::read_to_string(avd.join(name)).unwrap(), contents);
    }
    assert!(!avd.join("install-mobile.pending").exists());
}

#[test]
fn creating_and_removing_a_second_profile_never_copies_or_resets_the_first() {
    let dir = tempfile::tempdir().unwrap();
    let paths = Paths {
        root: dir.path().join("RiotProfiles"),
    };
    run(&paths, Action::Create("First".into())).unwrap();
    let first = paths.profiles().unwrap().remove(0);
    let original = paths.avd(&first);
    fs::write(original.join("userdata-qemu.img"), b"profile one only").unwrap();
    fs::write(
        original.join("owner-mobile.json"),
        b"profile-bound evidence",
    )
    .unwrap();
    assert!(run(&paths, Action::Create("first".into())).is_err());
    run(&paths, Action::Create("Другий".into())).unwrap();
    let profiles = paths.profiles().unwrap();
    assert_eq!(profiles.len(), 2);
    let second = profiles.iter().find(|p| p.id != first.id).unwrap();
    let other = paths.avd(second);
    assert!(other.join("install-mobile.pending").is_file());
    assert!(!other.join("owner-mobile.json").exists());
    assert!(!other.join("userdata-qemu.img").exists());
    assert!(!other.join("launcher-runtime.json").exists());
    run(&paths, Action::Delete(second.id.clone())).unwrap();
    assert!(!other.exists());
    assert_eq!(paths.profiles().unwrap().remove(0).id, first.id);
    assert_eq!(
        fs::read(original.join("userdata-qemu.img")).unwrap(),
        b"profile one only"
    );
    assert_eq!(
        fs::read(original.join("owner-mobile.json")).unwrap(),
        b"profile-bound evidence"
    );
}

#[test]
fn malformed_or_ambiguous_indexes_never_get_replaced_by_an_empty_profile_list() {
    let dir = tempfile::tempdir().unwrap();
    let paths = Paths {
        root: dir.path().join("RiotProfiles"),
    };
    let index = paths.root.join("data/profiles.json");
    fs::create_dir_all(index.parent().unwrap()).unwrap();
    let id = "1".repeat(32);
    for contents in [
        "{broken".to_owned(),
        json!({"schema":2,"profiles":[]}).to_string(),
        json!({"schema":1,"profiles":[{"id":"invalid","name":"A"}]}).to_string(),
        json!({"schema":1,"profiles":[{"id":id,"name":"A"},{"id":id,"name":"B"}]}).to_string(),
    ] {
        fs::write(&index, &contents).unwrap();
        assert!(paths.profiles().is_err(), "Accepted index: {contents}");
        assert!(run(&paths, Action::Create("Extra".into())).is_err());
        assert_eq!(fs::read_to_string(&index).unwrap(), contents);
    }
}

#[test]
fn cancellation_and_lock_contention_cannot_mutate_the_index() {
    let dir = tempfile::tempdir().unwrap();
    let paths = Paths {
        root: dir.path().join("RiotProfiles"),
    };
    run(&paths, Action::Create("Keep".into())).unwrap();
    let profile = paths.profiles().unwrap().remove(0);
    let before = fs::read(paths.index()).unwrap();
    let delete = Action::Delete(profile.id.clone());
    let cancelled = core::execute(&paths, delete.clone(), &|_| {}, &AtomicBool::new(true));
    assert_eq!(cancelled.unwrap_err(), "canceled");
    let _launch = core::lock(&paths.data().join("launch.lock")).unwrap();
    assert_eq!(run(&paths, delete).unwrap_err(), "busy");
    assert_eq!(fs::read(paths.index()).unwrap(), before);
    assert!(paths.avd(&profile).is_dir());
}
