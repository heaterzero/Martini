//! One tracing setup for every binary.
//!
//! Filter with `VICTORY_LOG` (falls back to `RUST_LOG`), e.g.
//! `VICTORY_LOG=victory_loader=trace,info`. Debug and trace output exist
//! only in builds with the `diagnostics` feature; a plain release build
//! logs info and above whatever the filter asks for.
//!
//! A thread that logs does not write (0.10.6.2): it queues the line for one
//! writer thread, `victory-log`, which writes to stderr. Until then every
//! line was written by the thread that logged it, holding stderr's lock; the
//! launcher reads stderr through a pipe, so while the pipe was full every
//! thread that logged waited in the write, the presenting thread with its
//! burst of lines each second among them. The queue is bounded
//! (`VICTORY_LOG_QUEUE`): when it is full an info line is dropped at once, a
//! warning first waits up to `VICTORY_LOG_WARN_WAIT_MS` (10 ms since
//! 0.10.6.2.1; 250 ms in 0.10.6.2) for room, an error up to 250 ms, and the
//! writer says how many it dropped, of each severity. Colours only when
//! stderr is a terminal (the launcher's log files had escape codes on every
//! line).
//!
//! What ends the process calls [`flush`] (or [`finish`]) first: queued lines
//! die with the process, or with the writer thread when the loader ends
//! every other thread at exit.

use std::cell::Cell;
use std::collections::VecDeque;
use std::ffi::OsStr;
use std::io::{self, IsTerminal, Write};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Condvar, Mutex, MutexGuard, OnceLock};
use std::time::{Duration, Instant};

use tracing_subscriber::EnvFilter;
use tracing_subscriber::filter::LevelFilter;
use tracing_subscriber::fmt::MakeWriter;
use tracing_subscriber::fmt::writer::{EitherWriter, MakeWriterExt};
use tracing_subscriber::layer::SubscriberExt;
use tracing_subscriber::util::SubscriberInitExt;

/// The most verbose level this build can log.
const CAP: LevelFilter = if cfg!(feature = "diagnostics") {
    LevelFilter::TRACE
} else {
    LevelFilter::INFO
};

/// Lines that may wait for the writer when `VICTORY_LOG_QUEUE` does not say.
const QUEUE_LINES: usize = 16_384;
/// The most lines `VICTORY_LOG_QUEUE` may ask for.
const MOST_QUEUE_LINES: usize = 1_048_576;
/// How long an error waits for room in a full queue (and a warning in
/// 0.10.6.2, as with `VICTORY_LOG_WARN_WAIT_MS=250`).
const URGENT_WAIT: Duration = Duration::from_millis(250);
/// How long a warning waits for room when `VICTORY_LOG_WARN_WAIT_MS` does
/// not say, and the most it may ask for (an error's wait).
const WARN_WAIT_MS: u64 = 10;
const MOST_WARN_WAIT_MS: u64 = 250;
/// The most lines one write takes from the queue, and the most bytes
/// (unless its first line alone is longer).
const BATCH_LINES: usize = 256;
const BATCH_BYTES: usize = 64 * 1024;
/// How often [`flush`] looks whether the writer is done.
const FLUSH_POLL: Duration = Duration::from_millis(1);

/// The writer, once [`init`] made it.
static LOG: OnceLock<Log> = OnceLock::new();

thread_local! {
    /// Set on the writer thread, which must never wait for itself.
    static WRITER: Cell<bool> = const { Cell::new(false) };
}

pub fn init(default_level: &str) {
    let filter = std::env::var("VICTORY_LOG")
        .or_else(|_| std::env::var("RUST_LOG"))
        .ok()
        .and_then(|v| EnvFilter::try_new(v).ok())
        .unwrap_or_else(|| EnvFilter::new(default_level));
    let mut made = false;
    let log = LOG.get_or_init(|| {
        made = true;
        log_for(queue_lines(), warn_wait_ms())
    });
    if made && log.capacity > 0 {
        start_writer(log);
    }
    let colours = ansi(
        io::stderr().is_terminal(),
        std::env::var_os("NO_COLOR").as_deref(),
    );
    let _ = tracing_subscriber::registry()
        .with(CAP)
        .with(filter)
        .with(
            tracing_subscriber::fmt::layer()
                .with_target(true)
                .with_ansi(colours)
                .with_writer(lines()),
        )
        .try_init();
}

/// The log [`init`] makes: room for `capacity` lines (`VICTORY_LOG_QUEUE`),
/// a warning waits up to `warn_wait_ms` for room (`VICTORY_LOG_WARN_WAIT_MS`),
/// an error up to 250 ms, an info line never (0.10.6.2.1).
fn log_for(capacity: usize, warn_wait_ms: u64) -> Log {
    Log::with_waits(capacity, Duration::from_millis(warn_wait_ms), URGENT_WAIT)
}

/// What [`lines`] makes for an event: the [`Line`] of the severity of its
/// level, from the first link of the chain whose filter takes it.
type Routed = EitherWriter<Line, EitherWriter<Line, Line>>;

/// The writers [`init`] gives the fmt layer: an error's line is of
/// [`Severity::Error`], a warning's of [`Severity::Warn`], the rest of
/// [`Severity::Info`]; each waits for room as long as its severity's wait
/// (an info line never).
fn lines() -> impl for<'a> MakeWriter<'a, Writer = Routed> + Send + Sync + 'static {
    Lines::of(Severity::Error)
        .with_filter(|meta| Severity::of(LevelFilter::from_level(*meta.level())) == Severity::Error)
        .or_else(
            Lines::of(Severity::Warn)
                .with_filter(|meta| Severity::of(LevelFilter::from_level(*meta.level())) == Severity::Warn)
                .or_else(Lines::of(Severity::Info)),
        )
}

/// The severity of the line [`lines`] made.
fn routed_severity(writer: Routed) -> Severity {
    match writer {
        EitherWriter::A(line) | EitherWriter::B(EitherWriter::A(line) | EitherWriter::B(line)) => line.severity,
    }
}

/// Tests of [`init`]'s routing with real events, for a crate that can log
/// them (this one does not depend on `tracing`; victory-loader's tests do):
/// while it lives, events of this thread go through the very writers `init`
/// gives the fmt layer ([`lines`]), and each line's severity is noted with
/// the wait it gets in a log made as `init` makes it with
/// `VICTORY_LOG_WARN_WAIT_MS` set to `warn_wait_ms` (`None`: not set).
/// Nothing is written, and no line reaches the log writer.
#[doc(hidden)]
pub fn routing_probe(warn_wait_ms: Option<&str>) -> RoutingProbe {
    let waits = log_for(0, warn_wait_ms_from(warn_wait_ms)).waits;
    let seen = std::sync::Arc::new(Mutex::new(Vec::new()));
    let noted = std::sync::Arc::clone(&seen);
    let chain = lines();
    // The fmt layer asks this filter about each event with its metadata: the
    // filter asks the chain for the event's writer, notes it, and lets
    // nothing through.
    let writer = io::sink.with_filter(move |meta| {
        let severity = routed_severity(chain.make_writer_for(meta));
        noted
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .push((severity.name(), waits[severity as usize]));
        false
    });
    let subscriber = tracing_subscriber::registry().with(tracing_subscriber::fmt::layer().with_writer(writer));
    RoutingProbe { _scope: Box::new(subscriber.set_default()), seen }
}

/// See [`routing_probe`]: events of this thread go through it until it is
/// dropped.
#[doc(hidden)]
pub struct RoutingProbe {
    _scope: Box<dyn std::any::Any>,
    seen: std::sync::Arc<Mutex<Vec<(&'static str, Duration)>>>,
}

impl RoutingProbe {
    /// The severity (`"error"`, `"warn"`, `"info"`) and wait of each event's
    /// line so far, in order.
    pub fn seen(&self) -> Vec<(&'static str, Duration)> {
        self.seen.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }
}

/// What the log writer did since the last call to [`stats`] (each value
/// starts again from 0, the queue peak from the lines waiting now).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LogStats {
    /// Lines written to stderr.
    pub lines: u64,
    /// Bytes written to stderr.
    pub bytes: u64,
    /// Lines dropped: the queue was full, or stderr could not be written.
    /// The sum of the three below.
    pub dropped: u64,
    /// Of `dropped` (0.10.6.2.1): info lines and below (debug, trace),
    /// dropped at once when the queue is full.
    pub dropped_info: u64,
    /// Of `dropped`: warnings, dropped after `VICTORY_LOG_WARN_WAIT_MS`.
    pub dropped_warn: u64,
    /// Of `dropped`: errors, dropped after 250 ms.
    pub dropped_error: u64,
    /// The longest single write to stderr, µs: how long the reader of
    /// stderr (the launcher's pipe) held the writer back.
    pub longest_write_us: u64,
    /// The most lines waiting for the writer at once.
    pub queue_peak: u64,
}

/// Waits up to `timeout` until the writer has written (or, with nobody
/// reading stderr, dropped) every line queued so far, and its line about
/// lines dropped so far; true if it has. True at once without a queue
/// (`VICTORY_LOG_QUEUE=0`) or before [`init`].
/// Takes no lock, so a crash report may call it on any thread; on the
/// writer thread itself it does not wait.
pub fn flush(timeout: Duration) -> bool {
    LOG.get().is_none_or(|log| log.flush(timeout))
}

/// For what ends the process through the C runtime's `exit`: [`flush`], and
/// from then on every line is written by the thread that logs it, as with
/// `VICTORY_LOG_QUEUE=0`. That `exit` runs the loader's `detach_all`, which
/// ends every other thread, the writer too, before the title's images
/// detach: their lines, and the loader's own, would wait for a writer that
/// is gone. True if every queued line went out within `timeout`, those of
/// threads already on their way into the queue as it ended among them.
pub fn finish(timeout: Duration) -> bool {
    LOG.get().is_none_or(|log| log.finish(timeout))
}

/// What the writer did since the last call: lines and bytes written,
/// lines dropped (in all and by severity), the longest write and the
/// queue's peak.
pub fn stats() -> LogStats {
    LOG.get().map(Log::stats).unwrap_or_default()
}

/// `VICTORY_LOG_QUEUE=<lines>` (0..1048576, default 16384), 0.10.6.2: how
/// many log lines may wait for the writer thread, which writes them to
/// stderr, so a thread that logs never waits for the reader of stderr (the
/// launcher's pipe). A full queue drops an info line at once, a warning
/// after `VICTORY_LOG_WARN_WAIT_MS` (10 ms), an error after 250 ms, and the
/// writer says how many it dropped. 16384
/// lines are minutes of a run's logging (about 53 lines a second, 60 at
/// once each second, in the 2026-12-02 log). A write that fails drops its
/// lines (counted, the next are written); once stderr is a closed pipe
/// (nobody reads it any more) nothing more is written and every line is only
/// counted as dropped. (`VICTORY_LOG_QUEUE=0`: each line is written by the
/// thread that logs it, as in 0.10.6.1, but for that closed pipe.)
fn queue_lines() -> usize {
    static LINES: OnceLock<usize> = OnceLock::new();
    *LINES.get_or_init(|| queue_lines_from(std::env::var("VICTORY_LOG_QUEUE").ok().as_deref()))
}

fn queue_lines_from(value: Option<&str>) -> usize {
    value
        .and_then(|v| v.trim().parse().ok())
        .unwrap_or(QUEUE_LINES)
        .min(MOST_QUEUE_LINES)
}

/// `VICTORY_LOG_WARN_WAIT_MS=<ms>` (0..250, default 10), 0.10.6.2.1: how
/// long a warning waits for room in a full log queue before it is dropped
/// (and counted as a dropped warning). An error still waits up to 250 ms;
/// info lines and below never wait. In 0.10.6.2 a warning waited as long as
/// an error, so a burst of warnings could hold the thread that logged them
/// (the presenting thread among them) a quarter of a second each: 250
/// restores that, 0 drops a warning at once as an info line is. Not a number:
/// the default; above 250: 250. Nothing waits for room without a queue
/// (`VICTORY_LOG_QUEUE=0`).
fn warn_wait_ms() -> u64 {
    static MS: OnceLock<u64> = OnceLock::new();
    *MS.get_or_init(|| warn_wait_ms_from(std::env::var("VICTORY_LOG_WARN_WAIT_MS").ok().as_deref()))
}

fn warn_wait_ms_from(value: Option<&str>) -> u64 {
    value
        .and_then(|v| v.trim().parse::<u64>().ok())
        .unwrap_or(WARN_WAIT_MS)
        .min(MOST_WARN_WAIT_MS)
}

/// How a line is treated when the queue is full, by its level (0.10.6.2.1).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Severity {
    /// Info, debug and trace: dropped at once.
    Info = 0,
    /// Waits up to `VICTORY_LOG_WARN_WAIT_MS` for room.
    Warn = 1,
    /// Waits up to 250 ms for room.
    Error = 2,
}

/// Lines by [`Severity`] (its value is the index).
type Counts = [u64; 3];

impl Severity {
    /// The severity of an event at `level`.
    fn of(level: LevelFilter) -> Severity {
        if level == LevelFilter::ERROR {
            Severity::Error
        } else if level == LevelFilter::WARN {
            Severity::Warn
        } else {
            Severity::Info
        }
    }

    /// Its name in [`RoutingProbe::seen`].
    fn name(self) -> &'static str {
        match self {
            Severity::Info => "info",
            Severity::Warn => "warn",
            Severity::Error => "error",
        }
    }

    /// One line of this severity.
    fn one(self) -> Counts {
        let mut counts = [0; 3];
        counts[self as usize] = 1;
        counts
    }
}

/// Colours (ANSI escape codes) only for a terminal, and not with `NO_COLOR`
/// set (tracing-subscriber's own default): in the launcher's log files they
/// were on every line, in the way of anything that reads the log.
fn ansi(stderr_is_terminal: bool, no_color: Option<&OsStr>) -> bool {
    stderr_is_terminal && no_color.is_none_or(OsStr::is_empty)
}

/// Starts the writer thread; without one, lines are written as with
/// `VICTORY_LOG_QUEUE=0`.
fn start_writer(log: &'static Log) {
    let started = std::thread::Builder::new()
        .name("victory-log".into())
        .spawn(move || log.serve(&mut io::stderr()));
    log.queued.store(started.is_ok(), Ordering::Release);
}

/// The log writer: its queue, and what went through it since [`stats`]
/// last asked.
struct Log {
    /// Lines that may wait (`VICTORY_LOG_QUEUE`); 0: none.
    capacity: usize,
    /// How long a line of each [`Severity`] waits for room: none for info
    /// lines, `VICTORY_LOG_WARN_WAIT_MS` for warnings, 250 ms for errors.
    waits: [Duration; 3],
    /// Lines go through the queue. Otherwise the thread that logs a line
    /// writes it: `VICTORY_LOG_QUEUE=0`, no writer thread, or after [`finish`].
    queued: AtomicBool,
    /// A write found the pipe closed (nobody reads stderr any more):
    /// nothing more is written, and every line counts as dropped.
    broken: AtomicBool,
    state: Mutex<State>,
    /// The writer waits here for lines.
    arrived: Condvar,
    /// Warnings and errors wait here for room.
    room: Condvar,
    /// Lines queued, and lines the writer is done with (written or
    /// dropped): [`flush`] waits for the second to reach the first.
    pushed: AtomicU64,
    done: AtomicU64,
    /// Lines about drops owed (one each time drops begin to go unreported),
    /// and those the writer is done with: [`flush`] waits for these too.
    reports_owed: AtomicU64,
    reports_done: AtomicU64,
    /// Threads in [`Log::send`] past its look at `queued`, on their way into
    /// the queue: [`finish`] waits for them.
    in_flight: AtomicU64,
    /// Lines waiting or being written now.
    depth: AtomicU64,
    // Since `stats` last asked (see `LogStats`):
    lines: AtomicU64,
    bytes: AtomicU64,
    /// Lines dropped by [`Severity`].
    dropped: [AtomicU64; 3],
    longest_write_us: AtomicU64,
    queue_peak: AtomicU64,
}

struct State {
    /// Each line with its severity: a write that fails drops it as such.
    lines: VecDeque<(Severity, Vec<u8>)>,
    /// Lines the writer took and has not written yet: they still take room.
    taken: usize,
    /// Lines dropped that the writer has not reported yet, by severity.
    unreported: Counts,
    /// Tests only: the writer returns once it has nothing left to do.
    closing: bool,
}

/// The writer's line about drops is a warning: a failed write of it drops
/// one warning.
const REPORT_LINE: Counts = [0, 1, 0];

fn total(counts: &Counts) -> u64 {
    counts.iter().sum()
}

impl Log {
    /// A log with room for `capacity` lines (0: none, lines are written by
    /// the thread that logs them), where a warning waits up to `warn_wait`
    /// for room and an error up to `error_wait`; an info line never waits.
    fn with_waits(capacity: usize, warn_wait: Duration, error_wait: Duration) -> Self {
        Self {
            capacity,
            waits: [Duration::ZERO, warn_wait, error_wait],
            queued: AtomicBool::new(false),
            broken: AtomicBool::new(false),
            state: Mutex::new(State {
                lines: VecDeque::new(),
                taken: 0,
                unreported: [0; 3],
                closing: false,
            }),
            arrived: Condvar::new(),
            room: Condvar::new(),
            pushed: AtomicU64::new(0),
            done: AtomicU64::new(0),
            reports_owed: AtomicU64::new(0),
            reports_done: AtomicU64::new(0),
            in_flight: AtomicU64::new(0),
            depth: AtomicU64::new(0),
            lines: AtomicU64::new(0),
            bytes: AtomicU64::new(0),
            dropped: [const { AtomicU64::new(0) }; 3],
            longest_write_us: AtomicU64::new(0),
            queue_peak: AtomicU64::new(0),
        }
    }

    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// One event's line of `severity`: queued, or written to `direct` now
    /// when lines are not queued.
    fn send_as(&self, line: Vec<u8>, severity: Severity, direct: &mut dyn Write) {
        if line.is_empty() {
            return;
        }
        if self.broken.load(Ordering::Relaxed) {
            self.count_dropped(severity.one());
            return;
        }
        // Counted before the look at `queued`, which [`Log::finish`] clears
        // before it looks at this (both SeqCst): either this line sees the
        // queue ended, or finish sees it on its way.
        self.in_flight.fetch_add(1, Ordering::SeqCst);
        if self.queued.load(Ordering::SeqCst) {
            self.push(line, severity);
            self.in_flight.fetch_sub(1, Ordering::Release);
        } else {
            self.in_flight.fetch_sub(1, Ordering::Release);
            self.write_out(direct, &line, severity.one());
        }
    }

    /// Queues `line`; drops it (and counts it by `severity`) while the queue
    /// is full, after waiting up to its severity's wait for room (an info
    /// line at once).
    fn push(&self, line: Vec<u8>, severity: Severity) {
        let wait = self.waits[severity as usize];
        let mut state = self.lock();
        let mut until = None;
        while state.lines.len() + state.taken >= self.capacity {
            let now = Instant::now();
            let until = *until.get_or_insert(now + wait);
            if now >= until || self.broken.load(Ordering::Relaxed) {
                // Counted under the lock: the writer, busy with a full
                // queue, finds it when it next looks. The first of a run of
                // drops owes the line about them, which flush waits for.
                let first = total(&state.unreported) == 0;
                state.unreported[severity as usize] += 1;
                if first {
                    self.reports_owed.fetch_add(1, Ordering::Release);
                }
                drop(state);
                self.count_dropped(severity.one());
                self.queue_peak
                    .fetch_max(self.capacity as u64, Ordering::Relaxed);
                return;
            }
            state = self
                .room
                .wait_timeout(state, until - now)
                .unwrap_or_else(|e| e.into_inner())
                .0;
        }
        state.lines.push_back((severity, line));
        let depth = (state.lines.len() + state.taken) as u64;
        self.depth.store(depth, Ordering::Relaxed);
        self.pushed.fetch_add(1, Ordering::Release);
        drop(state);
        self.queue_peak.fetch_max(depth, Ordering::Relaxed);
        self.arrived.notify_one();
    }

    /// The writer thread: writes queued lines to `out` a batch at a time,
    /// outside the lock, and after any drops one line saying how many.
    /// Returns only once a test closed the queue.
    fn serve(&self, out: &mut dyn Write) {
        let _ = WRITER.try_with(|w| w.set(true));
        let mut took = Vec::with_capacity(BATCH_LINES);
        let mut batch = Vec::with_capacity(BATCH_BYTES);
        loop {
            let (n, missed) = {
                let mut state = self.lock();
                while state.lines.is_empty() && total(&state.unreported) == 0 {
                    if state.closing {
                        return;
                    }
                    state = self.arrived.wait(state).unwrap_or_else(|e| e.into_inner());
                }
                let (mut n, mut bytes) = (0, 0);
                for (_, line) in state.lines.iter().take(BATCH_LINES) {
                    if n > 0 && bytes + line.len() > BATCH_BYTES {
                        break;
                    }
                    bytes += line.len();
                    n += 1;
                }
                took.extend(state.lines.drain(..n));
                state.taken = n;
                (n, std::mem::take(&mut state.unreported))
            };
            if n > 0 {
                batch.clear();
                let mut counts = [0; 3];
                for (severity, line) in took.drain(..) {
                    counts[severity as usize] += 1;
                    batch.extend_from_slice(&line);
                }
                self.write_out(out, &batch, counts);
            }
            if total(&missed) > 0 {
                if !self.broken.load(Ordering::Relaxed) {
                    self.write_out(out, dropped_line(missed, self.capacity).as_bytes(), REPORT_LINE);
                }
                self.reports_done.fetch_add(1, Ordering::Release);
            }
            if n > 0 {
                let mut state = self.lock();
                state.taken = 0;
                self.depth
                    .store(state.lines.len() as u64, Ordering::Relaxed);
                self.done.fetch_add(n as u64, Ordering::Release);
                drop(state);
                self.room.notify_all();
            }
        }
    }

    /// Writes `bytes` (`lines` lines, by severity) to `out` and counts
    /// them. A failed write counts them as dropped; one that finds the pipe
    /// closed (`BrokenPipe`: whoever read stderr is gone) ends all writing,
    /// and from then on every line is only counted as dropped.
    fn write_out(&self, out: &mut dyn Write, bytes: &[u8], lines: Counts) {
        if self.broken.load(Ordering::Relaxed) {
            self.count_dropped(lines);
            return;
        }
        let start = Instant::now();
        let wrote = out.write_all(bytes);
        let took = start.elapsed().as_micros() as u64;
        match wrote {
            Ok(()) => {
                self.lines.fetch_add(total(&lines), Ordering::Relaxed);
                self.bytes.fetch_add(bytes.len() as u64, Ordering::Relaxed);
                self.longest_write_us.fetch_max(took, Ordering::Relaxed);
            }
            Err(e) => {
                if e.kind() == io::ErrorKind::BrokenPipe {
                    self.broken.store(true, Ordering::Relaxed);
                }
                self.count_dropped(lines);
            }
        }
    }

    /// Counts `lines` as dropped, by severity.
    fn count_dropped(&self, lines: Counts) {
        for (dropped, n) in self.dropped.iter().zip(lines) {
            if n > 0 {
                dropped.fetch_add(n, Ordering::Relaxed);
            }
        }
    }

    /// See [`flush`]: polls, so that it takes no lock.
    fn flush(&self, timeout: Duration) -> bool {
        let lines = self.pushed.load(Ordering::Acquire);
        let reports = self.reports_owed.load(Ordering::Acquire);
        wait_until(timeout, || {
            self.done.load(Ordering::Acquire) >= lines
                && self.reports_done.load(Ordering::Acquire) >= reports
        })
    }

    /// See [`finish`].
    fn finish(&self, timeout: Duration) -> bool {
        let start = Instant::now();
        // Lines queued before the switch go out ahead of those written after it.
        let drained = self.flush(timeout);
        self.queued.store(false, Ordering::SeqCst);
        // Lines past their look at `queued` (a warning waiting for room
        // among them) are waited for until they are in the queue, then
        // written with the rest.
        let arrived = wait_until(timeout.saturating_sub(start.elapsed()), || {
            self.in_flight.load(Ordering::SeqCst) == 0
        });
        self.flush(timeout.saturating_sub(start.elapsed())) && drained && arrived
    }

    fn stats(&self) -> LogStats {
        let [info, warn, error] = self.dropped.each_ref().map(|d| d.swap(0, Ordering::Relaxed));
        LogStats {
            lines: self.lines.swap(0, Ordering::Relaxed),
            bytes: self.bytes.swap(0, Ordering::Relaxed),
            dropped: info + warn + error,
            dropped_info: info,
            dropped_warn: warn,
            dropped_error: error,
            longest_write_us: self.longest_write_us.swap(0, Ordering::Relaxed),
            queue_peak: self
                .queue_peak
                .swap(self.depth.load(Ordering::Relaxed), Ordering::Relaxed),
        }
    }

    #[cfg(test)]
    fn close(&self) {
        self.lock().closing = true;
        self.arrived.notify_all();
    }
}

/// Waits up to `timeout` until `done` says so; whether it does. Polls, so
/// that it takes no lock; on the writer thread (a crash report there) it does
/// not wait for what only the writer could do.
fn wait_until(timeout: Duration, done: impl Fn() -> bool) -> bool {
    if done() {
        return true;
    }
    if WRITER.try_with(Cell::get).unwrap_or(false) {
        return false;
    }
    let start = Instant::now();
    while start.elapsed() < timeout {
        std::thread::sleep(FLUSH_POLL);
        if done() {
            return true;
        }
    }
    done()
}

/// The writer's line about lines it never got (`missed`, by severity),
/// formatted as the fmt layer formats a warning without colours, so that log
/// readers take it as one. Its words up to the closing parenthesis are
/// 0.10.6.2's; the split by severity follows (0.10.6.2.1).
fn dropped_line(missed: Counts, capacity: usize) -> String {
    use tracing_subscriber::fmt::format::Writer;
    use tracing_subscriber::fmt::time::{FormatTime, SystemTime};
    let mut stamp = String::new();
    if SystemTime.format_time(&mut Writer::new(&mut stamp)).is_err() {
        stamp = "<unknown time>".into();
    }
    let [info, warn, error] = missed;
    format!(
        "{stamp}  WARN victory_core::logging: log: {} lines dropped because the writer \
         could not keep up (VICTORY_LOG_QUEUE={capacity}): {info} info or lower, {warn} warnings, {error} errors\n",
        total(&missed)
    )
}

/// Makes a [`Line`] for each event, of the severity of the events it is
/// given (see [`lines`]).
struct Lines {
    severity: Severity,
}

impl Lines {
    fn of(severity: Severity) -> Lines {
        Lines { severity }
    }
}

impl<'a> MakeWriter<'a> for Lines {
    type Writer = Line;

    fn make_writer(&'a self) -> Line {
        Line {
            severity: self.severity,
            line: Vec::new(),
        }
    }
}

/// One event's line. The fmt layer writes the whole line, then drops its
/// writer: queued lines are sent then.
struct Line {
    severity: Severity,
    line: Vec<u8>,
}

impl Write for Line {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        match LOG.get() {
            Some(log) if log.queued.load(Ordering::Acquire) => self.line.extend_from_slice(buf),
            // As in 0.10.6.1: written now, by the thread that logs it.
            Some(log) if self.line.is_empty() => log.write_out(&mut io::stderr(), buf, self.severity.one()),
            Some(_) => self.line.extend_from_slice(buf),
            None => {
                let _ = io::stderr().write_all(buf);
            }
        }
        Ok(buf.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

impl Drop for Line {
    fn drop(&mut self) {
        if let Some(log) = LOG.get() {
            log.send_as(std::mem::take(&mut self.line), self.severity, &mut io::stderr());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    /// The forms the 0.10.6.2 tests below were written for, where warnings
    /// and errors waited alike ("urgent").
    impl Log {
        fn new(capacity: usize, urgent_wait: Duration) -> Self {
            Log::with_waits(capacity, urgent_wait, urgent_wait)
        }

        /// `urgent`: a warning (with [`Log::new`], one that waits as an
        /// error does); otherwise an info line.
        fn send(&self, line: Vec<u8>, urgent: bool, direct: &mut dyn Write) {
            let severity = if urgent { Severity::Warn } else { Severity::Info };
            self.send_as(line, severity, direct);
        }
    }

    /// What the writer wrote.
    #[derive(Clone, Default)]
    struct Sink(Arc<Mutex<Vec<u8>>>);

    impl Sink {
        fn text(&self) -> String {
            String::from_utf8(self.0.lock().unwrap().clone()).unwrap()
        }
    }

    impl Write for Sink {
        fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
            self.0.lock().unwrap().extend_from_slice(buf);
            Ok(buf.len())
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    /// A reader that takes its time with each write.
    struct Slow(Sink, Duration);

    impl Write for Slow {
        fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
            std::thread::sleep(self.1);
            self.0.write(buf)
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    /// A reader that waits for a word before its first write.
    struct Held<W>(W, Option<std::sync::mpsc::Receiver<()>>);

    impl<W: Write> Write for Held<W> {
        fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
            if let Some(go) = self.1.take() {
                let _ = go.recv();
            }
            self.0.write(buf)
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    /// Stderr whose first writes (as many as its count) fail, not for a
    /// closed pipe (a full disk, say).
    struct Failing(Sink, u32);

    impl Write for Failing {
        fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
            if self.1 > 0 {
                self.1 -= 1;
                return Err(io::Error::other("no room on the disk"));
            }
            self.0.write(buf)
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    /// Until the writer holds a batch it took (and is writing it).
    fn until_taken(log: &Log) {
        while log.lock().taken == 0 {
            std::thread::yield_now();
        }
    }

    /// A pipe nobody reads any more.
    struct Closed;

    impl Write for Closed {
        fn write(&mut self, _: &[u8]) -> io::Result<usize> {
            Err(io::ErrorKind::BrokenPipe.into())
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    fn queued(capacity: usize, urgent_wait: Duration) -> Arc<Log> {
        let log = Arc::new(Log::new(capacity, urgent_wait));
        log.queued.store(true, Ordering::Release);
        log
    }

    fn serve(log: &Arc<Log>, mut out: impl Write + Send + 'static) -> std::thread::JoinHandle<()> {
        let log = Arc::clone(log);
        std::thread::spawn(move || log.serve(&mut out))
    }

    fn stop(log: &Log, writer: std::thread::JoinHandle<()>) {
        log.close();
        writer.join().unwrap();
    }

    fn line(i: usize) -> Vec<u8> {
        format!("line {i}\n").into_bytes()
    }

    fn lines(range: std::ops::Range<usize>) -> String {
        range.map(|i| format!("line {i}\n")).collect()
    }

    #[test]
    fn a_full_queue_drops_info_lines_and_the_writer_says_how_many() {
        let log = queued(2, Duration::from_secs(10));
        for i in 0..5 {
            log.send(line(i), false, &mut io::sink());
        }
        let stats = log.stats();
        assert_eq!((stats.dropped, stats.queue_peak, stats.lines), (3, 2, 0));
        let sink = Sink::default();
        let writer = serve(&log, sink.clone());
        assert!(log.flush(Duration::from_secs(10)));
        stop(&log, writer);
        let text = sink.text();
        let (written, report) = text.split_at(lines(0..2).len());
        assert_eq!(written, lines(0..2));
        let (stamp, said) = report.split_once("  WARN ").expect(report);
        assert!(stamp.ends_with('Z') && stamp.contains('T'), "{stamp}");
        assert_eq!(
            said,
            "victory_core::logging: log: 3 lines dropped because the writer could not keep up \
             (VICTORY_LOG_QUEUE=2): 3 info or lower, 0 warnings, 0 errors\n"
        );
        let stats = log.stats();
        assert_eq!(stats.lines, 3, "two lines and the report");
        assert_eq!(stats.bytes, text.len() as u64);
        // The window started with two lines waiting.
        assert_eq!((stats.dropped, stats.queue_peak), (0, 2));
        assert_eq!(log.stats(), LogStats::default(), "each window starts again");
    }

    #[test]
    fn a_warning_waits_for_room_then_is_dropped() {
        let wait = Duration::from_millis(100);
        let log = queued(1, wait);
        log.send(line(0), false, &mut io::sink());
        let start = Instant::now();
        log.send(line(1), true, &mut io::sink());
        let waited = start.elapsed();
        assert!(waited >= wait, "{waited:?}");
        assert_eq!(log.stats().dropped, 1);
        // An info line does not wait.
        let start = Instant::now();
        log.send(line(2), false, &mut io::sink());
        assert!(start.elapsed() < wait, "{:?}", start.elapsed());
        assert_eq!(log.stats().dropped, 1);
    }

    #[test]
    fn a_warning_gets_the_room_the_writer_makes() {
        let log = queued(1, Duration::from_secs(30));
        log.send(line(0), false, &mut io::sink());
        let sink = Sink::default();
        let late = Arc::clone(&log);
        let mut out = sink.clone();
        let writer = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(50));
            late.serve(&mut out);
        });
        let start = Instant::now();
        log.send(line(1), true, &mut io::sink());
        assert!(start.elapsed() < Duration::from_secs(30));
        assert!(log.flush(Duration::from_secs(10)));
        stop(&log, writer);
        assert_eq!(sink.text(), lines(0..2));
        assert_eq!(log.stats().dropped, 0);
    }

    #[test]
    fn flush_waits_until_the_writer_has_written_everything() {
        let log = queued(64, URGENT_WAIT);
        let sink = Sink::default();
        let writer = serve(&log, Slow(sink.clone(), Duration::from_millis(2)));
        for i in 0..20 {
            log.send(line(i), false, &mut io::sink());
        }
        assert!(log.flush(Duration::from_secs(10)));
        assert_eq!(sink.text(), lines(0..20));
        let stats = log.stats();
        assert_eq!((stats.lines, stats.dropped), (20, 0));
        assert!(stats.longest_write_us >= 1_000, "{stats:?}");
        stop(&log, writer);
    }

    /// Lines dropped after the writer took its last batch: flush waits for
    /// the line about them as well, not only for the lines queued.
    #[test]
    fn flush_waits_for_the_line_about_drops() {
        let log = queued(1, Duration::from_secs(10));
        let sink = Sink::default();
        let (go, gate) = std::sync::mpsc::channel();
        let writer = serve(&log, Held(Slow(sink.clone(), Duration::from_millis(20)), Some(gate)));
        log.send(line(0), false, &mut io::sink());
        // The writer holds line 0: the queue is full, line 1 is dropped.
        until_taken(&log);
        log.send(line(1), false, &mut io::sink());
        go.send(()).unwrap();
        assert!(log.flush(Duration::from_secs(10)));
        let text = sink.text();
        assert!(text.starts_with(&lines(0..1)), "{text}");
        assert!(
            text.ends_with("log: 1 lines dropped because the writer could not keep up (VICTORY_LOG_QUEUE=1): \
                            1 info or lower, 0 warnings, 0 errors
"),
            "{text}"
        );
        stop(&log, writer);
        assert_eq!(log.stats().dropped, 1);
    }

    /// A line on its way into the queue as finish ends it (past its look at
    /// the queue, not in it yet: here held at the queue's lock) is waited
    /// for and written before finish returns; a line after finish is
    /// written by the thread that logs it.
    #[test]
    fn finish_waits_for_lines_on_their_way_into_the_queue() {
        let log = queued(4, URGENT_WAIT);
        let sink = Sink::default();
        let writer = serve(&log, sink.clone());
        let held = log.lock();
        let late = Arc::clone(&log);
        let mut direct = sink.clone();
        let on_its_way = std::thread::spawn(move || late.send(line(0), false, &mut direct));
        while log.in_flight.load(Ordering::SeqCst) == 0 {
            std::thread::yield_now();
        }
        // Past its look at `queued`, waiting for the lock.
        std::thread::sleep(Duration::from_millis(20));
        let ending = Arc::clone(&log);
        let finisher = std::thread::spawn(move || ending.finish(Duration::from_secs(10)));
        std::thread::sleep(Duration::from_millis(50));
        assert!(!finisher.is_finished(), "finish waits for the line on its way");
        drop(held);
        assert!(finisher.join().unwrap());
        assert_eq!(sink.text(), lines(0..1), "written before finish returned");
        on_its_way.join().unwrap();
        assert_eq!(log.in_flight.load(Ordering::SeqCst), 0);
        let mut after = Sink::default();
        log.send(line(1), false, &mut after);
        assert_eq!(after.text(), lines(1..2));
        stop(&log, writer);
        assert_eq!(log.stats().dropped, 0);
    }

    /// A write that fails, the pipe not closed: its lines are dropped and
    /// counted, and the next are written, with a queue or without.
    #[test]
    fn a_failed_write_drops_its_lines_and_writing_goes_on() {
        let log = Log::new(0, URGENT_WAIT);
        let sink = Sink::default();
        let mut out = Failing(sink.clone(), 1);
        log.send(line(0), false, &mut out);
        log.send(line(1), false, &mut out);
        assert!(!log.broken.load(Ordering::Relaxed));
        assert_eq!(sink.text(), lines(1..2));
        let stats = log.stats();
        assert_eq!((stats.lines, stats.dropped), (1, 1));

        let log = queued(8, URGENT_WAIT);
        let sink = Sink::default();
        let writer = serve(&log, Failing(sink.clone(), 1));
        log.send(line(0), false, &mut io::sink());
        assert!(log.flush(Duration::from_secs(10)));
        log.send(line(1), false, &mut io::sink());
        assert!(log.flush(Duration::from_secs(10)));
        stop(&log, writer);
        assert!(!log.broken.load(Ordering::Relaxed));
        assert_eq!(sink.text(), lines(1..2));
        let stats = log.stats();
        assert_eq!((stats.lines, stats.dropped), (1, 1));
    }

    #[test]
    fn flush_gives_up_after_its_timeout() {
        let log = queued(4, URGENT_WAIT);
        assert!(log.flush(Duration::ZERO), "nothing queued yet");
        log.send(line(0), false, &mut io::sink());
        let start = Instant::now();
        assert!(!log.flush(Duration::from_millis(30)), "no writer");
        assert!(start.elapsed() >= Duration::from_millis(30));
    }

    #[test]
    fn the_writer_does_not_wait_for_itself() {
        /// Flushes from inside the writer's own write, as a crash report on
        /// its thread would.
        struct Flushing(Arc<Mutex<Option<Arc<Log>>>>, Sink);
        impl Write for Flushing {
            fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
                if let Some(log) = self.0.lock().unwrap().take() {
                    let start = Instant::now();
                    log.flush(Duration::from_secs(30));
                    assert!(start.elapsed() < Duration::from_secs(5));
                }
                self.1.write(buf)
            }

            fn flush(&mut self) -> io::Result<()> {
                Ok(())
            }
        }
        let log = queued(4, URGENT_WAIT);
        let sink = Sink::default();
        let me = Arc::new(Mutex::new(Some(Arc::clone(&log))));
        let writer = serve(&log, Flushing(Arc::clone(&me), sink.clone()));
        log.send(line(0), false, &mut io::sink());
        assert!(log.flush(Duration::from_secs(10)));
        stop(&log, writer);
        assert_eq!(sink.text(), lines(0..1));
    }

    #[test]
    fn a_closed_pipe_stops_the_writing_and_counts_what_is_dropped() {
        let log = queued(8, Duration::from_secs(30));
        let writer = serve(&log, Closed);
        for i in 0..3 {
            log.send(line(i), false, &mut io::sink());
        }
        assert!(log.flush(Duration::from_secs(10)));
        assert!(log.broken.load(Ordering::Relaxed));
        // Nothing waits for a reader that is gone, warnings neither.
        let start = Instant::now();
        log.send(line(3), true, &mut io::sink());
        assert!(start.elapsed() < Duration::from_secs(30));
        let stats = log.stats();
        assert_eq!((stats.lines, stats.bytes, stats.dropped), (0, 0, 4));
        stop(&log, writer);
    }

    #[test]
    fn without_a_queue_the_thread_that_logs_writes() {
        let log = Log::new(0, URGENT_WAIT);
        let mut sink = Sink::default();
        log.send(line(0), false, &mut sink);
        log.send(line(1), true, &mut sink);
        assert_eq!(sink.text(), lines(0..2));
        assert!(log.flush(Duration::ZERO));
        let stats = log.stats();
        assert_eq!((stats.lines, stats.bytes, stats.dropped, stats.queue_peak), (2, 14, 0, 0));
        // A closed pipe: counted as dropped, then nothing more is written.
        log.send(line(2), false, &mut Closed);
        log.send(line(3), false, &mut sink);
        assert_eq!(log.stats().dropped, 2);
        assert_eq!(sink.text(), lines(0..2));
    }

    #[test]
    fn a_line_longer_than_a_batch_is_written_whole() {
        let log = queued(8, URGENT_WAIT);
        let long = vec![b'x'; BATCH_BYTES * 2];
        log.send(line(0), false, &mut io::sink());
        log.send(long.clone(), false, &mut io::sink());
        log.send(line(1), false, &mut io::sink());
        let sink = Sink::default();
        let writer = serve(&log, sink.clone());
        assert!(log.flush(Duration::from_secs(10)));
        stop(&log, writer);
        let expected = [line(0), long, line(1)].concat();
        assert_eq!(*sink.0.lock().unwrap(), expected);
    }

    #[test]
    fn colours_only_for_a_terminal() {
        assert!(ansi(true, None));
        assert!(!ansi(false, None));
        assert!(!ansi(true, Some(OsStr::new("1"))));
        assert!(ansi(true, Some(OsStr::new(""))));
        assert!(!ansi(false, Some(OsStr::new(""))));
    }

    #[test]
    fn queue_lines_are_read_and_clamped() {
        assert_eq!(queue_lines_from(None), QUEUE_LINES);
        assert_eq!(queue_lines_from(Some("0")), 0);
        assert_eq!(queue_lines_from(Some(" 64 ")), 64);
        assert_eq!(queue_lines_from(Some("lots")), QUEUE_LINES);
        assert_eq!(queue_lines_from(Some("-1")), QUEUE_LINES);
        assert_eq!(queue_lines_from(Some("99999999")), MOST_QUEUE_LINES);
    }

    // --- 0.10.6.2.1: each severity its own wait, drops counted by severity ---

    /// A queued log as [`init`] makes it (a warning waits `warn_wait`, an
    /// error 250 ms), of `capacity` lines.
    fn queued_as_made(capacity: usize, warn_wait: Duration, error_wait: Duration) -> Arc<Log> {
        let log = Arc::new(Log::with_waits(capacity, warn_wait, error_wait));
        log.queued.store(true, Ordering::Release);
        log
    }

    /// A log as [`init`] makes it whose queue of one line is full and whose
    /// writer never comes.
    fn full(warn_wait: Duration) -> Arc<Log> {
        let log = queued_as_made(1, warn_wait, URGENT_WAIT);
        log.send_as(line(0), Severity::Info, &mut io::sink());
        log
    }

    /// How long sending a line of `severity` to `log` took.
    fn time_to_send(log: &Log, severity: Severity) -> Duration {
        let start = Instant::now();
        log.send_as(line(1), severity, &mut io::sink());
        start.elapsed()
    }

    fn dropped(stats: &LogStats) -> (u64, u64, u64, u64) {
        (stats.dropped, stats.dropped_info, stats.dropped_warn, stats.dropped_error)
    }

    #[test]
    fn levels_have_their_severities() {
        assert_eq!(Severity::of(LevelFilter::ERROR), Severity::Error);
        assert_eq!(Severity::of(LevelFilter::WARN), Severity::Warn);
        for level in [LevelFilter::INFO, LevelFilter::DEBUG, LevelFilter::TRACE] {
            assert_eq!(Severity::of(level), Severity::Info, "{level}");
        }
        assert_eq!(Severity::Info.one(), [1, 0, 0]);
        assert_eq!(Severity::Warn.one(), [0, 1, 0]);
        assert_eq!(Severity::Error.one(), [0, 0, 1]);
        assert_eq!(REPORT_LINE, Severity::Warn.one(), "the line about drops is a warning");
    }

    /// A warning in a full queue waits about 10 ms, then is dropped; the
    /// bounds are generous (a coarse timer, a busy machine), the upper one
    /// still well under an error's 250 ms.
    #[test]
    fn a_warning_waits_its_own_short_wait_then_is_dropped() {
        let log = full(Duration::from_millis(WARN_WAIT_MS));
        assert_eq!(log.waits, [Duration::ZERO, Duration::from_millis(10), URGENT_WAIT]);
        let waited = time_to_send(&log, Severity::Warn);
        assert!(waited >= Duration::from_millis(10), "{waited:?}");
        assert!(waited < Duration::from_millis(200), "{waited:?}");
        assert_eq!(dropped(&log.stats()), (1, 0, 1, 0));
        // An info line still does not wait.
        let waited = time_to_send(&log, Severity::Info);
        assert!(waited < Duration::from_millis(100), "{waited:?}");
        assert_eq!(dropped(&log.stats()), (1, 1, 0, 0));
        // VICTORY_LOG_WARN_WAIT_MS=0: a warning is dropped at once too.
        let log = full(Duration::ZERO);
        let waited = time_to_send(&log, Severity::Warn);
        assert!(waited < Duration::from_millis(100), "{waited:?}");
        assert_eq!(dropped(&log.stats()), (1, 0, 1, 0));
    }

    #[test]
    fn an_error_still_waits_up_to_a_quarter_second_then_is_dropped() {
        let log = full(Duration::from_millis(WARN_WAIT_MS));
        let waited = time_to_send(&log, Severity::Error);
        assert!(waited >= URGENT_WAIT, "{waited:?}");
        assert!(waited < Duration::from_secs(5), "{waited:?}");
        assert_eq!(dropped(&log.stats()), (1, 0, 0, 1));
    }

    #[test]
    fn an_error_gets_the_room_the_writer_makes() {
        let log = queued_as_made(1, Duration::ZERO, Duration::from_secs(30));
        log.send_as(line(0), Severity::Info, &mut io::sink());
        let sink = Sink::default();
        let late = Arc::clone(&log);
        let mut out = sink.clone();
        let writer = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(20));
            late.serve(&mut out);
        });
        log.send_as(line(1), Severity::Error, &mut io::sink());
        assert!(log.flush(Duration::from_secs(10)));
        stop(&log, writer);
        assert_eq!(sink.text(), lines(0..2));
        assert_eq!(dropped(&log.stats()), (0, 0, 0, 0));
    }

    #[test]
    fn the_warning_wait_is_read_and_clamped_and_250_is_0_10_6_2s() {
        assert_eq!(warn_wait_ms_from(None), 10);
        assert_eq!(warn_wait_ms_from(Some("0")), 0);
        assert_eq!(warn_wait_ms_from(Some(" 25 ")), 25);
        assert_eq!(warn_wait_ms_from(Some("250")), 250);
        assert_eq!(warn_wait_ms_from(Some("251")), MOST_WARN_WAIT_MS);
        assert_eq!(warn_wait_ms_from(Some("99999999999")), MOST_WARN_WAIT_MS);
        for junk in ["soon", "-1", "", "1.5"] {
            assert_eq!(warn_wait_ms_from(Some(junk)), WARN_WAIT_MS, "{junk:?}");
        }
        // As made by default: info 0, warnings 10 ms, errors 250 ms.
        let made = |value| Log::with_waits(1, Duration::from_millis(warn_wait_ms_from(value)), URGENT_WAIT);
        assert_eq!(made(None).waits, [Duration::ZERO, Duration::from_millis(10), Duration::from_millis(250)]);
        // 250: the waits of 0.10.6.2, where warnings and errors waited alike.
        assert_eq!(made(Some("250")).waits, Log::new(1, URGENT_WAIT).waits);
        let log = full(Duration::from_millis(warn_wait_ms_from(Some("250"))));
        let waited = time_to_send(&log, Severity::Warn);
        assert!(waited >= URGENT_WAIT, "{waited:?}");
        assert_eq!(dropped(&log.stats()), (1, 0, 1, 0));
    }

    #[test]
    fn drops_are_counted_by_severity_and_the_writer_says_how_many_of_each() {
        let log = queued_as_made(1, Duration::ZERO, Duration::from_millis(1));
        log.send_as(line(0), Severity::Info, &mut io::sink());
        let severities = [Severity::Info, Severity::Info, Severity::Info, Severity::Warn, Severity::Warn, Severity::Error];
        for (i, severity) in severities.into_iter().enumerate() {
            log.send_as(line(i + 1), severity, &mut io::sink());
        }
        let stats = log.stats();
        assert_eq!(dropped(&stats), (6, 3, 2, 1));
        assert_eq!(stats.dropped, stats.dropped_info + stats.dropped_warn + stats.dropped_error);
        let sink = Sink::default();
        let writer = serve(&log, sink.clone());
        assert!(log.flush(Duration::from_secs(10)));
        stop(&log, writer);
        let text = sink.text();
        let report = text.strip_prefix(lines(0..1).as_str()).expect(&text);
        let (stamp, said) = report.split_once("  WARN ").expect(report);
        assert!(stamp.ends_with('Z') && stamp.contains('T'), "{stamp}");
        assert_eq!(
            said,
            "victory_core::logging: log: 6 lines dropped because the writer could not keep up \
             (VICTORY_LOG_QUEUE=1): 3 info or lower, 2 warnings, 1 errors\n"
        );
        let stats = log.stats();
        assert_eq!(stats.lines, 2, "the line and the report");
        assert_eq!(dropped(&stats), (0, 0, 0, 0), "each window starts again");
    }

    /// 0.10.6.2's words, up to the closing parenthesis, then the split.
    #[test]
    fn the_line_about_drops_keeps_its_words_and_adds_the_split() {
        let text = dropped_line([5, 0, 2], 16_384);
        let (_, said) = text.split_once("  WARN ").expect(&text);
        let old = "victory_core::logging: log: 7 lines dropped because the writer could not keep up (VICTORY_LOG_QUEUE=16384)";
        assert_eq!(said, format!("{old}: 5 info or lower, 0 warnings, 2 errors\n"));
        assert_eq!(text.matches('\n').count(), 1);
    }

    /// A write that fails drops a batch of mixed lines, each as what it was.
    #[test]
    fn a_failed_write_drops_its_lines_by_severity() {
        let log = queued(8, URGENT_WAIT);
        log.send_as(line(0), Severity::Info, &mut io::sink());
        log.send_as(line(1), Severity::Warn, &mut io::sink());
        log.send_as(line(2), Severity::Error, &mut io::sink());
        let sink = Sink::default();
        let writer = serve(&log, Failing(sink.clone(), 1));
        assert!(log.flush(Duration::from_secs(10)));
        log.send_as(line(3), Severity::Error, &mut io::sink());
        assert!(log.flush(Duration::from_secs(10)));
        stop(&log, writer);
        assert_eq!(sink.text(), lines(3..4));
        let stats = log.stats();
        assert_eq!(stats.lines, 1);
        assert_eq!(dropped(&stats), (3, 1, 1, 1));
    }

    /// The log [`init`] makes from the switch's value: an info line never
    /// waits, a warning `VICTORY_LOG_WARN_WAIT_MS` (10 ms when not set), an
    /// error 250 ms; 250 gives 0.10.6.2's waits. (How each level reaches its
    /// severity is tested with real events in victory-loader, through
    /// [`routing_probe`]: this crate cannot make them.)
    #[test]
    fn the_log_init_makes_waits_by_the_switch() {
        for value in [None, Some("0"), Some("25"), Some("250"), Some("999"), Some("soon")] {
            let ms = warn_wait_ms_from(value);
            let log = log_for(64, ms);
            assert_eq!(log.waits, [Duration::ZERO, Duration::from_millis(ms), Duration::from_millis(250)], "{value:?}");
            assert_eq!(log.capacity, 64);
        }
        assert_eq!(log_for(1, warn_wait_ms_from(None)).waits[1], Duration::from_millis(10));
        assert_eq!(log_for(1, warn_wait_ms_from(Some("999"))).waits[1], Duration::from_millis(250));
        assert_eq!(log_for(1, warn_wait_ms_from(Some("250"))).waits, Log::new(1, URGENT_WAIT).waits);
        // As made, a warning in a full queue waits its own wait, not an error's.
        let log = Arc::new(log_for(1, 0));
        log.queued.store(true, Ordering::Release);
        log.send_as(line(0), Severity::Info, &mut io::sink());
        assert!(time_to_send(&log, Severity::Warn) < Duration::from_millis(100));
        assert_eq!(dropped(&log.stats()), (1, 0, 1, 0));
    }

    /// Whichever link of the chain made the line, its severity is read off it.
    #[test]
    fn the_severity_of_a_routed_line_is_its_own() {
        let line = |severity| Line { severity, line: Vec::new() };
        for severity in [Severity::Info, Severity::Warn, Severity::Error] {
            assert_eq!(routed_severity(EitherWriter::A(line(severity))), severity);
            assert_eq!(routed_severity(EitherWriter::B(EitherWriter::A(line(severity)))), severity);
            assert_eq!(routed_severity(EitherWriter::B(EitherWriter::B(line(severity)))), severity);
        }
        assert_eq!(
            [Severity::Info, Severity::Warn, Severity::Error].map(Severity::name),
            ["info", "warn", "error"]
        );
        assert_eq!(Lines::of(Severity::Warn).make_writer().severity, Severity::Warn);
    }

    /// `VICTORY_LOG_QUEUE=0`: every line, of any severity, is written at
    /// once by the thread that logs it, as in 0.10.6.1; what a closed pipe
    /// drops is counted by severity.
    #[test]
    fn without_a_queue_every_severity_is_written_at_once() {
        let log = Log::with_waits(0, Duration::from_millis(WARN_WAIT_MS), URGENT_WAIT);
        let mut sink = Sink::default();
        for (i, severity) in [Severity::Info, Severity::Warn, Severity::Error].into_iter().enumerate() {
            log.send_as(line(i), severity, &mut sink);
            assert_eq!(sink.text(), lines(0..i + 1), "written before send returned");
        }
        assert!(log.flush(Duration::ZERO));
        let stats = log.stats();
        assert_eq!((stats.lines, stats.queue_peak), (3, 0));
        assert_eq!(dropped(&stats), (0, 0, 0, 0));
        log.send_as(line(3), Severity::Error, &mut Closed);
        log.send_as(line(4), Severity::Warn, &mut sink);
        log.send_as(line(5), Severity::Info, &mut sink);
        assert_eq!(sink.text(), lines(0..3));
        assert_eq!(dropped(&log.stats()), (3, 1, 1, 1));
    }
}
