// SPDX-License-Identifier: GPL-3.0-or-later
//! Conservative startup seeds, not measured hardware performance claims.
use std::{path::{Path, PathBuf}, process::Command, time::{SystemTime, UNIX_EPOCH}};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Plan {
    pub target: u32,
    pub scale: &'static str,
    pub quality: &'static str,
    pub texture: &'static str,
    pub anisotropy: &'static str,
    pub console: &'static str,
    pub learning: Option<Learning>,
}

pub(crate) fn target(mode: &str) -> Option<u32> {
    match mode {
        "automatic" | "quality" => Some(30),
        "balanced" => Some(45),
        "performance" => Some(60),
        _ => None, // Manual and legacy Adaptive FPS keep their previous semantics.
    }
}

pub(crate) fn seed(mode: &str, vram: Option<u64>, budget: Option<u64>, pixels: Option<u64>) -> Option<Plan> {
    let target = target(mode)?;
    // Budget is a launcher-side hint only; live pressure uses the game's DXGI budget.
    let gib = 1u64 << 30;
    let usable = vram.filter(|n| *n > 0).map(|n| budget.filter(|b| *b > 0).map_or(n, |b| n.min(b)));
    let tier = match usable { Some(n) if n >= 14*gib => 3, Some(n) if n >= 9*gib => 2,
        Some(n) if n >= 6*gib => 1, _ => 0 };
    // Unknown or larger outputs use conservative seeds. A memory tier is not a speed tier.
    let large = pixels.is_none_or(|p| p > 2560*1440);
    let demanding = pixels.is_some_and(|p| p > 1920*1080);
    let index = match (mode, tier) {
        ("quality", 3) => 0, ("automatic" | "quality", 2 | 3) => 1,
        ("automatic" | "quality", 1) => 2,
        ("balanced", 2 | 3) => 2, ("balanced", 1) | ("performance", 2 | 3) => 3,
        _ => 4,
    };
    let index = (index + usize::from(large || (demanding && tier < 2))).min(4);
    let (scale, quality) = [("1.0", "Native"), ("0.77", "Ultra Quality"), ("0.6666666666666666", "Quality"), ("0.58", "Balanced"), ("0.5", "Performance")][index];
    Some(Plan { target, scale, quality, texture: if tier == 0 { "1" } else { "0" },
        anisotropy: if tier >= 2 { "16" } else if tier == 1 { "8" } else { "auto" },
        // Series X changes title pools and rendering behavior; do not infer safety from VRAM alone.
        console: "series-s", learning: None })
}

impl Plan {
    pub(crate) fn apply_env(&self, child: &mut Command) {
        // Use the runtime's initialized-backend selection, not a vendor guess.
        // Keep the title's supported cap separate from the optimization target.
        child.env("LARP_UPSCALER", "auto")
            .env("LARP_UPSCALER_SCALE", self.scale)
            .env("VODKA_AUTO_CONTEXT_SEED", self.scale)
            .env("LARP_TEXTURE_DETAIL", self.texture)
            .env("LARP_FRAME_RATE", "60")
            .env("LARP_FRAME_GENERATION", "off")
            .env("LARP_RR", "off").env("LARP_XESS_FG", "0");
        // A worker experiment compares fixed visual settings, not a concurrent
        // quality search. The ordinary Automatic mode is unchanged.
        if worker_requested() && !self.learning.as_ref().is_some_and(|l| l.worker_mode && l.veto) {
            child.env("VODKA_ADAPTIVE_FPS", "0");
        }
        if let Some(learning) = &self.learning {
            if learning.worker_mode {
                if learning.veto { child.env("VODKA_DEV16_WORKER_SWEEP", "0"); }
                else if let Some((full, selected)) = learning.worker_preferred {
                    child.env("VODKA_WORKER_ADAPTER", &learning.adapter)
                        .env("VODKA_WORKER_FULL", full.to_string())
                        .env("VODKA_WORKER_SELECTED", selected.to_string());
                }
                return;
            }
            if learning.veto { child.env("VODKA_AUTO_REJECT_ADAPTER", &learning.adapter); }
            child.env("VODKA_AUTO_EDGE_ADAPTER", &learning.adapter)
                .env("VODKA_AUTO_REJECT_EDGES", learning.edges.to_string());
            if !learning.veto && let Some(level) = learning.preferred {
                child.env("VODKA_AUTO_LEARN_ADAPTER", &learning.adapter)
                    .env("VODKA_AUTO_LEARN_SEED", self.scale)
                    .env("VODKA_AUTO_LEARN_LEVEL", level.to_string());
            }
        }
    }
}

/// Exact-context history. Repeated stable windows are evidence for a startup
/// candidate, not a guarantee across different scenes. Runtime checks the adapter.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Learning {
    pub adapter: String,
    key: String,
    pub veto: bool,
    pub preferred: Option<usize>,
    pub edges: u32,
    pub worker_mode: bool,
    pub worker_preferred: Option<(usize, usize)>,
    worker_title: Option<crate::settings::Values>,
}
fn worker_requested() -> bool {
    std::env::var("VODKA_DEV16_WORKER_SWEEP").as_deref() == Ok("1")
        && std::env::var_os("LARP_DEFER_LISTS").is_none()
        && std::env::var("VODKA_DEV15_CPU_CALIBRATION").as_deref() != Ok("0")
}
/// Mirror the runtime's bounded candidate set. Never import arbitrary caps.
pub(crate) fn valid_worker_pair(full: usize, selected: usize) -> bool {
    (2..=32).contains(&full) && selected != 0
        && (selected == full || selected == full/2 || selected == full*3/4)
}
const TTL: u64 = 7 * 24 * 3600;
const MAX_RECORDS: usize = 32;
#[derive(Serialize, Deserialize)]
struct Record { key: String, at: u64, rejections: u8, #[serde(default)] successes: Vec<Success>, #[serde(default)] edges: Vec<FailedEdge>, #[serde(default)] worker: Option<WorkerSuccess> }
#[derive(Serialize, Deserialize)]
struct WorkerSuccess { full: usize, selected: usize, at: u64, sessions: u16 }
#[derive(Serialize, Deserialize)]
struct Success { level: usize, at: u64, sessions: u16, mean_fps: f64 }
#[derive(Serialize, Deserialize)]
struct FailedEdge { bit: u8, at: u64, sessions: u16 }
fn valid_edge(bit: u8) -> bool { bit < 25 && (bit/5).abs_diff(bit%5)==1 }
#[derive(Serialize, Deserialize)]
struct History { version: u32, records: Vec<Record> }
impl Default for History { fn default() -> Self { Self { version: 1, records: Vec::new() } } }
fn now() -> u64 { SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs()) }
fn load(path: &Path, at: u64) -> History {
    let mut history: History = std::fs::metadata(path).ok().filter(|m| m.len() <= 64*1024)
        .and_then(|_| std::fs::read(path).ok()).and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
    if history.version != 1 || history.records.len() > MAX_RECORDS { return History::default(); }
    for r in &mut history.records {
        if r.worker.as_ref().is_some_and(|w| !valid_worker_pair(w.full,w.selected) || w.sessions == 0
            || at.checked_sub(w.at).is_none_or(|age| age > TTL)) { r.worker = None; }
        if r.successes.len() > 5 { r.successes.clear(); }
        if r.edges.len() > 8 { r.edges.clear(); }
        r.edges.retain(|e| valid_edge(e.bit) && e.sessions > 0 && at.checked_sub(e.at).is_some_and(|age| age <= TTL));
        r.successes.retain(|s| s.level < 5 && s.sessions > 0 && s.mean_fps.is_finite()
            && (24. ..=120.).contains(&s.mean_fps) && at.checked_sub(s.at).is_some_and(|age| age <= TTL));
    }
    history.records.retain(|r| r.key.len() == 64 && r.key.bytes().all(|b| b.is_ascii_hexdigit())
        && (r.rejections > 0 || !r.successes.is_empty() || !r.edges.is_empty() || r.worker.is_some()) && at.checked_sub(r.at).is_some_and(|age| age <= TTL));
    history
}
fn stamp(path: &Path) -> Option<(u64, u64)> {
    let m = std::fs::metadata(path).ok()?;
    Some((m.len(), m.modified().ok()?.duration_since(UNIX_EPOCH).ok()?.as_secs()))
}
fn mod_stamps(path: &Path) -> Option<Vec<(PathBuf, (u64,u64))>> {
    let read = match std::fs::read_dir(path) {
        Ok(r) => r,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Some(Vec::new()),
        Err(_) => return None,
    };
    let mut files = Vec::new();
    for (i, entry) in read.enumerate() {
        if i >= 256 { return None; }
        let entry = entry.ok()?;
        let kind = entry.file_type().ok()?;
        // Unknown trees/links may change rendering without changing DLL metadata.
        if !kind.is_file() { return None; }
        files.push((entry.path(), stamp(&entry.path())?));
    }
    files.sort_by(|a,b| a.0.cmp(&b.0));
    Some(files)
}
fn history_path(base: &Path) -> PathBuf { base.join("wine-auto-learning.json") }
pub(crate) fn learning(base: &Path, config: &crate::config::Config, hardware: &crate::hardware::Hardware, plan: &Plan, root: &Path, pixels: Option<u64>, changes: &crate::settings::Values) -> Option<Learning> {
    // Environment-only experiments are not part of the saved launch options.
    // The worker sweep has its own history namespace; no quality learning in it.
    let worker_mode = worker_requested();
    if std::env::vars_os().any(|(key,_)| {
        let key = key.to_string_lossy().to_ascii_uppercase();
        (key.starts_with("LARP_") || key.starts_with("VODKA_"))
            && !(worker_mode && key == "VODKA_DEV16_WORKER_SWEEP")
    }) { return None; }
    let adapter = hardware.adapter_identity.clone()?;
    let core = stamp(&config.paths.larp_exe)?;
    let game = stamp(&config.paths.game_dir.join(crate::config::GAME_EXE))?;
    let mods = if config.launch.disable_native_mods { Vec::new() } else {
        let mut files = mod_stamps(&root.join("mods"))?;
        if let Some(extra) = crate::mods::extra_dir(config).ok()? { files.extend(mod_stamps(&extra)?); }
        files
    };
    // No CPU ID, unknown output or development build: do not reuse learning.
    let cpu = hardware.cpu.as_ref()?;
    let pixels = pixels?;
    if env!("VODKA_BUILD_ID") == "dev" { return None; }
    let mut title = crate::settings::load(&config.paths.data_dir).ok()?;
    for (key, value) in changes {
        if value == crate::settings::DEFAULT { title.remove(key); }
        else { title.insert(key.clone(), value.clone()); }
    }
    let bytes = serde_json::to_vec(&(env!("VODKA_BUILD_ID"), &adapter, cpu,
        (hardware.logical_cores, hardware.ram_bytes, hardware.physical_cores, &hardware.efficiency_classes),
        (hardware.refresh_hz, hardware.display_width, hardware.display_height, pixels),
        (plan.scale, plan.target, worker_mode), core, game, mods, config, &title)).ok()?;
    let key = format!("{:x}", Sha256::digest(bytes));
    let at = now();
    let history = load(&history_path(base), at);
    let record = history.records.iter().find(|r| r.key == key);
    let veto = record.is_some_and(|r| r.rejections >= 2);
    let preferred = record.filter(|_| !veto).and_then(|r| r.successes.iter()
        .filter(|s| s.sessions >= 2 && s.mean_fps >= f64::from(plan.target))
        .map(|s| s.level).max());
    let edges = record.map_or(0, |r| r.edges.iter().filter(|e| e.sessions>=2).fold(0u32, |mask,e| mask | (1u32<<e.bit)));
    let worker_preferred = record.filter(|_| worker_mode && !veto).and_then(|r| r.worker.as_ref())
        .filter(|w| w.sessions >= 2).map(|w| (w.full,w.selected));
    Some(Learning { adapter, key, veto, preferred, edges, worker_mode, worker_preferred,
        worker_title: worker_mode.then_some(title) })
}
pub(crate) fn record_rejection(base: &Path, learning: &Learning) -> anyhow::Result<()> {
    record_rejection_count(base, learning, 1)
}
/// A crash during a provisional change is not proof of its cause, but avoid
/// repeating that learned setting immediately on the next launch.
pub(crate) fn record_interrupted(base: &Path, learning: &Learning) -> anyhow::Result<()> {
    record_rejection_count(base, learning, 2)
}
fn record_rejection_count(base: &Path, learning: &Learning, count: u8) -> anyhow::Result<()> {
    let path = history_path(base);
    let at = now();
    let mut history = load(&path, at);
    if let Some(r) = history.records.iter_mut().find(|r| r.key == learning.key) {
        r.rejections = r.rejections.saturating_add(count); r.at = at; r.successes.clear(); r.worker = None;
    } else {
        history.records.push(Record { key: learning.key.clone(), at, rejections: count, successes: Vec::new(), edges: Vec::new(), worker: None });
    }
    history.records.sort_by_key(|r| std::cmp::Reverse(r.at));
    history.records.truncate(MAX_RECORDS);
    crate::settings::atomic_write(&path, &serde_json::to_vec_pretty(&history)?)
}

/// Store at most one conclusive result per clean session. A different winner
/// restarts the evidence count; this is not a permanent hardware verdict.
pub(crate) fn record_worker(base: &Path, learning: &Learning, full: usize, selected: usize) -> anyhow::Result<()> {
    anyhow::ensure!(learning.worker_mode && valid_worker_pair(full,selected), "invalid worker calibration outcome");
    let path = history_path(base); let at = now(); let mut history = load(&path, at);
    let i = if let Some(i) = history.records.iter().position(|r| r.key == learning.key) { i }
        else { history.records.push(Record { key: learning.key.clone(), at, rejections: 0, successes: Vec::new(), edges: Vec::new(), worker: None }); history.records.len()-1 };
    let r = &mut history.records[i];
    if r.rejections >= 2 { return Ok(()); }
    let sessions = r.worker.as_ref().filter(|w| w.full==full && w.selected==selected).map_or(1, |w| w.sessions.saturating_add(1));
    r.at = at; r.worker = Some(WorkerSuccess { full, selected, at, sessions });
    history.records.sort_by_key(|r| std::cmp::Reverse(r.at)); history.records.truncate(MAX_RECORDS);
    crate::settings::atomic_write(&path, &serde_json::to_vec_pretty(&history)?)
}
pub(crate) fn worker_title_matches(learning: &Learning, data: &Path) -> bool {
    learning.worker_title.as_ref().is_some_and(|expected| crate::settings::load(data).is_ok_and(|actual| &actual == expected))
}

/// One stable interval per clean session, never count repeated log lines as sessions.
pub(crate) fn record_outcome(base: &Path, learning: &Learning, stable: Option<(usize,f64)>, edges: u32) -> anyhow::Result<()> {
    anyhow::ensure!(!learning.worker_mode, "worker trials must not update graphics history");
    anyhow::ensure!(stable.is_none_or(|(level,fps)| level < 5 && fps.is_finite() && (24. ..=120.).contains(&fps)), "invalid stable window");
    let path = history_path(base);
    let at = now();
    let mut history = load(&path, at);
    let i = if let Some(i) = history.records.iter().position(|r| r.key == learning.key) { i }
        else { history.records.push(Record { key: learning.key.clone(), at, rejections: 0, successes: Vec::new(), edges: Vec::new(), worker: None }); history.records.len()-1 };
    let r = &mut history.records[i];
    r.at = at;
    if let Some((level,fps)) = stable {
        if let Some(s) = r.successes.iter_mut().find(|s| s.level == level) {
            let n = f64::from(s.sessions);
            s.mean_fps = (s.mean_fps*n + fps)/(n+1.);
            s.sessions = s.sessions.saturating_add(1); s.at = at;
        } else { r.successes.push(Success { level, at, sessions: 1, mean_fps: fps }); }
    }
    for bit in 0u8..25 {
        if valid_edge(bit) && edges & (1u32<<bit)!=0 {
            if let Some(e) = r.edges.iter_mut().find(|e| e.bit==bit) { e.sessions=e.sessions.saturating_add(1); e.at=at; }
            else { r.edges.push(FailedEdge { bit, at, sessions: 1 }); }
        }
    }
    history.records.sort_by_key(|r| std::cmp::Reverse(r.at));
    history.records.truncate(MAX_RECORDS);
    crate::settings::atomic_write(&path, &serde_json::to_vec_pretty(&history)?)
}

#[cfg(test)]
mod tests {
    use super::*;
    const G: u64 = 1<<30;
    #[test]
    fn interrupted_trial_immediately_quarantines_context() {
        let tmp = tempfile::tempdir().unwrap();
        let l = Learning { adapter: "adapter".into(), key: "b".repeat(64), veto: false, preferred: None, edges: 0, worker_mode: false, worker_preferred: None, worker_title: None };
        record_outcome(tmp.path(), &l, Some((2, 35.0)), 0).unwrap();
        record_interrupted(tmp.path(), &l).unwrap();
        let h = load(&history_path(tmp.path()), now());
        assert!(h.records[0].rejections >= 2);
        assert!(h.records[0].successes.is_empty());
    }
    #[test]
    fn negative_learning_is_bounded_and_expires() {
        let tmp = tempfile::tempdir().unwrap();
        let l = Learning { adapter: "adapter".into(), key: "a".repeat(64), veto: false, preferred: None, edges: 0, worker_mode: false, worker_preferred: None, worker_title: None };
        record_rejection(tmp.path(), &l).unwrap();
        record_rejection(tmp.path(), &l).unwrap();
        let path = history_path(tmp.path());
        assert_eq!(load(&path, now()).records[0].rejections, 2);
        assert!(load(&path, now() + TTL + 1).records.is_empty());
        std::fs::write(&path, "broken").unwrap();
        assert!(load(&path, now()).records.is_empty());
    }
    #[test]
    fn stable_windows_are_retained_by_level_and_rejection_invalidates_them() {
        let tmp = tempfile::tempdir().unwrap();
        let l = Learning { adapter: "adapter".into(), key: "b".repeat(64), veto: false, preferred: None, edges: 0, worker_mode: false, worker_preferred: None, worker_title: None };
        record_outcome(tmp.path(), &l, Some((2,32.)), 1<<13).unwrap();
        record_outcome(tmp.path(), &l, Some((2,34.)), 1<<13).unwrap();
        record_outcome(tmp.path(), &l, Some((3,31.)), 0).unwrap();
        let h = load(&history_path(tmp.path()), now());
        assert_eq!(h.records[0].successes[0].sessions,2);
        assert_eq!(h.records[0].successes[0].mean_fps,33.);
        assert_eq!(h.records[0].successes[1].sessions,1);
        assert_eq!(h.records[0].edges[0].sessions,2);
        assert!(record_outcome(tmp.path(), &l, Some((5,40.)), 0).is_err());
        record_rejection(tmp.path(), &l).unwrap();
        assert!(load(&history_path(tmp.path()), now()).records[0].successes.is_empty());
    }
    #[test]
    fn worker_learning_needs_matching_sessions_and_expires() {
        let tmp = tempfile::tempdir().unwrap();
        let l = Learning { adapter: "adapter".into(), key:"c".repeat(64), veto:false, preferred:None, edges:0,
            worker_mode:true, worker_preferred:None, worker_title:None };
        assert!(record_worker(tmp.path(), &l, 8, 0).is_err());
        assert!(record_worker(tmp.path(), &l, 8, 7).is_err());
        record_worker(tmp.path(), &l, 8, 4).unwrap();
        record_worker(tmp.path(), &l, 8, 4).unwrap();
        let h = load(&history_path(tmp.path()), now());
        assert_eq!(h.records[0].worker.as_ref().unwrap().sessions,2);
        record_worker(tmp.path(), &l, 8, 6).unwrap();
        let h = load(&history_path(tmp.path()), now());
        assert_eq!(h.records[0].worker.as_ref().unwrap().sessions,1);
        assert!(h.records[0].successes.is_empty());
        assert!(load(&history_path(tmp.path()), now()+TTL+1).records.is_empty());
        record_interrupted(tmp.path(), &l).unwrap();
        assert!(load(&history_path(tmp.path()), now()).records[0].worker.is_none());
        assert!(record_outcome(tmp.path(), &l, Some((2,40.)),0).is_err());
    }
    #[test]
    fn seeds_are_bounded_and_targets_are_independent_of_cap() {
        assert!(seed("manual", Some(32*G), None, Some(1920*1080)).is_none());
        assert!(seed("adaptive", None, None, None).is_none());
        let a = seed("automatic", Some(8*G), Some(7*G), Some(1920*1080)).unwrap();
        assert_eq!((a.target, a.scale, a.texture, a.console), (30,"0.6666666666666666","0","series-s"));
        let b = seed("balanced", Some(16*G), None, Some(1920*1080)).unwrap();
        assert_eq!((b.target,b.scale), (45,"0.6666666666666666"));
        let c = seed("quality", None, None, None).unwrap();
        assert_eq!((c.scale,c.texture), ("0.5","1"));
        assert_eq!(seed("quality", Some(32*G), Some(4*G), Some(3840*2160)).unwrap().texture,"1");
        let mut command = Command::new("unused");
        b.apply_env(&mut command);
        assert_eq!(command.get_envs().find(|(k,_)| *k == "LARP_FRAME_RATE").unwrap().1.unwrap(), "60");
    }
}
