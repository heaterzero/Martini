//! Command planning for adjacent reads into one GPU readback buffer.
use std::sync::Arc;

/// Emit the same ordered byte copies. Joining requires both source and
/// destination continuity. Callers keep individual pieces for merging and
/// integrity checks after the fence signals.
pub(super) fn record_readbacks<T>(
    pieces: &[(Arc<T>, usize, usize, u64)],
    batch: bool,
    mut record: impl FnMut(&T, usize, u64, usize),
) -> usize {
    if !batch {
        for (source, start, end, target) in pieces {
            record(source, *start, *target, end - start);
        }
        return pieces.len();
    }
    let mut commands = 0;
    for group in pieces.chunk_by(|a, b| {
        Arc::ptr_eq(&a.0, &b.0) && a.2 == b.1 && a.3.checked_add((a.2 - a.1) as u64) == Some(b.3)
    }) {
        let (source, start, _, target) = &group[0];
        record(source, *start, *target, group[group.len() - 1].2 - start);
        commands += 1;
    }
    commands
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn readbacks_require_continuity_on_both_sides() {
        let a = Arc::new(10u8);
        let b = Arc::new(10u8); // Same contents, separate GPU resources.
        let pieces = vec![
            (a.clone(), 3, 11, 30), (a.clone(), 11, 13, 38),
            (a.clone(), 14, 20, 40), (a.clone(), 20, 22, 47),
            (b.clone(), 22, 24, 49), (b.clone(), 20, 24, 51),
            (a.clone(), 24, 26, u64::MAX - 1), (a, 26, 28, 0),
        ];
        let mut commands = Vec::new();
        let count = record_readbacks(&pieces, true, |_, s, d, n| commands.push((s,d,n)));
        assert_eq!(commands, [(3,30,10), (14,40,6), (20,47,2), (22,49,2), (20,51,4), (24,u64::MAX-1,2), (26,0,2)]);
        assert_eq!(count, commands.len());
        assert_eq!(record_readbacks(&pieces, false, |_,_,_,_| {}), pieces.len());
        assert_eq!(record_readbacks::<u8>(&[], true, |_,_,_,_| panic!()), 0);
    }

    #[test]
    fn mixed_readbacks_match_every_byte_including_untouched_gaps() {
        let buffers: Vec<_> = (0..4).map(|k| Arc::new((0..4096).map(|i| ((i*17+k*67)%251) as u8).collect::<Vec<_>>())).collect();
        let mut seed = 141u32;
        let mut random = || { seed = seed.wrapping_mul(1664525).wrapping_add(1013904223); seed >> 8 };
        for _ in 0..512 {
            let (mut index, mut source, mut target) = (0, 7, 1);
            let mut pieces = Vec::new();
            for _ in 0..64 {
                let len = (random() % 21 + 1) as usize;
                match random()%7 {
                    0 => index = random() as usize % buffers.len(),
                    1 => source = random() as usize % 2500,
                    2 => target = random() as usize % 2500,
                    _ => {}
                }
                pieces.push((buffers[index].clone(), source, source + len, target as u64));
                source += len;
                target += len;
            }
            let replay = |batch| {
                let mut dst = vec![0xDA;4096];
                record_readbacks(&pieces, batch, |buf, src, dst_at, n| {
                    let dst_at = dst_at as usize;
                    dst[dst_at..dst_at+n].copy_from_slice(&buf[src..src+n]);
                });
                dst
            };
            assert_eq!(replay(true), replay(false));
        }
    }
}
