// SPDX-License-Identifier: GPL-3.0-or-later
//! Bounded, opt-in native-frame-time control. No continuous DRS, no FG
//! multiplier, and no changes to the player's saved DLSS selection.
use std::{sync::OnceLock, time::{Duration, Instant}};
static ADAPTER: OnceLock<String> = OnceLock::new();
pub(crate) fn set_adapter_identity(identity: String) {
    println!("wine-auto adapter={identity}");
    let _ = ADAPTER.set(identity);
}
pub(crate) fn persisted_veto() -> bool {
    static VETO: OnceLock<bool> = OnceLock::new();
    *VETO.get_or_init(|| ADAPTER.get().is_some_and(|id| std::env::var("VODKA_AUTO_REJECT_ADAPTER").as_deref() == Ok(id.as_str())))
}

#[derive(Default)]
pub(crate) struct Governor {
    last: Option<Instant>,
    since: Option<Instant>,
    key: u32,
    reduced: bool,
    baseline: Option<(f64, f64)>,
    bad_since: Option<Instant>,
    blocked: bool,
    evidence_sum: (f64, f64, u32),
}

/// Only known title quality presets, one step at most. Do not reinterpret
/// arbitrary user scales or lower Performance/Ultra Performance further.
pub(crate) fn lower(scale: f32) -> Option<f32> {
    [(1.0f32, 0.77f32), (0.77, 2.0 / 3.0), (2.0 / 3.0, 0.58), (0.58, 0.5)]
        .into_iter().find_map(|(base, next)| ((base - scale).abs() < 0.0001).then_some(next))
}

impl Governor {
    /// A dropped draw after a completed change is a reason to abandon this trial.
    pub(crate) fn reject(&mut self, key: u32) {
        self.key = key; self.blocked = true; self.since = None; self.bad_since = None;
    }

    pub(crate) fn rejected(&self) -> bool { self.blocked }

    /// Return a new reduction state only after continuous qualifying evidence.
    /// Busy is the layer's queued-work estimate, not hardware occupancy.
    pub(crate) fn observe(&mut self, now: Instant, key: u32, reduced: bool,
        sample: Option<(f64, f64, f64, f64)>) -> Option<bool> {
        if self.key != key { self.blocked = false; self.baseline = None; }
        if self.key != key || self.reduced != reduced {
            self.key = key;
            self.reduced = reduced;
            self.since = None;
            self.last = None;
            self.bad_since = None;
            self.evidence_sum = (0., 0., 0);
        }
        if self.last.is_some_and(|last| now <= last) { return None; }
        if self.last.is_some_and(|last| now.duration_since(last) > Duration::from_millis(2500)) {
            self.since = None;
            self.bad_since = None;
            self.evidence_sum = (0., 0., 0);
        }
        self.last = Some(now);
        let Some((fps, busy, target, draws)) = sample.filter(|(fps, busy, target, draws)|
            fps.is_finite() && busy.is_finite() && target.is_finite()
                && *fps > 0.0 && (0.0..=100.0).contains(busy) && (24.0..=120.0).contains(target)
                && draws.is_finite() && *draws >= 500.0) else {
            self.since = None; self.bad_since = None; self.evidence_sum = (0., 0., 0);
            return None;
        };
        if self.blocked && !reduced { return None; }
        // Draw count is only a coarse scene-similarity proxy; require sustained
        // regression before reverting and never claim a visual equivalence test.
        if reduced && self.baseline.is_some_and(|(old_fps, old_draws)|
            fps < old_fps * 0.95 && (draws - old_draws).abs() <= old_draws * 0.2) {
            let since = *self.bad_since.get_or_insert(now);
            if now.duration_since(since) >= Duration::from_secs(15) {
                self.reject(key); return Some(false);
            }
        } else { self.bad_since = None; }
        let recovery_fps = if target >= 60.0 { target * 0.95 } else { target * 1.10 };
        let qualifies = if reduced { fps >= recovery_fps && busy <= 75.0 }
                        else { fps < target * 0.98 && busy >= 95.0 };
        if !qualifies { self.since = None; self.evidence_sum = (0., 0., 0); return None; }
        if !reduced {
            self.evidence_sum.0 += fps; self.evidence_sum.1 += draws; self.evidence_sum.2 += 1;
        }
        let since = *self.since.get_or_insert(now);
        let required = Duration::from_secs(if reduced { 60 } else { 15 });
        if now.duration_since(since) < required { return None; }
        if !reduced {
            let (f,d,n) = self.evidence_sum;
            if n > 0 { self.baseline = Some((f / f64::from(n), d / f64::from(n))); }
        }
        self.since = None; self.evidence_sum = (0., 0., 0);
        Some(!reduced)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn known_scales_only_and_one_step() {
        assert_eq!(lower(0.77), Some(2.0 / 3.0));
        assert_eq!(lower(2.0 / 3.0), Some(0.58));
        assert_eq!(lower(0.5), None);
        assert_eq!(lower(0.71), None);
        assert_eq!(lower(f32::NAN), None);
    }
    #[test]
    fn sustained_gpu_limit_then_slow_recovery() {
        let t = Instant::now(); let mut g = Governor::default();
        for i in 0..15 { assert_eq!(g.observe(t + Duration::from_secs(i), 1, false, Some((40., 99., 60., 1000.))), None); }
        assert_eq!(g.observe(t + Duration::from_secs(15), 1, false, Some((40., 99., 60., 1000.))), Some(true));
        for i in 16..76 { assert_eq!(g.observe(t + Duration::from_secs(i), 1, true, Some((60., 70., 60., 1000.))), None); }
        assert_eq!(g.observe(t + Duration::from_secs(76), 1, true, Some((60., 70., 60., 1000.))), Some(false));
    }
    #[test]
    fn thirty_target_and_failed_trial_roll_back() {
        let t = Instant::now(); let mut g = Governor::default();
        for i in 0..15 { assert_eq!(g.observe(t + Duration::from_secs(i), 1, false, Some((28., 99., 30., 1000.))), None); }
        assert_eq!(g.observe(t + Duration::from_secs(15), 1, false, Some((28., 99., 30., 1000.))), Some(true));
        for i in 16..31 { assert_eq!(g.observe(t + Duration::from_secs(i), 1, true, Some((24., 99., 30., 1000.))), None); }
        assert_eq!(g.observe(t + Duration::from_secs(31), 1, true, Some((24., 99., 30., 1000.))), Some(false));
        for i in 32..80 { assert_eq!(g.observe(t + Duration::from_secs(i), 1, false, Some((28., 99., 30., 1000.))), None); }
    }
    #[test]
    fn menus_and_shader_warmup_cannot_create_a_trial() {
        let t = Instant::now(); let mut g = Governor::default();
        for i in 0..100 { assert_eq!(g.observe(t + Duration::from_secs(i), 1, false, Some((15., 99., 30., 100.))), None); }
    }
    #[test]
    fn cpu_limit_missing_data_gaps_and_preference_changes_never_trigger() {
        let t = Instant::now(); let mut g = Governor::default();
        for i in 0..50 { assert_eq!(g.observe(t + Duration::from_secs(i), 1, false, Some((30., 50., 60., 1000.))), None); }
        for i in 50..65 { assert_eq!(g.observe(t + Duration::from_secs(i), 1, false, Some((40., 99., 60., 1000.))), None); }
        assert_eq!(g.observe(t + Duration::from_secs(65), 1, false, None), None);
        assert_eq!(g.observe(t + Duration::from_secs(80), 1, false, Some((40., 99., 60., 1000.))), None);
        assert_eq!(g.observe(t + Duration::from_secs(81), 2, false, Some((40., 99., 60., 1000.))), None);
    }
}
