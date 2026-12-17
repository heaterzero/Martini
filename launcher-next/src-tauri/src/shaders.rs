// SPDX-License-Identifier: GPL-3.0-or-later
//! Stock shader audit and isolated verified restoration. Never writes to an existing installation. This
//! manifest describes the CI-verified checkpoint, not future upstream packs.
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::{fs::{self, File, Metadata}, io::{self, Read, Write}, path::{Path, PathBuf}};

const MANIFEST: &str = include_str!("stock-shaders.sha256");
const MAX_FILE_BYTES: u64 = 16 << 20;
const MAX_PACK_BYTES: u64 = 64 << 20;
include!(concat!(env!("OUT_DIR"), "/stock_pack.rs"));

#[derive(Debug, Serialize, Default)]
pub struct Audit {
    expected: usize,
    verified: usize,
    missing: Vec<String>,
    mismatched: Vec<String>,
    unreadable: Vec<String>,
}

fn manifest() -> Result<Vec<(&'static str, &'static str)>, String> {
    let mut entries = Vec::new();
    for line in MANIFEST.lines() {
        let (digest, name) = line.split_once("  ").ok_or("Invalid embedded shader manifest")?;
        if digest.len() != 64 || !digest.bytes().all(|b| b.is_ascii_hexdigit())
            || !valid_name(name) || entries.iter().any(|(old, _)| *old == name)
        {
            return Err("Invalid embedded shader manifest".into());
        }
        entries.push((name, digest));
    }
    if entries.len() != 182 { return Err("Unexpected stock shader count".into()); }
    Ok(entries)
}

fn valid_name(name: &str) -> bool {
    let name = name.strip_prefix("nvidia-od/").unwrap_or(name);
    let parts: Vec<_> = name.split('.').collect();
    parts.len() == 3
        && parts[0].len() == 16 && parts[0].bytes().all(|b| b.is_ascii_hexdigit())
        && matches!(parts[1], "compute" | "pixel" | "vertex" | "mesh")
        && matches!(parts[2], "dxil" | "views" | "interface" | "cbvs" | "srvs" | "tsrvs" | "tuavs")
}

fn linked(meta: &Metadata) -> bool {
    if meta.file_type().is_symlink() { return true; }
    #[cfg(windows)] {
        use std::os::windows::fs::MetadataExt;
        if meta.file_attributes() & 0x400 != 0 { return true; } // FILE_ATTRIBUTE_REPARSE_POINT
    }
    false
}

fn checked_dir(dir: &Path) -> io::Result<()> {
    for part in dir.ancestors().filter(|p| !p.as_os_str().is_empty()) {
        let meta = fs::symlink_metadata(part)?;
        if linked(&meta) || !meta.is_dir() {
            return Err(io::Error::new(io::ErrorKind::InvalidInput, "Linked or non-directory shader path"));
        }
    }
    Ok(())
}

fn checked_root(dir: &Path) -> io::Result<PathBuf> {
    use std::path::Component;
    if !dir.is_absolute() || dir.components().any(|c| matches!(c, Component::ParentDir)) {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, "Choose an absolute folder without parent traversal"));
    }
    #[cfg(windows)] {
        use std::path::Prefix;
        if !matches!(dir.components().next(), Some(Component::Prefix(p)) if matches!(p.kind(), Prefix::Disk(_) | Prefix::VerbatimDisk(_))) {
            return Err(io::Error::new(io::ErrorKind::InvalidInput, "Choose a local drive folder"));
        }
    }
    checked_dir(dir)?;
    Ok(dir.to_owned())
}

#[derive(Debug, PartialEq, Eq)]
enum Check { Verified, Missing, Mismatch, Unreadable }

fn verify_file(dir: &Path, name: &str, digest: &str) -> Check {
    let file_path = dir.join(name);
    let parent = match file_path.parent() { Some(p) => p, None => return Check::Unreadable };
    // Root checked once, and nested stock directory checked before any read.
    if parent != dir {
        if let Err(e) = checked_dir(parent) {
            return if e.kind() == io::ErrorKind::NotFound { Check::Missing } else { Check::Unreadable };
        }
    }
    let meta = match fs::symlink_metadata(&file_path) {
        Ok(meta) => meta,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Check::Missing,
        Err(_) => return Check::Unreadable,
    };
    if linked(&meta) || !meta.is_file() { return Check::Unreadable; }
    if meta.len() == 0 || meta.len() > MAX_FILE_BYTES { return Check::Mismatch; }
    let result = (|| -> io::Result<bool> {
        let file = File::open(&file_path)?;
        let open_meta = file.metadata()?;
        if !open_meta.is_file() || open_meta.len() != meta.len() { return Ok(false); }
        let mut hasher = Sha256::new();
        let mut source = file.take(MAX_FILE_BYTES + 1);
        let mut chunk = [0u8; 64 * 1024];
        let mut total = 0u64;
        loop {
            let n = source.read(&mut chunk)?;
            if n == 0 { break; }
            total += n as u64;
            hasher.update(&chunk[..n]);
        }
        let actual: String = hasher.finalize().iter().map(|b| format!("{b:02x}")).collect();
        Ok(total == meta.len() && total <= MAX_FILE_BYTES && actual == digest)
    })();
    match result {
        Ok(true) => Check::Verified,
        Ok(false) => Check::Mismatch,
        Err(_) => Check::Unreadable,
    }
}

pub fn audit(dir: &Path) -> Result<Audit, String> {
    let dir = checked_root(dir).map_err(|e| e.to_string())?;
    let entries = manifest()?;
    let mut result = Audit { expected: entries.len(), ..Audit::default() };
    for (name, digest) in entries {
        match verify_file(&dir, name, digest) {
            Check::Verified => result.verified += 1,
            Check::Missing => result.missing.push(name.into()),
            Check::Mismatch => result.mismatched.push(name.into()),
            Check::Unreadable => result.unreadable.push(name.into()),
        }
    }
    Ok(result)
}

#[derive(Debug, Serialize)]
pub struct RestoredPack {
    folder: String,
    verified: usize,
}

fn hash_bytes(bytes: &[u8]) -> String {
    Sha256::digest(bytes).iter().map(|b| format!("{b:02x}")).collect()
}

// Create only the launcher-owned path passed by the Tauri application path
// resolver, never a renderer-supplied installation path. Don't follow links.
fn create_owned_dir(dir: &Path) -> io::Result<()> {
    match fs::symlink_metadata(dir) {
        Ok(_) => return checked_dir(dir),
        Err(e) if e.kind() == io::ErrorKind::NotFound => {},
        Err(e) => return Err(e),
    }
    let parent = dir.parent().ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "Invalid app directory"))?;
    create_owned_dir(parent)?;
    match fs::create_dir(dir) {
        Ok(()) => checked_dir(dir),
        Err(e) if e.kind() == io::ErrorKind::AlreadyExists => checked_dir(dir),
        Err(e) => Err(e),
    }
}

fn restore_with(app_dir: &Path, pack: &[(&str, &[u8])]) -> Result<RestoredPack, String> {
    let entries = manifest()?;
    let mut total = 0u64;
    if pack.len() != entries.len() { return Err("Embedded stock pack count mismatch".into()); }
    // Validate every member before creating any directory or writing bytes.
    for ((name, expected), (actual_name, bytes)) in entries.iter().zip(pack) {
        total = total.checked_add(bytes.len() as u64).ok_or("Stock pack is too large")?;
        if name != actual_name || bytes.is_empty() || bytes.len() as u64 > MAX_FILE_BYTES
            || total > MAX_PACK_BYTES || hash_bytes(bytes) != *expected
        {
            return Err(format!("Embedded stock pack failed verification: {name}"));
        }
    }
    let root = app_dir.join("restored-stock-packs");
    create_owned_dir(&root).map_err(|e| e.to_string())?;
    let root = checked_root(&root).map_err(|e| e.to_string())?;
    // Each restoration is a fresh directory. Interrupted or failed writes
    // cannot replace an earlier complete pack, alter mods, or change profiles.
    let staging = tempfile::Builder::new().prefix("stock-").tempdir_in(&root)
        .map_err(|e| e.to_string())?;
    checked_dir(staging.path()).map_err(|e| e.to_string())?;
    for (name, bytes) in pack {
        let file_path = staging.path().join(name);
        let parent = file_path.parent().ok_or("Invalid stock file path")?;
        create_owned_dir(parent).map_err(|e| e.to_string())?;
        let mut file = fs::OpenOptions::new().write(true).create_new(true).open(&file_path)
            .map_err(|e| e.to_string())?;
        file.write_all(bytes).and_then(|_| file.sync_all()).map_err(|e| e.to_string())?;
    }
    let verified = audit(staging.path())?;
    if verified.verified != entries.len() { return Err("Written stock pack failed verification".into()); }
    let folder = staging.path().to_str().ok_or("Stock folder cannot be represented in a profile")?.to_owned();
    let _retained = staging.keep();
    Ok(RestoredPack { folder, verified: verified.verified })
}

pub fn restore_stock(app_dir: &Path) -> Result<RestoredPack, String> {
    restore_with(app_dir, STOCK_PACK)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn embedded_manifest_matches_ci_verified_pack() {
        let pack = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../ci/verified-stock-shaders");
        let result = audit(&pack.canonicalize().unwrap()).unwrap();
        assert_eq!(result.expected, 182);
        assert_eq!(result.verified, result.expected, "{result:?}");
    }
    #[test]
    fn missing_mismatch_and_extra_files_are_never_modified() {
        let folder = tempfile::tempdir().unwrap();
        let entries = manifest().unwrap();
        let (name, _) = entries.iter().copied().find(|(name, _)| !name.contains('/')).unwrap();
        fs::write(folder.path().join(name), b"custom replacement").unwrap();
        fs::write(folder.path().join("mod.txt"), b"keep").unwrap();
        let result = audit(&folder.path().canonicalize().unwrap()).unwrap();
        assert_eq!(result.verified, 0);
        assert_eq!(result.mismatched, [name.to_owned()]);
        assert_eq!(result.missing.len(), 181);
        assert_eq!(fs::read(folder.path().join(name)).unwrap(), b"custom replacement");
        assert_eq!(fs::read(folder.path().join("mod.txt")).unwrap(), b"keep");
    }
    #[test]
    fn restored_packs_are_verified_separate_and_no_existing_file_changes() {
        let root = tempfile::tempdir().unwrap();
        let app_dir = root.path().canonicalize().unwrap().join("app");
        let original = root.path().join("shader-replace");
        fs::create_dir(&original).unwrap();
        fs::write(original.join("custom.txt"), b"keep").unwrap();
        let first = restore_stock(&app_dir).unwrap();
        let second = restore_stock(&app_dir).unwrap();
        assert_eq!(first.verified, 182);
        assert_ne!(first.folder, second.folder);
        assert!(Path::new(&first.folder).starts_with(&app_dir));
        assert_eq!(audit(Path::new(&first.folder)).unwrap().verified, 182);
        assert_eq!(audit(Path::new(&second.folder)).unwrap().verified, 182);
        assert_eq!(fs::read(original.join("custom.txt")).unwrap(), b"keep");
        assert!(!app_dir.join("profile-v1.json").exists());
    }

    #[test]
    fn corrupt_embedded_bytes_fail_before_creating_destination() {
        let root = tempfile::tempdir().unwrap();
        let app_dir = root.path().join("app");
        let mut corrupt = STOCK_PACK.to_vec();
        corrupt[0].1 = b"damaged";
        assert!(restore_with(&app_dir, &corrupt).is_err());
        assert!(!app_dir.exists());
    }

    #[test]
    fn reject_traversal_and_invalid_manifest_names() {
        assert!(audit(Path::new("../shader-replace")).is_err());
        assert!(!valid_name("../002e93a6cc2aa355.compute.dxil"));
        assert!(!valid_name("nvidia-od/../../002e93a6cc2aa355.compute.dxil"));
        assert!(!valid_name("002e93a6cc2aa355.compute.exe"));
    }
}
