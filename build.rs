//! Use the installed Windows SDK, not a downloaded resource compiler.
use std::{
    env, fs,
    path::{Path, PathBuf},
    process::Command,
};

fn rc_compiler() -> PathBuf {
    let kits = PathBuf::from(env::var_os("ProgramFiles(x86)").expect("Windows x64"))
        .join("Windows Kits/10/bin");
    let mut compilers = fs::read_dir(kits)
        .expect("Install the Windows 10 or 11 SDK")
        .filter_map(Result::ok)
        .filter_map(|e| {
            let path = e.path().join("x64/rc.exe");
            let ver = e
                .file_name()
                .to_str()?
                .split('.')
                .map(str::parse::<u32>)
                .collect::<Result<Vec<_>, _>>()
                .ok()?;
            path.is_file().then_some((ver, path))
        })
        .collect::<Vec<_>>();
    compilers.sort();
    compilers
        .pop()
        .expect("Windows SDK x64 rc.exe is required")
        .1
}
fn main() {
    println!("cargo:rerun-if-changed=assets/launcher.rc");
    println!("cargo:rerun-if-changed=assets/phone.ico");
    if env::var("TARGET").unwrap() != "x86_64-pc-windows-msvc" {
        panic!("Riot Profiles requires Windows x64 MSVC");
    }
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let icon = Path::new("assets/phone.ico").canonicalize().unwrap();
    let version = env!("CARGO_PKG_VERSION");
    let parts = version
        .split('.')
        .map(str::parse::<u16>)
        .collect::<Result<Vec<_>, _>>()
        .expect("Use a three-part numeric version");
    assert_eq!(parts.len(), 3);
    let rc = fs::read_to_string("assets/launcher.rc")
        .unwrap()
        .replace("@NUMERIC@", &format!("{},0", version.replace('.', ",")))
        .replace("@VERSION@", version);
    let input = out.join("launcher.rc");
    let output = out.join("launcher.res");
    fs::copy(icon, out.join("phone.ico")).unwrap();
    fs::write(&input, rc).unwrap();
    assert!(
        Command::new(rc_compiler())
            .current_dir(&out)
            .args(["/nologo", "/fo", "launcher.res", "launcher.rc"])
            .status()
            .expect("Run Windows resource compiler")
            .success()
    );
    println!("cargo:rustc-link-arg-bin=RiotProfiles={}", output.display());
    println!("cargo:rustc-link-arg-bin=RiotProfiles=/Brepro");
}
