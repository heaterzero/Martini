// SPDX-License-Identifier: GPL-3.0-or-later
//! Read-only stock shader audit. Never writes to an installation. This
//! manifest describes the CI-verified checkpoint, not future upstream packs.
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::{fs::{self, File, Metadata}, io::{self, Read}, path::{Path, PathBuf}};

const MANIFEST: &str = include_str!("stock-shaders.sha256");
const MAX_FILE_BYTES: u64 = 16 << 20;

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
    fn reject_traversal_and_invalid_manifest_names() {
        assert!(audit(Path::new("../shader-replace")).is_err());
        assert!(!valid_name("../002e93a6cc2aa355.compute.dxil"));
        assert!(!valid_name("nvidia-od/../../002e93a6cc2aa355.compute.dxil"));
        assert!(!valid_name("002e93a6cc2aa355.compute.exe"));
    }
}
