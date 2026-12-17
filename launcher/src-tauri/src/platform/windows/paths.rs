use crate::config::{Config, GAME_EXE, Paths};
use std::{
    env,
    path::{Path, PathBuf},
};
/// Use the Windows display language, which may differ from the regional format.
pub fn system_language() -> Option<String> {
    #[cfg(windows)]
    {
        use windows::Win32::Globalization::{GetUserDefaultUILanguage, LCIDToLocaleName};
        let mut name = [0u16; 85];
        // SAFETY: the default sort ID is zero. The binding supplies the buffer length.
        let n =
            unsafe { LCIDToLocaleName(u32::from(GetUserDefaultUILanguage()), Some(&mut name), 0) };
        if n > 1 {
            return String::from_utf16(&name[..n as usize - 1]).ok();
        }
    }
    None
}

pub fn initial(base: &Path) -> Config {
    let from_env = |key| {
        env::var_os(key)
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
    };
    let cwd = env::current_dir().ok();
    let launcher = env::current_exe().ok();
    let beside = launcher.as_deref().and_then(Path::parent);
    let game_dir = from_env("LARP_GAME_DIR")
        .or_else(|| {
            [cwd.as_deref(), beside, beside.and_then(Path::parent)]
                .into_iter()
                .flatten()
                .find(|dir| dir.join(GAME_EXE).is_file())
                .map(Path::to_owned)
        })
        .unwrap_or_default();
    // Prefer Martini across discovery locations. Legacy names are only
    // selected automatically beside this launcher (the unexported package).
    let locations = [beside, cwd.as_deref(), Some(game_dir.as_path())];
    let larp_exe = locations.into_iter().flatten()
        .filter(|dir| dir.is_absolute())
        .flat_map(|dir| [dir.join("martini.exe"), dir.join("bin/martini.exe")])
        .find(|file| file.is_file())
        .or_else(|| beside.into_iter().flat_map(|dir| [
            dir.join("vodka.exe"), dir.join("bin/vodka.exe"),
            dir.join("larp.exe"), dir.join("bin/larp.exe"),
        ]).find(|file| file.is_file()))
        .unwrap_or_default();
    let bindings = from_env("LARP_MNK_BINDINGS").unwrap_or_default();
    let data_dir = from_env("LARP_DATA_DIR").unwrap_or_else(|| base.join("data"));
    let cache_dir = from_env("LARP_CACHE_DIR").unwrap_or_else(|| base.join("cache"));
    Config {
        paths: Paths {
            game_dir,
            larp_exe,
            data_dir,
            bindings,
            cache_dir,
            shader_replace: from_env("LARP_SHADER_REPLACE").unwrap_or_default(),
            mods_dir: PathBuf::new(),
        },
        ..Config::default()
    }
}
pub(crate) fn save_candidates() -> Vec<(PathBuf, String)> {
    use std::fs;
    let mut candidates: Vec<(PathBuf, String)> = Vec::new();
    let beside = std::env::current_exe().ok().and_then(|p| p.parent().map(Path::to_owned));
    for old in super::legacy_config::legacy_bases(beside.as_deref()) {
        candidates.push((old.join("data"), "Previous launcher (read-only source)".into()));
        if let Ok(Some(config)) = Config::read_saved(&old) {
            if config.paths.data_dir.is_absolute() {
                candidates.push((config.paths.data_dir, "Previous custom save folder".into()));
            }
        }
    }
    if let Ok(data) = std::env::var("LOCALAPPDATA") {
        let dir = PathBuf::from(data);
        if dir.is_absolute() {
            candidates.push((dir.join("larp/data"), "Previous runtime (AppData)".into()));
        }
    }
    if let Some(local) = std::env::var_os("LOCALAPPDATA").map(PathBuf::from) {
        candidates.push((local.join("larp").join("data"), "LarpCity (AppData)".into()));
        for entry in fs::read_dir(&local).into_iter().flatten().flatten() {
            let name = entry.file_name().to_string_lossy().to_ascii_lowercase();
            if !(name.contains("larp") || name.contains("americas") || name.contains("gta")) {
                continue;
            }
            for sub in fs::read_dir(entry.path()).into_iter().flatten().flatten() {
                candidates.push((
                    sub.path().join("data"),
                    entry.file_name().to_string_lossy().into_owned(),
                ));
                for deeper in fs::read_dir(sub.path()).into_iter().flatten().flatten() {
                    candidates.push((
                        deeper.path().join("data"),
                        entry.file_name().to_string_lossy().into_owned(),
                    ));
                }
            }
        }
    }
    candidates
}

pub(crate) fn base_dir(
    launcher: &Path,
    fallback: impl FnOnce() -> anyhow::Result<PathBuf>,
) -> anyhow::Result<PathBuf> {
    let portable = launcher.parent().filter(|dir| crate::portable_directory(dir));
    let base = match portable {
        Some(dir) => dir.join(super::legacy_config::STATE_DIR),
        None => fallback()?,
    };
    super::legacy_config::ensure_managed_dir(&base)?;
    Ok(base)
}

pub(crate) fn shader_dir(root: &Path) -> Option<PathBuf> {
    let source_shaders = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../shaders/replace");
    [root.join("shader-replace"), source_shaders]
        .into_iter()
        .find(|p| p.is_dir())
}

pub(crate) use crate::config::validate_path as check_path;

pub(crate) use crate::config::migrate_core_exe as migrate_core;
