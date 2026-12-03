//! DirectStorage numbers for the stall watchdog: how many requests wait and
//! run, how long they waited and took, and how long title threads waited for
//! room in a queue. Fed by [`crate::modules::dstorage`]; read lock-free.
//!
//! Everything here is atomics: the scheduler's lock is never taken to read
//! them, so the watchdog may read them at any time, also while another
//! thread is suspended. Times are on the GPU side's shared clock
//! (`victory_gpu::now_us`), kept as stamps of it plus one, so that 0 means
//! "never". Waits and latencies go into histograms of power-of-two buckets
//! of microseconds, whose 50th and 99th percentiles are read as the top of
//! their bucket (never above the longest, which is exact).
#![cfg_attr(not(windows), allow(dead_code))]

use std::sync::atomic::{AtomicI64, AtomicU64, Ordering};

use victory_gpu::activity::{self, Activity};

/// Since the last call of [`storage_window`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct StorageWindow {
    /// Requests a worker finished (read, unpacked and written), failed ones
    /// included.
    pub completed: u64,
    /// Bytes those requests delivered (the failed ones' not counted).
    pub bytes: u64,
    /// From submit to a worker taking the request: p50, p99, longest (µs).
    pub queue_wait_us: [u64; 3],
    /// From submit to the status written: p50, p99, longest (µs), of the
    /// status entries written (what the title polls).
    pub latency_us: [u64; 3],
    /// Title threads that found a queue full and waited for room (counted
    /// when the wait ends).
    pub lane_full_waits: u64,
    /// Their time waiting (µs).
    pub lane_full_wait_us: u64,
}

/// The window's numbers, set back to zero. One reader only (the watchdog).
pub fn storage_window() -> StorageWindow {
    STATS.window()
}

/// Requests submitted and not yet taken by a worker, and requests running.
pub fn storage_depth() -> (u64, u64) {
    STATS.depth()
}

/// How long the oldest running request has been running (µs); 0 when none.
pub fn storage_oldest_us() -> u64 {
    STATS.oldest_at(stamp())
}

/// The numbers of the scheduler the title's queues run on.
pub(crate) static STATS: Stats = Stats::new();

/// The shared clock plus one: 0 is "never".
#[cfg(windows)]
pub(crate) fn stamp() -> u64 {
    victory_gpu::now_us() + 1
}

#[cfg(not(windows))]
pub(crate) fn stamp() -> u64 {
    static EPOCH: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
    EPOCH.get_or_init(std::time::Instant::now).elapsed().as_micros() as u64 + 1
}

/// Power-of-two buckets: bucket 0 holds 0 µs, bucket `b` holds
/// `2^(b-1) ..= 2^b - 1` µs, the last one everything from `2^38` µs (three
/// days) on.
const BUCKETS: usize = 40;

/// Workers whose running request is kept for [`storage_oldest_us`]; a
/// worker numbered past them is not seen there (only more than 128 are).
const RUNNING: usize = 128;

/// A histogram of microseconds, filled from any thread, taken by one.
pub(crate) struct Histogram {
    counts: [AtomicU64; BUCKETS],
    longest: AtomicU64,
}

impl Histogram {
    pub(crate) const fn new() -> Self {
        Histogram { counts: [const { AtomicU64::new(0) }; BUCKETS], longest: AtomicU64::new(0) }
    }

    /// The bucket of `us`.
    fn bucket(us: u64) -> usize {
        ((u64::BITS - us.leading_zeros()) as usize).min(BUCKETS - 1)
    }

    /// The least and the most bucket `b` holds.
    fn bounds(b: usize) -> (u64, u64) {
        match b {
            0 => (0, 0),
            _ if b == BUCKETS - 1 => (1 << (b - 1), u64::MAX),
            _ => (1 << (b - 1), (1 << b) - 1),
        }
    }

    pub(crate) fn add(&self, us: u64) {
        self.counts[Self::bucket(us)].fetch_add(1, Ordering::Relaxed);
        self.longest.fetch_max(us, Ordering::Relaxed);
    }

    /// p50, p99 and the longest since the last call; set back to zero.
    pub(crate) fn take(&self) -> [u64; 3] {
        let longest = self.longest.swap(0, Ordering::Relaxed);
        let counts: [u64; BUCKETS] = std::array::from_fn(|b| self.counts[b].swap(0, Ordering::Relaxed));
        [percentile(&counts, longest, 500), percentile(&counts, longest, 990), longest]
    }
}

/// The value `per_mille` of the samples in `counts` are at or below: the top
/// of the bucket the sample of that rank is in, but not above `longest`
/// (nor below the bucket). 0 without samples.
fn percentile(counts: &[u64; BUCKETS], longest: u64, per_mille: u64) -> u64 {
    let total: u64 = counts.iter().sum();
    if total == 0 {
        return 0;
    }
    let rank = ((u128::from(total) * u128::from(per_mille)).div_ceil(1000) as u64).max(1);
    let mut seen = 0;
    for (b, &n) in counts.iter().enumerate() {
        seen += n;
        if seen >= rank {
            let (least, most) = Histogram::bounds(b);
            return most.min(longest.max(least));
        }
    }
    longest
}

/// The numbers: depth, the window's counts and histograms, and since when
/// each worker runs its request.
pub(crate) struct Stats {
    /// Submitted, not yet taken by a worker.
    waiting: AtomicI64,
    /// Taken by a worker, not yet finished.
    running: AtomicI64,
    completed: AtomicU64,
    bytes: AtomicU64,
    queue_wait: Histogram,
    latency: Histogram,
    lane_full_waits: AtomicU64,
    lane_full_wait_us: AtomicU64,
    /// By worker: since when it runs its request (a stamp; 0: none).
    since: [AtomicU64; RUNNING],
}

impl Stats {
    pub(crate) const fn new() -> Self {
        Stats {
            waiting: AtomicI64::new(0),
            running: AtomicI64::new(0),
            completed: AtomicU64::new(0),
            bytes: AtomicU64::new(0),
            queue_wait: Histogram::new(),
            latency: Histogram::new(),
            lane_full_waits: AtomicU64::new(0),
            lane_full_wait_us: AtomicU64::new(0),
            since: [const { AtomicU64::new(0) }; RUNNING],
        }
    }

    /// `reads` requests were submitted.
    pub(crate) fn submitted(&self, reads: usize) {
        self.waiting.fetch_add(reads as i64, Ordering::Relaxed);
    }

    /// `reads` submitted requests were dropped before a worker took them
    /// (their queue was closed).
    pub(crate) fn dropped(&self, reads: usize) {
        self.waiting.fetch_sub(reads as i64, Ordering::Relaxed);
    }

    /// A worker took a submitted request. (Counted running first: a reader
    /// in between sees it twice, never not at all.)
    pub(crate) fn taken(&self) {
        self.running.fetch_add(1, Ordering::Relaxed);
        self.waiting.fetch_sub(1, Ordering::Relaxed);
    }

    /// A worker finished a request; `bytes` it delivered (`None`: it failed).
    pub(crate) fn finished(&self, bytes: Option<u64>) {
        self.running.fetch_sub(1, Ordering::Relaxed);
        self.completed.fetch_add(1, Ordering::Relaxed);
        if let Some(bytes) = bytes {
            self.bytes.fetch_add(bytes, Ordering::Relaxed);
        }
    }

    /// A status entry submitted at stamp `submitted` (0: unknown) is written
    /// at stamp `now`.
    pub(crate) fn written(&self, submitted: u64, now: u64) {
        if submitted != 0 {
            self.latency.add(now.saturating_sub(submitted));
        }
    }

    /// Worker number `worker` begins a request submitted at stamp
    /// `submitted` (0: unknown): its wait is counted, and it is running
    /// until the guard is dropped.
    pub(crate) fn running(&self, worker: usize, submitted: u64) -> Running<'_> {
        self.running_at(worker, submitted, stamp())
    }

    fn running_at(&self, worker: usize, submitted: u64, now: u64) -> Running<'_> {
        if submitted != 0 {
            self.queue_wait.add(now.saturating_sub(submitted));
        }
        let slot = self.since.get(worker).map(|since| {
            since.store(now, Ordering::Relaxed);
            worker
        });
        Running { stats: self, slot }
    }

    /// A title thread waits for room in a full queue until the guard is
    /// dropped; the thread is labelled [`Activity::StorageLaneFull`] meanwhile.
    pub(crate) fn lane_full(&self) -> LaneFull<'_> {
        LaneFull { stats: self, since: stamp(), _label: activity::enter(Activity::StorageLaneFull) }
    }

    pub(crate) fn window(&self) -> StorageWindow {
        StorageWindow {
            completed: self.completed.swap(0, Ordering::Relaxed),
            bytes: self.bytes.swap(0, Ordering::Relaxed),
            queue_wait_us: self.queue_wait.take(),
            latency_us: self.latency.take(),
            lane_full_waits: self.lane_full_waits.swap(0, Ordering::Relaxed),
            lane_full_wait_us: self.lane_full_wait_us.swap(0, Ordering::Relaxed),
        }
    }

    pub(crate) fn depth(&self) -> (u64, u64) {
        let count = |n: &AtomicI64| n.load(Ordering::Relaxed).max(0) as u64;
        (count(&self.waiting), count(&self.running))
    }

    /// The oldest running request's age at stamp `now` (µs, at least 1); 0
    /// when none runs.
    fn oldest_at(&self, now: u64) -> u64 {
        self.since
            .iter()
            .map(|since| since.load(Ordering::Relaxed))
            .filter(|&since| since != 0)
            .min()
            .map_or(0, |since| now.saturating_sub(since).max(1))
    }
}

/// A worker's request running ([`Stats::running`]).
pub(crate) struct Running<'a> {
    stats: &'a Stats,
    slot: Option<usize>,
}

impl Drop for Running<'_> {
    fn drop(&mut self) {
        if let Some(slot) = self.slot {
            self.stats.since[slot].store(0, Ordering::Relaxed);
        }
    }
}

/// A title thread waiting for room in a full queue ([`Stats::lane_full`]).
pub(crate) struct LaneFull<'a> {
    stats: &'a Stats,
    since: u64,
    _label: activity::Scope,
}

impl Drop for LaneFull<'_> {
    fn drop(&mut self) {
        let waited = stamp().saturating_sub(self.since);
        self.stats.lane_full_waits.fetch_add(1, Ordering::Relaxed);
        self.stats.lane_full_wait_us.fetch_add(waited, Ordering::Relaxed);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn microseconds_go_into_power_of_two_buckets() {
        let b = Histogram::bucket;
        assert_eq!([b(0), b(1), b(2), b(3), b(4), b(7), b(8)], [0, 1, 2, 2, 3, 3, 4]);
        assert_eq!((b(1023), b(1024)), (10, 11));
        assert_eq!((b(1 << 38), b(u64::MAX)), (BUCKETS - 1, BUCKETS - 1));
        // Every value is within the bounds of its bucket.
        for us in [0, 1, 5, 999, 1_000_000, 123_456_789, 1 << 40, u64::MAX] {
            let (least, most) = Histogram::bounds(b(us));
            assert!(least <= us && us <= most, "{us}: {least}..={most}");
        }
    }

    #[test]
    fn percentiles_are_their_buckets_top_but_never_past_the_longest() {
        let h = Histogram::new();
        assert_eq!(h.take(), [0, 0, 0], "nothing yet");
        // 98 short waits (bucket 8..=15) and two long ones (4096..=8191).
        for _ in 0..98 {
            h.add(10);
        }
        h.add(5000);
        h.add(4500);
        assert_eq!(h.take(), [15, 5000, 5000]);
        // Taken: back to zero.
        assert_eq!(h.take(), [0, 0, 0]);
        // One sample is its own every percentile.
        h.add(3);
        assert_eq!(h.take(), [3, 3, 3]);
        h.add(0);
        assert_eq!(h.take(), [0, 0, 0]);
        // Half of them at or under 1 µs: p50 is 1; p99 is the top one.
        for us in [1, 1, 1, 1, 1, 200, 300, 400, 500, 600] {
            h.add(us);
        }
        assert_eq!(h.take(), [1, 600, 600]);
    }

    #[test]
    fn a_percentile_ranks_by_rounding_up() {
        let mut counts = [0; BUCKETS];
        counts[Histogram::bucket(10)] = 1;
        counts[Histogram::bucket(100)] = 1;
        // Of two samples the 50th percentile is the first, the 99th the second.
        assert_eq!(percentile(&counts, 100, 500), 15);
        assert_eq!(percentile(&counts, 100, 990), 100);
        // A longest below the bucket (taken while a sample was being added)
        // still gives a value of the bucket.
        assert_eq!(percentile(&counts, 50, 990), 64);
    }

    #[test]
    fn the_depth_follows_requests_from_submit_to_finish() {
        let s = Stats::new();
        s.submitted(3);
        assert_eq!(s.depth(), (3, 0));
        s.taken();
        s.taken();
        assert_eq!(s.depth(), (1, 2));
        s.finished(Some(4096));
        assert_eq!(s.depth(), (1, 1));
        // The queue closes: what was not taken is dropped.
        s.dropped(1);
        assert_eq!(s.depth(), (0, 1));
        s.finished(None);
        assert_eq!(s.depth(), (0, 0));
        let w = s.window();
        assert_eq!((w.completed, w.bytes), (2, 4096), "a failed request delivers nothing");
        assert_eq!(s.window(), StorageWindow::default(), "taken: back to zero");
        // Never read below zero.
        s.finished(None);
        assert_eq!(s.depth(), (0, 0));
    }

    #[test]
    fn waits_are_counted_from_the_submit() {
        let s = Stats::new();
        let submitted = 1_000;
        drop(s.running_at(0, submitted, submitted + 250));
        drop(s.running_at(1, 0, 5_000)); // not stamped: not counted
        s.written(submitted, submitted + 9_000);
        s.written(0, 7);
        let w = s.window();
        assert_eq!(w.queue_wait_us, [250, 250, 250]);
        assert_eq!(w.latency_us, [9_000, 9_000, 9_000]);
    }

    #[test]
    fn the_oldest_running_request_is_the_earliest_begun() {
        let s = Stats::new();
        assert_eq!(s.oldest_at(1_000), 0, "none running");
        let first = s.running_at(3, 0, 100);
        let second = s.running_at(7, 0, 400);
        assert_eq!(s.oldest_at(1_000), 900);
        drop(first);
        assert_eq!(s.oldest_at(1_000), 600);
        // Begun this very microsecond: running, so not 0.
        assert_eq!(s.oldest_at(400), 1);
        drop(second);
        assert_eq!(s.oldest_at(1_000), 0);
        // A worker past the kept ones runs unseen, and is no trouble.
        drop(s.running_at(RUNNING + 5, 0, 10));
        assert_eq!(s.oldest_at(1_000), 0);
    }

    #[cfg(windows)]
    #[test]
    fn a_wait_for_room_is_counted_and_labels_the_thread() {
        let s = Stats::new();
        // SAFETY: a plain query.
        let tid = unsafe { windows_sys::Win32::System::Threading::GetCurrentThreadId() };
        let label = || {
            let mut slots = [activity::Slot::default(); activity::SLOTS];
            let n = activity::read(&mut slots);
            slots[..n].iter().find(|slot| slot.tid == tid).map_or(Activity::None, |slot| Activity::from_u8(slot.activity))
        };
        {
            let _waiting = s.lane_full();
            assert_eq!(label(), Activity::StorageLaneFull);
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        assert_eq!(label(), Activity::None);
        let w = s.window();
        assert_eq!(w.lane_full_waits, 1);
        assert!(w.lane_full_wait_us >= 1_000, "{}", w.lane_full_wait_us);
        assert_eq!(s.window().lane_full_waits, 0);
    }
}
