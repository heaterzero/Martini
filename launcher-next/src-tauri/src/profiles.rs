// SPDX-License-Identifier: GPL-3.0-or-later
//! Isolated launcher-owned profile drafts. Never opens a game, save or cache path.
use serde::{Deserialize, Serialize};
use std::{
    fs::{self, File},
    io::{self, Read, Write},
    path::Path,
};
use tempfile::NamedTempFile;

const PROFILE_NAME: &str = "profile-v1.json";
const PREVIOUS_NAME: &str = "profile-v1.previous.json";
const MAX_BYTES: usize = 128 * 1024;

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Profile {
    schema: u32,
    paths: Paths,
    graphics: Graphics,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Paths {
    runtime: String,
    game: String,
    data: String,
    cache: String,
    replacements: String,
    mods: String,
    bindings: String,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Graphics {
    console: String,
    resolution: String,
}

fn invalid(message: &'static str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message)
}

fn parse(text: &str) -> io::Result<Profile> {
    if text.len() > MAX_BYTES {
        return Err(invalid("Profile exceeds 128 KiB"));
    }
    let profile: Profile = serde_json::from_str(text).map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
    if profile.schema != 1
        || !matches!(profile.graphics.console.as_str(), "series-s" | "series-x")
        || !matches!(profile.graphics.resolution.as_str(), "auto" | "1920x1080" | "2560x1440" | "3840x2160")
    {
        return Err(invalid("Unsupported profile schema or graphics settings"));
    }
    for path in [
        &profile.paths.runtime, &profile.paths.game, &profile.paths.data, &profile.paths.cache,
        &profile.paths.replacements, &profile.paths.mods, &profile.paths.bindings,
    ] {
        if path.encode_utf16().count() > 32767 || path.chars().any(|c| c as u32 <= 31) {
            return Err(invalid("A profile path is invalid or too long"));
        }
    }
    Ok(profile)
}

pub fn load(dir: &Path) -> io::Result<Option<String>> {
    load_named(dir, PROFILE_NAME)
}

pub fn load_previous(dir: &Path) -> io::Result<Option<String>> {
    load_named(dir, PREVIOUS_NAME)
}

fn load_named(dir: &Path, name: &str) -> io::Result<Option<String>> {
    let target = dir.join(name);
    match fs::symlink_metadata(&target) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e),
        Ok(m) if !m.is_file() || m.len() > MAX_BYTES as u64 => {
            return Err(invalid("Profile is not a regular file or exceeds 128 KiB"));
        }
        Ok(_) => {}
    }
    let mut text = String::new();
    File::open(&target)?.take(MAX_BYTES as u64 + 1).read_to_string(&mut text)?;
    parse(&text)?;
    Ok(Some(text))
}

pub fn save(dir: &Path, text: &str) -> io::Result<()> {
    let validated = parse(text)?;
    // Never replace an existing invalid or unreadable profile automatically.
    let prior = load(dir)?;
    let mut bytes = serde_json::to_vec_pretty(&validated)
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
    bytes.push(b'\n');
    if bytes.len() > MAX_BYTES { return Err(invalid("Profile exceeds 128 KiB")); }
    fs::create_dir_all(dir)?;
    if let Some(prior) = prior {
        if prior.as_bytes() == bytes.as_slice() { return Ok(()); }
        // Do not overwrite an invalid backup or follow a non-regular target.
        load_previous(dir)?;
        write_owned(dir, PREVIOUS_NAME, prior.as_bytes())?;
    }
    write_owned(dir, PROFILE_NAME, &bytes)
}

fn write_owned(dir: &Path, name: &str, bytes: &[u8]) -> io::Result<()> {
    let mut temporary = NamedTempFile::new_in(dir)?;
    temporary.write_all(bytes)?;
    temporary.as_file().sync_all()?;
    temporary.persist(dir.join(name)).map_err(|e| e.error)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn sample(resolution: &str) -> String {
        json!({"schema":1,"paths":{"runtime":"C:\\Martini\\martini.exe","game":"D:\\Game",
            "data":"E:\\Saves","cache":"E:\\Cache","replacements":"","mods":"","bindings":""},
            "graphics":{"console":"series-x","resolution":resolution}}).to_string()
    }

    #[test]
    fn saves_and_replaces_only_its_own_file() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join("launcher-config.json"), "legacy").unwrap();
        assert_eq!(load(dir.path()).unwrap(), None);
        save(dir.path(), &sample("1920x1080")).unwrap();
        save(dir.path(), &sample("3840x2160")).unwrap();
        let profile = parse(&load(dir.path()).unwrap().unwrap()).unwrap();
        assert_eq!(profile.graphics.resolution, "3840x2160");
        assert_eq!(profile.paths.data, "E:\\Saves");
        assert_eq!(fs::read_to_string(dir.path().join("launcher-config.json")).unwrap(), "legacy");
    }

    #[test]
    fn retains_previous_distinct_saved_profile() {
        let dir = tempfile::tempdir().unwrap();
        save(dir.path(), &sample("1920x1080")).unwrap();
        assert_eq!(load_previous(dir.path()).unwrap(), None);
        save(dir.path(), &sample("3840x2160")).unwrap();
        save(dir.path(), &sample("3840x2160")).unwrap();
        let previous = load_previous(dir.path()).unwrap().unwrap();
        assert_eq!(parse(&previous).unwrap().graphics.resolution, "1920x1080");
        assert!(save(dir.path(), "{}").is_err());
        assert_eq!(load_previous(dir.path()).unwrap().unwrap(), previous);
    }

    #[test]
    fn rejects_malformed_profile_without_overwriting_previous_data() {
        let dir = tempfile::tempdir().unwrap();
        save(dir.path(), &sample("1920x1080")).unwrap();
        let previous = load(dir.path()).unwrap().unwrap();
        assert!(save(dir.path(), &sample("bad")).is_err());
        assert!(save(dir.path(), "{}").is_err());
        assert_eq!(load(dir.path()).unwrap().unwrap(), previous);
        fs::write(dir.path().join(PROFILE_NAME), "not JSON").unwrap();
        assert!(save(dir.path(), &sample("1920x1080")).is_err());
        assert_eq!(fs::read_to_string(dir.path().join(PROFILE_NAME)).unwrap(), "not JSON");
    }

    #[test]
    fn rejects_oversized_and_control_character_paths() {
        let mut value: serde_json::Value = serde_json::from_str(&sample("auto")).unwrap();
        value["paths"]["data"] = json!("C:\\data\u{0000}bad");
        assert!(parse(&value.to_string()).is_err());
        assert!(parse(&"x".repeat(MAX_BYTES+1)).is_err());
    }
}
