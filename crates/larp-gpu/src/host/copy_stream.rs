//! Bypass the copy-span planner when uploads are already disjoint.

use super::{CopySpan, copy_spans};

pub(super) struct Upload {
    pub(super) to: usize,
    pub(super) from: usize,
    pub(super) at: u64,
    pub(super) offset: u64,
    pub(super) len: u64,
    pub(super) class: usize,
}

pub(super) enum Plan {
    Direct(usize),
    Interleaved(usize),
    Spans(Vec<CopySpan>),
}

/// The common case is grouped by destination, with increasing offsets.
fn linear(n: usize, upload: &impl Fn(usize) -> Upload) -> bool {
    let mut previous = None;
    for index in 0..n {
        let c = upload(index);
        let Some(end) = c.at.checked_add(c.len) else { return false };
        if c.len == 0 || previous.is_some_and(|(to, end)| c.to < to || (c.to == to && c.at < end)) {
            return false;
        }
        previous = Some((c.to, end));
    }
    true
}

/// Also accept interleaved uploads when each destination is ordered on its
/// own. Keep the number of comparisons per upload bounded.
fn interleaved(n: usize, upload: &impl Fn(usize) -> Upload) -> bool {
    let mut ends = [(0usize, 0u64); 8];
    let mut used = 0;
    for index in 0..n {
        let c = upload(index);
        let Some(end) = c.at.checked_add(c.len) else { return false };
        if c.len == 0 {
            return false;
        }
        if let Some((_, last)) = ends[..used].iter_mut().find(|(to, _)| *to == c.to) {
            if c.at < *last {
                return false;
            }
            *last = end;
        } else {
            if used == ends.len() {
                return false;
            }
            ends[used] = (c.to, end);
            used += 1;
        }
    }
    true
}

pub(super) fn prepare(n: usize, upload: impl Fn(usize) -> Upload) -> Plan {
    // Only the proven-disjoint interleaved case may reorder different
    // destinations. Keep the experiment independently reversible.
    static GROUP: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    let group = *GROUP.get_or_init(|| std::env::var("LARP_DEV12_INTERLEAVED_COPIES")
        .is_ok_and(|v| v.trim() == "1"));
    prepare_with(n, upload, group)
}

fn prepare_with(n: usize, upload: impl Fn(usize) -> Upload, group: bool) -> Plan {
    if linear(n, &upload) {
        Plan::Direct(n)
    } else if n >= 16 && interleaved(n, &upload) {
        if group { Plan::Interleaved(n) } else { Plan::Direct(n) }
    } else {
        Plan::Spans(copy_spans((0..n).map(|i| {
            let c = upload(i);
            (c.to, c.at, c.len)
        })))
    }
}

impl Plan {
    pub(super) fn is_empty(&self) -> bool {
        match self {
            Self::Direct(n) | Self::Interleaved(n) => *n == 0,
            Self::Spans(spans) => spans.is_empty(),
        }
    }

    /// Emit (upload index, destination offset, source offset, length).
    pub(super) fn emit(
        &self,
        upload: impl Fn(usize) -> Upload,
        copy: impl FnMut(usize, u64, u64, u64),
    ) {
        match self {
            Self::Direct(n) => emit((0..*n).map(|i| (i, upload(i))), copy),
            Self::Interleaved(n) => emit_interleaved((0..*n).map(|i| (i, upload(i))), copy),
            Self::Spans(spans) => emit(
                spans.iter().map(|span| {
                    let mut c = upload(span.copy);
                    c.offset += span.from - c.at;
                    c.at = span.from;
                    c.len = span.to - span.from;
                    (span.copy, c)
                }),
                copy,
            ),
        }
    }
}

// Only combine copies with identical source, destination and accounting
// class, and exactly adjacent source AND destination ranges.
fn combine(current: &mut Upload, next: &Upload) -> bool {
    if (current.to, current.from, current.class) == (next.to, next.from, next.class)
        && current.at.checked_add(current.len) == Some(next.at)
        && current.offset.checked_add(current.len) == Some(next.offset)
        && let Some(length) = current.len.checked_add(next.len)
    {
        current.len = length;
        true
    } else { false }
}

fn emit(
    mut uploads: impl Iterator<Item = (usize, Upload)>,
    mut copy: impl FnMut(usize, u64, u64, u64),
) {
    let Some((mut first, mut current)) = uploads.next() else { return };
    for (index, next) in uploads {
        if !combine(&mut current, &next) {
            copy(first, current.at, current.offset, current.len);
            first = index;
            current = next;
        }
    }
    copy(first, current.at, current.offset, current.len);
}

// `interleaved` has proved at most eight ordered, disjoint destinations.
// Sources are immutable staging buffers and destinations are non-aliasing
// (the same contract as copy_spans). No changes across copy_send boundaries.
fn emit_interleaved(
    uploads: impl Iterator<Item = (usize, Upload)>,
    mut copy: impl FnMut(usize, u64, u64, u64),
) {
    let mut pending: [Option<(usize, Upload)>; 8] = std::array::from_fn(|_| None);
    for (index, next) in uploads {
        if let Some(i) = pending.iter().position(|slot| slot.as_ref().is_some_and(|(_, c)| c.to == next.to)) {
            let slot = &mut pending[i];
            let (first, current) = slot.as_mut().expect("occupied destination");
            if !combine(current, &next) {
                copy(*first, current.at, current.offset, current.len);
                *slot = Some((index, next));
            }
        } else if let Some(slot) = pending.iter_mut().find(|slot| slot.is_none()) {
            *slot = Some((index, next));
        } else {
            // Defensive fallback: flush all pending disjoint copies if the
            // input ever exceeds the planner's destination limit.
            for (first, c) in pending.iter_mut().filter_map(Option::take) {
                copy(first, c.at, c.offset, c.len);
            }
            pending[0] = Some((index, next));
        }
    }
    for (first, c) in pending.into_iter().flatten() {
        copy(first, c.at, c.offset, c.len);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn direct_uploads_fold_only_matching_adjacent_ranges() {
        let info = |index| Upload {
            to: 0,
            from: 1,
            at: (index * 4) as u64,
            offset: (index * 4) as u64,
            len: 4,
            class: usize::from(index == 2),
        };
        let plan = prepare_with(3, info, false);
        assert!(matches!(plan, Plan::Direct(3)));
        let mut sent = Vec::new();
        plan.emit(info, |index, at, offset, len| sent.push((index, at, offset, len)));
        assert_eq!(sent, [(0, 0, 0, 8), (2, 8, 8, 4)]);
    }

    #[test]
    fn grouped_copies_preserve_bytes_and_reduce_calls() {
        let info = |i: usize| Upload {
            to: i % 2, from: 10 + i % 2, at: (i / 2 * 4) as u64,
            offset: (i / 2 * 4) as u64, len: 4, class: 0,
        };
        let mut reference = [[None; 32]; 2];
        let mut grouped = [[None; 32]; 2];
        let mut counts = [0; 2];
        for (enabled, image) in [(false, &mut reference), (true, &mut grouped)] {
            let plan = prepare_with(16, info, enabled);
            assert_eq!(matches!(plan, Plan::Interleaved(16)), enabled);
            plan.emit(info, |i, at, offset, len| {
                let c = info(i);
                counts[usize::from(enabled)] += 1;
                for p in 0..len {
                    assert!(image[c.to][(at+p) as usize].replace((c.from, offset+p)).is_none());
                }
            });
        }
        assert_eq!(reference, grouped);
        assert_eq!(counts, [16, 2]);
    }

    #[test]
    fn grouped_copies_do_not_bridge_gaps_or_merge_different_sources_or_classes() {
        let info = |i: usize| Upload {
            to: i % 2, from: 10 + i % 2 + usize::from(i >= 8) * 2,
            at: (i / 2 * 8) as u64, offset: (i / 2 * 8) as u64,
            len: 4, class: usize::from(i >= 4),
        };
        let plan = prepare_with(16, info, true);
        assert!(matches!(plan, Plan::Interleaved(16)));
        let mut emitted = Vec::new();
        plan.emit(info, |i, at, offset, len| emitted.push((i, at, offset, len)));
        emitted.sort_unstable();
        assert_eq!(emitted, (0..16).map(|i| {let c=info(i); (i,c.at,c.offset,c.len)}).collect::<Vec<_>>());
        // More than eight interleaved destinations must retain the general planner.
        let many = |i| Upload { to:i%9, ..info(i) };
        assert!(matches!(prepare_with(18, many, true), Plan::Spans(_)));
    }

    #[test]
    fn interleaved_uploads_need_disjoint_preordered_destinations() {
        let info = |index: usize| Upload {
            to: index % 2,
            from: 2,
            at: (index / 2 * 4) as u64,
            offset: (index * 4) as u64,
            len: 4,
            class: 0,
        };
        assert!(matches!(prepare_with(16, info, false), Plan::Direct(16)));
        let overlapping = |index| {
            let mut c = info(index);
            if index == 14 {
                c.at -= 2;
            }
            c
        };
        let plan = prepare_with(16, overlapping, true);
        assert!(matches!(plan, Plan::Spans(_)));
        let mut sent = Vec::new();
        plan.emit(overlapping, |index, at, offset, len| {
            if index == 12 || index == 14 {
                sent.push((index, at, offset, len));
            }
        });
        assert_eq!(sent, [(12, 24, 48, 2), (14, 26, 56, 4)]);
    }
}
