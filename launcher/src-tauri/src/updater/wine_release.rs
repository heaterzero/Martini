//! Martini-only release notification. No archive download or installation.
use super::{GitHubRelease, SemVer, UpdateInfo, parse_semver};
use anyhow::{Context, Result, ensure};
use std::{io::Read, time::Duration};

/// Public Martini version, separate from the upstream runtime ABI metadata.
pub const VERSION: &str = concat!(env!("CARGO_PKG_VERSION"), "-alpha");
const API: &str = "https://api.github.com/repos/heaterzero/Martini/releases?per_page=100";
const PAGE: &str = "https://github.com/heaterzero/Martini/releases";
const LIMIT: usize = 4 * 1024 * 1024;

// Accept only our documented tag and package convention. No upstream tags,
// drafts, unrecognized channels or arbitrary URL paths can become updates.
fn package(tag: &str) -> Option<(SemVer, String)> {
    let version = tag.strip_prefix('v')?;
    let (core, stage) = version.split_once('-').unwrap_or((version, ""));
    let parts: Vec<_> = core.split('.').collect();
    if parts.len() != 3 || !parts.iter().all(|part| {
        part.parse::<u64>().is_ok_and(|n| n.to_string() == *part)
    }) {
        return None;
    }
    let label = match stage {
        "" if version == core => "",
        "alpha" => "-Alpha",
        "beta" => "-Beta",
        "rc" => "-RC",
        _ => return None,
    };
    Some((parse_semver(version)?, format!("Martini-{core}{label}-Windows-x64.zip")))
}

fn select(releases: &[GitHubRelease], installed: &str) -> Result<UpdateInfo> {
    let current = parse_semver(installed).context("Invalid installed Martini version")?;
    let (release, latest, size) = releases.iter().filter_map(|r| {
        if r.draft { return None; }
        let (version, filename) = package(&r.tag_name)?;
        // GitHub's Latest label may be set on a public alpha. Keep its
        // actual alpha version semantics, regardless of the presentation flag.
        // A stable-looking tag marked as a pre-release is still ambiguous.
        if r.prerelease && version.pre.is_empty() { return None; }
        let find = |name: &str| {
            let mut found = r.assets.iter().filter(|a| a.name == name && a.size > 0);
            let asset = found.next()?;
            if found.next().is_some() { return None; }
            Some(asset.size)
        };
        let size = find(&filename)?;
        find("SHA256SUMS.txt")?;
        Some((r, version, size))
    }).max_by(|a,b| a.1.cmp(&b.1)).context("No eligible Martini Windows release is published")?;
    Ok(UpdateInfo {
        current_version: installed.to_owned(),
        latest_version: release.tag_name[1..].to_owned(),
        update_available: latest > current,
        release_name: release.name.clone().unwrap_or_else(|| release.tag_name.clone()),
        release_url: format!("{PAGE}/tag/{}", release.tag_name),
        notes: release.body.clone().unwrap_or_default(),
        asset_url: None, // Browser review only. Never invoke the inherited installer.
        asset_size: Some(size),
        checksums_url: None,
        source: "GitHub — Martini".to_owned(),
    })
}

pub fn check() -> Result<UpdateInfo> {
    let client = reqwest::blocking::Client::builder()
        .user_agent(format!("Martini-Launcher/{VERSION}"))
        .timeout(Duration::from_secs(15))
        .redirect(reqwest::redirect::Policy::none())
        .build()?;
    let response = client.get(API)
        .header("Accept", "application/vnd.github+json")
        .send().context("Could not check Martini releases on GitHub")?;
    ensure!(response.status().is_success(), "Martini update check returned HTTP {}", response.status());
    let mut body = Vec::new();
    response.take((LIMIT + 1) as u64).read_to_end(&mut body)?;
    ensure!(body.len() <= LIMIT, "Martini release response is too large");
    let releases: Vec<GitHubRelease> = serde_json::from_slice(&body)?;
    select(&releases, VERSION)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn fixture(tag: &str, draft: bool, filename: &str, checksum: bool) -> GitHubRelease {
        let mut assets = vec![json!({"name":filename, "size":123,"browser_download_url":"https://example.invalid/ignored"})];
        if checksum { assets.push(json!({"name":"SHA256SUMS.txt","size":100,"browser_download_url":"https://example.invalid/ignored"})); }
        serde_json::from_value(json!({"tag_name":tag,"draft":draft,"prerelease":tag.contains('-'),"name":tag,"assets":assets})).unwrap()
    }

    #[test]
    fn only_martini_published_archives_with_checksums_count() {
        let releases = [
            fixture("v0.1.0-alpha", false, "Martini-0.1.0-Alpha-Windows-x64.zip", true),
            fixture("v0.2.0-alpha", false, "Martini-0.2.0-Alpha-Windows-x64.zip", true),
            fixture("v9.0.0-alpha", true, "Martini-9.0.0-Alpha-Windows-x64.zip", true),
            fixture("v8.0.0-alpha", false, "vodka-win64.zip", true),
            fixture("v8.1.0-alpha", false, "Wine-8.1.0-Alpha-Windows-x64.zip", true),
            fixture("v7.0.0-alpha", false, "Martini-7.0.0-Alpha-Windows-x64.zip", false),
            fixture("v6.0.0-unsafe", false, "Martini-6.0.0-Unsafe-Windows-x64.zip", true),
        ];
        let info = select(&releases, "0.1.1-alpha").unwrap();
        assert!(info.update_available);
        assert_eq!(info.latest_version, "0.2.0-alpha");
        assert_eq!(info.release_url, format!("{PAGE}/tag/v0.2.0-alpha"));
        assert!(info.asset_url.is_none() && info.checksums_url.is_none());
        assert!(!select(&releases, "0.2.0-alpha").unwrap().update_available);
        assert!(!select(&releases, "0.3.0-alpha").unwrap().update_available);
        assert!(select(&releases[2..], "0.1.1-alpha").is_err());
    }

    #[test]
    fn alpha_marked_latest_is_still_an_eligible_alpha() {
        let mut latest = fixture("v0.3.0-alpha", false, "Martini-0.3.0-Alpha-Windows-x64.zip", true);
        latest.prerelease = false;
        let info = select(&[latest], "0.2.0-alpha").unwrap();
        assert_eq!(info.latest_version, "0.3.0-alpha");
        assert!(info.update_available && info.asset_url.is_none());
    }

    #[test]
    fn stable_versions_sort_above_alpha_and_tags_cannot_escape_the_repo() {
        let releases = [
            fixture("v0.2.0-alpha", false, "Martini-0.2.0-Alpha-Windows-x64.zip", true),
            fixture("v0.2.0", false, "Martini-0.2.0-Windows-x64.zip", true),
        ];
        assert_eq!(select(&releases, "0.2.0-alpha").unwrap().latest_version, "0.2.0");
        for tag in ["v01.2.0-alpha", "v0.2-alpha", "v0.2.0-", "v0.2.0-alpha/../../", "v0.2.0+dev", "v0.2.0-unknown"] {
            assert!(package(tag).is_none(), "{tag}");
        }
    }
}
