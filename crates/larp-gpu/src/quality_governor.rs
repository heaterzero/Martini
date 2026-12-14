// SPDX-License-Identifier: GPL-3.0-or-later
//! Optional memory-pressure quality governor. The existing streaming policy
//! remains authoritative. No FPS-only inference, no changes to title settings,
//! render dimensions, population or saved preferences.
use std::time::{Duration, Instant};

const HOT: Duration = Duration::from_secs(12);
const COOL: Duration = Duration::from_secs(45);
const MAX_GAP: Duration = Duration::from_secs(1);

#[derive(Default)]
pub(crate) struct Governor {
    reduced: bool,
    last: Option<(u64, Instant)>,
    streak: Option<Instant>,
}

#[derive(Clone, Copy)]
pub(crate) struct Evidence {
    pub(crate) budget: u64,
    pub(crate) used: u64,
    pub(crate) target: u64,
    pub(crate) pool_milli: u64,
    pub(crate) pressure: u32,
    pub(crate) refused: u64,
}

impl Governor {
    pub(crate) fn observe(&mut self, frame: u64, now: Instant, evidence: Option<Evidence>) -> Option<bool> {
        // A repeated frame, pause, telemetry gap or non-monotonic timestamp
        // must not manufacture sustained pressure or recovery.
        if let Some((old, at)) = self.last {
            if frame <= old || now <= at { return None; }
            if old.checked_add(1) != Some(frame) || now.duration_since(at) > MAX_GAP {
                self.streak = None;
            }
        }
        self.last = Some((frame, now));
        let Some(e) = evidence.filter(|e| e.budget > 0 && e.target > 0 && e.target <= e.budget) else {
            self.streak = None;
            return None;
        };
        // Only the combination of hard card-budget pressure and a full
        // streaming pool justifies degrading near textures ahead of the
        // original emergency policy. Do not react to an FPS dip alone.
        let qualifies = if self.reduced {
            e.refused == 0 && e.pressure == 0 && e.pool_milli < 850
                && e.used <= e.target.saturating_sub(e.budget / 32)
        } else {
            e.used >= e.budget && e.pool_milli >= 900 && e.pressure >= 2
        };
        if !qualifies {
            self.streak = None;
            return None;
        }
        let since = *self.streak.get_or_insert(now);
        let required = if self.reduced { COOL } else { HOT };
        if now.duration_since(since) < required { return None; }
        self.reduced = !self.reduced;
        self.streak = None;
        Some(self.reduced)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const HOT_SAMPLE: Evidence = Evidence { budget: 8000, used: 8100, target: 7750, pool_milli: 950, pressure: 2, refused: 1 };
    const COOL_SAMPLE: Evidence = Evidence { budget: 8000, used: 7000, target: 7750, pool_milli: 700, pressure: 0, refused: 0 };
    fn step(g: &mut Governor, start: Instant, i: u64, e: Option<Evidence>) -> Option<bool> {
        g.observe(i, start + Duration::from_millis(i * 100), e)
    }
    #[test]
    fn one_level_and_slow_recovery() {
        let t = Instant::now(); let mut g = Governor::default();
        for i in 0..120 { assert_eq!(step(&mut g, t, i, Some(HOT_SAMPLE)), None); }
        assert_eq!(step(&mut g, t, 120, Some(HOT_SAMPLE)), Some(true));
        for i in 121..571 { assert_eq!(step(&mut g, t, i, Some(COOL_SAMPLE)), None); }
        assert_eq!(step(&mut g, t, 571, Some(COOL_SAMPLE)), Some(false));
    }
    #[test]
    fn gaps_duplicates_and_invalid_budgets_do_not_create_evidence() {
        let t = Instant::now(); let mut g = Governor::default();
        for i in 0..119 { assert_eq!(step(&mut g, t, i, Some(HOT_SAMPLE)), None); }
        assert_eq!(step(&mut g, t, 500, Some(HOT_SAMPLE)), None);
        assert_eq!(step(&mut g, t, 500, Some(HOT_SAMPLE)), None);
        assert_eq!(step(&mut g, t, 501, None), None);
        assert_eq!(step(&mut g, t, 502, Some(Evidence { budget: 0, ..HOT_SAMPLE })), None);
        assert!(!g.reduced);
    }
    #[test]
    fn gpu_budget_alone_and_pool_alone_are_insufficient() {
        let t = Instant::now(); let mut g = Governor::default();
        for i in 0..300 {
            assert_eq!(step(&mut g, t, i, Some(Evidence { pool_milli: 500, ..HOT_SAMPLE })), None);
        }
        for i in 300..600 {
            assert_eq!(step(&mut g, t, i, Some(Evidence { used: 7000, ..HOT_SAMPLE })), None);
        }
        assert!(!g.reduced);
    }
    #[test]
    fn missing_samples_never_restore_quality() {
        let t = Instant::now(); let mut g = Governor::default();
        for i in 0..=120 { step(&mut g, t, i, Some(HOT_SAMPLE)); }
        for i in 121..1000 { assert_eq!(step(&mut g, t, i, None), None); }
        assert!(g.reduced);
    }
}
