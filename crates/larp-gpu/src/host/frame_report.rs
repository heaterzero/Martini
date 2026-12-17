//! Sort the existing report in place and reuse storage for the changes
//! between neighboring intervals. Keep this code independent of D3D12.
pub(super) fn sort_for_summary(times: &mut [u32], steps: &mut Vec<u32>) {
    steps.clear();
    steps.extend(times.windows(2).map(|w| w[0].abs_diff(w[1])));
    times.sort_unstable();
    steps.sort_unstable();
}

/// Accumulate on the same present boundaries as the raw interval vector.
/// A missing reading stays visible in the count. Never carry a prior
/// window's minimum forward to fill a gap.
#[derive(Default)]
pub(super) struct Health {
    pub(super) samples: usize,
    pub(super) min_room: Option<i64>,
    pub(super) peak_pressure: u32,
    pub(super) indirect: u64,
    pub(super) warp_enabled: bool,
}

impl Health {
    pub(super) fn sample(&mut self, room: Option<i64>, pressure: u32) {
        self.peak_pressure = self.peak_pressure.max(pressure);
        if let Some(mb) = room {
            self.samples += 1;
            self.min_room = Some(self.min_room.map_or(mb, |v| v.min(mb)));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn budget_window_preserves_gaps_peak_pressure_and_negative_headroom() {
        let mut health = Health::default();
        health.sample(Some(900), 0);
        health.sample(None, 3);
        health.sample(Some(-1), 1);
        health.sample(Some(800), 0);
        health.indirect = 1;
        health.warp_enabled = true;
        let flushed = std::mem::take(&mut health);
        assert!(flushed.warp_enabled);
        assert!(!health.warp_enabled);
        assert_eq!((flushed.samples, flushed.min_room, flushed.peak_pressure, flushed.indirect), (3, Some(-1), 3, 1));
        assert_eq!((health.samples, health.min_room, health.peak_pressure, health.indirect), (0, None, 0, 0));
    }

    #[test]
    fn reuse_preserves_original_neighbor_deltas_and_discards_old_steps() {
        let mut scratch = vec![99; 12];
        let capacity = scratch.capacity();
        let mut times = [33, 16, 16, 50, 20];
        sort_for_summary(&mut times, &mut scratch);
        assert_eq!(times, [16, 16, 20, 33, 50]);
        assert_eq!(scratch, [0, 17, 30, 34]);
        sort_for_summary(&mut [u32::MAX, 0], &mut scratch);
        assert_eq!(scratch, [u32::MAX]);
        assert_eq!(scratch.capacity(), capacity);
        sort_for_summary(&mut [77], &mut scratch);
        assert!(scratch.is_empty());
    }

    #[test]
    fn same_samples_as_the_original_collector() {
        let mut scratch = Vec::new();
        for n in [0, 1, 2, 101, 1200, 3, 99] {
            let mut times: Vec<u32> = (0..n).map(|i| (i * 7919) % 41771).collect();
            let mut expected = times.clone();
            let mut steps: Vec<_> = times.windows(2).map(|w| w[0].abs_diff(w[1])).collect();
            expected.sort_unstable();
            steps.sort_unstable();
            sort_for_summary(&mut times, &mut scratch);
            assert_eq!(times, expected);
            assert_eq!(scratch, steps);
        }
    }
}
