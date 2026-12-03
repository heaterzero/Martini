//! What a thread is doing inside our code at this moment, for the stall
//! watchdog (0.10.6.2). Our waits on locks and conditions all look alike to
//! the system (one wait reason, the instruction pointer in ntdll), and the
//! title's threads waiting at its frame wait, at a present or for a pipeline
//! look like any other wait of theirs: a label set where such a wait or call
//! begins says which it is.
//!
//! A thread takes one place of a fixed table ([`SLOTS`] of them) the first
//! time it labels itself and gives it back when it ends. Labelling is two
//! stores and a clock read, without a lock; nothing is allocated after a
//! thread's first label (the place's release is registered then). [`read`]
//! copies the table without a lock, from any thread, also while another one
//! is suspended.

use std::cell::Cell;
use std::marker::PhantomData;
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};

/// What a thread is labelled with.
#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Activity {
    /// No label: not inside one of the places below.
    None = 0,
    /// The title's ExecuteCommandLists.
    ExecuteLists,
    /// The title's Present.
    Present,
    /// The title's thread waits, at its present, for the present before it
    /// to be sent (`VICTORY_SUBMIT_FRAMES`).
    PresentWait,
    /// The title's frame wait (the frame clock's sleep).
    FrameWait,
    /// The title's thread waits for a pipeline being made, within the
    /// frame's budget (`VICTORY_PIPELINE_WAIT_MS`, `VICTORY_SCREEN_WAIT_MS`).
    PipelineWait,
    /// The title's thread waits, at a bake's pipeline, for its lists to be
    /// translated (`VICTORY_THIN_BAKE`).
    BakeWait,
    /// The title's thread waits for room in a full DirectStorage queue.
    StorageLaneFull,
    /// The title's thread polls a DirectStorage request.
    StoragePoll,
    /// Title memory is mapped.
    MapMemory,
    /// Anything else labelled.
    Other,
}

impl Activity {
    /// In words, for a report.
    pub const fn name(self) -> &'static str {
        match self {
            Activity::None => "none",
            Activity::ExecuteLists => "submitting lists",
            Activity::Present => "presenting",
            Activity::PresentWait => "waiting at a present for the one before it",
            Activity::FrameWait => "waiting for the frame",
            Activity::PipelineWait => "waiting for a pipeline",
            Activity::BakeWait => "waiting for lists to be translated",
            Activity::StorageLaneFull => "waiting for room in a DirectStorage queue",
            Activity::StoragePoll => "polling DirectStorage",
            Activity::MapMemory => "mapping memory",
            Activity::Other => "other work of ours",
        }
    }

    /// From [`Slot::activity`]; what no label has is [`Activity::Other`].
    pub fn from_u8(v: u8) -> Self {
        match v {
            0 => Activity::None,
            1 => Activity::ExecuteLists,
            2 => Activity::Present,
            3 => Activity::PresentWait,
            4 => Activity::FrameWait,
            5 => Activity::PipelineWait,
            6 => Activity::BakeWait,
            7 => Activity::StorageLaneFull,
            8 => Activity::StoragePoll,
            9 => Activity::MapMemory,
            _ => Activity::Other,
        }
    }
}

/// One thread's place, as [`read`] copies it.
#[derive(Clone, Copy, Debug, Default)]
pub struct Slot {
    /// The thread's id (the system's).
    pub tid: u32,
    /// Its label ([`Activity::from_u8`]).
    pub activity: u8,
    /// Since when it has it (`now_us()` plus one; 0: no label).
    pub since_us: u64,
}

/// The places of the table: more than the threads that ever label themselves
/// at once (ours that do, the title's that call in).
pub const SLOTS: usize = 256;

/// The label's bits in a place's word; the rest is its `since_us`.
const SHIFT: u32 = 56;
const SINCE: u64 = (1 << SHIFT) - 1;

fn word(activity: Activity, since_us: u64) -> u64 {
    (u64::from(activity as u8) << SHIFT) | (since_us & SINCE)
}

/// The table: per place, the thread that holds it (0: free) and its label
/// and since when ([`word`]).
struct Table<const N: usize> {
    tids: [AtomicU32; N],
    words: [AtomicU64; N],
}

impl<const N: usize> Table<N> {
    const fn new() -> Self {
        Table { tids: [const { AtomicU32::new(0) }; N], words: [const { AtomicU64::new(0) }; N] }
    }

    /// A place for thread `tid`, which has none yet: one still held in its
    /// id, else a free one, if there is one. A place held in its id is of a
    /// thread that ended without giving it back (ended by TerminateThread,
    /// say) and whose id the system gave to this one: it is taken over, its
    /// label cleared, so that no id is in the table twice.
    fn claim(&self, tid: u32) -> Option<usize> {
        let tid = tid.max(1);
        if let Some(i) = self.tids.iter().position(|place| place.load(Ordering::Acquire) == tid) {
            self.words[i].store(0, Ordering::Relaxed);
            return Some(i);
        }
        for (i, place) in self.tids.iter().enumerate() {
            if place.load(Ordering::Relaxed) == 0
                && place.compare_exchange(0, tid, Ordering::Acquire, Ordering::Relaxed).is_ok()
            {
                self.words[i].store(0, Ordering::Relaxed);
                return Some(i);
            }
        }
        None
    }

    /// Place `at` is free again (its thread ends).
    fn release(&self, at: usize) {
        self.words[at].store(0, Ordering::Relaxed);
        self.tids[at].store(0, Ordering::Release);
    }

    /// Labels place `at`: what it had before.
    fn set(&self, at: usize, word: u64) -> u64 {
        self.words[at].swap(word, Ordering::Relaxed)
    }

    fn restore(&self, at: usize, word: u64) {
        self.words[at].store(word, Ordering::Relaxed);
    }

    /// Copies the places held into `out`: how many.
    fn read(&self, out: &mut [Slot]) -> usize {
        let mut n = 0;
        for (tid, word) in self.tids.iter().zip(&self.words) {
            if n == out.len() {
                break;
            }
            let tid = tid.load(Ordering::Acquire);
            if tid == 0 {
                continue;
            }
            let word = word.load(Ordering::Relaxed);
            out[n] = Slot { tid, activity: (word >> SHIFT) as u8, since_us: word & SINCE };
            n += 1;
        }
        n
    }
}

static TABLE: Table<SLOTS> = Table::new();

/// This thread's place: not asked for yet, none (the table was full), or its
/// index; given back when the thread ends.
struct Mine(Cell<usize>);

const UNASKED: usize = usize::MAX;
const NONE: usize = usize::MAX - 1;

impl Drop for Mine {
    fn drop(&mut self) {
        let at = self.0.get();
        if at < SLOTS {
            TABLE.release(at);
        }
    }
}

thread_local! {
    static MINE: Mine = const { Mine(Cell::new(UNASKED)) };
}

/// This thread's place, taken on the first call.
fn mine() -> usize {
    MINE.try_with(|mine| {
        if mine.0.get() == UNASKED {
            mine.0.set(TABLE.claim(thread_id()).unwrap_or(NONE));
        }
        mine.0.get()
    })
    .unwrap_or(NONE)
}

#[cfg(windows)]
fn thread_id() -> u32 {
    crate::host::thread_id()
}

#[cfg(not(windows))]
fn thread_id() -> u32 {
    counted_thread_id()
}

/// One number per thread, where the system's ids are not used: counted on
/// the thread's first call and kept for its others.
#[cfg(any(not(windows), test))]
fn counted_thread_id() -> u32 {
    static NEXT: AtomicU32 = AtomicU32::new(1);
    thread_local! {
        static ID: Cell<u32> = const { Cell::new(0) };
    }
    let next = || NEXT.fetch_add(1, Ordering::Relaxed).max(1);
    ID.try_with(|id| {
        if id.get() == 0 {
            id.set(next());
        }
        id.get()
    })
    .unwrap_or_else(|_| next())
}

/// The shared clock (`crate::host::now_us`) plus one: 0 is "never".
#[cfg(windows)]
fn stamp() -> u64 {
    crate::host::now_us() + 1
}

#[cfg(not(windows))]
fn stamp() -> u64 {
    static EPOCH: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
    EPOCH.get_or_init(std::time::Instant::now).elapsed().as_micros() as u64 + 1
}

/// A label on the calling thread ([`enter`]): the one before it comes back
/// when this is dropped.
#[must_use = "the label is taken off again when this is dropped"]
pub struct Scope {
    at: usize,
    before: u64,
    /// Put back on the thread that labelled itself.
    _here: PhantomData<*const ()>,
}

impl Drop for Scope {
    fn drop(&mut self) {
        if self.at < SLOTS {
            TABLE.restore(self.at, self.before);
        }
    }
}

/// Labels the calling thread with `a` until the scope is dropped.
pub fn enter(a: Activity) -> Scope {
    let at = mine();
    let before = if at < SLOTS { TABLE.set(at, word(a, stamp())) } else { 0 };
    Scope { at, before, _here: PhantomData }
}

/// Copies the label of every thread that has a place into `out` (as many
/// as fit): how many were copied. No lock, no allocation.
pub fn read(out: &mut [Slot]) -> usize {
    TABLE.read(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_full_table_gives_no_place_and_a_given_back_one_is_taken_again() {
        let table: Table<2> = Table::new();
        let a = table.claim(11).unwrap();
        let b = table.claim(12).unwrap();
        assert_ne!(a, b);
        assert_eq!(table.claim(13), None);
        table.set(a, word(Activity::FrameWait, 5));
        let mut out = [Slot::default(); 4];
        assert_eq!(table.read(&mut out), 2);
        assert_eq!((out[0].tid, Activity::from_u8(out[0].activity), out[0].since_us), (11, Activity::FrameWait, 5));
        assert_eq!((out[1].tid, Activity::from_u8(out[1].activity), out[1].since_us), (12, Activity::None, 0));
        table.release(a);
        assert_eq!(table.read(&mut out), 1);
        assert_eq!(out[0].tid, 12);
        let c = table.claim(14).unwrap();
        assert_eq!(c, a);
        assert_eq!(table.read(&mut out), 2);
        assert_eq!((out[0].tid, out[0].activity, out[0].since_us), (14, 0, 0));
        // What fits is copied.
        assert_eq!(table.read(&mut out[..1]), 1);
    }

    /// A thread that ended without giving its place back (no TLS destructor)
    /// leaves its id and label there; a new thread given the same id takes
    /// that place over, cleared, instead of a second one.
    #[test]
    fn a_place_left_in_an_id_is_taken_over_by_the_next_thread_of_that_id() {
        let table: Table<4> = Table::new();
        let other = table.claim(20).unwrap();
        let stale = table.claim(21).unwrap();
        table.set(stale, word(Activity::FrameWait, 5));
        table.set(other, word(Activity::Present, 6));
        // Thread 21 ended without its release; another thread 21 comes.
        assert_eq!(table.claim(21), Some(stale));
        let mut out = [Slot::default(); 4];
        assert_eq!(table.read(&mut out), 2);
        let mine: Vec<_> = out[..2].iter().filter(|s| s.tid == 21).collect();
        assert_eq!(mine.len(), 1, "no id twice");
        assert_eq!((mine[0].activity, mine[0].since_us), (0, 0));
        assert_eq!(Activity::from_u8(out[other].activity), Activity::Present);
        // A new id still takes a free place.
        let fresh = table.claim(22).unwrap();
        assert!(fresh != stale && fresh != other);
    }

    /// Where the system's ids are not used, a thread keeps the one number it
    /// was counted, and another thread has another.
    #[test]
    fn a_counted_thread_id_is_one_per_thread() {
        let here = counted_thread_id();
        assert_ne!(here, 0);
        assert_eq!(counted_thread_id(), here);
        let there = std::thread::spawn(|| [counted_thread_id(), counted_thread_id()]).join().unwrap();
        assert_eq!(there[0], there[1]);
        assert_ne!(there[0], here);
    }

    #[test]
    fn a_label_is_seen_and_the_one_before_comes_back() {
        let table: Table<4> = Table::new();
        let at = table.claim(7).unwrap();
        let outer = table.set(at, word(Activity::Present, 100));
        let inner = table.set(at, word(Activity::PresentWait, 200));
        let mut out = [Slot::default(); 4];
        table.read(&mut out);
        assert_eq!(Activity::from_u8(out[0].activity), Activity::PresentWait);
        assert_eq!(out[0].since_us, 200);
        table.restore(at, inner);
        table.read(&mut out);
        assert_eq!(Activity::from_u8(out[0].activity), Activity::Present);
        assert_eq!(out[0].since_us, 100);
        table.restore(at, outer);
        table.read(&mut out);
        assert_eq!((out[0].activity, out[0].since_us), (0, 0));
    }

    #[test]
    fn every_label_has_a_number_and_a_name() {
        for v in 0..=10u8 {
            let a = Activity::from_u8(v);
            assert_eq!(a as u8, v);
            assert!(!a.name().is_empty());
        }
        assert_eq!(Activity::from_u8(200), Activity::Other);
    }

    /// The table seen from another thread: a thread's label while it has it,
    /// the one before once its scope ends, and its place free once it ends.
    #[test]
    fn a_threads_label_is_read_from_another_and_its_place_freed_when_it_ends() {
        use std::sync::mpsc::channel;
        let (told, labelled) = channel::<u32>();
        let (go_on, wait) = channel::<()>();
        let (told_back, unlabelled) = channel::<()>();
        let worker = std::thread::spawn(move || {
            let outer = enter(Activity::Other);
            {
                let _inner = enter(Activity::BakeWait);
                told.send(thread_id()).unwrap();
                wait.recv().unwrap();
            }
            told_back.send(()).unwrap();
            wait.recv().unwrap();
            drop(outer);
        });
        let tid = labelled.recv().unwrap();
        let find = || {
            let mut out = [Slot::default(); SLOTS];
            let n = read(&mut out);
            out[..n].iter().find(|s| s.tid == tid).copied()
        };
        let seen = find().expect("the thread has a place");
        assert_eq!(Activity::from_u8(seen.activity), Activity::BakeWait);
        assert!(seen.since_us > 0);
        go_on.send(()).unwrap();
        unlabelled.recv().unwrap();
        assert_eq!(Activity::from_u8(find().expect("still there").activity), Activity::Other);
        go_on.send(()).unwrap();
        worker.join().unwrap();
        assert!(find().is_none(), "the place is given back when the thread ends");
    }
}
