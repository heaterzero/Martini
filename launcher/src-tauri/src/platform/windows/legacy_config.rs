//! Read-only discovery of pre-isolation installations. Only an explicit
//! import writes to the new Martini state; no migration rewrites old files.
use crate::{Config, config::GAME_EXE, settings};
use anyhow::{Context, Result, ensure};
use std::{fs, io::Read, path::{Path, PathBuf}};

const LEGACY_ID: &str = "app.skuza.vodka";
pub(crate) const STATE_DIR: &str = "martini-state";
pub(crate) const APP_ID: &str = "app.heaterzero.martini";

pub(super) fn legacy_bases(beside: Option<&Path>) -> Vec<PathBuf> {
    let mut bases = Vec::new();
    if let Some(dir) = beside {
        bases.push(dir.to_owned());
    }
    if let Some(appdata) = std::env::var_os("APPDATA").map(PathBuf::from).filter(|p| p.is_absolute()) {
        bases.push(appdata.join(LEGACY_ID));
    }
    let dev = PathBuf::from("F:/UserData/larp-launcher");
    // The old optional developer drive is not present on most machines.
    if dev.join("launcher-config.json").is_file() {
        bases.push(dev);
    }
    bases
}

fn sources(base: &Path) -> Vec<PathBuf> {
    if base.file_name().is_some_and(|n| n == STATE_DIR) {
        legacy_bases(base.parent())
    } else if base.file_name().is_some_and(|n| n == APP_ID) {
        legacy_bases(None)
    } else {
        // Standalone tools and test fixtures can pass an independent base.
        Vec::new()
    }
}

pub(crate) fn candidate(base: &Path) -> Result<Option<PathBuf>> {
    // A new state file, even malformed, is never overwritten by an import.
    if !crate::first_run::no_config(&base.join("launcher-config.json")) {
        return Ok(None);
    }
    for old in sources(base) {
        let path = old.join("launcher-config.json");
        if path.try_exists()? {
            return Ok(Some(path));
        }
    }
    Ok(None)
}

fn imported_settings(base: &Path, old: &Config) -> Result<Config> {
    let mut c = super::initial(base);
    // Import preferences, not executable/cache/shader/mod paths or a DLL.
    c.launch = old.launch.clone();
    c.launch.mfg_unlocker.clear();
    c.theme = old.theme.clone();
    c.language = old.language.clone();
    c.remember_window_state = old.remember_window_state;
    if old.paths.game_dir.is_absolute() && old.paths.game_dir.join(GAME_EXE).is_file() {
        c.paths.game_dir = old.paths.game_dir.clone();
    }
    c.paths.data_dir = base.join("data");
    c.paths.cache_dir = base.join("cache");
    c.paths.bindings.clear();
    c.paths.shader_replace.clear();
    c.paths.mods_dir.clear();
    c.validate()?;
    Ok(c)
}

fn load_previous(base: &Path) -> Result<Option<(PathBuf, Config)>> {
    let Some(path) = candidate(base)? else { return Ok(None) };
    let old = Config::read_saved(path.parent().context("Missing legacy parent")?)?
        .context("Previous launcher settings disappeared")?;
    Ok(Some((path, old)))
}

pub(crate) fn prior(base: &Path) -> Result<Option<Config>> {
    load_previous(base)?.map(|(_, old)| imported_settings(base, &old)).transpose()
}

pub(crate) fn ready(base: &Path) -> Result<()> {
    ensure!(candidate(base)?.is_none(), "Review previous launcher settings before continuing");
    Ok(())
}

/// Never create or write through an existing linked managed directory.
pub(crate) fn ensure_managed_dir(dir: &Path) -> Result<()> {
    use std::os::windows::fs::MetadataExt;
    match fs::symlink_metadata(dir) {
        Ok(m) => ensure!(m.is_dir() && m.file_attributes() & 0x400 == 0, "Unsafe Martini state directory: {}", dir.display()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            fs::create_dir_all(dir)?;
            let m = fs::symlink_metadata(dir)?;
            ensure!(m.is_dir() && m.file_attributes() & 0x400 == 0, "Unsafe Martini state directory: {}", dir.display());
        }
        Err(e) => return Err(e.into()),
    }
    Ok(())
}

// The old source remains intact. Small INI files are copied on explicit
// approval, never over a destination previously edited by the player.
fn copy_ini(source: &Path, dest: &Path) -> Result<()> {
    if !crate::first_run::no_config(dest) {
        return Ok(());
    }
    let meta = match fs::metadata(source) {
        Ok(m) if m.is_file() => m,
        Ok(_) => return Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(e.into()),
    };
    const MAX: u64 = 2 << 20;
    ensure!(meta.len() <= MAX, "Previous INI exceeds the import limit");
    let mut bytes = Vec::new();
    fs::File::open(source)?.take(MAX + 1).read_to_end(&mut bytes)?;
    ensure!(bytes.len() as u64 <= MAX, "Previous INI exceeds the import limit");
    // An INI is data only, but do not publish binary/malformed text.
    std::str::from_utf8(&bytes).context("Previous INI is not UTF-8")?;
    let file = settings::stage_write(dest, &bytes)?;
    match file.persist_noclobber(dest) {
        Ok(_) => Ok(()),
        Err(e) if e.error.kind() == std::io::ErrorKind::AlreadyExists => Ok(()),
        Err(e) => Err(e.error.into()),
    }
}

pub(crate) fn accept(base: &Path, import: bool) -> Result<Config> {
    ensure!(candidate(base)?.is_some(), "No pending settings import");
    ensure_managed_dir(base)?;
    let c = if import {
        let (previous, old) = load_previous(base)?.context("Previous launcher settings disappeared")?;
        let c = imported_settings(base, &old)?;
        ensure_managed_dir(&c.paths.data_dir)?;
        let title = c.paths.data_dir.join("7952987A");
        ensure_managed_dir(&title)?;
        let old_data = if old.paths.data_dir.is_absolute() {
            old.paths.data_dir.clone()
        } else {
            previous.parent().context("Missing previous settings parent")?.join("data")
        };
        copy_ini(&settings::path(&old_data), &settings::path(&c.paths.data_dir))?;
        let old_binding = if old.paths.bindings.is_absolute() {
            Some(old.paths.bindings.clone())
        } else {
            [&old.paths.game_dir, &old_data].into_iter()
                .filter(|p| p.is_absolute()).map(|p| p.join("bindings.ini")).find(|p| p.is_file())
        };
        if let Some(path) = old_binding {
            copy_ini(&path, &c.paths.data_dir.join("bindings.ini"))?;
        }
        c
    } else {
        super::initial(base)
    };
    c.save(base)?;
    Ok(c)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn explicit_import_keeps_legacy_files_and_rebuilds_managed_paths() {
        let temp = tempfile::tempdir().unwrap();
        let old = temp.path();
        let base = old.join(STATE_DIR);
        let mut cfg = Config::default();
        cfg.launch.console = "series-x".into();
        cfg.paths.game_dir = old.join("game");
        cfg.paths.larp_exe = old.join("vodka.exe");
        cfg.paths.cache_dir = old.join("cache");
        cfg.paths.data_dir = old.join("data");
        cfg.paths.shader_replace = old.join("old-shaders");
        cfg.paths.mods_dir = old.join("mods");
        fs::create_dir_all(&cfg.paths.game_dir).unwrap();
        fs::write(cfg.paths.game_dir.join(GAME_EXE), b"fixture").unwrap();
        fs::create_dir_all(cfg.paths.data_dir.join("7952987A")).unwrap();
        fs::write(settings::path(&cfg.paths.data_dir), b"resolution=1920x1080\n").unwrap();
        fs::write(cfg.paths.data_dir.join("bindings.ini"), b"A = Enter\n").unwrap();
        cfg.save(old).unwrap();
        let old_bytes = fs::read(old.join("launcher-config.json")).unwrap();
        assert!(ready(&base).is_err());
        assert!(!base.exists());
        let imported = accept(&base, true).unwrap();
        assert_eq!(imported.paths.game_dir, cfg.paths.game_dir);
        assert_eq!(imported.launch.console, "series-x");
        assert_ne!(imported.paths.larp_exe, cfg.paths.larp_exe);
        assert!(imported.paths.shader_replace.as_os_str().is_empty());
        assert!(imported.paths.mods_dir.as_os_str().is_empty());
        assert_eq!(imported.paths.cache_dir, base.join("cache"));
        assert_eq!(imported.paths.data_dir, base.join("data"));
        assert_eq!(fs::read(settings::path(&imported.paths.data_dir)).unwrap(), b"resolution=1920x1080\n");
        assert_eq!(fs::read(imported.paths.data_dir.join("bindings.ini")).unwrap(), b"A = Enter\n");
        assert_eq!(fs::read(old.join("launcher-config.json")).unwrap(), old_bytes);
        assert!(accept(&base, true).is_err());
        assert!(ready(&base).is_ok());
    }
}
