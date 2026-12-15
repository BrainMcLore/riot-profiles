//! Play-sourced caches and isolated file installs. File digests and Windows
//! DPAPI are integrity controls; neither is a Riot-provided signer allowlist.
use crate::core::{
    self, Event, PACKAGE, Paths, Profile, Response, adb, lock, verify_profile, write_json,
};
use crate::mobile::{package, shell};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::Path;
use std::ptr::{null, null_mut};
use std::sync::atomic::{AtomicBool, Ordering};
use windows_sys::Win32::{
    Foundation::LocalFree,
    Security::Cryptography::{
        CRYPT_INTEGER_BLOB, CRYPTPROTECT_UI_FORBIDDEN, CryptProtectData, CryptUnprotectData,
    },
};
use zip::{CompressionMethod, ZipArchive, ZipWriter, write::SimpleFileOptions};
pub(crate) const MAX: u64 = 512 * 1024 * 1024;
const CACHE: &str = "owner-mobile.zip";
const PROOF: &str = "owner.proof";
const SCHEMA: &str = "owner-play-v1";
fn checked<T, E>(v: Result<T, E>) -> Response<T> {
    v.map_err(|_| "untrusted".into())
}
fn require(valid: bool) -> Response<()> {
    if valid {
        Ok(())
    } else {
        Err("untrusted".into())
    }
}
fn cancel_if(c: &AtomicBool) -> Response<()> {
    if c.load(Ordering::Acquire) {
        Err("canceled".into())
    } else {
        Ok(())
    }
}
fn dpapi(input: &[u8], decrypt: bool) -> Response<Vec<u8>> {
    require(!input.is_empty() && input.len() <= 32768)?;
    let source = CRYPT_INTEGER_BLOB {
        cbData: input.len() as u32,
        pbData: input.as_ptr().cast_mut(),
    };
    let mut out = CRYPT_INTEGER_BLOB::default();
    // Protect receipts for this Windows user only; never prompt for credentials.
    unsafe {
        let ok = if decrypt {
            CryptUnprotectData(
                &source,
                null_mut(),
                null(),
                null(),
                null(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut out,
            )
        } else {
            CryptProtectData(
                &source,
                null(),
                null(),
                null(),
                null(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut out,
            )
        };
        require(ok != 0 && !out.pbData.is_null())?;
        let data = std::slice::from_raw_parts(out.pbData, out.cbData as usize).to_vec();
        LocalFree(out.pbData.cast());
        Ok(data)
    }
}
fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}
fn unhex(data: &str) -> Response<Vec<u8>> {
    require(!data.is_empty() && data.len() % 2 == 0 && data.is_ascii() && data.len() <= 65536)?;
    (0..data.len())
        .step_by(2)
        .map(|i| checked(u8::from_str_radix(&data[i..i + 2], 16)))
        .collect()
}
pub(crate) fn digest(p: &Path) -> Response<String> {
    let mut f = checked(File::open(p))?;
    let mut h = Sha256::new();
    checked(std::io::copy(&mut f, &mut h))?;
    Ok(format!("{:x}", h.finalize()))
}
fn valid_leaf(s: &str) -> bool {
    (s == "base.apk" || s.starts_with("split_") && s.ends_with(".apk") && s.len() <= 160)
        && s.bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"_.-".contains(&c))
}
fn remote_name(remote: &str) -> Response<&str> {
    let tail = remote.strip_prefix("/data/app/").ok_or("untrusted")?;
    let (parent, leaf) = tail.rsplit_once('/').ok_or("untrusted")?;
    let mut parts = parent.split('/');
    let first = parts.next().ok_or("untrusted")?;
    let folder = if first.starts_with("~~") {
        parts.next().ok_or("untrusted")?
    } else {
        first
    };
    require(
        parts.next().is_none()
            && folder.starts_with(&format!("{PACKAGE}-"))
            && valid_leaf(leaf)
            && parent
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"._-+=~/".contains(&b)),
    )?;
    Ok(leaf)
}
fn version(listing: &str, play: bool) -> Response<u64> {
    require(listing.split_whitespace().next() == Some(&format!("package:{PACKAGE}")))?;
    let codes: Vec<_> = listing
        .split_whitespace()
        .filter_map(|s| s.strip_prefix("versionCode:"))
        .collect();
    let installers: Vec<_> = listing
        .split_whitespace()
        .filter_map(|s| s.strip_prefix("installer="))
        .collect();
    require(codes.len() == 1 && (!play || installers == ["com.android.vending"]))?;
    let number = checked(codes[0].parse::<u64>())?;
    require(number > 0)?;
    Ok(number)
}
fn signer(paths: &Paths, serial: &str) -> Response<String> {
    let data = shell(paths, serial, &["pm", "get-app-links", PACKAGE], 8)?;
    require(data.lines().next() == Some(&format!("{PACKAGE}:")))?;
    let signatures: Vec<_> = data
        .lines()
        .filter_map(|v| v.trim().strip_prefix("Signatures:"))
        .collect();
    require(signatures.len() == 1)?;
    let fingerprint = signatures[0]
        .trim()
        .strip_prefix('[')
        .and_then(|s| s.strip_suffix(']'))
        .ok_or("untrusted")?;
    let parts: Vec<_> = fingerprint.split(':').collect();
    require(
        parts.len() == 32
            && parts
                .iter()
                .all(|s| s.len() == 2 && s.bytes().all(|b| b.is_ascii_hexdigit())),
    )?;
    Ok(parts.concat().to_lowercase())
}
fn usb(paths: &Paths) -> Response<String> {
    let result = adb(paths, &["-d", "get-serialno"], 8).map_err(|_| "usb_required")?;
    let serial = String::from_utf8_lossy(&result.stdout).trim().to_string();
    if !result.status.success()
        || !(3..=128).contains(&serial.len())
        || serial.starts_with("emulator-")
        || serial == "unknown"
        || !serial
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"_-".contains(&c))
    {
        return Err("usb_required".into());
    }
    Ok(serial)
}
fn check_source(paths: &Paths, p: Option<&Profile>, serial: &str) -> Response<()> {
    if let Some(p) = p {
        verify_profile(paths, p, serial)
    } else {
        require(usb(paths)? == serial)
    }
}
pub fn import_phone(paths: &Paths, progress: &dyn Fn(Event), cancel: &AtomicBool) -> Response<()> {
    progress(Event::Progress("importing".into()));
    let serial = usb(paths)?;
    let prop = |k: &str| shell(paths, &serial, &["getprop", k], 6);
    require(
        checked(prop("ro.build.version.sdk")?.parse::<u32>())? >= 31
            && prop("ro.build.type")? == "user"
            && prop("ro.boot.verifiedbootstate")? == "green"
            && matches!(prop("ro.kernel.qemu")?.as_str(), "" | "0"),
    )?;
    let listing = package(paths, &serial)?.ok_or("untrusted")?;
    save(paths, None, &serial, &listing, progress, cancel)
}
pub(crate) fn save_play(
    paths: &Paths,
    p: &Profile,
    s: &str,
    listing: &str,
    progress: &dyn Fn(Event),
    cancel: &AtomicBool,
) -> Response<()> {
    let code = version(listing, true)?;
    let cache = paths.data().join(CACHE);
    if cache.is_file()
        && header(&cache).is_ok_and(|h| h["version"].as_u64().unwrap_or_default() >= code)
    {
        return Ok(());
    }
    verify_target(paths, p, s, listing)?;
    save(paths, Some(p), s, listing, progress, cancel)
}
fn save(
    paths: &Paths,
    p: Option<&Profile>,
    s: &str,
    listing: &str,
    progress: &dyn Fn(Event),
    cancel: &AtomicBool,
) -> Response<()> {
    let code = version(listing, true)?;
    check_source(paths, p, s)?;
    let hash = signer(paths, s)?;
    let _guard = lock(&paths.data().join("owner-mobile.lock"))?;
    // Never let an interrupted/older capture displace a known, newer identity.
    if let Ok(previous) = header(&paths.data().join(CACHE)) {
        require(
            previous["signer"] == hash && previous["version"].as_u64().is_some_and(|v| v <= code),
        )?;
    }
    let stage = checked(tempfile::tempdir_in(paths.data()))?;
    let bundle = stage.path().join(CACHE);
    let mut archive = ZipWriter::new(checked(File::create(&bundle))?);
    let options = SimpleFileOptions::default().compression_method(CompressionMethod::Stored);
    let refs = shell(paths, s, &["pm", "path", PACKAGE], 8)?;
    require((1..=48).contains(&refs.lines().count()))?;
    let mut index = BTreeMap::new();
    let mut requirements = BTreeMap::new();
    let mut folders = BTreeSet::new();
    let mut remaining = MAX;
    progress(Event::Progress("saving_cache".into()));
    for line in refs.lines() {
        cancel_if(cancel)?;
        let remote = line.strip_prefix("package:").ok_or("untrusted")?;
        let name = remote_name(remote)?;
        folders.insert(remote.rsplit_once('/').ok_or("untrusted")?.0);
        require(folders.len() == 1 && !index.contains_key(name))?;
        let path = stage.path().join(name);
        require(!path.exists())?;
        let size = checked(shell(paths, s, &["stat", "-c", "%s", remote], 8)?.parse::<u64>())?;
        require(size > 0 && size <= remaining)?;
        remaining -= size;
        let expected = shell(paths, s, &["sha256sum", remote], 90)?;
        let fields: Vec<_> = expected.split_whitespace().collect();
        require(fields.len() == 2 && fields[1] == remote)?;
        check_source(paths, p, s)?;
        require(
            adb(
                paths,
                &["-s", s, "pull", remote, path.to_str().ok_or("io")?],
                120,
            )?
            .status
            .success(),
        )?;
        require(checked(path.metadata())?.len() == size && digest(&path)? == fields[0])?;
        requirements.insert(name, apk(&path)?);
        checked(archive.start_file(name, options))?;
        checked(std::io::copy(
            &mut checked(File::open(&path))?,
            &mut archive,
        ))?;
        index.insert(name, fields[0].to_owned());
    }
    require(index.contains_key("base.apk"))?;
    check_source(paths, p, s)?;
    require(
        version(&package(paths, s)?.ok_or("untrusted")?, true)? == code
            && signer(paths, s)? == hash
            && shell(paths, s, &["pm", "path", PACKAGE], 8)? == refs,
    )?;
    let source = if p.is_some() {
        "avd-play"
    } else {
        "owner-usb-play"
    };
    let info = json!({
        "kind":SCHEMA, "source":source, "package":PACKAGE, "signer":hash,
        "version":code, "files":index, "abis":requirements
    });
    checked(archive.start_file(PROOF, options))?;
    checked(archive.write_all(&dpapi(&checked(serde_json::to_vec(&info))?, false)?))?;
    checked(checked(archive.finish())?.sync_all())?;
    // Require round-trip DPAPI before atomically publishing the staged archive.
    require(header(&bundle)? == info)?;
    cancel_if(cancel)?;
    checked(fs::rename(bundle, paths.data().join(CACHE)))
}
fn split_abi(name: &str) -> Option<&'static str> {
    match name.strip_suffix(".apk")?.rsplit('.').next()? {
        "arm64_v8a" => Some("arm64-v8a"),
        "armeabi_v7a" => Some("armeabi-v7a"),
        "x86" => Some("x86"),
        "x86_64" => Some("x86_64"),
        "armeabi" => Some("armeabi"),
        "riscv64" => Some("riscv64"),
        _ => None,
    }
}
pub(crate) fn apk(path: &Path) -> Response<BTreeSet<String>> {
    let mut archive = checked(ZipArchive::new(checked(File::open(path))?))?;
    require(
        (1..=4 * 1024 * 1024).contains(&checked(archive.by_name("AndroidManifest.xml"))?.size()),
    )?;
    Ok(archive
        .file_names()
        .filter_map(|n| {
            n.strip_prefix("lib/")?
                .split_once('/')
                .filter(|(_, lib)| lib.ends_with(".so"))
                .map(|(abi, _)| abi.to_owned())
        })
        .collect())
}
fn header(path: &Path) -> Response<Value> {
    core::local(path)?;
    require(checked(path.metadata())?.len() <= MAX + 65536)?;
    let mut archive = checked(ZipArchive::new(checked(File::open(path))?))?;
    require((2..=49).contains(&archive.len()))?;
    let mut proof = checked(archive.by_name(PROOF))?;
    require(proof.size() <= 32768 && proof.compression() == CompressionMethod::Stored)?;
    let mut data = vec![];
    checked(proof.read_to_end(&mut data))?;
    let info: Value = checked(serde_json::from_slice(&dpapi(&data, true)?))?;
    require(
        info["kind"] == SCHEMA
            && info["package"] == PACKAGE
            && info["version"].as_u64().is_some_and(|v| v > 0)
            && info["signer"]
                .as_str()
                .is_some_and(|s| s.len() == 64 && s.bytes().all(|c| c.is_ascii_hexdigit()))
            && info["files"]["base.apk"].is_string(),
    )?;
    // Legacy owner-play-v1 receipts do not have these optional fields.
    if info.get("source").is_some() || info.get("abis").is_some() {
        require(
            matches!(info["source"].as_str(), Some("owner-usb-play" | "avd-play"))
                && info["abis"].is_object(),
        )?;
    }
    Ok(info)
}
pub fn cache_ready(paths: &Paths) -> bool {
    header(&paths.data().join(CACHE)).is_ok()
}

fn evidence(paths: &Paths, p: &Profile) -> std::path::PathBuf {
    paths.avd(p).join("owner-mobile.json")
}
fn save_proof(path: &Path, v: &Value) -> Response<()> {
    write_json(path, &hex(&dpapi(&checked(serde_json::to_vec(v))?, false)?))
}
pub(crate) fn install(paths: &Paths, p: &Profile, s: &str, cancel: &AtomicBool) -> Response<()> {
    let _guard = lock(&paths.data().join("owner-mobile.lock"))?;
    let cache = paths.data().join(CACHE);
    let Ok(info) = header(&cache) else {
        return Ok(());
    };
    let stage = checked(tempfile::tempdir_in(paths.data()))?;
    let mut archive = checked(ZipArchive::new(checked(File::open(&cache))?))?;
    let index = info["files"].as_object().ok_or("untrusted")?;
    require(index.len() + 1 == archive.len())?;
    let mut files = vec![];
    let mut available = MAX;
    let abi_list = shell(paths, s, &["getprop", "ro.product.cpu.abilist"], 8)?;
    for (name, hash) in index {
        require(valid_leaf(name))?;
        cancel_if(cancel)?;
        let mut input = checked(archive.by_name(name))?;
        require(input.size() <= available && input.compression() == CompressionMethod::Stored)?;
        available -= input.size();
        let path = stage.path().join(name);
        checked(std::io::copy(
            &mut input,
            &mut checked(File::create_new(&path))?,
        ))?;
        require(hash == &digest(&path)?)?;
        let native = apk(&path)?;
        if let Some(abis) = info.get("abis") {
            require(abis[name] == json!(native))?;
        }
        // ABI selectors are also present on resource-only split APKs.
        if split_abi(name).is_some_and(|abi| !abi_list.split(',').any(|a| a == abi))
            || (!native.is_empty() && !abi_list.split(',').any(|a| native.contains(a)))
        {
            return Ok(());
        }
        files.push(path.to_str().ok_or("io")?.to_owned());
    }
    verify_profile(paths, p, s)?;
    if package(paths, s)?.is_some() {
        return Ok(());
    }
    cancel_if(cancel)?;
    let target = evidence(paths, p);
    let proof = json!({"kind":SCHEMA,"profile":p.id,"package":PACKAGE,"version":info["version"],"signer":info["signer"]});
    save_proof(&target, &proof)?;
    verify_profile(paths, p, s)?;
    let mut args = vec![
        "-s",
        s,
        if files.len() == 1 {
            "install"
        } else {
            "install-multiple"
        },
    ];
    args.extend(files.iter().map(String::as_str));
    let result = adb(paths, &args, 120);
    verify_profile(paths, p, s)?;
    if let Ok(result) = result {
        let rejected = [&result.stdout, &result.stderr].iter().any(|bytes| {
            let text = String::from_utf8_lossy(bytes);
            text.contains("INSTALL_FAILED_") || text.contains("INSTALL_PARSE_FAILED_")
        });
        if rejected && package(paths, s)?.is_none() {
            checked(fs::remove_file(target))?;
        }
    }
    // Preserve the expected identity on an ambiguous install timeout.
    Ok(())
}
/// This path never reads or writes the Play/USB cache. Preserve proof before
/// dispatch so a disconnected ADB client cannot disarm later verification.
pub(crate) fn install_local(
    paths: &Paths,
    p: &Profile,
    s: &str,
    set: &crate::preload::VerifiedSet,
    cancel: &AtomicBool,
) -> Response<String> {
    use crate::preload::SIGNER;
    verify_profile(paths, p, s)?;
    let abis = shell(paths, s, &["getprop", "ro.product.cpu.abilist"], 8)?;
    if !abis.split(',').any(|a| a == "x86_64") {
        return Err("local_rejected".into());
    }
    let code = set.code();
    let target = evidence(paths, p);
    let prior = if checked(target.try_exists())? {
        let data = core::read_json(&target)?;
        let payload = unhex(data.as_str().ok_or("mismatch")?)?;
        let expected: Value = checked(serde_json::from_slice(&dpapi(&payload, true)?))?;
        require(
            expected["kind"] == SCHEMA
                && expected["profile"] == p.id
                && expected["package"] == PACKAGE
                && expected["signer"] == SIGNER
                && expected["version"].as_u64().is_some_and(|v| v <= code),
        )
        .map_err(|_| "mismatch")?;
        Some(data)
    } else {
        None
    };
    let proof =
        json!({"kind":SCHEMA,"profile":p.id,"package":PACKAGE,"version":code,"signer":SIGNER});
    cancel_if(cancel)?;
    verify_profile(paths, p, s)?;
    let current = package(paths, s)?;
    if current.is_none() {
        let files = set.filenames()?;
        let mut args = vec![
            "-s",
            s,
            if files.len() == 1 {
                "install"
            } else {
                "install-multiple"
            },
        ];
        args.extend(files.iter().map(String::as_str));
        verify_profile(paths, p, s)?;
        cancel_if(cancel)?;
        save_proof(&target, &proof)?;
        let result = adb(paths, &args, 120);
        verify_profile(paths, p, s)?;
        if let Ok(output) = result {
            let refused = [&output.stdout, &output.stderr].iter().any(|b| {
                let text = String::from_utf8_lossy(b);
                text.contains("INSTALL_FAILED_") || text.contains("INSTALL_PARSE_FAILED_")
            });
            if refused && package(paths, s)?.is_none() {
                if let Some(previous) = prior {
                    write_json(&target, &previous)?;
                } else {
                    checked(fs::remove_file(&target))?;
                }
                return Err("local_rejected".into());
            }
        }
    }
    cancel_if(cancel)?;
    verify_profile(paths, p, s)?;
    let confirmed = package(paths, s)?.ok_or("local_rejected")?;
    if version(&confirmed, false)? != code || signer(paths, s)? != SIGNER {
        return Err("mismatch".into());
    }
    verify_profile(paths, p, s)?;
    if current.is_some() {
        save_proof(&target, &proof)?;
    }
    Ok(confirmed)
}

pub(crate) fn verify_target(paths: &Paths, p: &Profile, s: &str, listing: &str) -> Response<()> {
    let target = evidence(paths, p);
    if !checked(target.try_exists())? {
        return Ok(());
    }
    let verify = || -> Response<()> {
        require(checked(target.metadata())?.len() < 32768)?;
        let payload = core::read_json(&target)?;
        let data = unhex(payload.as_str().ok_or("untrusted")?)?;
        let mut expected: Value = checked(serde_json::from_slice(&dpapi(&data, true)?))?;
        verify_profile(paths, p, s)?;
        let fingerprint = signer(paths, s)?;
        let code = version(listing, false)?;
        require(
            expected["kind"] == SCHEMA
                && expected["profile"] == p.id
                && expected["package"] == PACKAGE
                && expected["signer"] == fingerprint,
        )?;
        verify_profile(paths, p, s)?;
        let current = package(paths, s)?.ok_or("mismatch")?;
        require(version(&current, false)? == code)?;
        let previous = expected["version"].as_u64().ok_or("mismatch")?;
        if code != previous {
            require(
                !paths.avd(p).join("install-mobile.pending").exists()
                    && code > previous
                    && version(&current, true)? == code,
            )?;
            expected["version"] = json!(code);
            save_proof(&target, &expected)?;
        }
        Ok(())
    };
    verify().map_err(|_| "mismatch".into())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn proof_tampering_is_rejected() {
        let text = b"fixture";
        let mut proof = dpapi(text, false).unwrap();
        assert_eq!(dpapi(&proof, true).unwrap(), text);
        *proof.last_mut().unwrap() ^= 1;
        assert!(dpapi(&proof, true).is_err());
    }
    #[test]
    fn split_names_are_checked_even_without_native_code() {
        assert_eq!(split_abi("split_config.arm64_v8a.apk"), Some("arm64-v8a"));
        assert_eq!(split_abi("split_extra.config.x86_64.apk"), Some("x86_64"));
        assert_eq!(split_abi("split_config.ru.apk"), None);
    }
    #[test]
    fn package_and_install_paths_are_exact() {
        assert_eq!(
            remote_name(&format!("/data/app/~~abc==/{PACKAGE}-ab==/base.apk")).unwrap(),
            "base.apk"
        );
        for bad in ["../secret.apk", "base.apk;ignored", "..", "other.apk"] {
            assert!(remote_name(&format!("/data/app/{PACKAGE}-xxx/{bad}")).is_err());
        }
        assert!(
            version(
                &format!("package:{PACKAGE}.other versionCode:14 installer=com.android.vending"),
                true
            )
            .is_err()
        );
        assert!(
            version(
                &format!("package:{PACKAGE} versionCode:14 installer=com.android.shell"),
                true
            )
            .is_err()
        );
    }
}
