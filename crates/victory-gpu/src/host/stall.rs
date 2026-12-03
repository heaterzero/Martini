//! What the stall watchdog (0.10.6.2, a thread of victory-hle) reads while the
//! title does not present, and the frame line's measured split of the card's
//! idle time.
//!
//! A freeze logs nothing while it lasts: the frame line comes from a present
//! (`Meter::frame`), and the lines that tell what the submitting thread, the
//! line and the card were doing at a moment ([`super::removal_context`]) are
//! read under locks or after the fact. Here the same facts are kept in
//! atomics, stamped with the shared clock ([`now_us`] plus one, so that 0 is
//! "never" or "not now"), and read by [`host_context`] without a lock: from a
//! thread of ours while the title's are stuck, and never through the
//! presenter or submission locks.
//!
//! The card's clock (`CARD_CLOCK_US`) counted the time the card had nothing of
//! ours queued, and of it the time the submitting thread worked; the rest was
//! put down to the title not submitting, by elimination. With the line
//! (`VICTORY_ASYNC_SUBMIT=1`, `VICTORY_THIN=1`) that rest also held the time
//! the line stood at a fence or memory wait the title had queued, the time it
//! held lists still being translated, and the time its thread ran work of its
//! own outside the submitting thread's work: a present (`show_planes`, DXGI's
//! Present, the frame meter), a signal, a wait for the submission lock
//! (Freeze A and B of the 2026-12-02 log: 1,549 and 971 ms "while the title
//! had not submitted"). [`split_working`] and [`line_stands`] keep a clock of
//! those three shares while the submitting thread is not working, so the
//! frame line measures them ([`window`]). What is left is the time the line
//! held nothing to run, and the moment between the title's call and the
//! line's thread taking it up (microseconds, unless that thread waits for a
//! processor). Without the line, the title's own thread presents, and that
//! time stays in the rest.

use std::sync::OnceLock;
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering::Acquire, Ordering::Relaxed, Ordering::Release, fence};
use std::time::Instant;

use super::{CARD_CLOCK_US, FINISHED, STARTED, SUBMITTING, now_us, thread_id, worked};

/// The low bits of a packed word that hold a stamp ([`now_us`]); the high
/// byte holds what the stamp is of.
const STAMP: u64 = (1 << 56) - 1;
const KIND: u32 = 56;

// --- the title's presents and ours -----------------------------------------

/// The title's present calls so far (`crate::queue`'s count of frames).
pub fn title_presents() -> u64 {
    crate::queue::presents_so_far()
}

/// When the title last called present ([`now_us`] plus one).
static TITLE_PRESENTED_US: AtomicU64 = AtomicU64::new(0);

/// When the title last called present ([`now_us`] plus one; 0: never).
pub fn last_title_present_us() -> u64 {
    TITLE_PRESENTED_US.load(Relaxed)
}

/// The title presents (`crate::queue::present`, where it counts the frame).
pub(crate) fn title_presented() {
    TITLE_PRESENTED_US.store(now_us() + 1, Relaxed);
}

/// Frames we really presented (`Meter::frame` after a DXGI Present: not the
/// frames a first start holds back), when the last one was, and since when
/// a DXGI Present runs (0: none does).
static SHOWN: AtomicU64 = AtomicU64::new(0);
static SHOWN_US: AtomicU64 = AtomicU64::new(0);
static IN_DXGI_PRESENT_US: AtomicU64 = AtomicU64::new(0);

/// Frames we presented so far (DXGI Present called).
pub fn frames_shown() -> u64 {
    SHOWN.load(Relaxed)
}

/// When we last presented ([`now_us`] plus one; 0: never).
pub fn last_shown_us() -> u64 {
    SHOWN_US.load(Relaxed)
}

/// Just before the swap chain's Present (`Host::present_planes`).
pub(super) fn dxgi_present_begins() {
    IN_DXGI_PRESENT_US.store(now_us() + 1, Relaxed);
}

/// The swap chain's Present returned: a frame shown.
pub(super) fn dxgi_present_ends() {
    let now = now_us() + 1;
    IN_DXGI_PRESENT_US.store(0, Relaxed);
    SHOWN_US.store(now, Relaxed);
    SHOWN.fetch_add(1, Relaxed);
}

// --- the title's threads that matter ---------------------------------------

/// What a thread of the title was last seen doing in our calls.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    /// It called present.
    Presents,
    /// It called ExecuteCommandLists.
    SubmitsLists,
    /// It waited for the frame's beginning (the origin frame event).
    WaitsForFrame,
}

/// The latest thread of the title per role: the one that presents, the one
/// that waits for frames, and up to four that submit (the oldest noted gives
/// way to a new one).
static PRESENTER: AtomicU32 = AtomicU32::new(0);
static FRAME_WAITER: AtomicU32 = AtomicU32::new(0);
static SUBMITTERS: [AtomicU32; 4] = [const { AtomicU32::new(0) }; 4];
static NEXT_SUBMITTER: AtomicU32 = AtomicU32::new(0);

/// The calling thread, the title's, has `role` (a load and, when it changed,
/// a store).
pub(crate) fn title_role(role: Role) {
    let id = thread_id();
    let place = match role {
        Role::Presents => &PRESENTER,
        Role::WaitsForFrame => &FRAME_WAITER,
        Role::SubmitsLists => return note_submitter(&SUBMITTERS, &NEXT_SUBMITTER, id),
    };
    if place.load(Relaxed) != id {
        place.store(id, Relaxed);
    }
}

/// Notes `id` among `places` unless it is there: in a free place, else in
/// the place of the oldest noted.
fn note_submitter(places: &[AtomicU32], next: &AtomicU32, id: u32) {
    if places.iter().any(|p| p.load(Relaxed) == id) {
        return;
    }
    for place in places {
        if place.load(Relaxed) == 0 && place.compare_exchange(0, id, Relaxed, Relaxed).is_ok() {
            return;
        }
    }
    let at = next.fetch_add(1, Relaxed) as usize % places.len();
    places[at].store(id, Relaxed);
}

/// The title's threads by role ([`Role`]) into `out`, as many as fit: the
/// one that presents, the one that waits for frames, then those that submit.
/// How many. No lock, no allocation.
pub fn title_threads(out: &mut [(u32, Role)]) -> usize {
    let submitters = [0, 1, 2, 3].map(|i| SUBMITTERS[i].load(Relaxed));
    threads_of(PRESENTER.load(Relaxed), FRAME_WAITER.load(Relaxed), submitters, out)
}

fn threads_of(presenter: u32, waiter: u32, submitters: [u32; 4], out: &mut [(u32, Role)]) -> usize {
    let all = [(presenter, Role::Presents), (waiter, Role::WaitsForFrame)]
        .into_iter()
        .chain(submitters.map(|tid| (tid, Role::SubmitsLists)));
    let mut n = 0;
    for entry in all.filter(|e| e.0 != 0) {
        let Some(place) = out.get_mut(n) else { break };
        *place = entry;
        n += 1;
    }
    n
}

// --- the line: what it stands at -------------------------------------------

/// What the line of submissions (`crate::queue::behind`) stands at after a
/// look at it: nothing (empty), the fence or memory wait the title queued at
/// the head of a queue, or lists still being translated (a submission of
/// `VICTORY_THIN=1` whose parts are not known); or, while its thread runs an
/// entry, work of its own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Standing {
    Nothing = 0,
    FenceWait = 1,
    MemoryValue = 2,
    Lists = 3,
    /// Its thread runs an entry (a submission, a present, a signal; or
    /// waits for the submission lock to run one): set by the line as it
    /// begins, until the look ends.
    Busy = 4,
}

impl Standing {
    const fn name(self) -> &'static str {
        match self {
            Standing::Nothing => "",
            Standing::FenceWait => "a fence wait",
            Standing::MemoryValue => "a memory value",
            Standing::Lists => "lists being translated",
            Standing::Busy => "work of its own",
        }
    }

    fn from_kind(kind: u64) -> Self {
        match kind {
            1 => Standing::FenceWait,
            2 => Standing::MemoryValue,
            3 => Standing::Lists,
            4 => Standing::Busy,
            _ => Standing::Nothing,
        }
    }

    /// Its share of the card's idle time ([`SPLIT`]): 0 none, 1 a wait the
    /// title queued, 2 lists being translated, 3 work of the line's own.
    const fn share(self) -> u64 {
        match self {
            Standing::Nothing => 0,
            Standing::FenceWait | Standing::MemoryValue => 1,
            Standing::Lists => 2,
            Standing::Busy => 3,
        }
    }
}

/// What the line stands at ([`Standing`], high byte) and since when (the
/// rest, [`now_us`] plus one); 0: it stands at nothing.
static LINE: AtomicU64 = AtomicU64::new(0);

/// The line, after a look at it or as it begins to run something, stands at
/// `at` (only the line's thread calls this).
pub(crate) fn line_stands(at: Standing) {
    if LINE.load(Relaxed) >> KIND == at as u64 {
        return;
    }
    let now = now_us();
    let word = if at == Standing::Nothing { 0 } else { ((at as u64) << KIND) | ((now + 1) & STAMP) };
    LINE.store(word, Relaxed);
    SPLIT.change(now, |w| with_share(w, at.share()));
}

// --- the split of the card's idle time --------------------------------------

/// The clock of the card's idle shares. Its word: since when (the low bits,
/// [`now_us`]) the thread that holds the submission lock has been working or
/// not ([`super::working`]; the bit [`WORKING`]) and the line has stood at its
/// share ([`Standing::share`], the two bits above). Each change adds the time
/// since the last one to the share it ends, if the thread was not working:
/// the shares never count what the card clock counts as the card idle
/// behind us.
struct SplitClock {
    word: AtomicU64,
    /// Microseconds since the start the line stood at a wait the title
    /// queued, held lists being translated, and ran work of its own, while
    /// the submitting thread did not work.
    us: [AtomicU64; SHARES],
    /// Changes begun and changes ended. A change is two steps (the word, then
    /// the add to the share it ends), made by more than one thread (the
    /// line's, the submitting one): a look that finds no more begun after it
    /// than had ended before it saw no change half made ([`SplitClock::look`]).
    changes: [AtomicU64; 2],
}

static SPLIT: SplitClock = SplitClock::new();
const WORKING: u64 = 1 << KIND;
const SHARE: u32 = KIND + 1;
/// The shares the clock keeps ([`Standing::share`] 1 to 3).
const SHARES: usize = 3;

fn with_share(word: u64, share: u64) -> u64 {
    (word & !(3 << SHARE)) | (share << SHARE)
}

/// [`SPLIT`]'s word `old` changed by `change` at `now`: the new word, the
/// share (1 to 3; 0: none) the time since `old`'s stamp goes to, and that time.
fn split_step(old: u64, now: u64, change: impl Fn(u64) -> u64) -> (u64, usize, u64) {
    let since = old & STAMP;
    let now = now.max(since) & STAMP;
    let share = if old & WORKING != 0 { 0 } else { ((old >> SHARE) & 3) as usize };
    ((change(old) & !STAMP) | now, share, now - since)
}

impl SplitClock {
    const fn new() -> Self {
        SplitClock {
            word: AtomicU64::new(0),
            us: [const { AtomicU64::new(0) }; SHARES],
            changes: [const { AtomicU64::new(0) }; 2],
        }
    }

    /// The word changed by `change` at `now`, and the time since the last
    /// change added to the share it ends (from any thread).
    fn change(&self, now: u64, change: impl Fn(u64) -> u64) {
        self.changes[0].fetch_add(1, Relaxed);
        // What this change writes is seen only with its beginning counted.
        fence(Release);
        let mut old = self.word.load(Relaxed);
        loop {
            let (new, share, elapsed) = split_step(old, now, &change);
            match self.word.compare_exchange_weak(old, new, Relaxed, Relaxed) {
                Ok(_) => {
                    if share > 0 {
                        self.us[share - 1].fetch_add(elapsed, Relaxed);
                    }
                    break;
                }
                Err(seen) => old = seen,
            }
        }
        self.changes[1].fetch_add(1, Release);
    }

    /// The shares as of `now`, with the stretch under way, and whether no
    /// change was half made meanwhile (else they may count a stretch twice
    /// or miss one).
    fn look(&self, now: u64) -> ([u64; SHARES], bool) {
        let ended = self.changes[1].load(Acquire);
        let word = self.word.load(Relaxed);
        let mut totals = self.us.each_ref().map(|us| us.load(Relaxed));
        fence(Acquire);
        let settled = self.changes[0].load(Relaxed) == ended;
        let (_, share, elapsed) = split_step(word, now, |w| w);
        if share > 0 {
            totals[share - 1] += elapsed;
        }
        (totals, settled)
    }

    /// [`SplitClock::look`] again while a change is half made (a few ns),
    /// spinning: up to `LOOKS` looks, then the last, which [`split_of`] keeps
    /// within the idle stretch. Never a yield: both callers hold the card
    /// clock's lock, and a writer taken off its core would not finish within
    /// any number of yields anyway.
    fn totals(&self, now: u64) -> [u64; SHARES] {
        const LOOKS: u32 = 64;
        let mut seen = self.look(now);
        for _ in 1..LOOKS {
            if seen.1 {
                break;
            }
            std::hint::spin_loop();
            seen = self.look(now);
        }
        seen.0
    }
}

/// The thread that holds the submission lock starts (`on`) or stops working
/// (`super::working`).
pub(super) fn split_working(on: bool) {
    if (SPLIT.word.load(Relaxed) & WORKING != 0) == on {
        return;
    }
    SPLIT.change(now_us(), |w| if on { w | WORKING } else { w & !WORKING });
}

/// [`SPLIT`]'s shares as of `now`, with the stretch under way.
fn split_totals(now: u64) -> [u64; SHARES] {
    SPLIT.totals(now)
}

/// Of an idle stretch of the card of `idle` µs, `behind` of them with the
/// submitting thread working: the µs the line stood at a wait, held lists
/// and ran work of its own, from what the shares grew by meanwhile
/// (`stood`), each within what is left of the stretch.
fn split_of(idle: u64, behind: u64, stood: [u64; SHARES]) -> [u64; SHARES] {
    let mut left = idle.saturating_sub(behind);
    stood.map(|us| {
        let us = us.min(left);
        left -= us;
        us
    })
}

/// The rest of the card's idle time per frame once the measured parts are
/// taken off (never below 0).
fn rest_of(idle: f64, behind: f64, shares: [f64; SHARES]) -> f64 {
    (idle - behind - shares.iter().sum::<f64>()).max(0.0)
}

/// Since when the card has had nothing of ours queued ([`now_us`] plus one;
/// 0: it has), and when lists of ours last went to it.
static CARD_IDLE_US: AtomicU64 = AtomicU64::new(0);
static CARD_SENT_US: AtomicU64 = AtomicU64::new(0);
/// [`split_totals`] when the current idle stretch began.
static SPLIT_THEN: [AtomicU64; SHARES] = [const { AtomicU64::new(0) }; SHARES];
/// Since the last frame line: µs of the card's idle stretches the line stood
/// at a wait the title queued, held lists being translated, and ran work of
/// its own.
static CARD_SPLIT_US: [AtomicU64; SHARES] = [const { AtomicU64::new(0) }; SHARES];

/// The card reached the clock's newest signal with nothing newer sent
/// (`super::card_clock_watch`, under the clock's lock): what the clock keeps
/// of the idle stretch that begins.
pub(super) fn card_idle_begins() -> (Instant, u64) {
    let now = now_us();
    let then = split_totals(now);
    for (kept, total) in SPLIT_THEN.iter().zip(then) {
        kept.store(total, Relaxed);
    }
    CARD_IDLE_US.store(now + 1, Relaxed);
    (Instant::now(), worked())
}

/// Lists of ours went to the queue (`Host::card_sent`, under the clock's
/// lock), ending the idle stretch `idle` if one was under way: the card
/// clock's idle and behind as before, and the shares of the rest.
pub(super) fn card_sent(idle: Option<(Instant, u64)>) {
    let now = now_us();
    CARD_SENT_US.store(now + 1, Relaxed);
    let Some((since, worked_then)) = idle else {
        return;
    };
    CARD_IDLE_US.store(0, Relaxed);
    let idle = since.elapsed().as_micros() as u64;
    let behind = worked().saturating_sub(worked_then);
    CARD_CLOCK_US[0].fetch_add(idle, Relaxed);
    CARD_CLOCK_US[1].fetch_add(behind, Relaxed);
    let totals = split_totals(now);
    let stood = std::array::from_fn(|i| totals[i].saturating_sub(SPLIT_THEN[i].load(Relaxed)));
    for (share, us) in CARD_SPLIT_US.iter().zip(split_of(idle, behind, stood)) {
        share.fetch_add(us, Relaxed);
    }
}

// --- the frame line ----------------------------------------------------------

/// Microseconds `Meter::frame` took since the last [`meter_cost`], and the
/// longest; the same since the last frame line.
static METER_COST: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];
static METER_WINDOW: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];

/// The time in the frame meter (`Meter::frame`: the frame line and the lines
/// beside it, written while the presenter is held) since the last call, in
/// µs, and the longest single call.
pub fn meter_cost() -> (u64, u64) {
    (METER_COST[0].swap(0, Relaxed), METER_COST[1].swap(0, Relaxed))
}

/// Times a call of the frame meter, until dropped.
#[must_use]
pub(super) struct Metered(Instant);

pub(super) fn metered() -> Metered {
    Metered(Instant::now())
}

impl Drop for Metered {
    fn drop(&mut self) {
        let us = self.0.elapsed().as_micros() as u64;
        for counts in [&METER_COST, &METER_WINDOW] {
            counts[0].fetch_add(us, Relaxed);
            counts[1].fetch_max(us, Relaxed);
        }
    }
}

/// The frame line's lines of this module (`Meter::frame`), `ms` being the
/// frame's time: the card's clock, then the presents of the window.
pub(super) fn window(frames: f64, ms: f64) {
    card_clock_line(frames, ms);
    presents_line();
}

/// [`CARD_CLOCK_US`] and [`CARD_SPLIT_US`] per frame. The words up to "the
/// rest" and the numbers of 0.10.6.1 stay as they were (under the host's
/// target); the measured shares come before the rest, which is what is left.
fn card_clock_line(frames: f64, ms: f64) {
    let [idle, behind, stood] = [0, 1, 2].map(|i| CARD_CLOCK_US[i].swap(0, Relaxed) as f64 / 1000.0 / frames);
    let shares = CARD_SPLIT_US.each_ref().map(|us| us.swap(0, Relaxed) as f64 / 1000.0 / frames);
    let rest = rest_of(idle, behind, shares);
    let [wait, lists, ran] = shares;
    tracing::info!(
        target: "victory_gpu::host",
        "the card's clock per frame: nothing of ours queued {idle:.1} ms (the card about {:.0}% busy by this count), \
         {behind:.1} ms of that while the submitting thread was working (the card idle behind us), {wait:.1} ms while our \
         line stood at a wait the title queued, {lists:.1} ms while it held lists still being translated, {ran:.1} ms \
         while it ran a present or other work of ours, the rest ({rest:.1} ms) while the title had not submitted; the \
         submitting thread stood waiting for the card {stood:.1} ms",
        if ms > 0.0 { (100.0 * (1.0 - idle / ms)).clamp(0.0, 100.0) } else { 0.0 }
    );
}

/// The title's presents and ours in the window, and what the frame meter
/// cost (up to the call before this one).
fn presents_line() {
    static SEEN: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];
    let now = [title_presents(), frames_shown()];
    let [title, shown] = [0, 1].map(|i| now[i].saturating_sub(SEEN[i].swap(now[i], Relaxed)));
    let [took, longest] = [0, 1].map(|i| METER_WINDOW[i].swap(0, Relaxed) as f64 / 1000.0);
    tracing::info!(
        "presents per window: the title {title}, shown {shown}; the frame meter took {took:.1} ms (longest {longest:.1})"
    );
}

// --- the title at its present, residency, the end ---------------------------

/// Since when a thread of the title waits at its present for the present
/// before it to be sent (`crate::queue::behind`, [`now_us`] plus one).
static AT_PRESENT_US: AtomicU64 = AtomicU64::new(0);

/// The title's thread waits at its present: stamped and labelled
/// ([`crate::activity::Activity::PresentWait`]) until dropped.
#[must_use]
pub(crate) struct AtPresent {
    _label: crate::activity::Scope,
}

pub(crate) fn title_at_present() -> AtPresent {
    AT_PRESENT_US.store(now_us() + 1, Relaxed);
    AtPresent { _label: crate::activity::enter(crate::activity::Activity::PresentWait) }
}

impl Drop for AtPresent {
    fn drop(&mut self) {
        AT_PRESENT_US.store(0, Relaxed);
    }
}

/// Since when each MakeResident under way runs (`super::resident`,
/// [`now_us`] plus one; 0: a free place). One more at once than there are
/// places is not seen.
static RESIDENT_SINCE: [AtomicU64; 32] = [const { AtomicU64::new(0) }; 32];

/// A MakeResident under way, until dropped.
#[must_use]
pub(super) struct MakingResident(Option<usize>);

pub(super) fn making_resident() -> MakingResident {
    let since = now_us() + 1;
    MakingResident(RESIDENT_SINCE.iter().position(|place| {
        place.load(Relaxed) == 0 && place.compare_exchange(0, since, Relaxed, Relaxed).is_ok()
    }))
}

impl Drop for MakingResident {
    fn drop(&mut self) {
        if let Some(at) = self.0 {
            RESIDENT_SINCE[at].store(0, Relaxed);
        }
    }
}

/// The oldest stamp of `places` (0: none).
fn oldest(places: &[AtomicU64]) -> u64 {
    places.iter().map(|p| p.load(Relaxed)).filter(|&s| s != 0).min().unwrap_or(0)
}

/// What the process does before the GPU side ends it ([`set_before_exit`]).
static BEFORE_EXIT: OnceLock<fn()> = OnceLock::new();

/// Sets what is done before the GPU side ends the process (a host GPU
/// failure, `super::fail`; a PC without the Direct3D 12 the shaders need):
/// the log written out, say. Set once; later calls are ignored.
pub fn set_before_exit(f: fn()) {
    let _ = BEFORE_EXIT.set(f);
}

/// Called just before the GPU side ends the process.
pub(super) fn before_exit() {
    if let Some(f) = BEFORE_EXIT.get() {
        f();
    }
}

// --- the snapshot -------------------------------------------------------------

/// The host side at a moment, for a stall report: every `*_us` is a stamp of
/// the shared clock ([`crate::now_us`] plus one), 0 for none.
#[derive(Clone, Copy, Debug, Default)]
pub struct HostContext {
    /// Host submissions begun and finished (waited for) so far.
    pub submissions_started: u64,
    pub submissions_finished: u64,
    /// What the submitting thread does ("preparing a submission", "waiting
    /// for the card to run a submission", "copying back what a submission
    /// wrote"; "" between submissions) and since when (0 between them).
    pub submit_phase: &'static str,
    pub submit_since_us: u64,
    /// Submissions and presents in the line not given to the host yet.
    pub line_queued: u64,
    /// What the line stands at ("a fence wait", "a memory value", "lists being
    /// translated", "work of its own" while its thread runs entries; "":
    /// nothing) and since when.
    pub line_standing: &'static str,
    pub line_standing_since_us: u64,
    /// Since when a thread of the title waits at its present for the one
    /// before it to be sent.
    pub title_at_present_since_us: u64,
    /// Since when a DXGI Present of ours runs.
    pub in_dxgi_present_since_us: u64,
    /// Since when the card has had nothing of ours queued.
    pub card_idle_since_us: u64,
    /// When lists of ours last went to the card.
    pub last_card_sent_us: u64,
    /// Pipelines queued and not made yet.
    pub pipelines_making: u64,
    /// Since when the oldest MakeResident under way runs.
    pub resident_in_progress_since_us: u64,
}

fn phase_name(phase: u64) -> &'static str {
    match phase {
        0 => "",
        1 => "preparing a submission",
        2 => "waiting for the card to run a submission",
        _ => "copying back what a submission wrote",
    }
}

/// The host side now ([`HostContext`]): atomics only, no lock (never the
/// presenter's or the submission lock), no allocation.
pub fn host_context() -> HostContext {
    let phase = SUBMITTING[0].load(Relaxed);
    let line = LINE.load(Relaxed);
    HostContext {
        submissions_started: STARTED.load(Relaxed),
        submissions_finished: FINISHED.load(Relaxed),
        submit_phase: phase_name(phase),
        submit_since_us: if phase == 0 { 0 } else { SUBMITTING[2].load(Relaxed) + 1 },
        line_queued: crate::queue::queued(),
        line_standing: Standing::from_kind(line >> KIND).name(),
        line_standing_since_us: line & STAMP,
        title_at_present_since_us: AT_PRESENT_US.load(Relaxed),
        in_dxgi_present_since_us: IN_DXGI_PRESENT_US.load(Relaxed),
        card_idle_since_us: CARD_IDLE_US.load(Relaxed),
        last_card_sent_us: CARD_SENT_US.load(Relaxed),
        pipelines_making: crate::pipeline::making(),
        resident_in_progress_since_us: oldest(&RESIDENT_SINCE),
    }
}

/// The card's memory as the system accounts it to this process, in bytes:
/// the budget and use of the card's own memory and of the PC's memory shared
/// with it.
#[derive(Clone, Copy, Debug, Default)]
pub struct VideoMemory {
    pub local_budget: u64,
    pub local_usage: u64,
    pub nonlocal_budget: u64,
    pub nonlocal_usage: u64,
}

/// [`VideoMemory`] as the system says it now (`Host::video_memory_groups`:
/// no cap applied, nothing logged or kept); `None` before the host device is
/// made or if the system does not say. A call into DXGI: not while a thread
/// is suspended.
pub fn video_memory() -> Option<VideoMemory> {
    let [own, shared] = super::host_made()?.video_memory_groups()?;
    Some(VideoMemory {
        local_budget: own[0],
        local_usage: own[1],
        nonlocal_budget: shared[0],
        nonlocal_usage: shared[1],
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn idle_time_goes_to_the_share_the_line_stood_at_while_nobody_worked() {
        let wait = |w| with_share(w, Standing::FenceWait.share());
        let lists = |w| with_share(w, Standing::Lists.share());
        let nothing = |w| with_share(w, Standing::Nothing.share());
        // Standing at nothing: the time goes nowhere.
        let (w, share, _) = split_step(0, 100, wait);
        assert_eq!((w & STAMP, share), (100, 0));
        // At a wait from 100 to 250.
        let (w, share, us) = split_step(w, 250, |w| w | WORKING);
        assert_eq!((share, us), (1, 150));
        // Working from 250 to 300: the card clock's "behind", not a share.
        let (w, share, us) = split_step(w, 300, |w| w & !WORKING);
        assert_eq!((share, us), (0, 50));
        // At the wait again from 300 to 340, then lists from 340 to 400.
        let (w, share, us) = split_step(w, 340, lists);
        assert_eq!((share, us), (1, 40));
        let (w, share, us) = split_step(w, 400, nothing);
        assert_eq!((share, us), (2, 60));
        // A stamp never goes back (a change noted with an older clock).
        let (w2, share, us) = split_step(w, 390, wait);
        assert_eq!((w2 & STAMP, share, us), (400, 0, 0));
        assert_eq!(Standing::MemoryValue.share(), Standing::FenceWait.share());
    }

    /// A look while a change is half made says so, and the totals are
    /// looked at again until it is not (or given as last seen).
    #[test]
    fn a_look_while_a_change_is_half_made_is_taken_again() {
        let clock = SplitClock::new();
        clock.change(100, |w| with_share(w, Standing::FenceWait.share()));
        assert_eq!(clock.look(150), ([50, 0, 0], true));
        // A change begun (its word, say) and not ended (its share not added).
        clock.changes[0].fetch_add(1, Relaxed);
        assert_eq!(clock.look(150), ([50, 0, 0], false));
        assert_eq!(clock.totals(150), [50, 0, 0], "the last look once the looks run out");
        clock.changes[1].fetch_add(1, Relaxed);
        assert_eq!(clock.look(150), ([50, 0, 0], true));
        // The next change ends the wait's stretch at 170.
        clock.change(170, |w| with_share(w, Standing::Lists.share()));
        assert_eq!(clock.look(200), ([70, 30, 0], true));
        // The line runs work of its own from 200, the last 20 µs of it with
        // the submitting thread working (not a share).
        clock.change(200, |w| with_share(w, Standing::Busy.share()));
        clock.change(250, |w| w | WORKING);
        assert_eq!(clock.look(270), ([70, 30, 50], true));
        clock.change(270, |w| with_share(w & !WORKING, Standing::Nothing.share()));
        assert_eq!(clock.look(400), ([70, 30, 50], true));
    }

    /// Two threads change the shares (never working, so every microsecond
    /// goes to one of them) while a third looks: a look that says it saw no
    /// change half made never counts a stretch twice or misses one.
    #[test]
    fn a_settled_look_never_sees_a_change_half_made() {
        const END: u64 = 1 << 40;
        const CHANGES: u64 = 50_000;
        let clock = SplitClock::new();
        clock.change(1, |w| with_share(w, 1));
        let done = AtomicU32::new(0);
        std::thread::scope(|s| {
            for writer in 0..2u64 {
                let (clock, done) = (&clock, &done);
                s.spawn(move || {
                    for k in 0..CHANGES {
                        clock.change(2 + 2 * k + writer, |w| with_share(w, 1 + (k + writer) % 3));
                    }
                    done.fetch_add(1, Relaxed);
                });
            }
            while done.load(Relaxed) < 2 {
                let (totals, whole) = clock.look(END);
                if whole {
                    assert_eq!(totals.iter().sum::<u64>(), END - 1, "a settled look adds up");
                }
            }
        });
        let totals = clock.totals(END);
        assert_eq!(totals.iter().sum::<u64>(), END - 1);
        assert_eq!(clock.changes.each_ref().map(|c| c.load(Relaxed)), [2 * CHANGES + 1; 2]);
    }

    #[test]
    fn the_shares_of_an_idle_stretch_never_exceed_what_is_left_of_it() {
        // 10 ms idle, 4 of them behind us: 6 left.
        assert_eq!(split_of(10_000, 4_000, [2_000, 1_000, 500]), [2_000, 1_000, 500]);
        assert_eq!(split_of(10_000, 4_000, [5_000, 3_000, 500]), [5_000, 1_000, 0]);
        assert_eq!(split_of(10_000, 4_000, [9_000, 3_000, 0]), [6_000, 0, 0]);
        assert_eq!(split_of(10_000, 4_000, [1_000, 1_000, 7_000]), [1_000, 1_000, 4_000]);
        // Worked longer than the stretch (clocks read apart): nothing left.
        assert_eq!(split_of(1_000, 1_200, [500, 500, 500]), [0, 0, 0]);
        assert_eq!(rest_of(10.0, 4.0, [2.0, 1.0, 0.5]), 2.5);
        assert_eq!(rest_of(10.0, 4.0, [5.0, 1.5, 0.0]), 0.0);
    }

    #[test]
    fn the_latest_submitters_are_kept_and_each_once() {
        let places = [const { AtomicU32::new(0) }; 4];
        let next = AtomicU32::new(0);
        for id in [5, 6, 5, 7, 8, 6] {
            note_submitter(&places, &next, id);
        }
        assert_eq!(places.each_ref().map(|p| p.load(Relaxed)), [5, 6, 7, 8]);
        // A fifth takes the place of the oldest noted, then the next.
        note_submitter(&places, &next, 9);
        note_submitter(&places, &next, 10);
        assert_eq!(places.each_ref().map(|p| p.load(Relaxed)), [9, 10, 7, 8]);
    }

    #[test]
    fn the_title_threads_come_by_role_as_many_as_fit() {
        let mut out = [(0, Role::Presents); 8];
        let n = threads_of(3, 0, [4, 0, 5, 0], &mut out);
        assert_eq!(&out[..n], &[(3, Role::Presents), (4, Role::SubmitsLists), (5, Role::SubmitsLists)]);
        let n = threads_of(3, 9, [4, 5, 6, 7], &mut out[..2]);
        assert_eq!(&out[..n], &[(3, Role::Presents), (9, Role::WaitsForFrame)]);
        assert_eq!(threads_of(0, 0, [0; 4], &mut out), 0);
    }

    #[test]
    fn the_oldest_resident_call_is_the_smallest_stamp() {
        let places = [const { AtomicU64::new(0) }; 4];
        assert_eq!(oldest(&places), 0);
        places[1].store(50, Relaxed);
        places[3].store(20, Relaxed);
        assert_eq!(oldest(&places), 20);
    }

    #[test]
    fn what_the_line_stands_at_reads_back_by_name() {
        for at in [Standing::Nothing, Standing::FenceWait, Standing::MemoryValue, Standing::Lists, Standing::Busy] {
            assert_eq!(Standing::from_kind(at as u64), at);
        }
        // Each share fits the clock's two bits, and only Nothing has none.
        assert_eq!(Standing::Busy.share() as usize, SHARES);
        assert_eq!(Standing::Lists.name(), "lists being translated");
        assert_eq!(Standing::Busy.name(), "work of its own");
        assert_eq!(Standing::Nothing.name(), "");
        assert_eq!(phase_name(0), "");
        assert_eq!(phase_name(2), "waiting for the card to run a submission");
    }
}
