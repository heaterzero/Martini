//! Split a large immediate title submission at dependency-closed list
//! boundaries so the GPU can run one group while the CPU prepares the next.
//! Each group uses the normal late flight path. The title queue and host
//! submission locks keep the groups ordered across concurrent calls.
//!
//! A cut must keep unknown title writes and setup syncs in the first group.
//! Later preparations must neither change what an earlier preparation
//! reads nor consume writes produced by an earlier group's flight. Duplicate
//! title lists use the original batch so they share their detached recording.
//!
//! `LARP_SEND_AS_PREPARED` defaults to live. Set it to `0` or `off` to disable
//! splitting, or `report` to time proposed cuts in a single submission.
//! `LARP_SEND_AS_PREPARED_PARTS` allows two or three groups. The default three
//! target a quarter, a quarter and a half of the batch's preparation weight.
//! `LARP_SEND_AS_PREPARED_MAX_INFLIGHT=0` restores depth-independent splitting.

use std::cell::RefCell;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
use std::sync::{Mutex, OnceLock};
use std::time::Instant;

use crate::object::This;

const OFF: u8 = 0;
const REPORT: u8 = 1;
const LIVE: u8 = 2;

// VODKA v0.7.7 (6a4f304a): include eight-core/16-thread frame pools in
// the existing small-pool policy. Keep the explicit override for A/B runs.
fn default_weight(frame_threads: usize) -> u64 {
    if frame_threads <= 16 { 512 } else { 256 }
}

/// A call below this weight (steps and 64 KiB units of bytes) is not split.
fn min_weight() -> u64 {
    static MIN: OnceLock<u64> = OnceLock::new();
    *MIN.get_or_init(|| {
        std::env::var("LARP_SEND_AS_PREPARED_MIN_WEIGHT")
            .ok()
            .and_then(|v| v.trim().parse().ok())
            .unwrap_or_else(|| default_weight(crate::host::effective_frame_threads()))
    })
}

// Adapted from VODKA v0.7.7. Queue depth is a planning hint, never a
// completion guarantee. The caller still submits the whole batch normally.
fn max_inflight() -> u64 {
    static LIMIT: OnceLock<u64> = OnceLock::new();
    *LIMIT.get_or_init(|| {
        std::env::var("LARP_SEND_AS_PREPARED_MAX_INFLIGHT")
            .ok()
            .and_then(|s| s.trim().parse().ok())
            .unwrap_or(2)
    })
}

fn keep_whole(sent: u64, limit: u64, completed: impl FnOnce() -> u64) -> bool {
    if limit == 0 || sent < limit {
        return false;
    }
    let done = completed();
    // D3D12 returns UINT64_MAX on device removal. Do not treat it as
    // an empty queue. Normal submission retains its device error handling.
    done == u64::MAX || sent.saturating_sub(done) >= limit
}

/// Boundaries looked at and found not closed, at most, in one call.
const MAX_TRIES: usize = 4;

/// The switch's value, read once.
fn mode() -> u8 {
    static MODE: OnceLock<u8> = OnceLock::new();
    *MODE.get_or_init(|| {
        let m = match std::env::var("LARP_SEND_AS_PREPARED").unwrap_or_default().trim().to_ascii_lowercase().as_str() {
            "0" | "off" => OFF,
            "report" => REPORT,
            _ => LIVE,
        };
        if m != OFF {
            FIRST_FRAME.store(crate::frame::current(), Relaxed);
            tracing::info!(
                mode = name(m),
                parts = parts(),
                min_weight = min_weight(),
                max_inflight = max_inflight(),
                "send as prepared: {}",
                if m == REPORT {
                    "groups planned and timed, behaviour unchanged"
                } else {
                    "each group of a submission goes to the queue once prepared"
                }
            );
        }
        m
    })
}

fn name(m: u8) -> &'static str {
    match m {
        REPORT => "report",
        LIVE => "1",
        _ => "off",
    }
}

/// `LARP_SEND_AS_PREPARED_PARTS`: the most groups a call is split into.
/// Defaults to 2 on <=12T CPUs (cuts extra ExecuteCommandLists overhead while
/// still overlapping GPU work) and 3 on >12T CPUs.
fn parts() -> usize {
    static PARTS: OnceLock<usize> = OnceLock::new();
    *PARTS.get_or_init(|| {
        let default = if crate::host::effective_frame_threads() <= 12 {
            2usize
        } else {
            3usize
        };
        std::env::var("LARP_SEND_AS_PREPARED_PARTS")
            .ok()
            .and_then(|v| v.trim().parse().ok())
            .unwrap_or(default)
            .clamp(2, 3)
    })
}

// The counters, since the start.
const CALLS: usize = 0;
const SMALL: usize = 1;
const SPLIT: usize = 2;
const GROUPS: usize = 3;
const EARLY: usize = 4;
const ADVANCE_US: usize = 5;
const SUBMITS: usize = 6;
const OUTSIDE_US: usize = 7;
const PLAN_US: usize = 8;
// Cut-offs: a boundary where a cut was due and could not be made, by the
// first reason found (in this order).
const CUT_TWICE: usize = 9;
const CUT_RUN: usize = 10;
const CUT_TITLE_WRITE: usize = 11;
const CUT_READ_REFRESH: usize = 12;
const CUT_READ_FILL: usize = 13;
const CUT_READ_HOST: usize = 14;
const CUT_READ_COPY: usize = 15;
const MISSED: usize = 16;
const LATER_BLOCKED: usize = 17;
const UNMATCHED: usize = 18;
const ORDER_BAD: usize = 19;
const DEP_UNSENT: usize = 20;
/// Otherwise splittable calls kept whole for a texture readback.
const CUT_READBACK: usize = 21;
const BUSY: usize = 22;
const N: usize = 23;

static TOTAL: [AtomicU64; N] = [const { AtomicU64::new(0) }; N];
static FIRST_FRAME: AtomicU64 = AtomicU64::new(0);

fn add(i: usize, n: u64) {
    TOTAL[i].fetch_add(n, Relaxed);
}

/// Says a must-be-zero event, the first few times.
fn said(counter: &str, what: std::fmt::Arguments) {
    static SAID: AtomicU64 = AtomicU64::new(0);
    if SAID.fetch_add(1, Relaxed) < 40 {
        tracing::warn!("send as prepared (LARP_SEND_AS_PREPARED={}): {counter}: {what}", name(mode()));
    }
}

fn reason_name(r: usize) -> &'static str {
    match r {
        CUT_TWICE => "a list named twice",
        CUT_RUN => "a later list may write unknown title memory or order the submission across queues",
        CUT_TITLE_WRITE => "a later preparation writes what an earlier list reads",
        CUT_READ_REFRESH => "a later refresh of another copy over what an earlier list's shaders write",
        CUT_READ_FILL => "a later fill reads what an earlier list writes",
        CUT_READ_HOST => "a later read on the CPU of what an earlier list writes",
        CUT_READ_COPY => "a later title buffer copy touches what an earlier list writes",
        _ => "?",
    }
}

// Read kinds of a list's steps.
const K_REFRESH: u8 = 0;
const K_FILL: u8 = 1;
const K_HOST: u8 = 2;
const K_COPY: u8 = 3;

/// What a title list's host lists do at submission, as the checks need it.
#[derive(Default)]
struct Summary {
    weight: u64,
    /// A step that may write title memory anywhere.
    run: bool,
    /// What its steps read: (copy for a refresh, else 0; from; to; kind).
    reads: Vec<(usize, usize, usize, u8)>,
    /// What it writes for later preparation to see: shaders' declared
    /// writes, read-backs, card copies (owner, from, to; owner 0 matches
    /// every copy).
    writes: Vec<(usize, usize, usize)>,
    /// Title memory its buffer copies write (from, to).
    title_writes: Vec<(usize, usize)>,
}

/// Resource keys only, collected across all title lists in the call.
type TextureWrites = smallvec::SmallVec<[usize; 32]>;

/// The summary of `hosts` (one title list's host lists). With `line` (the
/// flights' writes in the air, joined, and by copy), what planning may take
/// to the card is counted among the writes: copies that meet the flights'
/// writes, and the bytes other copies' flights write under a refresh (a
/// refresh followed by card copies closes them as that copy's writes).
fn summary(
    hosts: &[&super::HostList],
    line: Option<(&[(usize, usize)], &[(usize, usize, usize)])>,
    textures: &mut TextureWrites,
) -> Summary {
    use super::Step;
    let mut s = Summary::default();
    for h in hosts {
        let d = h.deferred();
        // HostList::wrote would lock again and clone every host texture.
        textures.extend(d.wrote.keys().copied());
        s.weight += 1;
        for step in &d.copies {
            s.weight += 1;
            match step {
                &Step::Copy(dst, src, len, _) => {
                    s.weight += (len >> 16) as u64;
                    s.reads.push((0, src, src + len, K_COPY));
                    s.reads.push((0, dst, dst + len, K_COPY));
                    s.title_writes.push((dst, dst + len));
                    // A copy may move to the card when it meets a flight.
                    s.writes.push((0, dst, dst + len));
                }
                &Step::Fill(_, src, len, _) => {
                    s.weight += (len >> 16) as u64;
                    s.reads.push((0, src, src + len, K_FILL));
                }
                &Step::HostRead(src, len, _) => s.reads.push((0, src, src + len, K_HOST)),
                Step::Refresh(copy, address, len, _) | Step::Exact(copy, address, len, _) => {
                    let (from, to) = (*address, *address + *len);
                    let mine = std::sync::Arc::as_ptr(copy) as usize;
                    s.reads.push((mine, from, to, K_REFRESH));
                    if matches!(step, Step::Refresh(..))
                        && let Some((w, by)) = line
                        && super::touches_other(w, by, mine, from, to)
                    {
                        // This may update a GPU-visible copy during
                        // preparation, ahead of every list in the group.
                        s.title_writes.push((from, to));
                        for &(o, a, b) in by.iter().filter(|&&(o, a, b)| o != mine && a < to && from < b) {
                            s.writes.push((o, a.max(from), b.min(to)));
                        }
                    }
                }
                Step::GpuWrite(copy, address, len) => {
                    s.writes.push((std::sync::Arc::as_ptr(copy) as usize, *address, *address + *len));
                }
                Step::Run(_) => s.run = true,
                Step::Host(_) => {}
            }
        }
        s.writes.extend(d.writes.iter().map(|&(at, _, len)| (0, at, at.saturating_add(len))));
        for &(_, at, [row, rows, pitch]) in d.backs.iter() {
            if row > 0 && rows > 0 {
                let span = rows.saturating_sub(1).saturating_mul(pitch).saturating_add(row);
                s.writes.push((0, at, at.saturating_add(span)));
            }
        }
    }
    s
}

/// The prefix's writes and reads, joined, for the checks of what follows.
#[derive(Default)]
struct Prefix {
    written: Vec<(usize, usize)>,
    by_copy: Vec<(usize, usize, usize)>,
    read: Vec<(usize, usize)>,
    // Per-plan only: owner identities must never survive a recording lifetime.
    other: OtherWrites,
}

// For each start-sorted prefix retain the two greatest ends belonging to
// distinct owners. Excluding any one owner therefore takes one binary search.
// Equal ends are harmless. Owner zero is a real unknown-writer identity.
#[derive(Default)]
struct OtherWrites {
    entries: Vec<(usize, Option<(usize, usize)>, Option<(usize, usize)>)>,
}
impl OtherWrites {
    fn rebuild(&mut self, ranges: &[(usize, usize, usize)]) {
        self.entries.clear();
        let mut sorted: Vec<_> = ranges.iter().copied().filter(|&(_, a, b)| a < b).collect();
        sorted.sort_unstable_by_key(|&(owner, a, b)| (a, b, owner));
        let mut best: Option<(usize, usize)> = None;
        let mut second: Option<(usize, usize)> = None;
        for (owner, a, b) in sorted {
            if best.is_some_and(|(o, _)| o == owner) {
                if let Some((_, end)) = best { best = Some((owner, end.max(b))); }
            } else if second.is_some_and(|(o, _)| o == owner) {
                if let Some((_, end)) = second { second = Some((owner, end.max(b))); }
            } else if second.is_none_or(|(_, end)| b > end) {
                second = Some((owner, b));
            }
            if second.is_some_and(|(_, end)| best.is_none_or(|(_, top)| end > top)) {
                std::mem::swap(&mut best, &mut second);
            }
            self.entries.push((a, best, second));
        }
    }
    fn overlaps(&self, owner: usize, from: usize, to: usize) -> bool {
        if from >= to { return false; }
        let n = self.entries.partition_point(|e| e.0 < to);
        n.checked_sub(1).and_then(|i| {
            let (_, best, second) = self.entries[i];
            best.filter(|&(o, _)| o != owner).or(second.filter(|&(o, _)| o != owner))
        }).is_some_and(|(_, end)| end > from)
    }
}

static INDEX_DISABLED: AtomicBool = AtomicBool::new(false);
static INDEX_CHECKED: AtomicU64 = AtomicU64::new(0);

fn indexed_mode() -> u8 {
    static MODE: OnceLock<u8> = OnceLock::new();
    if INDEX_DISABLED.load(Relaxed) { return 0; }
    *MODE.get_or_init(|| match std::env::var("VODKA_DEV18_DEP_INDEX").as_deref() {
        Ok("1") => { tracing::warn!("Wine dependency fast mode held; using verification only"); 2 },
        Ok("verify") => 2, _ => 0,
    })
}


impl Prefix {
    fn add_actual_writes(&mut self, more: Vec<(usize, usize, usize)>) {
        self.other.entries.clear();
        super::join_ranges(&mut self.written, more.iter().map(|&(_, a, b)| (a, b)));
        super::join_copy_ranges(&mut self.by_copy, more);
        // This path is diagnostic only. Leave the index invalidated.
    }

    fn take(&mut self, summaries: &[Summary]) {
        self.other.entries.clear();
        let writes = || summaries.iter().flat_map(|s| s.writes.iter().copied());
        super::join_ranges(&mut self.written, writes().map(|(_, a, b)| (a, b)));
        super::join_copy_ranges(&mut self.by_copy, writes());
        if indexed_mode() != 0 && self.by_copy.len() >= 32 {
            self.other.rebuild(&self.by_copy);
        } else {
            self.other.entries.clear();
        }
        super::join_ranges(
            &mut self.read,
            summaries.iter().flat_map(|s| s.reads.iter().map(|&(_, a, b, _)| (a, b))),
        );
    }
}

/// Whether `copy`'s refresh of `[from, to)` meets a write of another copy
/// (owner 0, a read-back or a card copy of unknown copy, is another to every
/// copy: a copy is never at address 0).
fn meets_other(p: &Prefix, copy: usize, from: usize, to: usize) -> bool {
    // Preserve the cheap broad rejection and always return the reference
    // decision in this candidate. Verification may disable itself, never
    // change submission order or resource lifetimes.
    if !super::touches(&p.written, from, to) { return false; }
    if indexed_mode() != 0 && !p.other.entries.is_empty() {
        let fast = p.other.overlaps(copy, from, to);
        let reference = super::touches_other(&p.written, &p.by_copy, copy, from, to);
        let checked = INDEX_CHECKED.fetch_add(1, Relaxed).saturating_add(1);
        if fast != reference && !INDEX_DISABLED.swap(true, Relaxed) {
            tracing::error!(checked, ranges=p.by_copy.len(), fast, reference, "wine dependency index mismatch; disabled for session");
        } else if checked.is_power_of_two() {
            tracing::debug!(checked, "wine dependency index comparisons");
        }
        return reference;
    }
    super::touches_other(&p.written, &p.by_copy, copy, from, to)
}

/// Why `rest` is not closed against the prefix `p`, if it is not.
fn rest_reason(p: &Prefix, rest: &[Summary]) -> Option<usize> {
    if rest.iter().any(|s| s.run) {
        return Some(CUT_RUN);
    }
    if rest.iter().flat_map(|s| s.title_writes.iter()).any(|&(a, b)| super::touches(&p.read, a, b)) {
        return Some(CUT_TITLE_WRITE);
    }
    if p.written.is_empty() {
        return None;
    }
    for s in rest {
        for &(copy, a, b, kind) in &s.reads {
            let hit = match kind {
                K_REFRESH => meets_other(p, copy, a, b),
                _ => super::touches(&p.written, a, b),
            };
            if hit {
                return Some(match kind {
                    K_REFRESH => CUT_READ_REFRESH,
                    K_FILL => CUT_READ_FILL,
                    K_HOST => CUT_READ_HOST,
                    _ => CUT_READ_COPY,
                });
            }
        }
    }
    None
}

#[derive(Debug, PartialEq, Eq)]
enum Cuts {
    /// No usable cut. Leave the original submission path alone.
    Fallback,
    /// A readback vetoed a usable cut. Submit once under the planning lock.
    Whole,
    /// Title-list boundaries [0, .., n].
    Split(Vec<usize>),
}

struct Plan {
    cuts: Cuts,
    hosts: Vec<usize>,
    summaries: Vec<Summary>,
}

/// Fast, usually allocation-free lower-bound weight estimate for `lists` so small
/// submissions (~85%+ of calls) skip `FastSet`, `line()` locking/cloning,
/// and per-list `Summary` heap allocations completely.
fn quick_weight(lists: &[This], threshold: u64) -> u64 {
    use super::Step;
    let mut total = 0u64;
    for &l in lists {
        for h in crate::list::host_lists_of(l) {
            let d = h.deferred();
            total += 1 + d.copies.len() as u64;
            if total >= threshold {
                return total;
            }
            for step in &d.copies {
                match step {
                    &Step::Copy(_, _, len, _) | &Step::Fill(_, _, len, _) => {
                        total += (len >> 16) as u64;
                        if total >= threshold {
                            return total;
                        }
                    }
                    _ => {}
                }
            }
        }
    }
    total
}

/// Plans the cuts of `lists` (the call's lists that run at once).
#[cfg(test)]
fn plan(lists: &[This]) -> Plan {
    plan_with(lists, min_weight())
}

fn plan_with(lists: &[This], threshold: u64) -> Plan {
    let mut seen = super::FastSet::<This>::default();
    if lists.iter().copied().filter(|list| !list.is_null()).any(|list| !seen.insert(list)) {
        add(CUT_TWICE, 1);
        return Plan { cuts: Cuts::Fallback, hosts: Vec::new(), summaries: Vec::new() };
    }
    let hosts: Vec<_> = lists.iter().map(|&l| crate::list::host_lists_of(l)).collect();
    let counts: Vec<usize> = hosts.iter().map(|h| h.len()).collect();
    let (written, by_copy) = {
        let line = super::line();
        (line.written.clone(), line.by_copy.clone())
    };
    let mut textures = TextureWrites::new();
    let sums: Vec<Summary> = lists.iter().zip(&hosts).map(|(&list, hosts)| {
        let mut summary = summary(hosts, Some((&written, &by_copy)), &mut textures);
        // Keep setup syncs in the first group because they order the whole
        // submission behind earlier work on the other queue.
        summary.run |= crate::list::has_setup_sync(list);
        summary
    }).collect();
    // Check at the last planning step under host.submitted, after releasing
    // line and every deferred lock. Never hold the registry across submit.
    let cuts = cut_bounds_with(&sums, parts(), threshold, || {
        crate::copyback::buffers::will_copy(&textures)
    });
    Plan { cuts, hosts: counts, summaries: sums }
}

#[cfg(test)]
fn cut_bounds(sums: &[Summary], groups: usize) -> Vec<usize> {
    match cut_bounds_with(sums, groups, 256, || false) {
        Cuts::Split(bounds) => bounds,
        Cuts::Fallback => vec![0, sums.len()],
        Cuts::Whole => unreachable!(),
    }
}

fn cut_bounds_with(
    sums: &[Summary],
    groups: usize,
    threshold: u64,
    will_copy: impl FnOnce() -> bool,
) -> Cuts {
    let n = sums.len();
    let total: u64 = sums.iter().map(|s| s.weight).sum();
    if total < threshold {
        add(SMALL, 1);
        return Cuts::Fallback;
    }
    // The remaining cut count is also the shift for the next target:
    // one quarter then one half for three groups, just half for two.
    let mut remaining = groups - 1;
    let mut bounds = Vec::with_capacity(groups + 1);
    bounds.push(0);
    let mut weight = 0u64;
    let mut prefix = Prefix::default();
    let mut covered = 0;
    let mut tries = 0;
    for j in 1..n {
        weight += sums[j - 1].weight;
        if remaining == 0 {
            break;
        }
        if weight < total >> remaining {
            continue;
        }
        prefix.take(&sums[covered..j]);
        covered = j;
        match rest_reason(&prefix, &sums[j..]) {
            None => {
                bounds.push(j);
                while remaining != 0 && weight >= total >> remaining {
                    remaining -= 1;
                }
            }
            Some(why) => {
                add(why, 1);
                // Each look scans what follows: a few, then the rest goes
                // as one group.
                tries += 1;
                if tries >= MAX_TRIES {
                    break;
                }
            }
        }
    }
    add(MISSED, remaining as u64);
    // CUWF #1048: the title reads exposure targets without waiting. Keep
    // their copies behind the whole call, as with send-as-prepared off.
    if bounds.len() == 1 {
        return Cuts::Fallback;
    }
    if will_copy() {
        add(CUT_READBACK, 1);
        return Cuts::Whole;
    }
    bounds.push(n);
    Cuts::Split(bounds)
}

/// The call this thread is sending, for the hooks in `Host::submit`.
struct Call {
    mode: u8,
    bounds: Vec<usize>,
    summaries: Vec<Summary>,
    /// Report: where each group's runs end in the one submission.
    run_ends: Vec<usize>,
    /// Live: the group being submitted.
    group: usize,
    /// The last group sent, and the fence value behind it.
    last_sent: Option<(usize, u64)>,
    /// Live: when each group was sent.
    sends: Vec<Instant>,
    /// The submission under way: its start, and each run's preparation's end.
    begun: Option<Instant>,
    prepared: Vec<Instant>,
}

thread_local! {
    static CALL: RefCell<Option<Call>> = const { RefCell::new(None) };
}

/// Clears this thread's call when the send is over, however it ends.
struct Clear;
impl Drop for Clear {
    fn drop(&mut self) {
        CALL.with(|c| *c.borrow_mut() = None);
    }
}

/// One observation per caller acquisition, never per group. This uses
/// elapsed wall time: blocked time and time descheduled can both count.
struct CallerLockTrace {
    threshold_us: u128,
    request_frame: u64,
    lock_wait_us: u64,
    plan_us: u64,
}

fn caller_lock_trace_due(threshold_us: u128, lock_wait_us: u64, plan_us: u64) -> bool {
    threshold_us != 0 && u128::from(lock_wait_us) + u128::from(plan_us) >= threshold_us
}

impl CallerLockTrace {
    fn report(&self, queue: usize, lists: usize, outcome: &'static str) {
        if caller_lock_trace_due(self.threshold_us, self.lock_wait_us, self.plan_us) {
            tracing::info!(
                queue,
                lists,
                request_frame = self.request_frame,
                lock_wait_us = self.lock_wait_us,
                plan_us = self.plan_us,
                outcome,
                "host submission caller lock trace"
            );
        }
    }
}

#[cfg(test)]
mod lock_trace_tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn inherited_wait_is_absent_not_a_measured_zero() {
        let start = Instant::now();
        assert_eq!(super::super::submit_lock_wait_us(true, start, start), None);
        assert_eq!(super::super::submit_lock_wait_us(false, start, start), Some(0));
        assert_eq!(
            super::super::submit_lock_wait_us(false, start, start + Duration::from_millis(12)),
            Some(12_000),
        );
    }

    #[test]
    fn caller_time_includes_wait_and_plan_at_exact_threshold() {
        assert!(!caller_lock_trace_due(0, 12_000, 5_000));
        assert!(!caller_lock_trace_due(10_000, 8_000, 1_999));
        assert!(caller_lock_trace_due(10_000, 8_000, 2_000));
        assert!(caller_lock_trace_due(10_000, 12_000, 0));
        assert!(caller_lock_trace_due(10_000, 0, 10_000));
        assert!(caller_lock_trace_due(u128::from(u64::MAX) + 1, u64::MAX, 1));
    }
}

/// From `crate::queue`'s `submit_cut`, for the lists of a call that run at
/// once, sent ahead ([`super::late`]): `false` with the switch off (the
/// caller sends them as before), else they are sent here.
pub(crate) fn execute(host: &super::Host, lists: &[This], queue: usize) -> bool {
    let m = mode();
    if m == OFF {
        return false;
    }
    line_due();
    add(CALLS, 1);
    if lists.len() < 2 {
        add(SMALL, 1);
        return false;
    }
    let threshold = min_weight();
    if quick_weight(lists, threshold) < threshold {
        add(SMALL, 1);
        return false;
    }
    // Only query a potentially splittable live submission, before taking
    // the submission lock or detaching lists. Never wait on the fence.
    if m == LIVE && keep_whole(host.signalled[queue].load(std::sync::atomic::Ordering::Acquire), max_inflight(), || {
        // SAFETY: the borrowed host owns the live queue's fence.
        unsafe { host.fences[queue].GetCompletedValue() }
    }) {
        add(BUSY, 1);
        return false;
    }
    let trace_threshold = super::host_submit_trace_threshold();
    let trace_frame = (trace_threshold != 0).then(crate::frame::current);
    let planning = Instant::now();
    let mut submitted = Some(host.submitted.lock().unwrap_or_else(|e| e.into_inner()));
    let acquired = trace_frame.map(|_| Instant::now());
    let plan = plan_with(lists, threshold);
    let planned = Instant::now();
    add(PLAN_US, (planned - planning).as_micros() as u64);
    let caller_trace = trace_frame.zip(acquired).map(|(request_frame, acquired)| CallerLockTrace {
        threshold_us: trace_threshold,
        request_frame,
        lock_wait_us: (acquired - planning).as_micros() as u64,
        plan_us: (planned - acquired).as_micros() as u64,
    });
    // Report after releasing the guard. The intervals cover only this
    // acquisition and planner, not detach, later sends, or GPU waits.
    let report_caller = |outcome| {
        if let Some(trace) = &caller_trace {
            trace.report(queue, lists.len(), outcome);
        }
    };
    let bounds = match plan.cuts {
        Cuts::Fallback => {
            drop(submitted);
            report_caller("fallback");
            return false;
        }
        Cuts::Whole => {
            // Returning false here would release both ordering locks. A
            // signal could pass us or another call could take the owed copy.
            let (taken, order) = crate::list::detach(lists);
            drop(host.execute_late_group(taken, order, queue, [0; 2], submitted));
            report_caller("whole");
            return true;
        }
        Cuts::Split(bounds) => bounds,
    };
    let groups = bounds.len() - 1;
    let _clear = Clear;
    if m == REPORT {
        let (taken, order) = crate::list::detach(lists);
        let mut run_ends = Vec::with_capacity(groups);
        let mut at = 0;
        for g in 0..groups {
            at += plan.hosts[bounds[g]..bounds[g + 1]].iter().sum::<usize>();
            run_ends.push(at);
        }
        if at == order.len() && order.iter().enumerate().all(|(i, &o)| i == o) {
            CALL.with(|c| {
                *c.borrow_mut() = Some(Call {
                    mode: m,
                    bounds,
                    summaries: Vec::new(),
                    run_ends,
                    group: 0,
                    last_sent: None,
                    sends: Vec::new(),
                    begun: None,
                    prepared: Vec::new(),
                })
            });
        } else {
            add(UNMATCHED, 1);
        }
        drop(host.execute_late_group(taken, order, queue, [0; 2], submitted));
        report_caller("report");
        return true;
    }
    CALL.with(|c| {
        *c.borrow_mut() = Some(Call {
            mode: m,
            bounds: bounds.clone(),
            summaries: plan.summaries,
            run_ends: Vec::new(),
            group: 0,
            last_sent: None,
            sends: Vec::new(),
            begun: None,
            prepared: Vec::new(),
        })
    });
    for g in 0..groups {
        CALL.with(|c| {
            if let Some(call) = c.borrow_mut().as_mut() {
                call.group = g;
            }
        });
        let (taken, order) = crate::list::detach(&lists[bounds[g]..bounds[g + 1]]);
        submitted = host.execute_late_group(taken, order, queue, [0; 2], submitted);
    }
    drop(submitted);
    report_caller("split");
    let sends = CALL.with(|c| c.borrow_mut().as_mut().map(|call| std::mem::take(&mut call.sends))).unwrap_or_default();
    add(GROUPS, sends.len() as u64);
    if sends.len() > 1 {
        add(SPLIT, 1);
        add(EARLY, (sends.len() - 1) as u64);
        let last = sends[sends.len() - 1];
        let advance: u64 = sends[..sends.len() - 1].iter().map(|&t| last.duration_since(t).as_micros() as u64).sum();
        add(ADVANCE_US, advance);
    }
    true
}

/// `Host::submit`, on entry.
pub(super) fn begin() {
    if mode() == OFF {
        return;
    }
    CALL.with(|c| {
        if let Some(call) = c.borrow_mut().as_mut() {
            call.begun = Some(Instant::now());
            call.prepared.clear();
        }
    });
}

/// `Host::submit`: a run's steps have run.
pub(super) fn prepared() {
    if mode() == OFF {
        return;
    }
    CALL.with(|c| {
        if let Some(call) = c.borrow_mut().as_mut() {
            call.prepared.push(Instant::now());
        }
    });
}

/// `Host::submit`: the submission's preparing waits for flights or settles
/// them (a read of what they write, a step that may write title memory, a
/// stale refresh under their writes, a fill's wait, the card's compare
/// results low). Counted for the later groups of a split call: the cost the
/// checks did not foresee.
pub(super) fn blocked() {
    if mode() != LIVE {
        return;
    }
    CALL.with(|c| {
        if let Some(call) = c.borrow().as_ref()
            && call.group > 0
        {
            add(LATER_BLOCKED, 1);
        }
    });
}

/// `Host::submit`: the group was sent with its fence signalled behind it.
pub(super) fn sent(sent: &super::Sent, runs: usize) {
    if mode() == OFF {
        return;
    }
    let super::Sent { queue, fence, back, backs, closed, .. } = sent;
    CALL.with(|c| {
        let mut c = c.borrow_mut();
        let Some(call) = c.as_mut() else { return };
        let now = Instant::now();
        if let Some(begun) = call.begun.take() {
            let outside = match (call.prepared.first(), call.prepared.last()) {
                (Some(&first), Some(&last)) => first.duration_since(begun) + now.duration_since(last),
                _ => now.duration_since(begun),
            };
            add(SUBMITS, 1);
            add(OUTSIDE_US, outside.as_micros() as u64);
        }
        if call.mode == REPORT {
            let groups = call.run_ends.len();
            add(GROUPS, groups as u64);
            if groups > 1 {
                add(SPLIT, 1);
                add(EARLY, (groups - 1) as u64);
            }
            if call.prepared.len() != runs || call.run_ends.last() != Some(&runs) {
                add(UNMATCHED, 1);
                return;
            }
            let advance: u64 = call.run_ends[..groups - 1]
                .iter()
                .filter(|&&end| end > 0)
                .map(|&end| now.duration_since(call.prepared[end - 1]).as_micros() as u64)
                .sum();
            add(ADVANCE_US, advance);
            return;
        }
        // Live: in order, above the group before.
        let g = call.group;
        if let Some((before, value)) = call.last_sent
            && (g <= before || *fence <= value)
        {
            add(ORDER_BAD, 1);
            said(
                "order_violations",
                format_args!("group {g} sent after group {before} (fence {fence} after {value}) on host queue {queue}"),
            );
        }
        call.last_sent = Some((g, *fence));
        call.sends.push(now);
        let end = call.bounds[g + 1];
        let rest = &call.summaries[end..];
        if rest.is_empty() {
            return;
        }
        // Check against this group's actual write ranges, including
        // the card copies that preparation added.
        let mut p = Prefix::default();
        p.take(&call.summaries[call.bounds[g]..end]);
        let more: Vec<(usize, usize, usize)> = back
            .iter()
            .flat_map(|(s, r)| {
                let o = std::sync::Arc::as_ptr(s) as usize;
                r.iter().map(move |&(a, b)| (o, a, b))
            })
            .chain(backs.iter().map(|&(a, b)| (0, a, b)))
            .chain(super::closed_in_line(closed))
            .collect();
        p.add_actual_writes(more);
        if let Some(why) = rest_reason(&p, rest) {
            add(DEP_UNSENT, 1);
            said("sent_with_unsent_dependency", format_args!("group {g} of {}: {}", call.bounds.len() - 1, reason_name(why)));
        }
        add(PLAN_US, now.elapsed().as_micros() as u64);
    });
}

/// The interval's line every 5 s; called at each call with the switch on.
fn line_due() {
    static LINE_MS: AtomicU64 = AtomicU64::new(0);
    static SHOWN: Mutex<([u64; N], u64, u64)> = Mutex::new(([0; N], 0, 0));
    let now = super::now_ms();
    let last = LINE_MS.load(Relaxed);
    if now < last + 5_000 || LINE_MS.compare_exchange(last, now, Relaxed, Relaxed).is_err() {
        return;
    }
    let total: [u64; N] = std::array::from_fn(|i| TOTAL[i].load(Relaxed));
    let frame = crate::frame::current();
    let (d, frames, secs) = {
        let mut shown = SHOWN.lock().unwrap_or_else(|e| e.into_inner());
        let d: [u64; N] = std::array::from_fn(|i| total[i].saturating_sub(shown.0[i]));
        let since = if shown.2 == 0 { FIRST_FRAME.load(Relaxed) } else { shown.1 };
        let secs = (if shown.2 == 0 { 0 } else { now.saturating_sub(shown.2) }) as f64 / 1e3;
        *shown = (total, frame, now.max(1));
        (d, frame.saturating_sub(since).max(1) as f64, secs)
    };
    say(&d, frames, &format!("last {secs:.0} s"));
}

fn say(d: &[u64; N], frames: f64, when: &str) {
    let per = |n: u64| n as f64 / frames;
    let ms = |us: u64| us as f64 / 1e3 / frames;
    let outside = if d[SUBMITS] == 0 { 0.0 } else { d[OUTSIDE_US] as f64 / 1e3 / d[SUBMITS] as f64 };
    tracing::info!(
        "send as prepared (LARP_SEND_AS_PREPARED={}) {when}: frames={frames:.0} calls={} split_calls={} small_calls={} \
         groups_per_frame={:.2} sent_early_per_frame={:.2} ms_gained_per_frame={:.2} ({}) \
         outside_steps_ms_per_submission={outside:.3} submissions={} plan_check_ms_per_frame={:.3} \
         later_groups_waited_for_flights={} unmatched={}; cut-offs: named_twice={} run={} title_write={} read_refresh={} \
         read_fill={} read_host={} read_copy={} targets_missed={} readback={}; must be zero: order_violations={} \
         sent_with_unsent_dependency={} busy_whole={}",
        name(mode()),
        d[CALLS],
        d[SPLIT],
        d[SMALL],
        per(d[GROUPS]),
        per(d[EARLY]),
        ms(d[ADVANCE_US]),
        if mode() == REPORT {
            "upper bound: planned groups' last list prepared to the send"
        } else {
            "early groups on the queue ahead of their call's last"
        },
        d[SUBMITS],
        ms(d[PLAN_US]),
        d[LATER_BLOCKED],
        d[UNMATCHED],
        d[CUT_TWICE],
        d[CUT_RUN],
        d[CUT_TITLE_WRITE],
        d[CUT_READ_REFRESH],
        d[CUT_READ_FILL],
        d[CUT_READ_HOST],
        d[CUT_READ_COPY],
        d[MISSED],
        d[CUT_READBACK],
        d[ORDER_BAD],
        d[DEP_UNSENT],
        d[BUSY],
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn depth_hint_neither_waits_nor_assumes_fence_progress() {
        assert!(!keep_whole(12, 0, || unreachable!()));
        assert!(!keep_whole(1, 2, || unreachable!()));
        assert!(keep_whole(10, 2, || 8));
        assert!(keep_whole(10, 2, || 0));
        assert!(!keep_whole(10, 2, || 9));
        assert!(!keep_whole(10, 2, || 11));
        assert!(keep_whole(10, 2, || u64::MAX));
    }

    #[test]
    fn weight_uses_the_effective_frame_pool() {
        assert_eq!([8, 12, 13, 16, 17, 32].map(default_weight), [512, 512, 512, 512, 256, 256]);
        let sums = [128, 128].map(|weight| Summary { weight, ..Summary::default() });
        assert_eq!(cut_bounds_with(&sums, 2, default_weight(16), || unreachable!()), Cuts::Fallback);
        assert_eq!(cut_bounds_with(&sums, 2, default_weight(17), || true), Cuts::Whole);
    }

    #[test]
    fn indexed_other_writes_match_linear_oracle() {
        let mut index = OtherWrites::default();
        let mut seed = 123456789u64;
        let mut next = || { seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1); (seed >> 32) as usize };
        for n in [0, 1, 2, 32, 128, 500] {
            for _ in 0..20 {
                let ranges: Vec<_> = (0..n).map(|_| {
                    let a = next() % 512;
                    (next() % 9, a, a + next() % 128)
                }).collect();
                index.rebuild(&ranges);
                for _ in 0..200 {
                    let a = next() % 640; let b = a + next() % 128; let owner = next() % 10;
                    let expected = a < b && ranges.iter().any(|&(o, l, h)| o != owner && l < h && l < b && a < h);
                    assert_eq!(index.overlaps(owner, a, b), expected);
                }
            }
        }
        index.rebuild(&[(1, 0, 100), (1, 1, 110), (2, 20, 80), (0, 40, 90)]);
        assert!(!index.overlaps(1, 90, 110));
        assert!(index.overlaps(1, 89, 110));
        assert!(index.overlaps(2, 100, 110));
        assert!(!index.overlaps(2, 110, 111));
        index.rebuild(&[]);
        assert!(!index.overlaps(0, 0, usize::MAX));
    }

    #[test]
    fn indexed_prefix_matches_reference_during_mutation_and_rebuild() {
        let mut seed = 0x19c0ffee_u64;
        let mut next = || { seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1); (seed >> 32) as usize };
        let mut comparisons = 0;
        for _ in 0..500 {
            let mut p = Prefix::default();
            for step in 0..20 {
                if step % 5 == 0 { p = Prefix::default(); }
                let more: Vec<_> = (0..40).map(|_| {
                    let start = next() % 2048;
                    (next() % 9, start, start + next() % 48)
                }).collect();
                if step % 2 == 0 {
                    p.take(&[Summary { writes: more, ..Summary::default() }]);
                } else {
                    p.add_actual_writes(more);
                    assert!(p.other.entries.is_empty());
                }
                p.other.rebuild(&p.by_copy);
                assert!(!p.other.entries.is_empty());
                for _ in 0..10 {
                    let from = next() % 2100;
                    let to = from + next() % 64;
                    let owner = next() % 10;
                    let expected = super::super::touches_other(&p.written,&p.by_copy,owner,from,to);
                    assert_eq!(p.other.overlaps(owner,from,to),expected,"seed 0x19c0ffee, comparison {comparisons}");
                    let rest = [Summary { reads: vec![(owner,from,to,K_REFRESH)], ..Summary::default() }];
                    assert_eq!(rest_reason(&p,&rest),expected.then_some(CUT_READ_REFRESH));
                    comparisons += 1;
                }
            }
        }
        assert_eq!(comparisons,100_000);
    }

    #[test]
    fn actual_writes_invalidate_prepared_index_before_diagnostic() {
        let mut prefix = Prefix::default();
        prefix.take(&[Summary { writes: (0..32).map(|i| (1, i*10, i*10+5)).collect(), ..Summary::default() }]);
        prefix.other.rebuild(&prefix.by_copy);
        assert!(!prefix.other.overlaps(2, 1004, 1012));
        prefix.add_actual_writes(vec![(0, 1000, 1024)]);
        assert!(prefix.other.entries.is_empty());
        assert!(meets_other(&prefix, 2, 1004, 1012));
    }

    #[test]
    fn only_heavy_batches_are_split_at_title_list_boundaries() {
        let mut lists = [63, 64, 128].map(|weight| Summary { weight, ..Summary::default() });
        assert_eq!(cut_bounds(&lists, 3), [0, 3]);
        lists[0].weight += 1;
        assert_eq!(cut_bounds(&lists, 3), [0, 1, 2, 3]);
        assert_eq!(cut_bounds(&lists, 2), [0, 2, 3]);
    }

    #[test]
    fn readback_cancels_every_cut_but_only_checks_splittable_calls() {
        let lists = [64, 64, 128].map(|weight| Summary { weight, ..Summary::default() });
        for groups in [2, 3] {
            assert_eq!(cut_bounds_with(&lists, groups, 256, || true), Cuts::Whole);
            assert_eq!(cut_bounds_with(&lists, groups, 512, || unreachable!()), Cuts::Fallback);
        }
        let blocked = [128, 128].map(|weight| Summary { weight, run: true, ..Summary::default() });
        assert_eq!(cut_bounds_with(&blocked, 2, 256, || unreachable!()), Cuts::Fallback);
    }

    #[test]
    fn readback_veto_retains_the_submission_instead_of_returning_it_to_the_caller() {
        let lists = [128, 128].map(|weight| Summary { weight, ..Summary::default() });
        assert_eq!(cut_bounds_with(&lists, 2, 256, || false), Cuts::Split(vec![0, 1, 2]));
        assert_eq!(cut_bounds_with(&lists, 2, 256, || true), Cuts::Whole);
        assert_eq!(cut_bounds_with(&lists, 2, 257, || unreachable!()), Cuts::Fallback);
    }

    #[test]
    fn delayed_cut_consumes_all_targets_already_reached() {
        let mut lists = [65, 64, 64, 66].map(|weight| Summary {
            weight,
            ..Summary::default()
        });
        // The first boundary reaches the quarter but a setup sync blocks it.
        // The next reaches half (rounded down), satisfying both targets.
        lists[1].run = true;
        assert_eq!(cut_bounds(&lists, 3), [0, 2, 4]);
        assert_eq!(cut_bounds(&lists, 2), [0, 2, 4]);
        lists[1].run = false;
        assert_eq!(cut_bounds(&lists, 3), [0, 1, 2, 4]);
    }

    #[test]
    fn duplicate_title_lists_keep_their_single_submission() {
        // The duplicate guard returns before the title lists are inspected.
        let list: This = std::ptr::dangling();
        assert_eq!(plan(&[list, list]).cuts, Cuts::Fallback);
    }

    #[test]
    fn rejects_a_cut_with_a_dependency_in_either_direction() {
        let mut prefix = Prefix::default();
        prefix.take(&[Summary {
            reads: vec![(1, 10, 20, K_REFRESH)],
            writes: vec![(1, 30, 40)],
            ..Summary::default()
        }]);
        assert_eq!(rest_reason(&prefix, &[Summary { run: true, ..Summary::default() }]), Some(CUT_RUN));
        let write = Summary { title_writes: vec![(19, 22)], ..Summary::default() };
        assert_eq!(rest_reason(&prefix, &[write]), Some(CUT_TITLE_WRITE));
        for (kind, reason) in [(K_REFRESH, CUT_READ_REFRESH), (K_FILL, CUT_READ_FILL), (K_HOST, CUT_READ_HOST), (K_COPY, CUT_READ_COPY)] {
            let read = Summary { reads: vec![(2, 35, 45, kind)], ..Summary::default() };
            assert_eq!(rest_reason(&prefix, &[read]), Some(reason));
        }
        let read = Summary { reads: vec![(1, 35, 45, K_REFRESH), (0, 40, 50, K_HOST)], ..Summary::default() };
        assert_eq!(rest_reason(&prefix, &[read]), None);
    }
}

