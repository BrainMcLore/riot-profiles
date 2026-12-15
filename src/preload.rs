//! User-selected APKs only. No acquisition, background scanning, global APK
//! cache or persistent copy. Authenticate every split before using its manifest.
//! Signer SHA-256 independently listed by APKMirror and APKCube (see docs);
//! not a hash of the archive and not a Riot-published attestation.
use crate::core::{self, Event, PACKAGE, Paths, Profile, Response};
use crate::{phone, runtime, sdk};
use std::collections::{BTreeMap, BTreeSet};
use std::fs::{File, OpenOptions};
use std::io::{Read, Seek};
use std::os::windows::fs::OpenOptionsExt;
use std::os::windows::process::CommandExt;
use std::path::{Component, Path, PathBuf, Prefix};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};
use windows_sys::Win32::Storage::FileSystem::FILE_SHARE_READ;
use windows_sys::Win32::System::Threading::CREATE_NO_WINDOW;
use zip::{CompressionMethod, ZipArchive};
pub(crate) const SIGNER: &str = "3188f4e648b14a3108cca38e0f57bd3d1a5d656d59f0bb3b1e4df53b8a93bed0";
const REJECT: &str = "local_rejected";
const TOOLS: &str = "local_tools";
fn check(ok: bool) -> Response<()> {
    if ok { Ok(()) } else { Err(REJECT.into()) }
}
fn checked<T, E>(v: Result<T, E>) -> Response<T> {
    v.map_err(|_| REJECT.into())
}
fn active(cancel: &AtomicBool) -> Response<()> {
    if cancel.load(Ordering::Acquire) {
        Err("canceled".into())
    } else {
        Ok(())
    }
}
fn local_path(path: &Path) -> bool {
    path.is_absolute()
        && matches!(path.components().next(),Some(Component::Prefix(p)) if matches!(p.kind(),Prefix::Disk(_) | Prefix::VerbatimDisk(_)))
        && path.components().all(|c| match c {
            Component::Normal(n) => !n.to_string_lossy().contains(':'),
            Component::ParentDir => false,
            _ => true,
        })
}
fn trusted_binary(p: &Path) -> bool {
    local_path(p)
        && core::local(p).is_ok()
        && p.metadata().is_ok_and(|m| m.is_file() && m.len() > 0)
}
pub(crate) fn java() -> Option<PathBuf> {
    std::env::var_os("JAVA_HOME")
        .map(PathBuf::from)
        .map(|p| p.join("bin/java.exe"))
        .filter(|p| trusted_binary(p))
}
pub(crate) fn tools(paths: &Paths) -> Option<PathBuf> {
    if sdk::tools_ready(paths) {
        return Some(sdk::tools_dir(paths));
    }
    let sdk = paths.sdk();
    std::env::var_os("RIOT_PROFILES_BUILD_TOOLS")
        .map(PathBuf::from)
        .into_iter()
        .chain(
            ["36.0.0", "35.0.0", "34.0.0", "33.0.2", "33.0.0"]
                .map(|v| sdk.join("build-tools").join(v)),
        )
        .find(|dir| {
            core::local(dir).is_ok()
                && core::local(&dir.join("lib")).is_ok()
                && trusted_binary(&dir.join("lib/apksigner.jar"))
                && trusted_binary(&dir.join("aapt2.exe"))
        })
}
// Don't use a shell, PATH, tool paths from the imported file, or user-supplied JVM flags.
fn report(mut cmd: Command, dir: &Path, cancel: &AtomicBool) -> Response<String> {
    active(cancel)?;
    let mut output = tempfile::tempfile().map_err(|_| "io")?;
    let mut child = cmd
        .creation_flags(CREATE_NO_WINDOW)
        .current_dir(dir)
        .env_remove("JDK_JAVA_OPTIONS")
        .env_remove("_JAVA_OPTIONS")
        .env_remove("JAVA_TOOL_OPTIONS")
        .env_remove("CLASSPATH")
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .stdout(checked(output.try_clone())?)
        .spawn()
        .map_err(|_| TOOLS)?;
    let until = Instant::now() + Duration::from_secs(45);
    loop {
        if let Ok(Some(exit)) = child.try_wait() {
            check(exit.success())?;
            break;
        }
        if cancel.load(Ordering::Relaxed)
            || Instant::now() > until
            || output
                .metadata()
                .map_or(true, |m| m.len() > 4 * 1024 * 1024)
        {
            let _ = child.kill();
            let _ = child.wait();
            active(cancel)?;
            return Err(REJECT.into());
        }
        std::thread::sleep(Duration::from_millis(32));
    }
    check(checked(output.metadata())?.len() <= 4 * 1024 * 1024)?;
    checked(output.rewind())?;
    let mut s = String::new();
    checked(output.read_to_string(&mut s))?;
    Ok(s)
}
fn verify_certificate(text: &str) -> Response<()> {
    let matching = text
        .lines()
        .filter_map(|line| line.strip_prefix("Signer #1 certificate SHA-256 digest: "))
        .collect::<Vec<_>>();
    let counts = text
        .lines()
        .filter_map(|line| line.strip_prefix("Number of signers: "))
        .collect::<Vec<_>>();
    let strong = text.lines().any(|line| {
        matches!(
            line,
            "Verified using v2 scheme (APK Signature Scheme v2): true"
                | "Verified using v3 scheme (APK Signature Scheme v3): true"
                | "Verified using v3.1 scheme (APK Signature Scheme v3.1): true"
        )
    });
    check(
        strong
            && counts == ["1"]
            && matching.len() == 1
            && matching[0].eq_ignore_ascii_case(SIGNER),
    )
}
#[derive(Debug)]
struct Identity {
    code: u64,
    version_name: String,
    split: String,
}
fn manifest(text: &str) -> Response<Identity> {
    let mut lines = text.lines().filter_map(|l| l.strip_prefix("package: "));
    let first = lines.next().ok_or(REJECT)?;
    check(lines.next().is_none())?;
    let field = |key: &str| -> Response<Option<String>> {
        let prefix = format!("{key}=");
        let mut values = first
            .split_ascii_whitespace()
            .filter_map(|v| v.strip_prefix(&prefix));
        let Some(value) = values.next() else {
            return Ok(None);
        };
        check(values.next().is_none())?;
        Ok(Some(
            value
                .strip_prefix('\'')
                .and_then(|v| v.strip_suffix('\''))
                .ok_or(REJECT)?
                .to_owned(),
        ))
    };
    check(field("name")?.as_deref() == Some(PACKAGE))?;
    let code = checked(field("versionCode")?.ok_or(REJECT)?.parse::<u64>())?;
    check(
        (1..=2_100_000_000).contains(&code) && field("versionCodeMajor")?.is_none_or(|v| v == "0"),
    )?;
    let version_name = field("versionName")?.unwrap_or_default();
    let split = field("split")?.unwrap_or_default();
    if split.is_empty() {
        check(!version_name.is_empty())?;
    } else {
        check(
            split.starts_with("config.")
                && split.len() <= 96
                && split
                    .bytes()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'.' | b'_' | b'-')),
        )?;
    }
    let mut sdk = text.lines().filter_map(|l| {
        l.strip_prefix("minSdkVersion:")
            .or_else(|| l.strip_prefix("sdkVersion:"))
    });
    if let Some(value) = sdk.next() {
        let sdk_min = checked(value.trim_matches('\'').parse::<u32>())?;
        check((1..=33).contains(&sdk_min) && sdk.next().is_none())?;
    } else {
        check(!split.is_empty())?;
    }
    for max in text
        .lines()
        .filter_map(|l| l.strip_prefix("maxSdkVersion:"))
    {
        check(checked(max.trim_matches('\'').parse::<u32>())? >= 33)?;
    }
    Ok(Identity {
        code,
        version_name,
        split,
    })
}

pub(crate) struct VerifiedSet {
    // Drop open handles before cleaning up the staging directory.
    files: BTreeMap<String, File>,
    code: u64,
    stage: tempfile::TempDir,
}
impl VerifiedSet {
    pub(crate) fn code(&self) -> u64 {
        self.code
    }
    pub(crate) fn filenames(&self) -> Response<Vec<String>> {
        self.files
            .keys()
            .map(|name| {
                self.stage
                    .path()
                    .join(name)
                    .to_str()
                    .map(str::to_owned)
                    .ok_or_else(|| REJECT.to_owned())
            })
            .collect()
    }
}
fn copy_bounded(
    mut src: impl Read,
    expected: u64,
    dest: &Path,
    remaining: &mut u64,
    cancel: &AtomicBool,
) -> Response<()> {
    use std::io::Write;
    check(expected > 0 && expected <= *remaining)?;
    let mut file = checked(File::create_new(dest))?;
    let mut n = 0;
    let mut buf = vec![0u8; 65536];
    loop {
        active(cancel)?;
        let read = checked(src.read(&mut buf))?;
        if read == 0 {
            break;
        }
        n += read as u64;
        check(n <= expected)?;
        checked(file.write_all(&buf[..read]))?;
    }
    check(n == expected)?;
    *remaining -= n;
    Ok(())
}
fn locked(p: &Path) -> Response<File> {
    checked(
        OpenOptions::new()
            .read(true)
            .share_mode(FILE_SHARE_READ)
            .open(p),
    )
}
fn stage_inputs(source: &Path, stage: &Path, cancel: &AtomicBool) -> Response<Vec<PathBuf>> {
    check(local_path(source))?;
    core::local(source)?;
    let file = locked(source)?;
    let meta = checked(file.metadata())?;
    check(meta.is_file() && meta.len() <= phone::MAX + 1024 * 1024)?;
    let ext = source
        .extension()
        .and_then(|s| s.to_str())
        .ok_or(REJECT)?
        .to_ascii_lowercase();
    let mut remaining = phone::MAX;
    let mut out = vec![];
    if ext == "apk" {
        let path = stage.join("candidate_0.apk");
        copy_bounded(file, meta.len(), &path, &mut remaining, cancel)?;
        out.push(path);
    } else {
        check(matches!(ext.as_str(), "zip" | "apkm" | "apks" | "xapk"))?;
        let mut archive = checked(ZipArchive::new(file))?;
        check((1..=128).contains(&archive.len()))?;
        let mut names = BTreeSet::new();
        for i in 0..archive.len() {
            let mut entry = checked(archive.by_index(i))?;
            let name = entry.name().to_ascii_lowercase();
            check(
                name.len() <= 200
                    && !name.contains(['\\', ':'])
                    && entry.enclosed_name().is_some()
                    && !name.split('/').any(|part| matches!(part, "." | ".."))
                    && !entry.is_symlink()
                    && names.insert(name.clone()),
            )?;
            if !name.ends_with(".apk") {
                continue;
            }
            check(
                !name.contains('/')
                    && entry.is_file()
                    && out.len() < 48
                    && matches!(
                        entry.compression(),
                        CompressionMethod::Stored | CompressionMethod::Deflated
                    ),
            )?;
            let path = stage.join(format!("candidate_{i}.apk"));
            let size = entry.size();
            copy_bounded(&mut entry, size, &path, &mut remaining, cancel)?;
            out.push(path);
        }
    }
    check(!out.is_empty())?;
    Ok(out)
}

fn verify(paths: &Paths, selected: &Path, cancel: &AtomicBool) -> Response<VerifiedSet> {
    let dir = tools(paths).ok_or(TOOLS)?;
    let java = java().ok_or(TOOLS)?;
    let stage = checked(tempfile::tempdir_in(paths.data()))?;
    let inputs = stage_inputs(selected, stage.path(), cancel)?;
    let mut files = BTreeMap::new();
    let mut names = BTreeSet::new();
    let mut version = None;
    let mut versions = BTreeSet::new();
    let mut compatible = false;
    let mut has_density = false;
    let mut has_xhdpi = false;
    let deadline = Instant::now() + Duration::from_secs(300);
    for path in inputs {
        active(cancel)?;
        check(Instant::now() < deadline)?;
        let guard = locked(&path)?;
        let mut apksigner = Command::new(&java);
        apksigner
            .args(["-Duser.language=en", "-Duser.country=US", "-jar"])
            .arg(dir.join("lib/apksigner.jar"))
            .args([
                "verify",
                "--min-sdk-version",
                "33",
                "--max-sdk-version",
                "33",
                "--verbose",
                "--print-certs",
            ])
            .arg(&path);
        verify_certificate(&report(apksigner, &dir, cancel)?)?;
        let mut aapt = Command::new(dir.join("aapt2.exe"));
        aapt.args(["dump", "badging"]).arg(&path);
        let id = manifest(&report(aapt, &dir, cancel)?)?;
        check(
            *version.get_or_insert(id.code) == id.code
                && names.insert(id.split.to_ascii_lowercase()),
        )?;
        if !id.version_name.is_empty() {
            versions.insert(id.version_name);
        }
        let native = phone::apk(&path).map_err(|_| REJECT)?;
        let file_name = if id.split.is_empty() {
            check(native.is_empty() || native.contains("x86_64"))?;
            compatible |= native.contains("x86_64");
            "base.apk".to_string()
        } else {
            // Validate everything, keep only the chosen guest's native code and
            // 320dpi resources. Locale splits are harmless and preserve all languages.
            let spec = id.split.strip_prefix("config.").ok_or(REJECT)?;
            match spec {
                "arm64_v8a" | "armeabi_v7a" | "armeabi" | "x86" | "riscv64" => continue,
                "x86_64" => {
                    check(native.len() == 1 && native.contains("x86_64"))?;
                    compatible = true;
                }
                "ldpi" | "mdpi" | "tvdpi" | "hdpi" | "xxhdpi" | "xxxhdpi" => {
                    has_density = true;
                    continue;
                }
                "xhdpi" => {
                    has_density = true;
                    has_xhdpi = true;
                    check(native.is_empty())?;
                }
                _ => check(native.is_empty() && !spec.is_empty())?,
            }
            format!("split_{}.apk", id.split)
        };
        // Input filenames never influence dispatch. Copy from the still locked,
        // verifier-approved bytes into an exclusively created staged file.
        let final_path = stage.path().join(&file_name);
        let mut remaining = phone::MAX;
        copy_bounded(
            &guard,
            checked(guard.metadata())?.len(),
            &final_path,
            &mut remaining,
            cancel,
        )?;
        let final_guard = locked(&final_path)?;
        check(phone::digest(&path)? == phone::digest(&final_path)?)?;
        files.insert(file_name, final_guard);
    }
    check(
        files.contains_key("base.apk")
            && compatible
            && versions.len() == 1
            && (!has_density || has_xhdpi),
    )?;
    Ok(VerifiedSet {
        files,
        code: version.ok_or(REJECT)?,
        stage,
    })
}

pub fn import(
    paths: &Paths,
    profile: &Profile,
    file: &Path,
    progress: &dyn Fn(Event),
    cancel: &AtomicBool,
) -> Response<()> {
    active(cancel)?;
    paths.validate()?;
    check(paths.get(&profile.id)?.id == profile.id)?;
    if !paths.sdk_ready() {
        return Err("needs_sdk".into());
    }
    progress(Event::Progress("validating_local".into()));
    let set = verify(paths, file, cancel)?;
    active(cancel)?;
    runtime::install_local(paths, profile, &set, progress, cancel)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exact_identity_and_api_required() {
        let text = format!(
            "package: name='{PACKAGE}' versionCode='61001' versionName='6.1'\nsdkVersion:'33'"
        );
        assert_eq!(manifest(&text).unwrap().code, 61001);
        // Current Google Build Tools 35.0.0 emits minSdkVersion, older builds sdkVersion.
        let modern = text.replace("sdkVersion:", "minSdkVersion:");
        assert_eq!(manifest(&modern).unwrap().code, 61001);
        assert!(manifest(&modern.replace("'33'", "'34'")).is_err());
        assert!(manifest(&format!("{modern}\nsdkVersion:'23'")).is_err());
        for bad in [
            text.replace("'33'", "'34'"),
            text.replace(PACKAGE, "wrong.name"),
            text.replace("'61001'", "'0'"),
            text.replace("'33'", "'Z'"),
            format!("{text}\n{text}"),
        ] {
            assert!(manifest(&bad).is_err());
        }
    }
    #[test]
    fn signature_must_be_single_pinned_v2_or_better() {
        let good = format!(
            "Verified using v3 scheme (APK Signature Scheme v3): true\nNumber of signers: 1\nSigner #1 certificate SHA-256 digest: {SIGNER}"
        );
        verify_certificate(&good).unwrap();
        for bad in [
            good.replace(SIGNER, &"aa".repeat(32)),
            good.replace("true", "false"),
            good.replace("signers: 1", "signers: 2"),
            format!("{good}\n{good}"),
        ] {
            assert!(verify_certificate(&bad).is_err());
        }
    }
}
