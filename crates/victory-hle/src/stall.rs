//! The stall watchdog (0.10.6.2): what the process did while the title did
//! not present.
//!
//! A freeze logs nothing while it lasts: the frame line comes from a present.
//! In the 2026-12-02 log two freezes (3,134 and 2,000 ms) showed only that our
//! submission path stood idle ("the rest while the title had not
//! submitted"). Whether the title's threads ran, waited for a processor,
//! waited for pages from disk, slept polling DirectStorage or stood on one of
//! our locks, nothing said. One thread of ours, `victory-stall` (above normal
//! priority, started once before the title's main thread by [`start`]),
//! watches for that:
//!
//! - Every 10 ms it reads the title's present count and stamp
//!   (`victory_gpu::title_presents`, `last_title_present_us`). The first
//!   present arms it.
//! - Once a second it takes one snapshot of every thread of the process
//!   (`NtQuerySystemInformation(SystemProcessInformation)`, into a buffer made
//!   up front and grown only outside a stall), puts new threads in a class
//!   (kept by thread id and creation time) and writes one line beginning
//!   "this second:": hard and page faults, CPU time of the title's threads,
//!   ours and the rest, threads ready but not running, the card's memory as
//!   the system sees it, DirectStorage, the log writer, the frame meter, the
//!   stalls that ended and the threads it suspended. The line is written
//!   during a stall too. In a stall, and once the title has gone half of
//!   `VICTORY_STALL_MS` without a present, nothing that may wait on another
//!   thread runs (the card's memory, the list of modules, naming new
//!   threads): that waits for a later quiet second. If the watchdog itself
//!   was held up for `VICTORY_STALL_MS` or more between two looks, the line
//!   says so: a stall may have come and gone unseen meanwhile.
//! - When the title has not presented for `VICTORY_STALL_MS`, it samples
//!   every `VICTORY_STALL_SAMPLE_MS`: the state of every thread by class, and
//!   for the title's threads with a role (they present, submit lists, wait for
//!   frames) their state, wait reason, our activity label and, unless
//!   `VICTORY_STALL_IP=0`, the instruction pointer and 64 words of the stack;
//!   for other threads, our activity labels (a wait for room in DirectStorage,
//!   a mapping).
//! - When the title presents again, a stall of `VICTORY_STALL_REPORT_MS` or
//!   more gets a report of at most 8 lines beginning "stall:"
//!   (`VICTORY_STALL_REPORTS` a minute for stalls under 1 s; stalls of 1 s or
//!   more always, at most 60 a minute; the rest are counted).
//!
//! Reading another thread's instruction pointer suspends it. Between
//! `SuspendThread` and `ResumeThread` only `GetThreadContext` and a
//! `ReadProcessMemory` of its stack into a buffer made up front run: nothing
//! allocates, takes a lock or logs then, because the suspended thread may
//! hold the heap's, the loader's or the log's lock. Threads and modules are
//! named only while no thread is suspended, and only on a quiet second or
//! after a stall (the stall may be a thread that holds one of those locks).
//!
//! Since 0.10.6.2.1 every suspension is timed, from immediately before
//! `SuspendThread` until `ResumeThread` has returned, and counted with the
//! steps that failed: the line a second says how many threads were suspended
//! and for how long ("no thread suspended (VICTORY_STALL_IP=0)" with the
//! switch off), and so does a report's first line for its stall. A
//! successful `SuspendThread` is followed by exactly one `ResumeThread` on
//! every path ([`Suspended`] resumes when dropped, and while it lives only
//! the thread's context and stack can be reached through it: [`Region`]);
//! should a
//! `ResumeThread` fail, a warning says so, at most once a minute. The line a
//! second also splits the log lines dropped by severity, when any were
//! ("N dropped (X info or lower, Y warnings, Z errors)").

use std::fmt::Write as _;
use std::sync::OnceLock;
use std::time::{Duration, Instant};

use victory_gpu::activity::{self, Activity, Slot};
use victory_gpu::{HostContext, Role};
use victory_loader::log_writer::{self, LogStats};

use crate::storage_stats::{StorageWindow, storage_depth, storage_oldest_us, storage_window};

// --- switches ---------------------------------------------------------------

/// The watchdog's switches, read once and clamped ([`switches`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Switches {
    /// `VICTORY_STALL_WATCH` (default on): `0` starts no watchdog thread (no
    /// line a second, no stall reports).
    watch: bool,
    /// `VICTORY_STALL_MS` (100, 20..10000): a gap this long without a title
    /// present is a stall.
    stall_ms: u64,
    /// `VICTORY_STALL_REPORT_MS` (250, 50..60000): stalls at least this long
    /// get a report.
    report_ms: u64,
    /// `VICTORY_STALL_SAMPLE_MS` (20, 5..200): how often a stall is sampled.
    sample_ms: u64,
    /// `VICTORY_STALL_IP` (default on): `0` never suspends a thread to read
    /// its instruction pointer and stack (no code places in reports).
    ip: bool,
    /// `VICTORY_STALL_REPORTS` (20, 1..120): reports a minute for stalls under
    /// 1 s. Stalls of 1 s or more always get one, at most 60 a minute.
    reports: usize,
}

impl Switches {
    /// The switches as `var` gives them (the environment, or a test's).
    fn read_with(var: impl Fn(&str) -> Option<String>) -> Switches {
        let on = |name: &str| var(name).is_none_or(|v| v.trim() != "0");
        let number = |name: &str, default, low, high| number(var(name).as_deref(), default, low, high);
        Switches {
            // On unless "0": the watchdog thread and everything it writes.
            watch: on("VICTORY_STALL_WATCH"),
            // Milliseconds without a title present that make a stall.
            stall_ms: number("VICTORY_STALL_MS", 100, 20, 10_000),
            // Milliseconds of stall from which a report is written.
            report_ms: number("VICTORY_STALL_REPORT_MS", 250, 50, 60_000),
            // Milliseconds between samples during a stall.
            sample_ms: number("VICTORY_STALL_SAMPLE_MS", 20, 5, 200),
            // On unless "0": suspend the title's role threads to read where they are.
            ip: on("VICTORY_STALL_IP"),
            // Reports a minute for stalls under 1 s.
            reports: number("VICTORY_STALL_REPORTS", 20, 1, 120) as usize,
        }
    }
}

/// `text` as a whole number, clamped to `low..=high`; `default` if it is not
/// one (or missing).
fn number(text: Option<&str>, default: u64, low: u64, high: u64) -> u64 {
    text.and_then(|t| t.trim().parse::<u64>().ok()).map_or(default, |n| n.clamp(low, high))
}

/// The switches (`VICTORY_STALL_WATCH`, `VICTORY_STALL_MS`,
/// `VICTORY_STALL_REPORT_MS`, `VICTORY_STALL_SAMPLE_MS`, `VICTORY_STALL_IP`,
/// `VICTORY_STALL_REPORTS`; see [`Switches`]), read once.
fn switches() -> Switches {
    static READ: OnceLock<Switches> = OnceLock::new();
    *READ.get_or_init(|| Switches::read_with(|name| std::env::var(name).ok()))
}

// --- start ----------------------------------------------------------------------

/// Starts the watchdog thread (`victory-stall`) unless `VICTORY_STALL_WATCH=0`.
/// Call once, before the title's main thread: a thread started later runs
/// the title's thread-attach code. Also has the GPU side write out the log
/// before it ends the process.
pub fn start() {
    victory_gpu::set_before_exit(write_out_log);
    let s = switches();
    if !s.watch {
        return;
    }
    match std::thread::Builder::new().name("victory-stall".into()).spawn(move || watch(s)) {
        Ok(_) => tracing::info!(
            "the stall watchdog runs: no title present for {} ms is a stall (VICTORY_STALL_MS), sampled every {} ms \
             (VICTORY_STALL_SAMPLE_MS), reported from {} ms (VICTORY_STALL_REPORT_MS), at most {} reports a minute under \
             1 s (VICTORY_STALL_REPORTS), instruction pointers {} (VICTORY_STALL_IP=0: not read); a line a second \
             (VICTORY_STALL_WATCH=0: no watchdog)",
            s.stall_ms,
            s.sample_ms,
            s.report_ms,
            s.reports,
            if s.ip { "read" } else { "not read" }
        ),
        Err(error) => tracing::warn!(%error, "the stall watchdog could not start (VICTORY_STALL_WATCH)"),
    }
}

/// Before the GPU side ends the process (`set_before_exit`): queued log
/// lines go out first. `std::process::exit` ends the process at once, so a
/// flush is enough.
fn write_out_log() {
    let _ = log_writer::flush(Duration::from_millis(500));
}

/// The watchdog thread.
fn watch(s: Switches) {
    use windows_sys::Win32::System::Threading::{GetCurrentThread, SetThreadPriority, THREAD_PRIORITY_ABOVE_NORMAL};
    // SAFETY: this thread's own priority.
    unsafe { SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_ABOVE_NORMAL) };
    let run = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| Watch::new(s).run()));
    if run.is_err() {
        tracing::warn!("the stall watchdog stopped after an error of its own (VICTORY_STALL_WATCH=0: not started)");
    }
}

// --- thread states and wait reasons ------------------------------------------------

/// Thread states (`KTHREAD_STATE`) as the snapshot gives them.
const READY: u32 = 1;
const RUNNING: u32 = 2;
const STANDBY: u32 = 3;
const WAITING: u32 = 5;
const TRANSITION: u32 = 6;
const DEFERRED_READY: u32 = 7;

/// Wait reasons (`KWAIT_REASON`) the buckets name.
mod reason {
    pub const EXECUTIVE: u32 = 0;
    pub const FREE_PAGE: u32 = 1;
    pub const PAGE_IN: u32 = 2;
    pub const DELAY_EXECUTION: u32 = 4;
    pub const USER_REQUEST: u32 = 6;
    pub const WR_FREE_PAGE: u32 = 8;
    pub const WR_PAGE_IN: u32 = 9;
    pub const WR_DELAY_EXECUTION: u32 = 11;
    pub const WR_USER_REQUEST: u32 = 13;
    pub const WR_QUEUE: u32 = 15;
    pub const WR_LPC_RECEIVE: u32 = 16;
    pub const WR_LPC_REPLY: u32 = 17;
    pub const WR_VIRTUAL_MEMORY: u32 = 18;
    pub const WR_PAGE_OUT: u32 = 19;
    pub const WR_KEYED_EVENT: u32 = 21;
    pub const WR_RESOURCE: u32 = 27;
    pub const WR_PUSH_LOCK: u32 = 28;
    pub const WR_MUTEX: u32 = 29;
    pub const WR_FAST_MUTEX: u32 = 34;
    pub const WR_GUARDED_MUTEX: u32 = 35;
    pub const WR_ALERT_BY_THREAD_ID: u32 = 37;
}

/// The wait reasons by number, as Windows names them (`KWAIT_REASON`).
const WAIT_REASONS: [&str; 42] = [
    "Executive",
    "FreePage",
    "PageIn",
    "PoolAllocation",
    "DelayExecution",
    "Suspended",
    "UserRequest",
    "WrExecutive",
    "WrFreePage",
    "WrPageIn",
    "WrPoolAllocation",
    "WrDelayExecution",
    "WrSuspended",
    "WrUserRequest",
    "WrSpare0",
    "WrQueue",
    "WrLpcReceive",
    "WrLpcReply",
    "WrVirtualMemory",
    "WrPageOut",
    "WrRendezvous",
    "WrKeyedEvent",
    "WrTerminated",
    "WrProcessInSwap",
    "WrCpuRateControl",
    "WrCalloutStack",
    "WrKernel",
    "WrResource",
    "WrPushLock",
    "WrMutex",
    "WrQuantumEnd",
    "WrDispatchInt",
    "WrPreempted",
    "WrYieldExecution",
    "WrFastMutex",
    "WrGuardedMutex",
    "WrRundown",
    "WrAlertByThreadId",
    "WrDeferredPreempt",
    "WrPhysicalFault",
    "WrIoRing",
    "WrMdlCache",
];

/// Wait reasons counted per role thread: those named, and one place for any other.
const REASONS: usize = WAIT_REASONS.len() + 1;

/// What a thread was doing at a sample, in the report's words.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Bucket {
    /// Running on a processor.
    Running,
    /// Ready, Standby, DeferredReady: it could run but had no processor.
    Ready,
    /// Waiting for memory or a page from disk, or its stack paged out
    /// (Transition).
    Paging,
    /// Waiting on events, fences, semaphores, I/O.
    Objects,
    /// In `Sleep`.
    Sleeping,
    /// On a lock or condition variable: SRW locks, critical sections,
    /// `WaitOnAddress`, Rust's own locks.
    Locks,
    /// Any other wait or state.
    Other,
}

const BUCKETS: usize = 7;

impl Bucket {
    const ALL: [Bucket; BUCKETS] =
        [Bucket::Running, Bucket::Ready, Bucket::Paging, Bucket::Objects, Bucket::Sleeping, Bucket::Locks, Bucket::Other];

    const fn name(self) -> &'static str {
        match self {
            Bucket::Running => "running",
            Bucket::Ready => "ready",
            Bucket::Paging => "paging",
            Bucket::Objects => "waiting on objects",
            Bucket::Sleeping => "sleeping",
            Bucket::Locks => "locks",
            Bucket::Other => "other",
        }
    }
}

/// The bucket of a thread in `state` (and, waiting, for `wait_reason`).
fn bucket(state: u32, wait_reason: u32) -> Bucket {
    use reason::*;
    match state {
        RUNNING => Bucket::Running,
        READY | STANDBY | DEFERRED_READY => Bucket::Ready,
        TRANSITION => Bucket::Paging,
        WAITING => match wait_reason {
            FREE_PAGE | PAGE_IN | WR_FREE_PAGE | WR_PAGE_IN | WR_VIRTUAL_MEMORY | WR_PAGE_OUT => Bucket::Paging,
            EXECUTIVE | USER_REQUEST | WR_USER_REQUEST | WR_QUEUE | WR_LPC_RECEIVE | WR_LPC_REPLY => Bucket::Objects,
            DELAY_EXECUTION | WR_DELAY_EXECUTION => Bucket::Sleeping,
            WR_ALERT_BY_THREAD_ID | WR_KEYED_EVENT | WR_PUSH_LOCK | WR_RESOURCE | WR_MUTEX | WR_FAST_MUTEX
            | WR_GUARDED_MUTEX => Bucket::Locks,
            _ => Bucket::Other,
        },
        _ => Bucket::Other,
    }
}

// --- thread classes -------------------------------------------------------------

/// Whose a thread is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Class {
    /// The title's: it starts in a title image (`victory-image-*.dll`) or in
    /// ucrtbase, is `title-main` or a thread that runs the title's XAsync
    /// callbacks (`title-xasync`), or has a role (presents, submits lists,
    /// waits for frames).
    Title,
    /// Ours: named `victory-*`, `dstorage N`, `mapping N`, `hid-pad`, or a
    /// Rust thread that starts in our exe.
    Ours,
    /// The graphics driver's: it starts in a module under DriverStore or one
    /// named nv*, amd*, igd*.
    Driver,
    /// Direct3D's: it starts in d3d12*, dxgi*.
    D3d,
    /// The system's thread pool: it starts in ntdll.
    Pool,
    /// Anything else (audio, Streamline, ...).
    Other,
}

const CLASSES: usize = 6;

impl Class {
    const ALL: [Class; CLASSES] = [Class::Title, Class::Ours, Class::Driver, Class::D3d, Class::Pool, Class::Other];

    const fn name(self) -> &'static str {
        match self {
            Class::Title => "the title",
            Class::Ours => "ours",
            Class::Driver => "driver",
            Class::D3d => "d3d",
            Class::Pool => "thread pool",
            Class::Other => "other",
        }
    }
}

/// What a module is, for a thread's start and a code place.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ModuleKind {
    /// A title image (`victory-image-<hash>.dll`, the prepared copy).
    Title,
    /// The C runtime the title starts threads through (`_beginthreadex`).
    Ucrt,
    /// Our exe.
    Exe,
    Ntdll,
    /// kernel32, kernelbase.
    Kernel,
    D3d,
    Driver,
    Other,
}

/// The kind of the module at `path` (`is_exe`: it is our exe).
fn module_kind(path: &str, is_exe: bool) -> ModuleKind {
    if is_exe {
        return ModuleKind::Exe;
    }
    let path = path.to_ascii_lowercase();
    let name = path.rsplit(['\\', '/']).next().unwrap_or(&path);
    if name.starts_with("victory-image-") && name.ends_with(".dll") {
        ModuleKind::Title
    } else if name == "ucrtbase.dll" {
        ModuleKind::Ucrt
    } else if name == "ntdll.dll" {
        ModuleKind::Ntdll
    } else if name == "kernelbase.dll" || name == "kernel32.dll" {
        ModuleKind::Kernel
    } else if name.starts_with("d3d12") || name.starts_with("dxgi") {
        ModuleKind::D3d
    } else if path.contains("\\driverstore\\") || ["nv", "amd", "igd"].iter().any(|p| name.starts_with(p)) {
        ModuleKind::Driver
    } else {
        ModuleKind::Other
    }
}

/// Whether a thread's name says it is ours: `victory-*` (and `victory XMA
/// decoder`), `dstorage N`, `mapping N`, `hid-pad`.
fn named_ours(name: &str) -> bool {
    ["victory-", "victory ", "dstorage ", "mapping "].iter().any(|p| name.starts_with(p)) || name == "hid-pad"
}

/// The class of a thread named `name` (empty: none) that starts in a module
/// of kind `start` (`None`: not known). A role makes a thread the title's
/// unless its name says it is ours ([`effective`]).
fn class_of(name: &str, start: Option<ModuleKind>) -> Class {
    if named_ours(name) {
        return Class::Ours;
    }
    // Rust threads that run the title: its main thread, and those that run
    // its XTaskQueue callbacks.
    if name == "title-main" || name == crate::modules::xasync::TITLE_THREAD {
        return Class::Title;
    }
    match start {
        Some(ModuleKind::Title | ModuleKind::Ucrt) => Class::Title,
        Some(ModuleKind::Exe) => Class::Ours,
        Some(ModuleKind::Driver) => Class::Driver,
        Some(ModuleKind::D3d) => Class::D3d,
        Some(ModuleKind::Ntdll) => Class::Pool,
        _ => Class::Other,
    }
}

/// The group of one of our threads: its name without the number at its end
/// (`victory-list-3` and `victory-list-12` are `victory-list`); "unnamed"
/// for none.
fn group_of(name: &str) -> &str {
    let group = name.trim_end_matches(|c: char| c.is_ascii_digit()).trim_end_matches(['-', ' ', '_', '#']);
    if group.is_empty() { "unnamed" } else { group }
}

/// Groups of our threads kept apart; the last place takes the rest.
const GROUPS: usize = 64;

/// A thread as last seen: its class (for the thread created at `created`)
/// and the CPU time it had used then.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Known {
    tid: u32,
    /// Its creation time (100 ns units): a thread id used again is a new thread.
    created: u64,
    class: Class,
    /// Its name says it is ours: a role does not make it the title's.
    named: bool,
    /// Its group ([`group_of`], an index into [`Threads::groups`]) if ours.
    group: u8,
    /// Kernel plus user time (100 ns) at the last snapshot.
    cpu: u64,
    /// The snapshot that last saw it.
    seen: u32,
}

impl Known {
    /// Its class with a role or without.
    fn effective(&self, role: bool) -> Class {
        if role && !self.named { Class::Title } else { self.class }
    }
}

/// The class a thread of a snapshot counts in, in every kind of snapshot:
/// as known ([`Known::effective`], `role`: it has a role now), or, not known
/// (first seen in or near a stall, not classified yet), the title's with a
/// role and none without (in a stall it is counted as new).
fn class_at(known: Option<&Known>, role: bool) -> Option<Class> {
    match known {
        Some(known) => Some(known.effective(role)),
        None => role.then_some(Class::Title),
    }
}

/// What classifying a thread found.
struct Classified {
    class: Class,
    named: bool,
    group: String,
}

/// The threads of the process as last seen, by id; and the names of our
/// groups.
struct Threads {
    list: Vec<Known>,
    groups: Vec<String>,
}

/// The CPU time a snapshot row adds to its thread's class.
struct Accounted {
    known: Known,
    cpu: u64,
}

impl Threads {
    fn new() -> Threads {
        Threads { list: Vec::with_capacity(4096), groups: Vec::with_capacity(GROUPS) }
    }

    /// The thread of `row` in snapshot `seen`: as known, with the CPU time
    /// since the last snapshot; or, new (or its id used again by a new
    /// thread), classified by `classify` if given, with its whole CPU time if
    /// `credit_new`. `None`: new and not classified (in a stall nothing is
    /// added).
    fn account(
        &mut self,
        row: &ThreadRow,
        seen: u32,
        classify: Option<&mut dyn FnMut(u32) -> Classified>,
        credit_new: bool,
    ) -> Option<Accounted> {
        let total = row.kernel.saturating_add(row.user);
        let found = self.list.binary_search_by_key(&row.tid, |k| k.tid);
        if let Ok(at) = found
            && self.list[at].created == row.created
        {
            let known = &mut self.list[at];
            let cpu = total.saturating_sub(known.cpu);
            known.cpu = total;
            known.seen = seen;
            return Some(Accounted { known: *known, cpu });
        }
        let classified = classify?(row.tid);
        let group = if classified.class == Class::Ours { self.group(&classified.group) } else { 0 };
        let known = Known {
            tid: row.tid,
            created: row.created,
            class: classified.class,
            named: classified.named,
            group,
            cpu: total,
            seen,
        };
        match found {
            Ok(at) => self.list[at] = known,
            Err(at) => self.list.insert(at, known),
        }
        Some(Accounted { known, cpu: if credit_new { total } else { 0 } })
    }

    /// The index of group `name`, added if new (the last place takes the
    /// groups beyond).
    fn group(&mut self, name: &str) -> u8 {
        if let Some(at) = self.groups.iter().position(|g| g == name) {
            return at as u8;
        }
        if self.groups.len() < GROUPS - 1 {
            self.groups.push(name.to_owned());
            return (self.groups.len() - 1) as u8;
        }
        if self.groups.len() == GROUPS - 1 {
            self.groups.push("other names".to_owned());
        }
        (GROUPS - 1) as u8
    }

    /// Forgets the threads snapshot `seen` did not see (they ended).
    fn forget_gone(&mut self, seen: u32) {
        self.list.retain(|k| k.seen == seen);
    }
}

// --- the snapshot --------------------------------------------------------------------

/// `SYSTEM_PROCESS_INFORMATION`, x64: 0x100 bytes, its threads after it.
const PROCESS_SIZE: usize = 0x100;
const PROCESS_THREADS: usize = 0x04;
/// `HardFaultCount`, a u32 in what the headers call `Reserved1`.
const PROCESS_HARD_FAULTS: usize = 0x10;
const PROCESS_ID: usize = 0x50;
/// `PageFaultCount` (soft and hard), what the headers call `Reserved4`.
const PROCESS_PAGE_FAULTS: usize = 0x80;
/// `SYSTEM_THREAD_INFORMATION`, x64: 0x50 bytes.
const THREAD_SIZE: usize = 0x50;
const THREAD_KERNEL_TIME: usize = 0x00;
const THREAD_USER_TIME: usize = 0x08;
const THREAD_CREATE_TIME: usize = 0x10;
/// `ClientId.UniqueThread`.
const THREAD_ID: usize = 0x30;
const THREAD_STATE: usize = 0x44;
const THREAD_WAIT_REASON: usize = 0x48;
/// The most threads of our process looked at in one snapshot.
const MOST_THREADS: usize = 8192;

fn u32_at(bytes: &[u8], at: usize) -> u32 {
    bytes.get(at..at + 4).and_then(|b| <[u8; 4]>::try_from(b).ok()).map_or(0, u32::from_le_bytes)
}

fn u64_at(bytes: &[u8], at: usize) -> u64 {
    bytes.get(at..at + 8).and_then(|b| <[u8; 8]>::try_from(b).ok()).map_or(0, u64::from_le_bytes)
}

/// One thread of a snapshot.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct ThreadRow {
    tid: u32,
    /// Kernel and user time used, 100 ns units.
    kernel: u64,
    user: u64,
    /// When it was created (100 ns units since 1601).
    created: u64,
    state: u32,
    wait_reason: u32,
}

impl ThreadRow {
    fn parse(entry: &[u8]) -> ThreadRow {
        ThreadRow {
            tid: u64_at(entry, THREAD_ID) as u32,
            kernel: u64_at(entry, THREAD_KERNEL_TIME),
            user: u64_at(entry, THREAD_USER_TIME),
            created: u64_at(entry, THREAD_CREATE_TIME),
            state: u32_at(entry, THREAD_STATE),
            wait_reason: u32_at(entry, THREAD_WAIT_REASON),
        }
    }
}

/// Our process in a snapshot.
struct ProcessView<'a> {
    hard_faults: u32,
    page_faults: u32,
    threads: &'a [u8],
}

impl ProcessView<'_> {
    fn threads(&self) -> impl Iterator<Item = ThreadRow> + '_ {
        self.threads.chunks_exact(THREAD_SIZE).map(ThreadRow::parse)
    }
}

/// Process `pid` in a `SystemProcessInformation` snapshot `buf`. The entries
/// are chained by `NextEntryOffset` (0 ends the list); each entry's threads
/// follow it, as many as fit before the next entry.
fn find_process(buf: &[u8], pid: u64) -> Option<ProcessView<'_>> {
    let mut at = 0usize;
    loop {
        let entry = buf.get(at..)?;
        if entry.len() < PROCESS_SIZE {
            return None;
        }
        let next = u32_at(entry, 0) as usize;
        if u64_at(entry, PROCESS_ID) == pid {
            let end = if next == 0 { entry.len() } else { next.min(entry.len()) };
            let room = end.saturating_sub(PROCESS_SIZE) / THREAD_SIZE;
            let count = (u32_at(entry, PROCESS_THREADS) as usize).min(room).min(MOST_THREADS);
            return Some(ProcessView {
                hard_faults: u32_at(entry, PROCESS_HARD_FAULTS),
                page_faults: u32_at(entry, PROCESS_PAGE_FAULTS),
                threads: &entry[PROCESS_SIZE..PROCESS_SIZE + count * THREAD_SIZE],
            });
        }
        if next == 0 {
            return None;
        }
        at = at.checked_add(next)?;
    }
}

#[link(name = "ntdll", kind = "raw-dylib")]
unsafe extern "system" {
    /// `(class, buffer, length, length needed out)`: an NTSTATUS. Class 5
    /// (`SystemProcessInformation`) gives every process and its threads.
    fn NtQuerySystemInformation(class: i32, info: *mut std::ffi::c_void, length: u32, returned: *mut u32) -> i32;
    /// `(thread, class, buffer, length, length out)`: an NTSTATUS. Class 9
    /// (`ThreadQuerySetWin32StartAddress`) gives the address the thread was
    /// started at.
    fn NtQueryInformationThread(
        thread: *mut std::ffi::c_void,
        class: i32,
        info: *mut std::ffi::c_void,
        length: u32,
        returned: *mut u32,
    ) -> i32;
}

const SYSTEM_PROCESS_INFORMATION: i32 = 5;
const THREAD_QUERY_SET_WIN32_START_ADDRESS: i32 = 9;
const STATUS_INFO_LENGTH_MISMATCH: i32 = 0xC000_0004_u32 as i32;
const STATUS_BUFFER_TOO_SMALL: i32 = 0xC000_0023_u32 as i32;

/// Where snapshots are taken: made with room for a busy system, grown only
/// outside a stall.
struct Snapshot {
    buf: Vec<u64>,
    /// Bytes the last snapshot used.
    used: usize,
    /// Bytes the system asked for when the buffer was too small.
    wanted: usize,
}

/// 2 MiB: about 25,000 threads system-wide.
const SNAPSHOT_FIRST: usize = 2 << 20;
const SNAPSHOT_MOST: usize = 256 << 20;

impl Snapshot {
    fn new() -> Snapshot {
        Snapshot { buf: vec![0; SNAPSHOT_FIRST / 8], used: 0, wanted: 0 }
    }

    /// Every process and thread now. With `may_grow` (not in a stall) a
    /// buffer the system finds too small is made bigger and the snapshot
    /// taken again; without, the snapshot is lost and the buffer grows the
    /// next time it may.
    fn take(&mut self, may_grow: bool) -> Option<&[u8]> {
        for _ in 0..4 {
            if may_grow && self.wanted > self.buf.len() * 8 {
                self.buf.resize(self.wanted.min(SNAPSHOT_MOST).div_ceil(8), 0);
            }
            let bytes = self.buf.len() * 8;
            let mut returned = 0u32;
            // SAFETY: the buffer has `bytes` bytes and is 8-aligned.
            let status = unsafe {
                NtQuerySystemInformation(
                    SYSTEM_PROCESS_INFORMATION,
                    self.buf.as_mut_ptr().cast(),
                    bytes.min(u32::MAX as usize) as u32,
                    &mut returned,
                )
            };
            if status >= 0 {
                self.used = (returned as usize).min(bytes);
                // SAFETY: `used` bytes of the buffer, which the call wrote.
                return Some(unsafe { std::slice::from_raw_parts(self.buf.as_ptr().cast::<u8>(), self.used) });
            }
            if status != STATUS_INFO_LENGTH_MISMATCH && status != STATUS_BUFFER_TOO_SMALL {
                return None;
            }
            // Room for the processes and threads that start meanwhile.
            self.wanted = (returned as usize).max(bytes) + (returned as usize).max(bytes) / 4 + (256 << 10);
            if !may_grow || bytes >= SNAPSHOT_MOST {
                return None;
            }
        }
        None
    }
}

// --- modules --------------------------------------------------------------------------

/// A loaded module.
struct Module {
    base: usize,
    end: usize,
    kind: ModuleKind,
    /// Its file name.
    name: String,
}

/// The modules of the process, by base: looked up without a call, learnt
/// only while no thread is suspended and outside a stall.
struct Modules {
    list: Vec<Module>,
    /// Our exe's base.
    exe: usize,
    /// Room for `K32EnumProcessModules`.
    handles: Vec<windows_sys::Win32::Foundation::HMODULE>,
}

impl Modules {
    fn new() -> Modules {
        use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
        // SAFETY: our exe's handle, no reference taken.
        let exe = unsafe { GetModuleHandleW(std::ptr::null()) } as usize;
        let mut modules =
            Modules { list: Vec::with_capacity(512), exe, handles: vec![std::ptr::null_mut(); 1024] };
        modules.add(exe);
        modules
    }

    /// The module that holds `address`, if known.
    fn find(&self, address: usize) -> Option<&Module> {
        let at = self.list.partition_point(|m| m.base <= address).checked_sub(1)?;
        let module = &self.list[at];
        (address < module.end).then_some(module)
    }

    fn kind_at(&self, address: usize) -> Option<ModuleKind> {
        self.find(address).map(|m| m.kind)
    }

    /// The start of the function that holds `address` ([`function_start`]) if
    /// a known module holds it, else `address` itself. Code outside every
    /// known image (made at run time) is not looked up: its unwind data may
    /// come from a callback of whoever made it, which may wait on a lock, in
    /// the middle of a stall.
    fn function_of(&self, address: u64) -> u64 {
        if self.find(address as usize).is_some() { function_start(address) } else { address }
    }

    /// `address` as module+offset (the module's file name), or the bare
    /// address if no known module holds it.
    fn place(&self, address: u64) -> String {
        match self.find(address as usize) {
            Some(m) => format!("{}+{:#x}", m.name, address as usize - m.base),
            None => format!("{address:#x}"),
        }
    }

    /// Learns the module that holds `address` (`GetModuleHandleExW`): its
    /// kind. Not while a thread is suspended or in a stall.
    fn learn(&mut self, address: usize) -> Option<ModuleKind> {
        use windows_sys::Win32::System::LibraryLoader::{
            GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS, GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT, GetModuleHandleExW,
        };
        if let Some(kind) = self.kind_at(address) {
            return Some(kind);
        }
        let mut module = std::ptr::null_mut();
        // SAFETY: looks up the module that holds `address`; no reference taken.
        let found = unsafe {
            GetModuleHandleExW(
                GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS | GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT,
                address as *const u16,
                &mut module,
            )
        } != 0;
        if !found {
            return None;
        }
        self.add(module as usize);
        self.kind_at(address)
    }

    /// Adds the module at `base` unless known: its file name
    /// (`GetModuleFileNameW`) and size (its PE header).
    fn add(&mut self, base: usize) {
        use windows_sys::Win32::System::LibraryLoader::GetModuleFileNameW;
        let at = self.list.partition_point(|m| m.base < base);
        if base == 0 || self.list.get(at).is_some_and(|m| m.base == base) {
            return;
        }
        let mut path = [0u16; 1024];
        // SAFETY: `base` is a module's handle; the buffer's length is passed.
        let len = unsafe { GetModuleFileNameW(base as _, path.as_mut_ptr(), path.len() as u32) } as usize;
        let path = String::from_utf16_lossy(&path[..len.min(path.len())]);
        let size = image_size(base).unwrap_or(1);
        let kind = module_kind(&path, base == self.exe);
        let name = path.rsplit(['\\', '/']).next().unwrap_or(&path).to_owned();
        self.list.insert(at, Module { base, end: base.saturating_add(size), kind, name });
    }

    /// Learns every module loaded now and forgets those gone
    /// (`K32EnumProcessModules`). Not while a thread is suspended or in a
    /// stall.
    fn refresh(&mut self) {
        use windows_sys::Win32::System::ProcessStatus::K32EnumProcessModules;
        use windows_sys::Win32::System::Threading::GetCurrentProcess;
        let mut needed = 0u32;
        for _ in 0..3 {
            let bytes = self.handles.len() * size_of::<usize>();
            // SAFETY: the buffer holds `bytes` bytes of module handles.
            let listed = unsafe {
                K32EnumProcessModules(GetCurrentProcess(), self.handles.as_mut_ptr(), bytes as u32, &mut needed)
            } != 0;
            if !listed {
                return;
            }
            if (needed as usize) <= bytes {
                break;
            }
            self.handles.resize(needed as usize / size_of::<usize>() + 64, std::ptr::null_mut());
        }
        let count = (needed as usize / size_of::<usize>()).min(self.handles.len());
        let mut bases: Vec<usize> = self.handles[..count].iter().map(|&h| h as usize).collect();
        bases.sort_unstable();
        self.list.retain(|m| m.base == self.exe || bases.binary_search(&m.base).is_ok());
        for base in bases {
            self.add(base);
        }
    }
}

/// The size of the image whose header `header` begins (`SizeOfImage`).
fn pe_size(header: &[u8]) -> Option<usize> {
    if header.get(..2)? != b"MZ" {
        return None;
    }
    // The NT headers: the signature, the file header (0x14 bytes), then the
    // optional header, whose SizeOfImage is at 0x38 (PE32 and PE32+ alike).
    let nt = u32_at(header, 0x3C) as usize;
    if header.get(nt..nt + 4)? != b"PE\0\0" {
        return None;
    }
    // 0 if the header ends before it.
    let size = u32_at(header, nt + 0x50) as usize;
    (size > 0).then_some(size)
}

/// The size of the loaded image at `base`, from its header (read with
/// `ReadProcessMemory`, which fails rather than faults if it is gone).
fn image_size(base: usize) -> Option<usize> {
    let mut header = [0u8; 4096];
    read_memory(base, &mut header).filter(|&n| n == header.len())?;
    pe_size(&header)
}

/// Copies memory of this process at `at` into `into`: the bytes copied, or
/// `None` if none could be.
fn read_memory(at: usize, into: &mut [u8]) -> Option<usize> {
    use windows_sys::Win32::System::Diagnostics::Debug::ReadProcessMemory;
    use windows_sys::Win32::System::Threading::GetCurrentProcess;
    let mut read = 0usize;
    // SAFETY: the kernel checks the source; `into` is ours, of its length.
    let ok = unsafe { ReadProcessMemory(GetCurrentProcess(), at as _, into.as_mut_ptr().cast(), into.len(), &mut read) };
    (ok != 0).then_some(read)
}

// --- threads: names, starts, instruction pointers -------------------------------------

/// Thread `tid`'s name (empty if none) and start address
/// (`ThreadQuerySetWin32StartAddress`). Allocates: not while a thread is
/// suspended, not in a stall.
fn describe(tid: u32) -> (String, Option<usize>) {
    use windows_sys::Win32::Foundation::{CloseHandle, LocalFree};
    use windows_sys::Win32::System::Threading::{
        GetThreadDescription, OpenThread, THREAD_QUERY_INFORMATION, THREAD_QUERY_LIMITED_INFORMATION,
    };
    // SAFETY: opens a thread of this process for queries.
    let thread = unsafe { OpenThread(THREAD_QUERY_INFORMATION | THREAD_QUERY_LIMITED_INFORMATION, 0, tid) };
    if thread.is_null() {
        return (String::new(), None);
    }
    let mut text: *mut u16 = std::ptr::null_mut();
    // SAFETY: `thread` is open; the system allocates the text (freed below).
    let named = unsafe { GetThreadDescription(thread, &mut text) } >= 0;
    let mut name = String::new();
    if named && !text.is_null() {
        // SAFETY: a NUL-terminated string the system made; read up to 256 units.
        let len = (0..256).take_while(|&i| unsafe { *text.add(i) } != 0).count();
        // SAFETY: `len` units of it, read above.
        name = String::from_utf16_lossy(unsafe { std::slice::from_raw_parts(text, len) });
    }
    if !text.is_null() {
        // SAFETY: the text `GetThreadDescription` allocated.
        unsafe { LocalFree(text.cast()) };
    }
    let mut start = 0usize;
    // SAFETY: writes one pointer-sized start address.
    let status = unsafe {
        NtQueryInformationThread(
            thread,
            THREAD_QUERY_SET_WIN32_START_ADDRESS,
            (&raw mut start).cast(),
            size_of::<usize>() as u32,
            std::ptr::null_mut(),
        )
    };
    // SAFETY: the handle opened above.
    unsafe { CloseHandle(thread) };
    (name, (status >= 0 && start != 0).then_some(start))
}

/// Puts thread `tid` in a class: by name, by role, by the module it starts
/// in. The watchdog's own thread is ours.
fn classify_thread(tid: u32, me: u32, modules: &mut Modules) -> Classified {
    let (name, start) = describe(tid);
    let kind = start.and_then(|address| modules.learn(address));
    let class = if tid == me { Class::Ours } else { class_of(&name, kind) };
    Classified { class, named: tid == me || named_ours(&name), group: group_of(&name).to_owned() }
}

/// Words of stack copied at an instruction-pointer sample.
const STACK_WORDS: usize = 64;

/// `CONTEXT` at the 16-byte alignment `GetThreadContext` wants.
#[repr(C, align(16))]
struct Context(windows_sys::Win32::System::Diagnostics::Debug::CONTEXT);

/// Reads thread `tid`'s instruction pointer and up to [`STACK_WORDS`] words at
/// its stack pointer into `stack`, suspending it for that
/// ([`suspend_and_read`]): what the suspension found and how long it took.
/// `None` if it was not tried: it is this thread, cannot be opened, or is not
/// the thread created at `created` (0: any).
fn read_thread(tid: u32, created: u64, stack: &mut [u64; STACK_WORDS]) -> Option<Suspension> {
    use windows_sys::Win32::Foundation::{CloseHandle, FILETIME};
    use windows_sys::Win32::System::Threading::{
        GetCurrentThreadId, GetThreadTimes, OpenThread, THREAD_GET_CONTEXT, THREAD_QUERY_LIMITED_INFORMATION,
        THREAD_SUSPEND_RESUME,
    };
    // SAFETY: plain query.
    if tid == unsafe { GetCurrentThreadId() } {
        return None;
    }
    // SAFETY: opens a thread of this process to suspend and read it.
    let thread =
        unsafe { OpenThread(THREAD_SUSPEND_RESUME | THREAD_GET_CONTEXT | THREAD_QUERY_LIMITED_INFORMATION, 0, tid) };
    if thread.is_null() {
        return None;
    }
    let mut times = [FILETIME { dwLowDateTime: 0, dwHighDateTime: 0 }; 4];
    let [made, ended, kernel, user] = &mut times;
    // SAFETY: `thread` is open; four FILETIMEs to fill.
    let timed = unsafe { GetThreadTimes(thread, made, ended, kernel, user) } != 0;
    let born = (u64::from(times[0].dwHighDateTime) << 32) | u64::from(times[0].dwLowDateTime);
    let read = if created == 0 || (timed && born == created) {
        Some(suspend_and_read(&mut Win32Thread::new(thread), stack))
    } else {
        None
    };
    // SAFETY: the handle opened above.
    unsafe { CloseHandle(thread) };
    read
}

// --- suspensions ------------------------------------------------------------------

/// What may be called while a thread is suspended, and nothing else: its
/// context and its stack ([`while_suspended`] sees only this). The guard
/// [`Suspended`] is the only `Region` a suspended thread offers, and it lives
/// in a module of its own ([`guard`]), so the trait's `resume`, `suspend`
/// and `clock` cannot be called while the thread is suspended, in the region
/// or in [`suspend_and_read`]: that would not compile. The types do not stop
/// code written directly in the region (an `Instant::now()`, an allocation,
/// a lock, a log); [`suspend_and_read`] lists what runs there, and the
/// double's tests check every call made through the traits.
trait Region {
    /// `GetThreadContext` (the control registers): the instruction and stack
    /// pointers, `None` if it failed.
    fn context(&mut self) -> Option<(u64, u64)>;
    /// `ReadProcessMemory` of `len` bytes (at most the buffer's) at `at` into
    /// `into`, made before: whether all of them were read, and the bytes read.
    fn read(&mut self, at: u64, into: &mut [u64; STACK_WORDS], len: usize) -> (bool, usize);
}

/// The calls one suspension makes ([`suspend_and_read`]): the four Win32
/// operations on a thread, and the clock that times them. [`Win32Thread`]
/// makes them on a thread of this process; the tests put a double in its
/// place, to fail any step and to see every call in order. While the thread
/// is suspended only its [`Region`] part is reachable, through [`Suspended`].
trait Suspendable: Region {
    /// `SuspendThread`: whether the thread is now suspended.
    fn suspend(&mut self) -> bool;
    /// `ResumeThread`: whether it succeeded.
    fn resume(&mut self) -> bool;
    /// Nanoseconds on a monotonic clock, read without allocating or locking.
    fn clock(&mut self) -> u64;
}

/// A thread of this process to suspend and read, with everything that needs
/// made before it is suspended: the process's handle, a `CONTEXT` that asks
/// for the control registers, the clock's epoch.
struct Win32Thread {
    thread: windows_sys::Win32::Foundation::HANDLE,
    process: windows_sys::Win32::Foundation::HANDLE,
    context: Context,
    epoch: Instant,
}

impl Win32Thread {
    /// `thread`: a thread of this process that is not this one, open for
    /// `THREAD_SUSPEND_RESUME | THREAD_GET_CONTEXT`.
    fn new(thread: windows_sys::Win32::Foundation::HANDLE) -> Win32Thread {
        use windows_sys::Win32::System::Diagnostics::Debug::CONTEXT_CONTROL_AMD64;
        use windows_sys::Win32::System::Threading::GetCurrentProcess;
        // SAFETY: CONTEXT is plain data; all zeros is a valid value.
        let mut context: Context = unsafe { std::mem::zeroed() };
        context.0.ContextFlags = CONTEXT_CONTROL_AMD64;
        // SAFETY: this process's pseudo-handle (nothing to close).
        let process = unsafe { GetCurrentProcess() };
        Win32Thread { thread, process, context, epoch: Instant::now() }
    }
}

impl Region for Win32Thread {
    fn context(&mut self) -> Option<(u64, u64)> {
        use windows_sys::Win32::System::Diagnostics::Debug::GetThreadContext;
        // SAFETY: `context` is aligned and asks for the control registers
        // only; the call also waits until the thread has really stopped.
        let got = unsafe { GetThreadContext(self.thread, &mut self.context.0) } != 0;
        got.then_some((self.context.0.Rip, self.context.0.Rsp))
    }

    fn read(&mut self, at: u64, into: &mut [u64; STACK_WORDS], len: usize) -> (bool, usize) {
        use windows_sys::Win32::System::Diagnostics::Debug::ReadProcessMemory;
        let len = len.min(size_of_val(into));
        let mut read = 0usize;
        // SAFETY: the kernel checks the source; `into` has at least `len` bytes.
        let whole = unsafe {
            ReadProcessMemory(self.process, at as usize as *const std::ffi::c_void, into.as_mut_ptr().cast(), len, &mut read)
        } != 0;
        (whole, read)
    }
}

impl Suspendable for Win32Thread {
    fn suspend(&mut self) -> bool {
        use windows_sys::Win32::System::Threading::SuspendThread;
        // SAFETY: a thread of this process that is not this one, open to be
        // suspended.
        let previous = unsafe { SuspendThread(self.thread) };
        previous != u32::MAX
    }

    fn resume(&mut self) -> bool {
        use windows_sys::Win32::System::Threading::ResumeThread;
        // SAFETY: the thread `suspend` suspended.
        let previous = unsafe { ResumeThread(self.thread) };
        previous != u32::MAX
    }

    fn clock(&mut self) -> u64 {
        // `Instant` reads QueryPerformanceCounter: no allocation, no lock.
        self.epoch.elapsed().as_nanos() as u64
    }
}

use guard::Suspended;

/// The guard [`Suspended`], in a module of its own: its fields and its
/// resume are private to this module, so nothing else in the watchdog (not
/// [`suspend_and_read`], not the region, not its tests) can reach the thread
/// it holds or resume it early. Outside, it offers [`Suspended::begin`],
/// [`Suspended::end`] and the thread's [`Region`], nothing else.
mod guard {
    use super::{Region, STACK_WORDS, Suspendable};

    /// A thread [`Suspended::begin`] suspended. It is resumed exactly once:
    /// by [`Suspended::end`] or, on any other way out of the region (an early
    /// return, a panic), when this is dropped. While it lives it holds the
    /// only way to the thread, and offers only the thread's [`Region`]: its
    /// context and its stack.
    #[must_use]
    pub(super) struct Suspended<'a, S: Suspendable> {
        calls: &'a mut S,
        /// `ResumeThread`'s result, once called.
        resumed: Option<bool>,
    }

    impl<'a, S: Suspendable> Suspended<'a, S> {
        /// `SuspendThread`; `None`, and nothing to resume, if it failed.
        pub(super) fn begin(calls: &'a mut S) -> Option<Suspended<'a, S>> {
            if calls.suspend() { Some(Suspended { calls, resumed: None }) } else { None }
        }

        /// `ResumeThread`: whether it succeeded.
        pub(super) fn end(mut self) -> bool {
            self.resume_once()
        }

        /// `ResumeThread` the first time, its result after.
        fn resume_once(&mut self) -> bool {
            match self.resumed {
                Some(resumed) => resumed,
                None => {
                    let resumed = self.calls.resume();
                    self.resumed = Some(resumed);
                    resumed
                }
            }
        }
    }

    /// The region's calls, passed on to the thread; the guard has no others.
    impl<S: Suspendable> Region for Suspended<'_, S> {
        fn context(&mut self) -> Option<(u64, u64)> {
            self.calls.context()
        }

        fn read(&mut self, at: u64, into: &mut [u64; STACK_WORDS], len: usize) -> (bool, usize) {
            self.calls.read(at, into, len)
        }
    }

    impl<S: Suspendable> Drop for Suspended<'_, S> {
        fn drop(&mut self) {
            self.resume_once();
        }
    }
}

/// What one suspension of a thread found, and how long it stayed suspended.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Suspension {
    /// `SuspendThread` succeeded (if not, nothing else happened).
    suspended: bool,
    /// The instruction pointer, if `GetThreadContext` succeeded.
    rip: Option<u64>,
    /// Bytes of stack copied.
    bytes: usize,
    /// Not a byte of the stack could be read (the context could).
    stack_failed: bool,
    /// `ResumeThread` succeeded.
    resumed: bool,
    /// From immediately before `SuspendThread` until `ResumeThread` had
    /// returned, ns.
    took_ns: u64,
}

impl Suspension {
    /// The instruction pointer and the words of stack read, if the context
    /// was read.
    fn ip(&self) -> Option<(u64, usize)> {
        self.rip.map(|rip| (rip, self.bytes / 8))
    }
}

/// Suspends a thread, reads its instruction pointer and the stack above its
/// stack pointer into `stack`, and resumes it; times the suspension from
/// immediately before `SuspendThread` until `ResumeThread` has returned.
///
/// The complete list of calls made while the thread is suspended, between
/// `SuspendThread` and `ResumeThread` ([`while_suspended`]):
/// - `GetThreadContext`, once, into the `CONTEXT` made before;
/// - `ReadProcessMemory` of the stack into `stack` (made before), once, and
///   once more, up to the end of the stack's page, if the first could not
///   read all of it.
///
/// Nothing else: no allocation, lock, log, module lookup,
/// `RtlLookupFunctionEntry`, tally or formatting, and no call that could wait
/// for what the suspended thread holds (the heap's, the loader's or the log's
/// lock). All of that runs after `ResumeThread` has returned. The clock
/// (`QueryPerformanceCounter`, through `Instant`) is read immediately before
/// `SuspendThread` and immediately after `ResumeThread`. A successful
/// `SuspendThread` is followed by exactly one `ResumeThread` on every path,
/// a failure or a panic among them ([`Suspended`]); a failed one by none.
fn suspend_and_read<S: Suspendable>(calls: &mut S, stack: &mut [u64; STACK_WORDS]) -> Suspension {
    let began = calls.clock();
    let Some(mut held) = Suspended::begin(calls) else {
        return Suspension::default();
    };
    // --- suspended: GetThreadContext and ReadProcessMemory only (the guard
    // offers nothing else, its fields are private to its module, and it
    // holds `calls` until it ends) ---
    let (rip, bytes, stack_failed) = while_suspended(&mut held, stack);
    let resumed = held.end();
    // --- resumed: from here on anything may run ---
    let took_ns = calls.clock().saturating_sub(began);
    Suspension { suspended: true, rip, bytes, stack_failed, resumed, took_ns }
}

/// The region of [`suspend_and_read`] while the thread is suspended:
/// `GetThreadContext`, then `ReadProcessMemory` of the stack (twice if the
/// first could not read all of it). The instruction pointer (`None`: no
/// context), the bytes of stack read, and whether not one could be. It is
/// given only the thread's [`Region`].
fn while_suspended<R: Region>(thread: &mut R, stack: &mut [u64; STACK_WORDS]) -> (Option<u64>, usize, bool) {
    let Some((rip, rsp)) = thread.context() else {
        return (None, 0, false);
    };
    let bytes = size_of_val(stack);
    let (whole, read) = thread.read(rsp, stack, bytes);
    if whole {
        return (Some(rip), read, false);
    }
    // The stack ends within the words asked for: up to its page's end.
    let len = (4096 - (rsp as usize & 4095)).min(bytes);
    let (_, read) = thread.read(rsp, stack, len);
    (Some(rip), read, read == 0)
}

/// Threads suspended to read where they were, and how long each stayed
/// suspended (0.10.6.2.1): for the line a second and a stall's report.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Suspensions {
    /// Successful `SuspendThread`s.
    count: u32,
    /// How long the threads stayed suspended, from immediately before
    /// `SuspendThread` until `ResumeThread` had returned: in all and the
    /// longest, ns.
    total_ns: u64,
    longest_ns: u64,
    /// Failures by step: `SuspendThread` (the thread was not suspended),
    /// `GetThreadContext`, `ReadProcessMemory` of the stack (not a byte
    /// read), `ResumeThread`.
    failed_suspend: u32,
    failed_context: u32,
    failed_stack: u32,
    failed_resume: u32,
}

impl Suspensions {
    const NONE: Suspensions = Suspensions {
        count: 0,
        total_ns: 0,
        longest_ns: 0,
        failed_suspend: 0,
        failed_context: 0,
        failed_stack: 0,
        failed_resume: 0,
    };

    fn note(&mut self, one: &Suspension) {
        if !one.suspended {
            self.failed_suspend = self.failed_suspend.saturating_add(1);
            return;
        }
        self.count = self.count.saturating_add(1);
        self.total_ns = self.total_ns.saturating_add(one.took_ns);
        self.longest_ns = self.longest_ns.max(one.took_ns);
        if one.rip.is_none() {
            self.failed_context = self.failed_context.saturating_add(1);
        } else if one.stack_failed {
            self.failed_stack = self.failed_stack.saturating_add(1);
        }
        if !one.resumed {
            self.failed_resume = self.failed_resume.saturating_add(1);
        }
    }

    fn average_ns(&self) -> u64 {
        self.total_ns.checked_div(u64::from(self.count)).unwrap_or(0)
    }

    fn failures(&self) -> u32 {
        [self.failed_suspend, self.failed_context, self.failed_stack, self.failed_resume]
            .into_iter()
            .fold(0, u32::saturating_add)
    }
}

/// The words about suspensions in the line a second and a report's first
/// line; the failures by step only if there were any.
fn suspensions_clause(n: &Suspensions) -> String {
    let mut text = format!(
        "threads suspended {} times, {:.1} ms in all (longest {} us, average {} us)",
        n.count,
        n.total_ns as f64 / 1e6,
        n.longest_ns / 1000,
        n.average_ns() / 1000
    );
    if n.failures() > 0 {
        let _ = write!(
            text,
            ", failed at SuspendThread {}, GetThreadContext {}, ReadProcessMemory {}, ResumeThread {}",
            n.failed_suspend, n.failed_context, n.failed_stack, n.failed_resume
        );
    }
    text
}

/// Successful `SuspendThread`s and `ResumeThread`s since the watchdog
/// started (0.10.6.2.1). Every successful suspension is followed by exactly
/// one `ResumeThread` ([`Suspended`]): only a `ResumeThread` that failed
/// makes the two differ, and then a thread may still be suspended.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Balance {
    suspended: u64,
    resumed: u64,
    /// When the last warning was logged (the clock plus one; 0: never) and
    /// the counts it named.
    warned_at: u64,
    warned: (u64, u64),
}

impl Balance {
    fn note(&mut self, one: &Suspension) {
        if one.suspended {
            self.suspended += 1;
            self.resumed += u64::from(one.resumed);
        }
    }

    /// The warning to log at `now` (no thread suspended then) if the counts
    /// differ: once for each new difference, at most once a minute. The
    /// counting goes on either way.
    fn warning(&mut self, now: u64) -> Option<String> {
        let gap = self.suspended.abs_diff(self.resumed);
        if gap == 0
            || gap == self.warned.0.abs_diff(self.warned.1)
            || (self.warned_at != 0 && age_us(self.warned_at, now) < MINUTE_US)
        {
            return None;
        }
        self.warned_at = now + 1;
        self.warned = (self.suspended, self.resumed);
        Some(format!(
            "the stall watchdog suspended threads {} times and resumed them {} times: a ResumeThread failed, and a \
             thread may still be suspended (VICTORY_STALL_IP=0: none suspended)",
            self.suspended, self.resumed
        ))
    }
}

/// What one suspension the watchdog tried adds up (0.10.6.2.1), after the
/// thread was resumed: the same result goes to the second's tally (the line
/// a second), the stall's (its report's first line) and the balance of
/// suspends and resumes (the warning after a failed `ResumeThread`).
fn tally(one: &Suspension, window: &mut Window, stall: &mut Stall, balance: &mut Balance) {
    window.suspensions.note(one);
    stall.suspensions.note(one);
    balance.note(one);
}

/// A sample's role threads read where they were, one at a time: `sampled`
/// holds (thread id, creation time, may be suspended) for each role thread
/// the snapshot found. `read` suspends one, reads it into `stack` and resumes
/// it ([`read_thread`] in the watchdog; `None`: not tried). After each has
/// been resumed, every result goes to [`tally`], and the role's tally in
/// `stall` gets the code read (its function in `modules`, and where a wait
/// outside the title and our exe was called from) or a failed read. Then,
/// with no thread suspended, the warning to log at `now` if suspends and
/// resumes no longer balance ([`Balance::warning`]).
#[allow(clippy::too_many_arguments)] // the watchdog's parts this fills, each its own
fn suspend_roles(
    sampled: &[(u32, u64, bool)],
    mut read: impl FnMut(u32, u64, &mut [u64; STACK_WORDS]) -> Option<Suspension>,
    window: &mut Window,
    stall: &mut Stall,
    balance: &mut Balance,
    modules: &Modules,
    stack: &mut [u64; STACK_WORDS],
    now: u64,
) -> Option<String> {
    for &(tid, created, may_suspend) in sampled {
        if !may_suspend {
            continue;
        }
        // Suspended and resumed within: everything below runs with no
        // thread suspended.
        let tried = read(tid, created, stack);
        if let Some(one) = &tried {
            tally(one, window, stall, balance);
        }
        let Some(role) = stall.role(tid) else { continue };
        let Some((rip, words)) = tried.and_then(|one| one.ip()) else {
            role.ip_failed += 1;
            continue;
        };
        role.ip_read += 1;
        role.places.add(modules.function_of(rip));
        let in_title_or_exe = |at: u64| matches!(modules.kind_at(at as usize), Some(ModuleKind::Title | ModuleKind::Exe));
        // Only words in the title or our exe are looked up.
        if !in_title_or_exe(rip)
            && let Some(chain) = called_from(&stack[..words.min(STACK_WORDS)], in_title_or_exe, function_entry)
        {
            role.called.add(chain);
        }
    }
    balance.warning(now)
}

/// The start of the function that holds `address`, from its unwind data
/// (`RtlLookupFunctionEntry`); `None` for code without any, or not code.
/// Not while a thread is suspended.
fn function_entry(address: u64) -> Option<u64> {
    use windows_sys::Win32::System::Diagnostics::Debug::RtlLookupFunctionEntry;
    let mut image = 0u64;
    // SAFETY: looks up the function table entry covering `address`, if any.
    let entry = unsafe { RtlLookupFunctionEntry(address, &mut image, std::ptr::null_mut()) };
    // SAFETY: a non-null entry of a loaded image's function table.
    (!entry.is_null()).then(|| image + u64::from(unsafe { (*entry).BeginAddress }))
}

/// The start of the function that holds `address` ([`function_entry`]), or
/// `address` itself (a leaf function, code without unwind data).
fn function_start(address: u64) -> u64 {
    function_entry(address).unwrap_or(address)
}

/// Where a wait outside the title and our exe was called from: the starts of
/// the first two distinct functions of the title or our exe
/// (`in_title_or_exe`) that words of `stack` point into, nearest first (the
/// second 0 if there is none). `function_of` gives the start of the function
/// that holds a word, `None` if it is not code: a return address is in a
/// function with unwind data (the caller calls, so it has some), most data
/// pointers are not. Two, because the nearest is often a wrapper every such
/// wait goes through (std's lock or condition variable), and the one that
/// called it says whose wait it was.
fn called_from(
    stack: &[u64],
    in_title_or_exe: impl Fn(u64) -> bool,
    function_of: impl Fn(u64) -> Option<u64>,
) -> Option<[u64; 2]> {
    let mut chain = [0u64; 2];
    let mut found = 0;
    for &word in stack {
        if !in_title_or_exe(word) {
            continue;
        }
        let Some(start) = function_of(word) else { continue };
        if found == 1 && chain[0] == start {
            continue;
        }
        chain[found] = start;
        found += 1;
        if found == chain.len() {
            break;
        }
    }
    (found > 0).then_some(chain)
}

// --- counting -------------------------------------------------------------------------

/// Counts per key, for up to `N` keys (more are counted as missed).
#[derive(Clone, Copy)]
struct Tally<K, const N: usize> {
    keys: [K; N],
    counts: [u32; N],
    len: usize,
    missed: u32,
}

impl<K: Copy + Ord, const N: usize> Tally<K, N> {
    /// None counted (`empty` fills the places not used).
    const fn new(empty: K) -> Tally<K, N> {
        Tally { keys: [empty; N], counts: [0; N], len: 0, missed: 0 }
    }

    fn add(&mut self, key: K) {
        if let Some(at) = self.keys[..self.len].iter().position(|&k| k == key) {
            self.counts[at] = self.counts[at].saturating_add(1);
        } else if self.len < N {
            self.keys[self.len] = key;
            self.counts[self.len] = 1;
            self.len += 1;
        } else {
            self.missed = self.missed.saturating_add(1);
        }
    }

    /// The `n` most counted, most first.
    fn top(&self, n: usize) -> Vec<(K, u32)> {
        let mut all: Vec<(K, u32)> = self.keys[..self.len].iter().copied().zip(self.counts[..self.len].iter().copied()).collect();
        all.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
        all.truncate(n);
        all
    }
}

/// `part` of `whole` in whole percent, rounded.
fn percent(part: u64, whole: u64) -> u64 {
    (part * 100 + whole / 2).checked_div(whole).unwrap_or(0)
}

/// The age at `now` of a stamp of the shared clock (`now_us()` plus one; 0:
/// none), in µs.
fn age_us(stamp: u64, now: u64) -> u64 {
    if stamp == 0 { 0 } else { (now + 1).saturating_sub(stamp) }
}

// --- rate limits ------------------------------------------------------------------------

/// When reports were made within the last minute, for up to `cap` of them.
struct Recent {
    at: [u64; 120],
    next: usize,
    cap: usize,
}

const MINUTE_US: u64 = 60_000_000;
/// Stalls this long or longer are always reported (at most
/// [`LONG_PER_MINUTE`] a minute).
const LONG_US: u64 = 1_000_000;
const LONG_PER_MINUTE: usize = 60;

impl Recent {
    const fn new(cap: usize) -> Recent {
        Recent { at: [0; 120], next: 0, cap }
    }

    fn within_a_minute(&self, now: u64) -> usize {
        self.at[..self.cap].iter().filter(|&&t| t != 0 && age_us(t, now) < MINUTE_US).count()
    }

    fn note(&mut self, now: u64) {
        self.at[self.next] = now + 1;
        self.next = (self.next + 1) % self.cap;
    }
}

/// The reports' rate limits: `VICTORY_STALL_REPORTS` a minute for stalls
/// under 1 s, at most 60 a minute for longer ones.
struct RateLimit {
    short: Recent,
    long: Recent,
}

impl RateLimit {
    const fn new() -> RateLimit {
        RateLimit { short: Recent::new(120), long: Recent::new(LONG_PER_MINUTE) }
    }

    /// Whether a stall of `took_us` that ended at `now` gets a report (noted
    /// if so), with `per_minute` reports a minute for stalls under 1 s.
    fn allow(&mut self, now: u64, took_us: u64, per_minute: usize) -> bool {
        let (recent, most) =
            if took_us >= LONG_US { (&mut self.long, LONG_PER_MINUTE) } else { (&mut self.short, per_minute.clamp(1, 120)) };
        if recent.within_a_minute(now) >= most {
            return false;
        }
        recent.note(now);
        true
    }
}

// --- stall detection ----------------------------------------------------------------------

/// What a look at the title's presents found.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Look {
    Nothing,
    /// No present for a stall's length: since the last one (its stamp).
    Begins { since: u64 },
    /// The title presented again after a stall of `took_us`.
    Ends { took_us: u64 },
}

/// Tells stalls from the title's present count and the stamp of its last
/// present ([`victory_gpu::now_us`] plus one). Armed by the first present.
struct Detector {
    gap_us: u64,
    presents: u64,
    armed: bool,
    /// The stamp of the present a stall under way began after.
    since: Option<u64>,
}

impl Detector {
    const fn new(gap_us: u64) -> Detector {
        Detector { gap_us, presents: 0, armed: false, since: None }
    }

    fn look(&mut self, now: u64, presents: u64, last: u64) -> Look {
        if presents != self.presents {
            self.presents = presents;
            self.armed = true;
            if let Some(since) = self.since.take() {
                // The count moves before the stamp: if the stamp is still the
                // old one, the present is now.
                let end = if last > since { last } else { now + 1 };
                return Look::Ends { took_us: end.saturating_sub(since) };
            }
            return Look::Nothing;
        }
        if self.armed && self.since.is_none() && last != 0 && age_us(last, now) >= self.gap_us {
            self.since = Some(last);
            return Look::Begins { since: last };
        }
        Look::Nothing
    }
}

/// Whether the line a second at `now` may make calls that can wait on
/// another thread (the card's memory, the list of modules, naming new
/// threads): not in a stall, and not once the title has gone half of
/// `VICTORY_STALL_MS` (`stall_ms`) without a present (its last stamped
/// `last_present`). A call held up across a freeze would keep the watchdog
/// from seeing it; what is skipped is done on a later quiet second.
fn quiet(in_stall: bool, last_present: u64, now: u64, stall_ms: u64) -> bool {
    !in_stall && age_us(last_present, now) < stall_ms * 1000 / 2
}

/// How long the watchdog was away between its look at `last` (`None`: no
/// look yet) and the one at `now`, if `VICTORY_STALL_MS` (`stall_ms`) or
/// more: long enough for a stall to begin and end unseen.
fn held_up(last: Option<u64>, now: u64, stall_ms: u64) -> Option<u64> {
    let gap = now.saturating_sub(last?);
    (gap >= stall_ms * 1000).then_some(gap)
}

/// The time between samples `stalled_us` into a stall:
/// `VICTORY_STALL_SAMPLE_MS`, and after 5 s no shorter than 200 ms (a title
/// that stopped presenting for long costs five snapshots a second, not fifty).
fn period_us(sample_ms: u64, stalled_us: u64) -> u64 {
    let ms = if stalled_us >= 5_000_000 { sample_ms.max(200) } else { sample_ms };
    ms * 1000
}

/// The length bucket of a stall that ended (under 250 ms, under 1 s, longer).
fn length_bucket(took_us: u64) -> usize {
    match took_us {
        0..250_000 => 0,
        250_000..1_000_000 => 1,
        _ => 2,
    }
}

// --- what a stall gathers ------------------------------------------------------------------

/// A class's samples during a stall.
#[derive(Clone, Copy)]
struct ClassTally {
    /// Thread samples per [`Bucket`].
    states: [u32; BUCKETS],
    /// The most threads of the class at a sample.
    threads: u32,
    /// CPU time used (100 ns).
    cpu: u64,
}

impl ClassTally {
    const EMPTY: ClassTally = ClassTally { states: [0; BUCKETS], threads: 0, cpu: 0 };
}

/// Role threads followed in one stall.
const ROLE_THREADS: usize = 6;
/// Role threads a report shows.
const ROLE_LINES: usize = 5;
/// Activity labels ([`Activity::from_u8`]).
const LABELS: usize = 11;

const PRESENTS: u8 = 1;
const WAITS_FOR_FRAMES: u8 = 2;
const SUBMITS_LISTS: u8 = 4;

/// One of the title's threads with a role, sampled during a stall.
#[derive(Clone, Copy)]
struct RoleTally {
    tid: u32,
    /// Its roles ([`PRESENTS`], [`WAITS_FOR_FRAMES`], [`SUBMITS_LISTS`]).
    roles: u8,
    /// Samples that found it, and its states then.
    seen: u32,
    states: [u32; BUCKETS],
    /// Its wait reasons (the last place: any other).
    waits: [u32; REASONS],
    /// Our activity labels on it.
    labels: [u32; LABELS],
    /// Instruction pointers read, and those that could not be.
    ip_read: u32,
    ip_failed: u32,
    /// The functions its instruction pointer was in (their starts; outside
    /// every known module, the pointer itself).
    places: Tally<u64, 32>,
    /// Where a wait outside the title and our exe was called from: the first
    /// two distinct functions of the title or our exe on its stack
    /// ([`called_from`]).
    called: Tally<[u64; 2], 16>,
}

impl RoleTally {
    const EMPTY: RoleTally = RoleTally {
        tid: 0,
        roles: 0,
        seen: 0,
        states: [0; BUCKETS],
        waits: [0; REASONS],
        labels: [0; LABELS],
        ip_read: 0,
        ip_failed: 0,
        places: Tally::new(0),
        called: Tally::new([0; 2]),
    };
}

/// The longest each host phase was seen during a stall, in µs.
#[derive(Clone, Copy, Debug, Default)]
struct Longest {
    submit: (u64, &'static str),
    line: (u64, &'static str),
    at_present: u64,
    in_dxgi: u64,
    card_idle: u64,
    resident: u64,
}

/// What a stall gathered: made once, cleared at each stall's start.
struct Stall {
    /// The stamp of the last present before it, and when it was seen.
    since: u64,
    seen_at: u64,
    samples: u32,
    /// Samples whose snapshot was lost (the buffer was too small).
    lost: u32,
    /// The most threads at a sample not classified yet (new in the stall).
    unknown: u32,
    /// The process's hard and page faults when seen and at the end.
    faults_then: (u32, u32),
    faults_end: (u32, u32),
    classes: [ClassTally; CLASSES],
    /// CPU time (100 ns) of our groups.
    groups: [u64; GROUPS],
    roles: [RoleTally; ROLE_THREADS],
    role_count: usize,
    /// Role threads beyond [`ROLE_THREADS`].
    roles_missed: u32,
    /// The host side when the stall was seen, and at the last sample.
    start: HostContext,
    last: HostContext,
    longest: Longest,
    /// DirectStorage: the most requests waiting and running, the oldest
    /// request's age (µs).
    storage_waiting: u64,
    storage_running: u64,
    storage_oldest_us: u64,
    /// The most pipelines being made.
    pipelines: u64,
    /// Per activity label, of threads without a role (a title thread that
    /// streams or maps memory, say): the most at one sample, and the longest
    /// one had its label (µs).
    others: [(u32, u64); LABELS],
    /// The role threads suspended to read where they were (0.10.6.2.1).
    suspensions: Suspensions,
}

impl Stall {
    const EMPTY: Stall = Stall {
        since: 0,
        seen_at: 0,
        samples: 0,
        lost: 0,
        unknown: 0,
        faults_then: (0, 0),
        faults_end: (0, 0),
        classes: [ClassTally::EMPTY; CLASSES],
        groups: [0; GROUPS],
        roles: [RoleTally::EMPTY; ROLE_THREADS],
        role_count: 0,
        roles_missed: 0,
        start: Stall::EMPTY_CONTEXT,
        last: Stall::EMPTY_CONTEXT,
        longest: Longest {
            submit: (0, ""),
            line: (0, ""),
            at_present: 0,
            in_dxgi: 0,
            card_idle: 0,
            resident: 0,
        },
        storage_waiting: 0,
        storage_running: 0,
        storage_oldest_us: 0,
        pipelines: 0,
        others: [(0, 0); LABELS],
        suspensions: Suspensions::NONE,
    };

    const EMPTY_CONTEXT: HostContext = HostContext {
        submissions_started: 0,
        submissions_finished: 0,
        submit_phase: "",
        submit_since_us: 0,
        line_queued: 0,
        line_standing: "",
        line_standing_since_us: 0,
        title_at_present_since_us: 0,
        in_dxgi_present_since_us: 0,
        card_idle_since_us: 0,
        last_card_sent_us: 0,
        pipelines_making: 0,
        resident_in_progress_since_us: 0,
    };

    /// Clears it for a stall after the present stamped `since`, seen at
    /// `now` with the host side at `start`.
    fn begin(&mut self, since: u64, now: u64, start: HostContext) {
        *self = Stall::EMPTY;
        self.since = since;
        self.seen_at = now;
        self.start = start;
        self.last = start;
    }

    /// The tally of role thread `tid`, added if there is room.
    fn role(&mut self, tid: u32) -> Option<&mut RoleTally> {
        let count = self.role_count;
        if let Some(at) = self.roles[..count].iter().position(|r| r.tid == tid) {
            return Some(&mut self.roles[at]);
        }
        if count == ROLE_THREADS {
            self.roles_missed = self.roles_missed.saturating_add(1);
            return None;
        }
        self.role_count += 1;
        self.roles[count] = RoleTally { tid, ..RoleTally::EMPTY };
        Some(&mut self.roles[count])
    }

    /// Notes the labels of threads that are not among `roles` at a sample at
    /// `now` (`slots`: [`activity::read`]). A thread of the title that waits
    /// for room in a DirectStorage queue or maps memory has no role, and the
    /// frame may wait for it all the same.
    fn note_others(&mut self, slots: &[Slot], roles: &[(u32, Role)], now: u64) {
        let mut threads = [0u32; LABELS];
        for slot in slots {
            let label = usize::from(slot.activity).min(LABELS - 1);
            if label == Activity::None as usize || roles.iter().any(|r| r.0 == slot.tid) {
                continue;
            }
            threads[label] += 1;
            let longest = &mut self.others[label].1;
            *longest = (*longest).max(age_us(slot.since_us, now));
        }
        for (other, n) in self.others.iter_mut().zip(threads) {
            other.0 = other.0.max(n);
        }
    }

    /// Notes the host side at a sample at `now`.
    fn note_host(&mut self, host: &HostContext, now: u64) {
        let longest = &mut self.longest;
        let submit = age_us(host.submit_since_us, now);
        if submit > longest.submit.0 {
            longest.submit = (submit, host.submit_phase);
        }
        let line = age_us(host.line_standing_since_us, now);
        if line > longest.line.0 {
            longest.line = (line, host.line_standing);
        }
        longest.at_present = longest.at_present.max(age_us(host.title_at_present_since_us, now));
        longest.in_dxgi = longest.in_dxgi.max(age_us(host.in_dxgi_present_since_us, now));
        longest.card_idle = longest.card_idle.max(age_us(host.card_idle_since_us, now));
        longest.resident = longest.resident.max(age_us(host.resident_in_progress_since_us, now));
        self.pipelines = self.pipelines.max(host.pipelines_making);
        self.last = *host;
    }
}

// --- the report ----------------------------------------------------------------------------

/// What only the live process can name, for a report.
struct Naming<'a> {
    /// A thread's name ("" if none).
    thread: &'a dyn Fn(u32) -> String,
    /// A code address as module+offset.
    place: &'a dyn Fn(u64) -> String,
    /// The names of our groups ([`Known::group`]).
    groups: &'a [String],
}

fn ms_of(us: u64) -> u64 {
    us / 1000
}

/// 100-ns units as whole milliseconds.
fn cpu_ms(units: u64) -> u64 {
    units / 10_000
}

/// The report of stall `stall` that took `took_us`: at most 8 lines, each
/// beginning "stall:". `unreported`: stalls not reported since the last
/// report (the rate limits).
fn report_lines(stall: &Stall, took_us: u64, unreported: u32, s: &Switches, naming: &Naming) -> Vec<String> {
    let mut lines = Vec::with_capacity(8);
    // The stall, its samples, the process's faults.
    let mut line = format!(
        "stall: {} ms without a title present, {} samples every {} ms",
        ms_of(took_us),
        stall.samples,
        s.sample_ms
    );
    if took_us >= 5_000_000 && s.sample_ms < 200 {
        line.push_str(" (every 200 ms after 5 s)");
    }
    let _ = write!(
        line,
        "; the process had {} hard faults and {} page faults meanwhile; {unreported} stalls not reported since the \
         last report (VICTORY_STALL_REPORTS={} a minute under 1 s)",
        stall.faults_end.0.wrapping_sub(stall.faults_then.0),
        stall.faults_end.1.wrapping_sub(stall.faults_then.1),
        s.reports
    );
    if s.ip {
        let _ = write!(line, "; {}", suspensions_clause(&stall.suspensions));
    }
    if stall.lost > 0 {
        let _ = write!(line, "; {} samples lost (the snapshot buffer was too small)", stall.lost);
    }
    if !s.ip {
        line.push_str("; no code places (VICTORY_STALL_IP=0)");
    }
    let hidden = stall.role_count.saturating_sub(ROLE_LINES);
    if hidden > 0 || stall.roles_missed > 0 {
        let more = if stall.roles_missed > 0 { " or more" } else { "" };
        let _ = write!(line, "; {hidden}{more} threads with a role not shown");
    }
    lines.push(line);

    // Every class: its states and CPU time.
    let mut line = String::from(
        "stall: share of thread samples running/ready/paging/waiting on objects/sleeping/locks/other, CPU ms:",
    );
    let mut first = true;
    for class in Class::ALL {
        let tally = &stall.classes[class as usize];
        let total: u64 = tally.states.iter().map(|&n| u64::from(n)).sum();
        if total == 0 && tally.cpu == 0 {
            continue;
        }
        let shares: Vec<String> = tally.states.iter().map(|&n| percent(u64::from(n), total).to_string()).collect();
        let _ = write!(
            line,
            "{} {} ({} threads) {}% {} ms",
            if first { "" } else { ";" },
            class.name(),
            tally.threads,
            shares.join("/"),
            cpu_ms(tally.cpu)
        );
        first = false;
        if class == Class::Ours {
            let mut groups: Vec<(usize, u64)> =
                stall.groups.iter().copied().enumerate().filter(|&(_, cpu)| cpu_ms(cpu) > 0).collect();
            groups.sort_by_key(|g| std::cmp::Reverse(g.1));
            let named: Vec<String> = groups
                .iter()
                .take(3)
                .map(|&(at, cpu)| {
                    format!("{} {}", naming.groups.get(at).map_or("other names", String::as_str), cpu_ms(cpu))
                })
                .collect();
            if !named.is_empty() {
                let _ = write!(line, " ({})", named.join(", "));
            }
        }
    }
    if first {
        line.push_str(" no samples");
    }
    if stall.unknown > 0 {
        let _ = write!(line, "; {} threads new in the stall, not in a class yet", stall.unknown);
    }
    lines.push(line);

    // The title's threads with a role.
    for role in &stall.roles[..stall.role_count.min(ROLE_LINES)] {
        lines.push(role_line(role, s, naming));
    }

    // The host side.
    lines.push(host_line(stall));
    lines
}

/// The words of a role thread's roles.
fn roles_named(roles: u8) -> String {
    let names: Vec<&str> = [(PRESENTS, "presents"), (SUBMITS_LISTS, "submits lists"), (WAITS_FOR_FRAMES, "waits for frames")]
        .iter()
        .filter(|(bit, _)| roles & bit != 0)
        .map(|&(_, name)| name)
        .collect();
    names.join(", ")
}

/// A label's name in a report.
fn label_named(label: usize) -> String {
    match Activity::from_u8(label as u8) {
        Activity::None => "no label".to_owned(),
        other => format!("{other:?}"),
    }
}

/// `(name, count)` pairs, most first, as "name N%" of `whole`.
fn shares(mut counts: Vec<(String, u64)>, whole: u64, most: usize) -> String {
    counts.retain(|c| c.1 > 0);
    counts.sort_by_key(|c| std::cmp::Reverse(c.1));
    let shown: Vec<String> =
        counts.iter().take(most).map(|(name, n)| format!("{name} {}%", percent(*n, whole))).collect();
    shown.join(", ")
}

/// One line about a role thread.
fn role_line(role: &RoleTally, s: &Switches, naming: &Naming) -> String {
    let name = (naming.thread)(role.tid);
    let mut line = format!("stall: thread {}", role.tid);
    if !name.is_empty() {
        let _ = write!(line, " {name}");
    }
    let _ = write!(line, " ({})", roles_named(role.roles));
    let seen = u64::from(role.seen);
    if seen == 0 {
        line.push_str(": not in the samples (it had ended, or the snapshots were lost)");
        return line;
    }
    let states = Bucket::ALL.iter().map(|b| (b.name().to_owned(), u64::from(role.states[*b as usize]))).collect();
    let _ = write!(line, ": {}", shares(states, seen, BUCKETS));
    let waits: Vec<(String, u64)> = role
        .waits
        .iter()
        .enumerate()
        .map(|(at, &n)| (WAIT_REASONS.get(at).map_or("other", |r| r).to_owned(), u64::from(n)))
        .collect();
    let waits = shares(waits, seen, 3);
    if !waits.is_empty() {
        let _ = write!(line, "; waits {waits}");
    }
    let labels = role.labels.iter().enumerate().map(|(at, &n)| (label_named(at), u64::from(n))).collect();
    let _ = write!(line, "; labels {}", shares(labels, seen, 3));
    if s.ip {
        let read = u64::from(role.ip_read);
        if read == 0 {
            let _ = write!(line, "; code not read ({} reads failed)", role.ip_failed);
        } else {
            let places = role.places.top(3).into_iter().map(|(at, n)| ((naming.place)(at), u64::from(n))).collect();
            let _ = write!(line, "; code {}", shares(places, read, 3));
            let called =
                role.called.top(2).into_iter().map(|(chain, n)| (chain_named(chain, naming), u64::from(n))).collect();
            let called = shares(called, read, 2);
            if !called.is_empty() {
                let _ = write!(line, "; called from {called}");
            }
        }
    }
    line
}

/// A "called from" chain ([`called_from`]) as "A < B": A, called from B.
fn chain_named(chain: [u64; 2], naming: &Naming) -> String {
    let mut text = (naming.place)(chain[0]);
    if chain[1] != 0 {
        let _ = write!(text, " < {}", (naming.place)(chain[1]));
    }
    text
}

/// The host side: at the start of the stall, the longest of each phase,
/// DirectStorage and pipelines.
fn host_line(stall: &Stall) -> String {
    let at = stall.seen_at;
    let start = &stall.start;
    let mut line = String::from("stall: at the start the submitting thread ");
    if start.submit_phase.is_empty() {
        line.push_str("was between submissions");
    } else {
        let _ = write!(line, "was {} for {} ms", start.submit_phase, ms_of(age_us(start.submit_since_us, at)));
    }
    let _ = write!(line, ", our line held {}", start.line_queued);
    if !start.line_standing.is_empty() {
        let _ = write!(
            line,
            " and stood at {} for {} ms",
            start.line_standing,
            ms_of(age_us(start.line_standing_since_us, at))
        );
    }
    if start.title_at_present_since_us != 0 {
        let _ = write!(line, ", the title at a present for {} ms", ms_of(age_us(start.title_at_present_since_us, at)));
    }
    if start.in_dxgi_present_since_us != 0 {
        let _ = write!(line, ", a DXGI Present for {} ms", ms_of(age_us(start.in_dxgi_present_since_us, at)));
    }
    if start.card_idle_since_us != 0 {
        let _ = write!(line, ", the card idle for {} ms", ms_of(age_us(start.card_idle_since_us, at)));
    } else if start.last_card_sent_us != 0 {
        let _ = write!(line, ", the card last sent lists {} ms before", ms_of(age_us(start.last_card_sent_us, at)));
    }
    if start.resident_in_progress_since_us != 0 {
        let _ =
            write!(line, ", a MakeResident for {} ms", ms_of(age_us(start.resident_in_progress_since_us, at)));
    }
    let l = &stall.longest;
    let mut longest = Vec::new();
    if l.submit.0 >= 1000 {
        longest.push(format!("{} {} ms", l.submit.1, ms_of(l.submit.0)));
    }
    if l.line.0 >= 1000 {
        longest.push(format!("our line at {} {} ms", l.line.1, ms_of(l.line.0)));
    }
    for (what, us) in [
        ("the title at a present", l.at_present),
        ("a DXGI Present", l.in_dxgi),
        ("the card idle", l.card_idle),
        ("a MakeResident", l.resident),
    ] {
        if us >= 1000 {
            longest.push(format!("{what} {} ms", ms_of(us)));
        }
    }
    let _ = write!(
        line,
        "; longest seen: {}; DirectStorage at most {} waiting and {} running, the oldest request {} ms; pipelines being \
         made at most {}; submissions begun/finished {}/{} at the start, {}/{} at the last sample",
        if longest.is_empty() { "nothing over 1 ms".to_owned() } else { longest.join(", ") },
        stall.storage_waiting,
        stall.storage_running,
        ms_of(stall.storage_oldest_us),
        stall.pipelines,
        start.submissions_started,
        start.submissions_finished,
        stall.last.submissions_started,
        stall.last.submissions_finished
    );
    let others: Vec<String> = stall
        .others
        .iter()
        .enumerate()
        .filter(|(_, other)| other.0 > 0)
        .map(|(label, &(most, us))| {
            format!("{} (at most {most} at once, the longest {} ms)", label_named(label), ms_of(us))
        })
        .collect();
    if !others.is_empty() {
        let _ = write!(line, "; threads without a role in our calls: {}", others.join(", "));
    }
    line
}

// --- the line a second ------------------------------------------------------------------------

/// What the line a second says.
#[derive(Clone, Copy, Debug, Default)]
struct Second {
    hard_faults: u32,
    page_faults: u32,
    /// CPU time per class (100 ns).
    cpu: [u64; CLASSES],
    /// Threads ready but not running at the last snapshot, and of them the
    /// title's.
    ready: u32,
    ready_title: u32,
    /// The card's memory, or why not.
    video: Video,
    storage: StorageWindow,
    /// DirectStorage requests waiting and running now.
    depth: (u64, u64),
    log: LogStats,
    /// The frame meter's time and longest call (µs).
    meter: (u64, u64),
    /// Stalls that ended, by length ([`length_bucket`]), and those not
    /// reported.
    stalls: [u32; 3],
    unreported: u32,
    /// The watchdog's own time (µs) and snapshots lost.
    watchdog_us: u64,
    lost: u32,
    /// How long the watchdog was held up between two looks at the title, in
    /// all, counting only gaps of `VICTORY_STALL_MS` or more ([`held_up`]).
    held_up_us: u64,
    /// `VICTORY_STALL_IP`: threads may be suspended; and those that were
    /// (0.10.6.2.1).
    ip: bool,
    suspensions: Suspensions,
}

/// The card's memory in the line a second.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Video {
    /// Local budget and use, shared budget and use (bytes).
    Read([u64; 4]),
    /// Not read: in a stall.
    InStall,
    /// Not read: the title had gone half a stall without a present ([`quiet`]).
    Late,
    /// No device yet.
    #[default]
    NotKnown,
}

/// The line a second, beginning "this second:".
fn second_line(n: &Second) -> String {
    const GIB: f64 = (1u64 << 30) as f64;
    let ms = |us: u64| us as f64 / 1000.0;
    let mut line = format!(
        "this second: {} hard faults, {} page faults; CPU ms the title {}, ours {}, driver and system {}; {} threads ready \
         but not running ({} of the title)",
        n.hard_faults,
        n.page_faults,
        cpu_ms(n.cpu[Class::Title as usize]),
        cpu_ms(n.cpu[Class::Ours as usize]),
        cpu_ms(n.cpu[Class::Driver as usize..].iter().sum()),
        n.ready,
        n.ready_title
    );
    match n.video {
        Video::Read([local_budget, local_use, shared_budget, shared_use]) => {
            let _ = write!(
                line,
                "; card memory {:.1} of {:.1} GiB, shared {:.1} of {:.1} GiB",
                local_use as f64 / GIB,
                local_budget as f64 / GIB,
                shared_use as f64 / GIB,
                shared_budget as f64 / GIB
            );
        }
        Video::InStall => line.push_str("; card memory not read in a stall"),
        Video::Late => line.push_str("; card memory not read (no title present for half of VICTORY_STALL_MS)"),
        Video::NotKnown => line.push_str("; card memory not known yet"),
    }
    let st = &n.storage;
    let _ = write!(
        line,
        "; DirectStorage {} done, {:.1} MiB, queue wait p50/p99/max {:.1}/{:.1}/{:.1} ms, latency {:.1}/{:.1}/{:.1} ms, \
         {} waiting, {} running, {} waits for room ({:.1} ms)",
        st.completed,
        st.bytes as f64 / (1u64 << 20) as f64,
        ms(st.queue_wait_us[0]),
        ms(st.queue_wait_us[1]),
        ms(st.queue_wait_us[2]),
        ms(st.latency_us[0]),
        ms(st.latency_us[1]),
        ms(st.latency_us[2]),
        n.depth.0,
        n.depth.1,
        st.lane_full_waits,
        ms(st.lane_full_wait_us)
    );
    let _ = write!(line, "; log {} lines, {:.1} KiB, {} dropped", n.log.lines, n.log.bytes as f64 / 1024.0, n.log.dropped);
    // The drops by severity (0.10.6.2.1), only when there were any.
    if n.log.dropped > 0 {
        let _ = write!(
            line,
            " ({} info or lower, {} warnings, {} errors)",
            n.log.dropped_info, n.log.dropped_warn, n.log.dropped_error
        );
    }
    let _ = write!(
        line,
        ", longest write {:.1} ms, queue peak {}; the frame meter {:.1} ms (longest {:.1}); stalls ended {}: {} under 250 \
         ms, {} under 1 s, {} of 1 s or more, {} not reported",
        ms(n.log.longest_write_us),
        n.log.queue_peak,
        ms(n.meter.0),
        ms(n.meter.1),
        n.stalls.iter().sum::<u32>(),
        n.stalls[0],
        n.stalls[1],
        n.stalls[2],
        n.unreported
    );
    // The watchdog's suspensions (0.10.6.2.1), next to its own time.
    if n.ip {
        let _ = write!(line, "; {}", suspensions_clause(&n.suspensions));
    } else {
        line.push_str("; no thread suspended (VICTORY_STALL_IP=0)");
    }
    let _ = write!(line, "; the watchdog {:.1} ms", ms(n.watchdog_us));
    if n.lost > 0 {
        let _ = write!(line, " ({} snapshots lost)", n.lost);
    }
    if n.held_up_us > 0 {
        let _ = write!(line, "; the watchdog held up {} ms", ms_of(n.held_up_us));
    }
    line
}

// --- the watchdog --------------------------------------------------------------------------

/// What a snapshot is for.
#[derive(Clone, Copy, Debug)]
struct Observe {
    /// New threads are classified (and the buffer may grow): not in a stall.
    classify: bool,
    /// A stall sample: states, roles, labels, instruction pointers, the host.
    sample: bool,
    /// CPU time goes to the stall too.
    stall_cpu: bool,
}

/// The snapshot a second.
const NORMAL: Observe = Observe { classify: true, sample: false, stall_cpu: false };
/// The snapshot a second once the title has gone half a stall without a
/// present ([`quiet`]): new threads wait for a quiet second.
const LATE: Observe = Observe { classify: false, sample: false, stall_cpu: false };
/// The first sample of a stall: its CPU time is from before the stall was seen.
const FIRST: Observe = Observe { classify: false, sample: true, stall_cpu: false };
const SAMPLE: Observe = Observe { classify: false, sample: true, stall_cpu: true };
/// After a stall: its CPU time up to the present.
const CLOSE: Observe = Observe { classify: true, sample: false, stall_cpu: true };

/// What the last snapshot said of the process.
#[derive(Clone, Copy, Debug, Default)]
struct Latest {
    faults: (u32, u32),
    ready: u32,
    ready_title: u32,
}

/// What the line a second adds up.
#[derive(Clone, Copy, Debug, Default)]
struct Window {
    cpu: [u64; CLASSES],
    /// The faults at the last line.
    faults: (u32, u32),
    stalls: [u32; 3],
    unreported: u32,
    watchdog_us: u64,
    lost: u32,
    held_up_us: u64,
    suspensions: Suspensions,
}

/// The watchdog's state: everything it fills made up front.
struct Watch {
    s: Switches,
    me: u32,
    pid: u64,
    snapshot: Snapshot,
    threads: Threads,
    modules: Modules,
    /// Snapshots so far (a thread's [`Known::seen`]).
    seen: u32,
    slots: Vec<Slot>,
    roles: [(u32, Role); 8],
    stack: [u64; STACK_WORDS],
    detector: Detector,
    stall: Box<Stall>,
    in_stall: bool,
    limit: RateLimit,
    /// Stalls not reported since the last report.
    unreported: u32,
    latest: Latest,
    window: Window,
    next_second: u64,
    next_sample: u64,
    next_modules: u64,
    /// When the last pass looked at the title's presents ([`held_up`]).
    last_look: Option<u64>,
    /// Successful suspensions and resumes since the start (0.10.6.2.1).
    balance: Balance,
}

impl Watch {
    fn new(s: Switches) -> Watch {
        use windows_sys::Win32::System::Threading::{GetCurrentProcessId, GetCurrentThreadId};
        let now = victory_gpu::now_us();
        let mut watch = Watch {
            s,
            // SAFETY: plain queries.
            me: unsafe { GetCurrentThreadId() },
            // SAFETY: as above.
            pid: u64::from(unsafe { GetCurrentProcessId() }),
            snapshot: Snapshot::new(),
            threads: Threads::new(),
            modules: Modules::new(),
            seen: 0,
            slots: vec![Slot::default(); activity::SLOTS],
            roles: [(0, Role::Presents); 8],
            stack: [0; STACK_WORDS],
            detector: Detector::new(s.stall_ms * 1000),
            stall: Box::new(Stall::EMPTY),
            in_stall: false,
            limit: RateLimit::new(),
            unreported: 0,
            latest: Latest::default(),
            window: Window::default(),
            next_second: now + 1_000_000,
            next_sample: 0,
            next_modules: now + 5_000_000,
            last_look: None,
            balance: Balance::default(),
        };
        watch.modules.refresh();
        watch.observe(now, NORMAL);
        watch.window = Window { faults: watch.latest.faults, ..Window::default() };
        watch
    }

    fn run(&mut self) {
        loop {
            let now = victory_gpu::now_us();
            // Each pass is timed: a watchdog held up (a call that waited, no
            // processor for it) may miss a whole stall, so that is counted.
            if let Some(gap) = held_up(self.last_look, now, self.s.stall_ms) {
                self.window.held_up_us += gap;
            }
            self.last_look = Some(now);
            match self.detector.look(now, victory_gpu::title_presents(), victory_gpu::last_title_present_us()) {
                Look::Begins { since } => self.begin(since, now),
                Look::Ends { took_us } => self.end(now, took_us),
                Look::Nothing => {}
            }
            if self.in_stall && now >= self.next_sample {
                self.observe(now, SAMPLE);
                self.next_sample = victory_gpu::now_us() + period_us(self.s.sample_ms, age_us(self.stall.since, now));
            }
            if now >= self.next_second {
                self.second(now);
                self.next_second += 1_000_000;
                if self.next_second <= now {
                    self.next_second = now + 1_000_000;
                }
            }
            let now = victory_gpu::now_us();
            let wait_us = if self.in_stall { self.next_sample.saturating_sub(now).clamp(1000, 10_000) } else { 10_000 };
            std::thread::sleep(Duration::from_micros(wait_us));
        }
    }

    /// A stall after the present stamped `since`, seen at `now`.
    fn begin(&mut self, since: u64, now: u64) {
        self.stall.begin(since, now, victory_gpu::host_context());
        self.in_stall = true;
        self.observe(now, FIRST);
        self.stall.faults_then = self.latest.faults;
        self.next_sample = victory_gpu::now_us() + period_us(self.s.sample_ms, age_us(since, now));
    }

    /// The title presented again after a stall of `took_us`.
    fn end(&mut self, now: u64, took_us: u64) {
        self.in_stall = false;
        self.observe(now, CLOSE);
        self.stall.faults_end = self.latest.faults;
        self.window.stalls[length_bucket(took_us)] += 1;
        if took_us < self.s.report_ms * 1000 {
            return;
        }
        if !self.limit.allow(now, took_us, self.s.reports) {
            self.unreported = self.unreported.saturating_add(1);
            self.window.unreported = self.window.unreported.saturating_add(1);
            return;
        }
        let began = Instant::now();
        let lines = self.report(took_us);
        for line in &lines {
            tracing::info!("{line}");
        }
        self.unreported = 0;
        self.window.watchdog_us += began.elapsed().as_micros() as u64;
    }

    /// The report of the stall that just ended. Names its threads and code
    /// places: no thread is suspended, and the stall is over.
    fn report(&mut self, took_us: u64) -> Vec<String> {
        let stall = &self.stall;
        for role in &stall.roles[..stall.role_count] {
            let called = role.called.top(2).into_iter().flat_map(|(chain, _)| chain).filter(|&at| at != 0);
            for at in role.places.top(3).into_iter().map(|(at, _)| at).chain(called) {
                if self.modules.find(at as usize).is_none() {
                    self.modules.learn(at as usize);
                }
            }
        }
        let modules = &self.modules;
        let place = |at: u64| modules.place(at);
        let thread = |tid: u32| describe(tid).0;
        let naming = Naming { thread: &thread, place: &place, groups: &self.threads.groups };
        report_lines(stall, took_us, self.unreported, &self.s, &naming)
    }

    /// The line a second ([`Watch::take_second`]).
    fn second(&mut self, now: u64) {
        let second = self.take_second(now);
        tracing::info!("{}", second_line(&second));
    }

    /// What the line a second says, the window starting again. Near a stall
    /// or in one ([`quiet`]) nothing that may wait on another thread: the
    /// card's memory, the modules and new threads wait for a quiet second.
    fn take_second(&mut self, now: u64) -> Second {
        let quiet = quiet(self.in_stall, victory_gpu::last_title_present_us(), now, self.s.stall_ms);
        if !self.in_stall {
            self.observe(now, if quiet { NORMAL } else { LATE });
            if quiet && now >= self.next_modules {
                let began = Instant::now();
                self.modules.refresh();
                self.window.watchdog_us += began.elapsed().as_micros() as u64;
                self.next_modules = now + 5_000_000;
            }
        }
        let window = std::mem::take(&mut self.window);
        let faults = self.latest.faults;
        let video = if self.in_stall {
            Video::InStall
        } else if !quiet {
            Video::Late
        } else {
            victory_gpu::video_memory().map_or(Video::NotKnown, |v| {
                Video::Read([v.local_budget, v.local_usage, v.nonlocal_budget, v.nonlocal_usage])
            })
        };
        let second = Second {
            hard_faults: faults.0.wrapping_sub(window.faults.0),
            page_faults: faults.1.wrapping_sub(window.faults.1),
            cpu: window.cpu,
            ready: self.latest.ready,
            ready_title: self.latest.ready_title,
            video,
            storage: storage_window(),
            depth: storage_depth(),
            log: log_writer::stats(),
            meter: victory_gpu::meter_cost(),
            stalls: window.stalls,
            unreported: window.unreported,
            watchdog_us: window.watchdog_us,
            lost: window.lost,
            held_up_us: window.held_up_us,
            ip: self.s.ip,
            suspensions: window.suspensions,
        };
        self.window.faults = faults;
        second
    }

    /// One snapshot of the process, for `how`.
    fn observe(&mut self, now: u64, how: Observe) {
        let began = Instant::now();
        // Roles in every snapshot, so that a thread's class is the same in the
        // line a second as in a stall's samples; labels only for samples.
        let roles = victory_gpu::title_threads(&mut self.roles);
        let slots = if how.sample { activity::read(&mut self.slots) } else { 0 };
        let Watch {
            snapshot,
            threads,
            modules,
            stall,
            window,
            latest,
            me,
            pid,
            seen,
            s,
            stack,
            roles: role_list,
            slots: labels,
            balance,
            ..
        } = self;
        let roles = &role_list[..roles];
        let labels = &labels[..slots];
        let Some(view) = snapshot.take(how.classify).and_then(|buf| find_process(buf, *pid)) else {
            window.lost = window.lost.saturating_add(1);
            if how.sample {
                stall.lost = stall.lost.saturating_add(1);
            }
            window.watchdog_us += began.elapsed().as_micros() as u64;
            return;
        };
        *seen = seen.wrapping_add(1);
        let first = *seen == 1;
        let role_bits = |tid: u32| {
            roles.iter().filter(|r| r.0 == tid).fold(0u8, |bits, r| {
                bits | match r.1 {
                    Role::Presents => PRESENTS,
                    Role::WaitsForFrame => WAITS_FOR_FRAMES,
                    Role::SubmitsLists => SUBMITS_LISTS,
                }
            })
        };
        let me = *me;
        let mut classifier = |tid: u32| classify_thread(tid, me, modules);
        let mut counts = [0u32; CLASSES];
        let mut unknown = 0u32;
        let (mut ready, mut ready_title) = (0, 0);
        // Role threads seen in this snapshot: (tid, created, may be suspended).
        let mut sampled = [(0u32, 0u64, false); ROLE_THREADS];
        let mut sampled_count = 0;
        for row in view.threads() {
            let classify: Option<&mut dyn FnMut(u32) -> Classified> =
                if how.classify { Some(&mut classifier) } else { None };
            let bits = role_bits(row.tid);
            let accounted = threads.account(&row, *seen, classify, !first);
            let state = bucket(row.state, row.wait_reason);
            let class = class_at(accounted.as_ref().map(|a| &a.known), bits != 0);
            if state == Bucket::Ready {
                ready += 1;
                if class == Some(Class::Title) {
                    ready_title += 1;
                }
            }
            let Some(class) = class else {
                // New in a stall, no role: counted as new, in no class.
                unknown += 1;
                continue;
            };
            if let Some(a) = &accounted {
                window.cpu[class as usize] += a.cpu;
                if how.stall_cpu {
                    stall.classes[class as usize].cpu += a.cpu;
                    if class == Class::Ours {
                        stall.groups[usize::from(a.known.group).min(GROUPS - 1)] += a.cpu;
                    }
                }
            }
            counts[class as usize] += 1;
            if how.sample {
                let tally = &mut stall.classes[class as usize];
                tally.states[state as usize] = tally.states[state as usize].saturating_add(1);
            }
            if how.sample
                && bits != 0
                && let Some(role) = stall.role(row.tid)
            {
                role.roles |= bits;
                role.seen += 1;
                role.states[state as usize] += 1;
                if row.state == WAITING {
                    role.waits[(row.wait_reason as usize).min(REASONS - 1)] += 1;
                }
                let label = labels.iter().find(|slot| slot.tid == row.tid).map_or(0, |slot| slot.activity);
                role.labels[usize::from(label).min(LABELS - 1)] += 1;
                let may_suspend = accounted.as_ref().is_some_and(|a| !a.known.named) && row.tid != me;
                if sampled_count < ROLE_THREADS {
                    sampled[sampled_count] = (row.tid, row.created, may_suspend);
                    sampled_count += 1;
                }
            }
        }
        *latest = Latest { faults: (view.hard_faults, view.page_faults), ready, ready_title };
        if how.classify {
            threads.forget_gone(*seen);
        }
        if how.sample {
            stall.samples += 1;
            stall.unknown = stall.unknown.max(unknown);
            for class in Class::ALL {
                let tally = &mut stall.classes[class as usize];
                tally.threads = tally.threads.max(counts[class as usize]);
            }
            let host = victory_gpu::host_context();
            stall.note_host(&host, now);
            stall.note_others(labels, roles, now);
            let (waiting, running) = storage_depth();
            stall.storage_waiting = stall.storage_waiting.max(waiting);
            stall.storage_running = stall.storage_running.max(running);
            stall.storage_oldest_us = stall.storage_oldest_us.max(storage_oldest_us());
            if s.ip {
                let sampled = &sampled[..sampled_count];
                let now = victory_gpu::now_us();
                if let Some(warning) = suspend_roles(sampled, read_thread, window, stall, balance, modules, stack, now) {
                    tracing::warn!("{warning}");
                }
            }
        }
        window.watchdog_us += began.elapsed().as_micros() as u64;
    }
}

#[cfg(test)]
mod tests;
