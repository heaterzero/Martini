// SPDX-License-Identifier: GPL-3.0-or-later
//! Bounded, opt-in native-frame-time control. No continuous DRS, no FG
//! multiplier, and no changes to the player's saved DLSS selection.
use std::time::{Duration, Instant};

#[derive(Default)]
pub(crate) struct Governor {
    last: Option<Instant>,
    since: Option<Instant>,
    key: u32,
    reduced: bool,
}

/// Only known title quality presets, one step at most. Do not reinterpret
/// arbitrary user scales or lower Performance/Ultra Performance further.
pub(crate) fn lower(scale: f32) -> Option<f32> {
    [(1.0f32, 0.77f32), (0.77, 2.0 / 3.0), (2.0 / 3.0, 0.58), (0.58, 0.5)]
        .into_iter().find_map(|(base, next)| ((base - scale).abs() < 0.0001).then_some(next))
}

impl Governor {
    /// Return a new reduction state only after continuous qualifying evidence.
    /// Busy is the layer's queued-work estimate, not hardware occupancy.
    pub(crate) fn observe(&mut self, now: Instant, key: u32, reduced: bool,
        sample: Option<(f64, f64, f64)>) -> Option<bool> {
        if self.key != key || self.reduced != reduced {
            self.key = key;
            self.reduced = reduced;
            self.since = None;
            self.last = None;
        }
        if self.last.is_some_and(|last| now <= last) { return None; }
        if self.last.is_some_and(|last| now.duration_since(last) > Duration::from_millis(2500)) {
            self.since = None;
        }
        self.last = Some(now);
        let Some((fps, busy, target)) = sample.filter(|(fps, busy, target)|
            fps.is_finite() && busy.is_finite() && target.is_finite()
                && *fps > 0.0 && (0.0..=100.0).contains(busy) && (24.0..=120.0).contains(target)) else {
            self.since = None;
            return None;
        };
        let qualifies = if reduced { fps >= target * 0.95 && busy <= 75.0 }
                        else { fps < target * 0.85 && busy >= 95.0 };
        if !qualifies { self.since = None; return None; }
        let since = *self.since.get_or_insert(now);
        let required = Duration::from_secs(if reduced { 60 } else { 15 });
        if now.duration_since(since) < required { return None; }
        self.since = None;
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
        for i in 0..15 { assert_eq!(g.observe(t + Duration::from_secs(i), 1, false, Some((40., 99., 60.))), None); }
        assert_eq!(g.observe(t + Duration::from_secs(15), 1, false, Some((40., 99., 60.))), Some(true));
        for i in 16..76 { assert_eq!(g.observe(t + Duration::from_secs(i), 1, true, Some((60., 70., 60.))), None); }
        assert_eq!(g.observe(t + Duration::from_secs(76), 1, true, Some((60., 70., 60.))), Some(false));
    }
    #[test]
    fn cpu_limit_missing_data_gaps_and_preference_changes_never_trigger() {
        let t = Instant::now(); let mut g = Governor::default();
        for i in 0..50 { assert_eq!(g.observe(t + Duration::from_secs(i), 1, false, Some((30., 50., 60.))), None); }
        for i in 50..65 { assert_eq!(g.observe(t + Duration::from_secs(i), 1, false, Some((40., 99., 60.))), None); }
        assert_eq!(g.observe(t + Duration::from_secs(65), 1, false, None), None);
        assert_eq!(g.observe(t + Duration::from_secs(80), 1, false, Some((40., 99., 60.))), None);
        assert_eq!(g.observe(t + Duration::from_secs(81), 2, false, Some((40., 99., 60.))), None);
    }
}
