//! Optional, explicit Google SDK setup. Catalog metadata is fetched only by the
//! setup action. No archive is requested until the exact plan is approved.
use crate::core::{Event, IMAGE, Paths, lock, write_json};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, HashSet};
use std::fs::{self, File};
use std::io::{Read, Seek, Write};
use std::os::windows::{ffi::OsStrExt, fs::MetadataExt};
use std::path::{Path, PathBuf};
use std::ptr::{null, null_mut};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;
use windows_sys::Win32::Security::Cryptography::*;
use windows_sys::Win32::Storage::FileSystem::{FILE_ATTRIBUTE_REPARSE_POINT, GetDiskFreeSpaceExW};
use xml::reader::{EventReader, XmlEvent};

type Res<T> = Result<T, String>;
type Progress<'a> = &'a dyn Fn(Event);
const BASE: &str = "https://dl.google.com/android/repository/";
const IMAGES: &str = "sys-img/google_apis_playstore/";
const MAX_CATALOG: u64 = 20 * 1024 * 1024;
const MAX_ARCHIVE: u64 = 4 * 1024 * 1024 * 1024;
const MAX_EXTRACTED: u64 = 10 * 1024 * 1024 * 1024;
const INVALID: &str = "archive_invalid";
const DOWNLOAD: &str = "download_failed";
fn io<T>(r: std::io::Result<T>) -> Res<T> {
    r.map_err(|_| "io".to_owned())
}
fn active(cancel: &AtomicBool) -> Res<()> {
    if cancel.load(Ordering::Relaxed) {
        Err("canceled".into())
    } else {
        Ok(())
    }
}

#[derive(Default)]
struct Node {
    name: String,
    attrs: BTreeMap<String, String>,
    text: String,
    children: Vec<Node>,
}
impl Node {
    fn child(&self, name: &str) -> Option<&Self> {
        self.children.iter().find(|c| c.name == name)
    }
    fn val(&self, name: &str) -> &str {
        self.child(name).map(|c| c.text.trim()).unwrap_or_default()
    }
    fn attr(&self, name: &str) -> &str {
        self.attrs.get(name).map(String::as_str).unwrap_or_default()
    }
}

fn parse_xml(body: &str) -> Res<Node> {
    if body.len() as u64 > MAX_CATALOG || body.contains("<!DOCTYPE") {
        return Err(INVALID.into());
    }
    let mut stack = vec![Node::default()];
    let mut count = 0usize;
    for event in EventReader::from_str(body) {
        match event.map_err(|_| INVALID)? {
            XmlEvent::StartElement {
                name, attributes, ..
            } => {
                count += 1;
                if count > 350_000 || stack.len() > 40 {
                    return Err(INVALID.into());
                }
                stack.push(Node {
                    name: name.local_name,
                    attrs: attributes
                        .into_iter()
                        .map(|a| (a.name.local_name, a.value))
                        .collect(),
                    ..Node::default()
                });
            }
            XmlEvent::Characters(s) | XmlEvent::CData(s) | XmlEvent::Whitespace(s) => {
                stack.last_mut().ok_or(INVALID)?.text.push_str(&s);
            }
            XmlEvent::EndElement { .. } => {
                let child = stack.pop().ok_or(INVALID)?;
                stack.last_mut().ok_or(INVALID)?.children.push(child);
            }
            _ => (),
        }
    }
    if stack.len() != 1 || stack[0].children.len() != 1 {
        return Err(INVALID.into());
    }
    stack[0].children.pop().ok_or_else(|| INVALID.into())
}

#[derive(Clone, Debug)]
struct Package {
    name: String,
    url: String,
    size: u64,
    digest: String,
    version: [u32; 3],
    terms: String,
}
impl Package {
    fn top(&self) -> &str {
        if self.name.starts_with("system-images;") {
            "x86_64"
        } else {
            &self.name
        }
    }
    fn relative(&self) -> PathBuf {
        PathBuf::from(self.name.replace(';', "/"))
    }
}
fn google(url: &str) -> bool {
    url.strip_prefix(BASE).is_some_and(|p| {
        p.split('/').all(|s| {
            !s.is_empty()
                && !matches!(s, "." | "..")
                && s.bytes()
                    .all(|c| c.is_ascii_alphanumeric() || b"-_.".contains(&c))
        })
    })
}
fn select(root: &Node, name: &str, folder: &str) -> Res<Package> {
    let mut best: Option<Package> = None;
    for package in root
        .children
        .iter()
        .filter(|n| n.name == "remotePackage" && n.attr("path") == name)
    {
        if package
            .child("channelRef")
            .is_some_and(|c| c.attr("ref") != "channel-0")
            || package.child("obsolete").is_some()
        {
            continue;
        }
        let revision = package.child("revision").ok_or(INVALID)?;
        if revision.child("preview").is_some() {
            continue;
        }
        let mut version = [0u32; 3];
        for (index, key) in ["major", "minor", "micro"].iter().enumerate() {
            if let Some(part) = revision.child(key) {
                version[index] = part.text.trim().parse().map_err(|_| INVALID)?;
            }
        }
        if best.as_ref().is_some_and(|p| p.version >= version) {
            continue;
        }
        let Some(complete) = package.child("archives").and_then(|list| {
            list.children
                .iter()
                .filter(|a| {
                    a.name == "archive"
                        && matches!(a.val("host-os"), "" | "windows")
                        && matches!(a.val("host-arch"), "" | "x86_64" | "amd64")
                        && matches!(a.val("host-bits"), "" | "64")
                })
                .find_map(|a| a.child("complete"))
        }) else {
            continue;
        };
        let id = package
            .child("uses-license")
            .ok_or("license_required")?
            .attr("ref");
        let terms = root
            .children
            .iter()
            .find(|n| n.name == "license" && !id.is_empty() && n.attr("id") == id)
            .filter(|n| !n.text.trim().is_empty() && n.children.is_empty())
            .ok_or("license_required")?
            .text
            .clone();
        let sum = complete.child("checksum").ok_or(INVALID)?;
        let digest = sum.text.trim().to_ascii_lowercase();
        let len = match sum
            .attr("type")
            .to_ascii_lowercase()
            .replace('-', "")
            .as_str()
        {
            "" | "sha1" => 40,
            "sha256" => 64,
            _ => return Err(INVALID.into()),
        };
        let size: u64 = complete.val("size").parse().map_err(|_| INVALID)?;
        let raw = complete.val("url");
        let url = if raw.starts_with(BASE) {
            raw.to_string()
        } else {
            format!("{BASE}{folder}{raw}")
        };
        if !google(&url)
            || !url.ends_with(".zip")
            || !(1..=MAX_ARCHIVE).contains(&size)
            || digest.len() != len
            || !digest.bytes().all(|c| c.is_ascii_hexdigit())
        {
            return Err(INVALID.into());
        }
        best = Some(Package {
            name: name.to_string(),
            url,
            size,
            digest,
            version,
            terms,
        });
    }
    best.ok_or_else(|| "sdk_failed".into())
}
fn fetch(url: &str) -> Res<ureq::Response> {
    if !google(url) {
        return Err(INVALID.into());
    }
    let agent = ureq::AgentBuilder::new()
        .redirects(0)
        .timeout_connect(Duration::from_secs(15))
        .timeout_read(Duration::from_secs(45))
        .build();
    let response = agent.get(url).call().map_err(|_| DOWNLOAD)?;
    if response.status() != 200 || response.get_url() != url {
        return Err(DOWNLOAD.into());
    }
    Ok(response)
}
fn catalog(relative: &str) -> Res<Node> {
    let mut text = String::new();
    fetch(&format!("{BASE}{relative}"))?
        .into_reader()
        .take(MAX_CATALOG + 1)
        .read_to_string(&mut text)
        .map_err(|_| DOWNLOAD)?;
    parse_xml(&text)
}
fn packages() -> Res<Vec<Package>> {
    let tools = catalog("repository2-1.xml")?;
    let image = catalog(&format!("{IMAGES}sys-img2-1.xml"))?;
    Ok(vec![
        select(&tools, "emulator", "")?,
        select(&tools, "platform-tools", "")?,
        select(&image, &IMAGE.replace('/', ";"), IMAGES)?,
    ])
}
fn describe(items: &[Package]) -> String {
    let mut result = String::new();
    let mut shown = HashSet::new();
    for p in items {
        let [a, b, c] = p.version;
        result.push_str(&format!(
            "{}  {a}.{b}.{c}  ({} bytes)\n{}\n{}\n\n",
            p.name, p.size, p.url, p.digest
        ));
    }
    for p in items {
        if shown.insert(p.terms.as_str()) {
            result.push_str(&p.terms);
            result.push_str("\n\n");
        }
    }
    result
}
pub fn plan() -> Res<String> {
    Ok(describe(&packages()?))
}

// Some Google catalogs still use SHA-1 over HTTPS. Use CNG for the
// catalog hash, not a local SHA-1 implementation or a shell command.
struct Checksum {
    alg: BCRYPT_ALG_HANDLE,
    hash: BCRYPT_HASH_HANDLE,
    size: usize,
}
impl Drop for Checksum {
    fn drop(&mut self) {
        // SAFETY: this object exclusively owns both handles, if initialized.
        unsafe {
            if !self.hash.is_null() {
                BCryptDestroyHash(self.hash);
            }
            if !self.alg.is_null() {
                BCryptCloseAlgorithmProvider(self.alg, 0);
            }
        }
    }
}
impl Checksum {
    fn new(hexlen: usize) -> Res<Self> {
        let id = match hexlen {
            40 => BCRYPT_SHA1_ALGORITHM,
            64 => BCRYPT_SHA256_ALGORITHM,
            _ => return Err(INVALID.into()),
        };
        let mut val = Self {
            alg: null_mut(),
            hash: null_mut(),
            size: hexlen / 2,
        };
        // SAFETY: CNG allocates its hash object when the buffer is null; these
        // handles stay alive until Drop, which releases them in reverse order.
        unsafe {
            if BCryptOpenAlgorithmProvider(&mut val.alg, id, null(), 0) != 0
                || BCryptCreateHash(val.alg, &mut val.hash, null_mut(), 0, null(), 0, 0) != 0
            {
                return Err(INVALID.into());
            }
        }
        Ok(val)
    }
    fn update(&self, bytes: &[u8]) -> Res<()> {
        let len = bytes.len().try_into().map_err(|_| INVALID)?;
        // SAFETY: synchronous input, valid for len bytes.
        if unsafe { BCryptHashData(self.hash, bytes.as_ptr(), len, 0) } != 0 {
            return Err(INVALID.into());
        }
        Ok(())
    }
    fn finish(self) -> Res<String> {
        let mut out = vec![0u8; self.size];
        // SAFETY: output size matches the selected provider.
        if unsafe { BCryptFinishHash(self.hash, out.as_mut_ptr(), self.size as u32, 0) } != 0 {
            return Err(INVALID.into());
        }
        Ok(hex(&out))
    }
}
fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}
fn download(
    mut reader: impl Read,
    file: &mut File,
    p: &Package,
    offset: u64,
    total: u64,
    progress: Progress<'_>,
    cancel: &AtomicBool,
) -> Res<()> {
    let mut buf = vec![0u8; 1024 * 1024];
    let mut count = 0u64;
    let check = Checksum::new(p.digest.len())?;
    let mut next = 0;
    loop {
        active(cancel)?;
        let n = reader.read(&mut buf).map_err(|_| DOWNLOAD)?;
        if n == 0 {
            break;
        }
        count += n as u64;
        if count > p.size {
            return Err(INVALID.into());
        }
        check.update(&buf[..n])?;
        io(file.write_all(&buf[..n]))?;
        if count >= next || count == p.size {
            progress(Event::Progress(format!(
                "downloading|{}|{total}",
                offset + count
            )));
            next = count + 1024 * 1024;
        }
    }
    if count != p.size || check.finish()? != p.digest {
        return Err(INVALID.into());
    }
    io(file.rewind())
}

fn safe_component(s: &str) -> bool {
    let base = s
        .split('.')
        .next()
        .unwrap_or("")
        .trim_end()
        .to_ascii_uppercase();
    !s.is_empty()
        && !s.ends_with([' ', '.'])
        && !s
            .chars()
            .any(|c| c.is_control() || "<>:\"\\|?*".contains(c))
        && !matches!(
            base.as_str(),
            "CON" | "PRN" | "NUL" | "AUX" | "CONIN$" | "CONOUT$"
        )
        && !((base.starts_with("COM") || base.starts_with("LPT"))
            && base.chars().count() == 4
            && base.ends_with([
                '0', '1', '2', '3', '4', '5', '6', '7', '8', '9', '¹', '²', '³',
            ]))
}
fn extract<R: Read + Seek>(source: R, dir: &Path, top: &str, cancel: &AtomicBool) -> Res<()> {
    let mut zip = zip::ZipArchive::new(source).map_err(|_| INVALID)?;
    if zip.is_empty() || zip.len() > 50000 {
        return Err(INVALID.into());
    }
    let mut unique = HashSet::new();
    let mut total = 0u64;
    for i in 0..zip.len() {
        active(cancel)?;
        let e = zip.by_index(i).map_err(|_| INVALID)?;
        let name = e.name().strip_suffix('/').unwrap_or(e.name());
        if name.split('/').next() != Some(top)
            || !name.split('/').all(safe_component)
            || e.enclosed_name().is_none()
            || e.is_symlink()
            || !unique.insert(name.to_lowercase())
            || e.unix_mode()
                .is_some_and(|v| !matches!(v & 0o170000, 0 | 0o040000 | 0o100000))
        {
            return Err(INVALID.into());
        }
        total = total.checked_add(e.size()).ok_or(INVALID)?;
        if total > MAX_EXTRACTED {
            return Err(INVALID.into());
        }
    }
    let mut buf = vec![0u8; 1024 * 1024];
    for i in 0..zip.len() {
        active(cancel)?;
        let mut entry = zip.by_index(i).map_err(|_| INVALID)?;
        let out = dir.join(entry.enclosed_name().ok_or(INVALID)?);
        if entry.is_dir() {
            io(fs::create_dir_all(&out))?;
            continue;
        }
        io(fs::create_dir_all(out.parent().ok_or(INVALID)?))?;
        let mut file = io(File::create_new(out))?;
        let mut count = 0u64;
        loop {
            active(cancel)?;
            let n = entry.read(&mut buf).map_err(|_| INVALID)?;
            if n == 0 {
                break;
            }
            count += n as u64;
            if count > entry.size() {
                return Err(INVALID.into());
            }
            io(file.write_all(&buf[..n]))?;
        }
        if count != entry.size() {
            return Err(INVALID.into());
        }
    }
    Ok(())
}
fn check_directory(path: &Path) -> Res<()> {
    let m = io(fs::symlink_metadata(path))?;
    if !m.is_dir() || m.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
        return Err(INVALID.into());
    }
    Ok(())
}
fn private_dir(path: &Path) -> Res<()> {
    if !io(path.try_exists())? {
        io(fs::create_dir(path))?;
    }
    check_directory(path)
}
fn free_bytes(path: &Path) -> Res<u64> {
    let path: Vec<u16> = path.as_os_str().encode_wide().chain([0]).collect();
    let mut free = 0u64;
    // SAFETY: NUL-terminated UTF-16 input and one writable u64.
    if unsafe { GetDiskFreeSpaceExW(path.as_ptr(), &mut free, null_mut(), null_mut()) } == 0 {
        return Err("io".into());
    }
    Ok(free)
}
fn complete(package: &Package, dir: &Path) -> bool {
    let files: &[&str] = match package.name.as_str() {
        "emulator" => &["emulator.exe"],
        "platform-tools" => &["adb.exe"],
        _ => &["system.img", "vendor.img"],
    };
    files.iter().all(|n| dir.join(n).is_file())
}
fn commit_package(stage: &Path, dest: &Path, root: &Path) -> Res<()> {
    check_directory(stage)?;
    let parent = dest.parent().ok_or(INVALID)?;
    let mut base = root.to_path_buf();
    for piece in parent.strip_prefix(root).map_err(|_| INVALID)?.iter() {
        base.push(piece);
        private_dir(&base)?;
    }
    let old = if io(dest.try_exists())? {
        check_directory(dest)?;
        // Keep the previous incomplete package recoverable; never delete an
        // existing application data folder or overwrite a working SDK.
        let backup = io(tempfile::Builder::new()
            .prefix("sdk-incomplete-")
            .tempdir_in(root))?
        .keep();
        let old = backup.join(dest.file_name().ok_or(INVALID)?);
        io(fs::rename(dest, &old))?;
        Some(old)
    } else {
        None
    };
    if fs::rename(stage, dest).is_err() {
        if let Some(old) = old {
            let _ = fs::rename(old, dest);
        }
        return Err("io".into());
    }
    Ok(())
}
fn verify_terms(list: &[Package], approved: &str) -> Res<()> {
    if approved.trim().is_empty() || approved != describe(list) {
        return Err("license_required".into());
    }
    Ok(())
}
pub fn install(
    paths: &Paths,
    approved: &str,
    progress: Progress<'_>,
    cancel: &AtomicBool,
) -> Res<()> {
    active(cancel)?;
    if paths.sdk_ready() {
        return Ok(());
    }
    if approved.trim().is_empty() {
        return Err("license_required".into());
    }
    progress(Event::Progress("checking_sdk".into()));
    let list = packages()?;
    verify_terms(&list, approved)?;
    active(cancel)?;
    io(fs::create_dir_all(&paths.root))?;
    check_directory(&paths.root)?;
    let _guard = lock(&paths.root.join("setup.lock"))?;
    if paths.sdk_ready() {
        return Ok(());
    }
    let sdk = paths.root.join("sdk");
    private_dir(&sdk)?;
    if free_bytes(&paths.root)? < 15 * 1024 * 1024 * 1024 {
        return Err("storage_low".into());
    }
    let pending: Vec<_> = list
        .iter()
        .filter(|p| !complete(p, &sdk.join(p.relative())))
        .collect();
    let total = pending.iter().map(|p| p.size).sum();
    let mut downloaded = 0;
    for p in pending {
        active(cancel)?;
        let stage = io(tempfile::Builder::new()
            .prefix(".sdk-stage-")
            .tempdir_in(&paths.root))?;
        let mut file = io(tempfile::tempfile_in(stage.path()))?;
        download(
            fetch(&p.url)?.into_reader(),
            &mut file,
            p,
            downloaded,
            total,
            progress,
            cancel,
        )?;
        downloaded += p.size;
        progress(Event::Progress("extracting".into()));
        extract(file, stage.path(), p.top(), cancel)?;
        let extracted = stage.path().join(p.top());
        if !complete(p, &extracted) {
            return Err(INVALID.into());
        }
        active(cancel)?;
        commit_package(&extracted, &sdk.join(p.relative()), &paths.root)?;
    }
    if !paths.sdk_ready() {
        return Err("sdk_failed".into());
    }
    let manifest = list
        .iter()
        .map(|p| {
            serde_json::json!({
                "name":p.name,"url":p.url,"digest":p.digest,
                "algorithm": if p.digest.len()==64 {"sha256"} else {"sha1"},
                "accepted_license_sha256":hex(&Sha256::digest(p.terms.as_bytes())),
            })
        })
        .collect::<Vec<_>>();
    write_json(
        &paths.root.join("sdk-install.json"),
        &serde_json::json!({"packages":manifest,"approved":approved}),
    )
}
// Android Build Tools are an independent opt-in. A base SDK installation never
// prompts for them and never downloads them together with the emulator.
const TOOLS_PACKAGE: &str = "build-tools;35.0.0";
const TOOLS_VERSION: &str = "35.0.0";

pub fn tools_dir(paths: &Paths) -> PathBuf {
    paths
        .root
        .join("sdk")
        .join("build-tools")
        .join(TOOLS_VERSION)
}

fn tools_complete(dir: &Path) -> bool {
    ["lib/apksigner.jar", "aapt2.exe"].iter().all(|name| {
        fs::symlink_metadata(dir.join(name)).is_ok_and(|m| {
            m.is_file() && m.len() > 0 && m.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT == 0
        })
    })
}

pub fn tools_ready(paths: &Paths) -> bool {
    let dir = tools_dir(paths);
    tools_complete(&dir)
        && [
            paths.root.join("sdk"),
            paths.root.join("sdk/build-tools"),
            dir.clone(),
            dir.join("lib"),
        ]
        .iter()
        .all(|p| check_directory(p).is_ok())
}

fn choose_tools(root: &Node) -> Res<Package> {
    let item = select(root, TOOLS_PACKAGE, "")?;
    if item.version != [35, 0, 0] || item.size > 256 * 1024 * 1024 {
        return Err(INVALID.into());
    }
    Ok(item)
}

pub fn tools_plan(paths: &Paths) -> Res<String> {
    if tools_ready(paths) {
        return Ok(String::new());
    }
    let package = choose_tools(&catalog("repository2-1.xml")?)?;
    Ok(describe(&[package]))
}

fn extract_tools<R: Read + Seek>(mut reader: R, stage: &Path, cancel: &AtomicBool) -> Res<PathBuf> {
    // Official build-tools archives use an Android release directory, not
    // "build-tools/<revision>". Its name is never used as the install target.
    active(cancel)?;
    let top = {
        let mut archive = zip::ZipArchive::new(&mut reader).map_err(|_| INVALID)?;
        let first = archive.by_index(0).map_err(|_| INVALID)?;
        first.name().split('/').next().ok_or(INVALID)?.to_string()
    };
    if !top.starts_with("android-") || !safe_component(&top) {
        return Err(INVALID.into());
    }
    io(reader.rewind())?;
    extract(reader, stage, &top, cancel)?;
    let dir = stage.join(top);
    if !tools_complete(&dir) {
        return Err(INVALID.into());
    }
    let properties = dir.join("source.properties");
    if io(fs::metadata(&properties))?.len() > 64 * 1024 {
        return Err(INVALID.into());
    }
    if !io(fs::read_to_string(properties))?.lines().any(|line| {
        line.split_once('=').is_some_and(|(key, value)| {
            key.trim() == "Pkg.Revision" && value.trim() == TOOLS_VERSION
        })
    }) {
        return Err(INVALID.into());
    }
    Ok(dir)
}

pub fn install_tools(
    paths: &Paths,
    approved: &str,
    progress: Progress<'_>,
    cancel: &AtomicBool,
) -> Res<()> {
    active(cancel)?;
    if tools_ready(paths) {
        return Ok(());
    }
    if approved.trim().is_empty() {
        return Err("license_required".into());
    }
    progress(Event::Progress("checking_sdk".into()));
    let package = choose_tools(&catalog("repository2-1.xml")?)?;
    verify_terms(std::slice::from_ref(&package), approved)?;
    active(cancel)?;
    io(fs::create_dir_all(&paths.root))?;
    check_directory(&paths.root)?;
    let _guard = lock(&paths.root.join("setup.lock"))?;
    if tools_ready(paths) {
        return Ok(());
    }
    if free_bytes(&paths.root)? < 1024 * 1024 * 1024 {
        return Err("storage_low".into());
    }
    let stage = io(tempfile::Builder::new()
        .prefix(".tools-stage-")
        .tempdir_in(&paths.root))?;
    let mut file = io(tempfile::tempfile_in(stage.path()))?;
    active(cancel)?;
    download(
        fetch(&package.url)?.into_reader(),
        &mut file,
        &package,
        0,
        package.size,
        progress,
        cancel,
    )?;
    progress(Event::Progress("extracting".into()));
    let extracted = extract_tools(file, stage.path(), cancel)?;
    active(cancel)?;
    commit_package(&extracted, &tools_dir(paths), &paths.root)?;
    if !tools_ready(paths) {
        return Err("sdk_failed".into());
    }
    write_json(
        &paths.root.join("sdk-tools-install.json"),
        &serde_json::json!({
            "name":package.name, "url":package.url, "digest":package.digest,
            "algorithm": if package.digest.len() == 64 { "sha256" } else { "sha1" },
            "accepted_license_sha256":hex(&Sha256::digest(package.terms.as_bytes())),
            "approved":approved,
        }),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;
    fn catalog_sample() -> String {
        let package = |rev: u32, channel: u8, os: &str| {
            format!(
                r#"<remotePackage path="emulator">
            <revision><major>{rev}</major></revision><uses-license ref="terms"/><channelRef ref="channel-{channel}"/>
            <archives><archive><host-os>{os}</host-os><complete><size>3</size>
            <checksum type="sha1">a9993e364706816aba3e25717850c26c9cd0d89d</checksum><url>emulator-{rev}.zip</url>
            </complete></archive></archives></remotePackage>"#
            )
        };
        format!(
            r#"<sdk xmlns="urn:google"><license id="terms">A &amp; B</license>{}{}{}{}{}</sdk>"#,
            package(1, 0, "windows"),
            package(3, 0, "windows"),
            package(2, 0, "windows"),
            package(4, 1, "windows"),
            package(5, 0, "linux")
        )
    }
    fn sample() -> Package {
        select(&parse_xml(&catalog_sample()).unwrap(), "emulator", "").unwrap()
    }
    #[test]
    fn stable_windows_only_and_exact_approval() {
        let p = sample();
        assert_eq!(p.version, [3, 0, 0]);
        assert_eq!(p.terms, "A & B");
        let text = describe(std::slice::from_ref(&p));
        assert!(verify_terms(std::slice::from_ref(&p), &text).is_ok());
        let mut changed = p.clone();
        changed.size += 1;
        assert!(verify_terms(&[changed], &text).is_err());
        assert!(verify_terms(&[p], "").is_err());
    }
    #[test]
    fn missing_terms_and_external_sources_rejected() {
        let body = catalog_sample().replace("A &amp; B", "");
        assert!(select(&parse_xml(&body).unwrap(), "emulator", "").is_err());
        for u in [
            "http://dl.google.com/android/repository/a.zip",
            "https://dl.google.com.evil.example/android/repository/a.zip",
            "https://dl.google.com/android/repository/../x.zip",
            "https://dl.google.com/android/repository/a%2Fb",
        ] {
            assert!(!google(u));
        }
        assert!(google(
            "https://dl.google.com/android/repository/sys-img/google_apis_playstore/x86_64-33_r09.zip"
        ));
    }
    #[test]
    fn bound_size_checksum_cancel() {
        let mut p = sample();
        let input = b"abc";
        let cancel = AtomicBool::new(false);
        let write = |p: &Package, bytes: &[u8]| {
            download(
                bytes,
                &mut tempfile::tempfile().unwrap(),
                p,
                0,
                p.size,
                &|_| {},
                &cancel,
            )
        };
        assert!(write(&p, input).is_ok());
        assert!(write(&p, b"bad").is_err());
        assert!(write(&p, b"ab").is_err());
        assert!(write(&p, b"abcd").is_err());
        p.digest = hex(&Sha256::digest(input));
        assert!(write(&p, input).is_ok());
        cancel.store(true, Ordering::Relaxed);
        assert_eq!(write(&p, input).unwrap_err(), "canceled");
    }
    fn archive(entry: &str) -> Cursor<Vec<u8>> {
        let mut z = zip::ZipWriter::new(Cursor::new(vec![]));
        for n in ["emulator/emulator.exe", entry] {
            z.start_file(n, zip::write::SimpleFileOptions::default())
                .unwrap();
            z.write_all(b"ok").unwrap();
        }
        z.finish().unwrap()
    }
    #[test]
    fn reject_bad_archive_before_first_write() {
        let tmp = tempfile::tempdir().unwrap();
        for entry in [
            "emulator/../escape",
            "somewhere/else",
            "emulator/CON.dll",
            "emulator/file:stream",
            "emulator/dir\\file",
            "emulator/EMULATOR.EXE",
        ] {
            assert!(
                extract(
                    archive(entry),
                    tmp.path(),
                    "emulator",
                    &AtomicBool::new(false)
                )
                .is_err(),
                "{entry}"
            );
            assert!(tmp.path().read_dir().unwrap().next().is_none());
        }
    }
    #[test]
    fn package_staged_and_committed_without_touching_profiles() {
        let tmp = tempfile::tempdir().unwrap();
        let stage = tempfile::tempdir_in(tmp.path()).unwrap();
        extract(
            archive("emulator/lib/a.dll"),
            stage.path(),
            "emulator",
            &AtomicBool::new(false),
        )
        .unwrap();
        let target = tmp.path().join("sdk/emulator");
        let existing = tmp.path().join("data");
        fs::create_dir(&existing).unwrap();
        fs::write(existing.join("sample"), b"intact").unwrap();
        commit_package(&stage.path().join("emulator"), &target, tmp.path()).unwrap();
        assert!(complete(&sample(), &target));
        assert_eq!(fs::read(existing.join("sample")).unwrap(), b"intact");
    }

    #[test]
    fn reuses_known_complete_local_sdk_without_requesting_licenses() {
        let home = tempfile::tempdir().unwrap();
        let paths = Paths {
            root: home.path().to_path_buf(),
        };
        for item in [
            "emulator/emulator.exe".into(),
            "platform-tools/adb.exe".into(),
            format!("{IMAGE}/system.img"),
            format!("{IMAGE}/vendor.img"),
        ] {
            let path = paths.root.join("sdk").join(item);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, b"synthetic").unwrap();
        }
        let progress = |_| panic!("Should not start online setup");
        install(&paths, "", &progress, &AtomicBool::new(false)).unwrap();
        assert!(!paths.root.join("sdk-install.json").exists());
    }
    #[test]
    fn cancel_does_not_even_create_the_sdk_root() {
        let temp = tempfile::tempdir().unwrap();
        let paths = Paths {
            root: temp.path().join("fresh"),
        };
        let result = install(
            &paths,
            "",
            &|_| panic!("Setup should not begin"),
            &AtomicBool::new(true),
        );
        assert_eq!(result.unwrap_err(), "canceled");
        assert!(!paths.root.exists());
    }

    #[test]
    fn tools_selection_is_separate_and_version_pinned() {
        let body = catalog_sample()
            .replace("path=\"emulator\"", "path=\"build-tools;35.0.0\"")
            .replace("<major>3</major>", "<major>35</major>");
        let package = choose_tools(&parse_xml(&body).unwrap()).unwrap();
        assert_eq!(package.version, [35, 0, 0]);
        assert!(verify_terms(&[package], &describe(&[sample()])).is_err());
        assert!(
            choose_tools(&parse_xml(&body.replace("<major>35", "<major>36")).unwrap()).is_err()
        );
    }
    #[test]
    fn tools_never_start_without_separate_consent() {
        let temp = tempfile::tempdir().unwrap();
        let paths = Paths {
            root: temp.path().join("fresh"),
        };
        let progress = |_| panic!("unexpected network setup");
        for (c, error) in [(true, "canceled"), (false, "license_required")] {
            assert_eq!(
                install_tools(&paths, "", &progress, &AtomicBool::new(c)).unwrap_err(),
                error
            );
        }
        assert!(!paths.root.exists());
    }
    #[test]
    fn only_a_complete_build_tools_payload_can_be_promoted() {
        fn tools(revision: &str, include_verifier: bool) -> Cursor<Vec<u8>> {
            let mut z = zip::ZipWriter::new(Cursor::new(vec![]));
            let mut files = vec![("aapt2.exe", "mock"), ("source.properties", revision)];
            if include_verifier {
                files.push(("lib/apksigner.jar", "mock"));
            }
            for (file, body) in files {
                z.start_file(
                    format!("android-15/{file}"),
                    zip::write::SimpleFileOptions::default(),
                )
                .unwrap();
                z.write_all(body.as_bytes()).unwrap();
            }
            z.finish().unwrap()
        }
        let cancel = AtomicBool::new(false);
        for case in [
            tools("Pkg.Revision=34.0.0", true),
            tools("Pkg.Revision=35.0.0", false),
        ] {
            let tmp = tempfile::tempdir().unwrap();
            assert!(extract_tools(case, tmp.path(), &cancel).is_err());
        }
        let root = tempfile::tempdir().unwrap();
        let paths = Paths {
            root: root.path().to_path_buf(),
        };
        let tmp = tempfile::tempdir_in(&paths.root).unwrap();
        let got = extract_tools(tools("Pkg.Revision=35.0.0", true), tmp.path(), &cancel).unwrap();
        commit_package(&got, &tools_dir(&paths), &paths.root).unwrap();
        assert!(tools_ready(&paths));
        assert_eq!(tools_plan(&paths).unwrap(), "");
        assert!(install_tools(&paths, "", &|_| panic!("offline"), &cancel).is_ok());
        assert!(!paths.sdk_ready());
        assert!(!paths.data().exists());
    }
}
