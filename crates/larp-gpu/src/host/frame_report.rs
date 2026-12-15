//! Sort the existing report in place and reuse storage for the changes
//! between neighboring intervals. Keep this code independent of D3D12.
pub(super) fn sort_for_summary(times: &mut [u32], steps: &mut Vec<u32>) {
    steps.clear();
    steps.extend(times.windows(2).map(|w| w[0].abs_diff(w[1])));
    times.sort_unstable();
    steps.sort_unstable();
}

#[cfg(test)]
mod tests {
    use super::*;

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
