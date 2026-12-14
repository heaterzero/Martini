//! Fork-only display policies. Never request another GPU allocation or storage read here.
use std::collections::BTreeSet;
use std::sync::OnceLock;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Mode {
    Off,
    Streaming,
    Strict,
    Balanced,
    Soft,
}

impl Mode {
    pub(crate) fn parse(name: &str) -> Self {
        match name.trim() {
            "streaming" => Self::Streaming,
            "strict" => Self::Strict,
            "balanced" => Self::Balanced,
            "soft" => Self::Soft,
            _ => Self::Off,
        }
    }

    pub(crate) fn enabled(self) -> bool {
        self != Self::Off
    }

    pub(crate) fn strict(self) -> bool {
        self == Self::Strict
    }

    pub(crate) fn guard_history(self) -> bool {
        matches!(self, Self::Balanced | Self::Soft)
    }

    // Limit combined negative sharpening, including any bias from the title.
    // A fixed floor applies consistently even before the upscaler reports a ratio.
    pub(crate) fn bias_floor(self) -> Option<f32> {
        match self {
            Self::Balanced => Some(-0.5),
            Self::Soft => Some(0.0),
            _ => None,
        }
    }
}

pub(crate) fn mode() -> Mode {
    static MODE: OnceLock<Mode> = OnceLock::new();
    *MODE.get_or_init(|| Mode::parse(&std::env::var("VODKA_TEXTURE_STABILITY").unwrap_or_default()))
}

/// An explicit launch choice overrides the texture profile. Auto preserves
/// the original fork's behavior and unknown values fail back to that policy.
fn resolve_switch(raw: &str, default: bool) -> bool {
    match raw.trim() {
        "on" => true,
        "off" => false,
        _ => default,
    }
}

pub(crate) fn history_guard() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| resolve_switch(&std::env::var("VODKA_HISTORY_GUARD").unwrap_or_default(), mode().guard_history()))
}

pub(crate) fn pressure_recovery() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| resolve_switch(&std::env::var("VODKA_PRESSURE_RECOVERY").unwrap_or_default(), mode().enabled()))
}

/// If a recovery would immediately put the texture pool back under pressure,
/// delay restoration slightly. This decision never raises pressure itself.
pub(crate) fn hold_recovery(budget: u64, target: u64, used: u64) -> bool {
    let margin = (budget / 128).min(64 << 20);
    used <= target && target - used < margin
}

/// A BTreeSet has at most one entry per pair. Count only entries inside the
/// requested rectangle, ignoring widened recovery data and unrelated slices.
pub(crate) fn missing(first: u32, end: u32, slices: u32, done: &BTreeSet<(u32, u32)>) -> usize {
    if first >= end || slices == 0 {
        return 0;
    }
    let required = (end - first) as usize * slices as usize;
    if required == 1 {
        return usize::from(!done.contains(&(first, 0)));
    }
    let covered = done
        .range((first, 0)..(end, 0))
        .filter(|&&(_, s)| s < slices)
        .count();
    required - covered
}

/// Level numbers are in title space. An SRV can safely start only at a mip
/// for which all slices and all coarser mips exist. A retained level counts
/// only when a verified source and successful copy plan cover it.
pub(crate) fn usable_tail(
    first: u32,
    end: u32,
    slices: u32,
    new: (u32, u32),
    done: &BTreeSet<(u32, u32)>,
    retained_from: Option<u32>,
) -> Option<u32> {
    if slices == 0 || first >= end {
        return None;
    }
    let mut tail = end;
    for level in (first..end).rev() {
        let available = if (new.0..new.1).contains(&level) {
            // The ordered range counts unique valid slices in one walk,
            // avoiding one tree lookup per array slice.
            done.range((level, 0)..(level, slices)).count() == slices as usize
        } else {
            retained_from.is_some_and(|base| level >= base)
        };
        if !available {
            break;
        }
        tail = level;
    }
    (tail < end).then_some(tail)
}

/// A changed output surface invalidates the upscaler history. A varying
/// input resolution alone is normal for dynamic resolution scaling.
pub(crate) fn output_changed(last: &std::sync::atomic::AtomicU64, size: [u32; 2]) -> bool {
    if size.contains(&0) {
        return false;
    }
    let key = (u64::from(size[0]) << 32) | u64::from(size[1]);
    let previous = last.swap(key, std::sync::atomic::Ordering::Relaxed);
    previous != 0 && previous != key
}

/// A discontinuity invalidates the previous motion transform. A normal pan
/// or smooth field-of-view animation should keep temporal history.
pub(crate) fn camera_cut(
    old_position: [f32; 3],
    position: [f32; 3],
    old_forward: [f32; 3],
    forward: [f32; 3],
) -> bool {
    let mut distance2 = 0.0;
    let mut dot = 0.0;
    let mut old_length2 = 0.0;
    let mut length2 = 0.0;
    for i in 0..3 {
        distance2 += (old_position[i] - position[i]).powi(2);
        dot += old_forward[i] * forward[i];
        old_length2 += old_forward[i] * old_forward[i];
        length2 += forward[i] * forward[i];
    }
    !distance2.is_finite() || !dot.is_finite() || !old_length2.is_finite()
        || !length2.is_finite() || old_length2 <= f32::EPSILON || length2 <= f32::EPSILON
        || distance2 > 64.0 * 64.0 || dot < 0.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn independent_switches_preserve_auto_and_override_both_directions() {
        for default in [true, false] {
            assert_eq!(resolve_switch("auto", default), default);
            assert_eq!(resolve_switch("invalid", default), default);
            assert!(resolve_switch("on", default));
            assert!(!resolve_switch("off", default));
        }
    }

    #[test]
    fn invalid_camera_axes_reset_history() {
        assert!(camera_cut([0.0; 3], [0.0; 3], [0.0; 3], [0.0, 0.0, 1.0]));
        assert!(camera_cut([0.0; 3], [0.0; 3], [0.0, 0.0, 1.0], [f32::INFINITY, 0.0, 1.0]));
    }

    #[test]
    fn stable_modes_leave_streaming_only_bias_untouched() {
        assert!(!Mode::parse("unknown").enabled());
        assert_eq!(Mode::parse("streaming").bias_floor(), None);
        assert_eq!(Mode::parse("balanced").bias_floor(), Some(-0.5));
        assert_eq!(Mode::parse("soft").bias_floor(), Some(0.0));
    }

    #[test]
    fn recovery_margin_never_masquerades_as_a_refusal() {
        let b = 8 << 30;
        let target = b - (256 << 20);
        assert!(hold_recovery(b, target, target - 1));
        assert!(!hold_recovery(b, target, target + 1));
        assert!(!hold_recovery(b, target, target - (64 << 20)));
        assert!(!hold_recovery(0, 0, 0));
    }

    #[test]
    fn every_subset_matches_reference_coverage_and_tail() {
        for mask in 0..4096 {
            let mut set = BTreeSet::from([(9, 2), (0, 99)]);
            for i in 0..12 {
                if mask & (1 << i) != 0 {
                    set.insert((i / 3, i % 3));
                }
            }
            for first in 0..=4 {
                let absent = (first..4)
                    .flat_map(|i| (0..3).map(move |j| (i, j)))
                    .filter(|p| !set.contains(p))
                    .count();
                assert_eq!(missing(first, 4, 3, &set), absent);
                let reference =
                    (first..4).find(|&n| (n..4).all(|l| (0..3).all(|s| set.contains(&(l, s)))));
                assert_eq!(usable_tail(first, 4, 3, (first, 4), &set, None), reference);
            }
        }
    }

    #[test]
    fn strict_keeps_sharpening_and_refuses_only_the_unverified_fallback() {
        let strict = Mode::parse("strict");
        assert!(strict.enabled() && strict.strict());
        assert_eq!(strict.bias_floor(), None);
        assert!(!Mode::Streaming.strict());
        assert!(!Mode::Off.strict());
    }

    #[test]
    fn partial_retained_tail_cannot_fill_a_gap() {
        let set = BTreeSet::from([(0, 0), (1, 0)]);
        assert_eq!(usable_tail(0, 5, 1, (0, 2), &set, Some(3)), Some(3));
        assert_eq!(usable_tail(0, 5, 1, (0, 2), &set, Some(2)), Some(0));
        assert_eq!(usable_tail(0, 5, 1, (0, 2), &set, None), None);
        assert_eq!(usable_tail(3, 5, 1, (3, 3), &set, Some(2)), Some(3));
        assert_eq!(missing(3, 2, 1, &set), 0);
    }

    #[test]
    fn only_real_output_changes_reset_history() {
        let last = std::sync::atomic::AtomicU64::new(0);
        assert!(
            !Mode::Streaming.guard_history()
                && Mode::Soft.guard_history()
                && Mode::Balanced.guard_history()
        );
        assert!(!output_changed(&last, [1920, 1080]));
        assert!(!output_changed(&last, [0, 1080]));
        assert!(!output_changed(&last, [1920, 1080]));
        assert!(output_changed(&last, [2560, 1440]));
        assert!(!output_changed(&last, [2560, 1440]));
    }

    #[test]
    fn stable_camera_survives_motion_but_not_a_cut() {
        let forward = [0.0, 0.0, 1.0];
        assert!(!camera_cut([0.0; 3], [3.0; 3], forward, [0.6, 0.0, 0.8]));
        assert!(camera_cut([0.0; 3], [65.0, 0.0, 0.0], forward, forward));
        assert!(camera_cut([0.0; 3], [0.0; 3], forward, [0.0, 0.0, -1.0]));
        assert!(camera_cut([0.0; 3], [f32::NAN; 3], forward, forward));
    }
}
