use super::checks::{free_gb, reg_multi_sz};
use crate::pcsetup::{Check, Facts, Status};
use std::path::Path;
const MEMORY_KEY: &str = r"SYSTEM\CurrentControlSet\Control\Session Manager\Memory Management";
/// How the pagefile is set, from the `PagingFiles` value.
#[derive(Debug, PartialEq)]
pub(crate) enum Pagefile {
    None,
    /// System managed (on some drive, or on all of them).
    Managed,
    /// Combined configured maximum of distinct fixed pagefiles in MB.
    Custom(u64),
}

// Parse sizes from the right so spaces in the path do not affect its identity.
pub(crate) fn fixed_pagefile(entry: &str) -> Option<(&str, u64)> {
    let entry = entry.trim_start_matches(r"\??\");
    if entry.starts_with('?') {
        return None;
    }
    let (prefix, maximum) = entry.rsplit_once(char::is_whitespace)?;
    let maximum = maximum.parse::<u64>().ok()?;
    let prefix = prefix.trim_end();
    let (path, initial) = prefix
        .rsplit_once(char::is_whitespace)
        .and_then(|(path, size)| size.parse::<u64>().ok().map(|n| (path.trim_end(), n)))
        .unwrap_or((prefix, 0));
    (initial != 0 || maximum != 0).then_some((path, maximum))
}

#[cfg(test)]
pub(crate) fn parse_pagefile(data: &str) -> Pagefile {
    parse_pagefile_entries(data.split("\\0"))
}

pub(crate) fn parse_pagefile_entries<'a>(entries: impl Iterator<Item = &'a str>) -> Pagefile {
    let mut limits = std::collections::BTreeMap::new();
    for entry in entries.map(str::trim).filter(|e| !e.is_empty()) {
        let Some((path, maximum)) = fixed_pagefile(entry) else {
            return Pagefile::Managed;
        };
        let limit = limits.entry(path.to_ascii_lowercase()).or_insert(0);
        *limit = maximum.max(*limit);
    }
    if limits.is_empty() {
        Pagefile::None
    } else {
        Pagefile::Custom(limits.into_values().fold(0, u64::saturating_add))
    }
}

pub(crate) fn extract_drive(entry: &str) -> Option<String> {
    let trimmed = entry.trim().trim_start_matches(r"\??\");
    let bytes = trimmed.as_bytes();
    if bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' {
        Some(format!("{}:", (bytes[0] as char).to_ascii_uppercase()))
    } else {
        None
    }
}

/// Drives that have a system-managed pagefile according to `PagingFiles` (and
/// `ExistingPageFiles` when `PagingFiles` uses `?:\pagefile.sys`), falling back
/// to `sys_drive` when no explicit drive letter is present (#236).
#[cfg(test)]
pub(crate) fn managed_pagefile_drives(
    paging_files: &str,
    existing: Option<&str>,
    sys_drive: &str,
) -> Vec<String> {
    managed_drives(paging_files.split("\\0"), existing.into_iter().flat_map(|s| s.split("\\0")), sys_drive)
}

fn managed_drives<'a>(
    paging_files: impl Iterator<Item = &'a str>,
    existing: impl Iterator<Item = &'a str>,
    sys_drive: &str,
) -> Vec<String> {
    let mut drives = Vec::new();
    let mut saw_auto = false;
    for entry in paging_files
        .map(str::trim)
        .filter(|e| !e.is_empty())
    {
        if fixed_pagefile(entry).is_some() {
            continue;
        }
        if entry.trim_start_matches(r"\??\").starts_with('?') {
            saw_auto = true;
        } else if let Some(d) = extract_drive(entry)
            && !drives.contains(&d)
        {
            drives.push(d);
        }
    }
    if saw_auto {
        for entry in existing
            .map(str::trim)
            .filter(|e| !e.is_empty())
        {
            if let Some(d) = extract_drive(entry)
                && !drives.contains(&d)
            {
                drives.push(d);
            }
        }
    }
    if drives.is_empty() {
        drives.push(extract_drive(sys_drive).unwrap_or_else(|| "C:".to_owned()));
    }
    drives
}

pub(crate) fn check_pagefile(facts: &Facts) -> Check {
    pagefile_check(facts, reg_multi_sz(MEMORY_KEY, "PagingFiles"))
}

pub(crate) fn pagefile_check(facts: &Facts, raw: Option<Vec<String>>) -> Check {
    let title = "Windows pagefile";
    let state = raw.as_ref().map(|entries| parse_pagefile_entries(entries.iter().map(String::as_str)));
    let ram_mb = (facts.ram_gb.max(0.0) * 1024.0) as u64;
    let min_commit_mb: u64 = 36 * 1024;
    let wanted_mb = min_commit_mb.saturating_sub(ram_mb).max(16 * 1024);
    let sys_drive = std::env::var("SystemDrive").unwrap_or_else(|_| "C:".into());
    match state {
        Some(Pagefile::Managed) => {
            let existing = reg_multi_sz(MEMORY_KEY, "ExistingPageFiles");
            let drives = managed_drives(
                raw.iter().flatten().map(String::as_str),
                existing.iter().flatten().map(String::as_str),
                &sys_drive,
            );
            let best = drives
                .iter()
                .filter_map(|d| free_gb(Path::new(&format!("{d}\\"))).map(|free| (d.as_str(), free)))
                .max_by(|a, b| a.1.total_cmp(&b.1));
            if let Some((drive, free)) = best
                && free < 20.0
            {
                Check::new(
                    "pagefile",
                    title,
                    Status::Warn,
                    format!(
                        "System managed, but only {free:.1} GB free on {drive} — Windows needs ~20 GB free to grow the pagefile or the game can crash with os error 1455."
                    ),
                )
            } else if best.is_none() {
                Check::new("pagefile", title, Status::Info, "System managed: free space on the pagefile drive could not be checked.")
            } else {
                Check::new("pagefile", title, Status::Ok, "System managed: Windows grows it when the game needs more memory.")
            }
        }
        Some(Pagefile::Custom(mb)) if mb >= wanted_mb => {
            Check::new("pagefile", title, Status::Ok, format!("Custom, up to {} GB.", mb / 1024))
        }
        Some(Pagefile::Custom(mb)) => Check::new(
            "pagefile",
            title,
            Status::Bad,
            format!(
                "Custom and small (up to {} GB; commit limit ~{} GB). The game and shader compiler can crash with os error 1455 / 0xC0000409 when commit runs out.",
                mb / 1024,
                (ram_mb + mb) / 1024
            ),
        )
        .fix("Set to System Managed", true, true),
        Some(Pagefile::None) => Check::new("pagefile", title, Status::Bad, "Turned off. The game needs one: crashes with os error 1455 are likely.")
            .fix("Set to System Managed", true, true),
        None => Check::new("pagefile", title, Status::Info, "Could not be read."),
    }
}
