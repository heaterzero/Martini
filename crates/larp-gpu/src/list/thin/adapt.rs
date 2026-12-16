//! `LARP_DEFER_LISTS=auto`: whether threads of ours translate the lists
//! written down, chosen by trying both while the title runs.
//!
//! Why: testers' A/Bs of the deferral (larpcity/larp#2837) split by machine.
//! Where cores sit idle (an 18-core Xeon, 12- and 16-core Ryzens under
//! Linux, X3D parts) our threads take the translation off the title's
//! render workers and frames are 12-24% shorter. Where the title already
//! keeps the cores busy (a 5700G, a 5900X under Windows with an RTX 4090),
//! our threads compete with the title's, the submission waits for a list a
//! descheduled thread of ours holds, and frames come long and short in turn.
//! Neither core counts nor cache sizes told the two apart beforehand; the
//! frames themselves do.
//!
//! How: the lists are always written down (`thin`); what changes is who
//! translates a chunk handed over. Deferring, threads of ours do; not, the
//! title's thread that recorded it does, at once, as before the deferral
//! (`Front::hand_over`). The switch takes effect at the next chunk, keeps
//! the chunks of a list in order (a list already with a thread of ours
//! stays with it) and needs no other change to a list.
//!
//! [`Adapt`] tries each way for a [`WINDOW`] in turn, [`PAIRS`] times, then
//! keeps the faster for [`HOLD`] and tries again ([`RETRY`] after a trial
//! that could compare too few pairs). A window is scored by its
//! mean frame time, plus half the mean change from one frame to the next
//! (uneven frames count against a way even when the mean is shorter), plus a
//! quarter of how far its longest frame lies above the mean (a way that
//! hitches loses though its mean is shorter: the window's longest of ~30-60
//! frames is its p97-p98). Only
//! neighbouring windows of a like load are compared (draws a frame within
//! [`LIKE_DRAWS`]), as the title's load moves with the camera. Deferring is
//! kept only if it wins by [`MARGIN`] in most pairs; a tie keeps the title's
//! threads, which costs less processor time.

use std::time::{Duration, Instant};

/// How long each way is tried at a time.
pub(super) const WINDOW: Duration = Duration::from_millis(1000);
/// What of a window is not counted: lists recorded before the switch are
/// still being submitted.
const SETTLE: Duration = Duration::from_millis(200);
/// A pause is not a scheduling comparison. Restart the current trial on resume.
const MAX_SAMPLE_GAP: Duration = Duration::from_secs(2);
/// Windows of each way per trial.
pub(super) const PAIRS: usize = 6;
/// How long the better way is kept before the next trial.
pub(super) const HOLD: Duration = Duration::from_secs(60);
// Allow an uninterrupted GPU quality/recovery window after CPU calibration.
pub(super) fn hold_duration() -> Duration {
    if std::env::var("VODKA_HARDWARE_AUTO").as_deref() == Ok("1") { Duration::from_secs(180) } else { HOLD }
}
/// After a trial that could compare too few pairs (menus, a loading screen),
/// how long until the next: not [`HOLD`], which kept the title's threads for
/// the first ~33 s in the world after every start (JokieDev on #3863, -12%).
pub(super) const RETRY: Duration = Duration::from_secs(5);
/// Neighbouring windows are compared only if their draws a frame are within
/// this share of each other.
const LIKE_DRAWS: f64 = 0.20;
/// Below this many draws a frame (menus, loading screens) a window says
/// nothing about the world and is not counted.
const FEW_DRAWS: f64 = 500.0;
/// The share by which deferring must score better in a pair to count as a
/// win.
const MARGIN: f64 = 0.03;
/// The weight of the frame-to-frame change in a window's score.
const UNEVEN: f64 = 0.5;
/// The weight of the longest frame's distance above the mean.
const TAIL: f64 = 0.25;

/// A window's frames.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Window {
    frames: u32,
    /// Sum of the frame times, ms.
    ms: f64,
    /// Sum of the changes from one frame time to the next, ms.
    steps: f64,
    steps_n: u32,
    draws: f64,
    /// The longest frame, ms.
    worst: f64,
}

impl Window {
    fn add(&mut self, ms: f64, step: Option<f64>, draws: f64) {
        self.frames += 1;
        self.ms += ms;
        self.worst = self.worst.max(ms);
        self.draws += draws;
        if let Some(step) = step {
            self.steps += step;
            self.steps_n += 1;
        }
    }

    fn draws(&self) -> f64 {
        self.draws / f64::from(self.frames.max(1))
    }

    /// Mean frame time, plus [`UNEVEN`] times the mean change from one frame
    /// to the next, plus [`TAIL`] times the longest frame's distance above the
    /// mean, ms; `None` if the window says nothing.
    fn score(&self) -> Option<f64> {
        if self.frames < 3 || self.draws() < FEW_DRAWS {
            return None;
        }
        let mean = self.ms / f64::from(self.frames);
        let uneven = if self.steps_n > 0 { self.steps / f64::from(self.steps_n) } else { 0.0 };
        let score = mean + UNEVEN * uneven + TAIL * (self.worst - mean).max(0.0);
        (score.is_finite() && score > 0.0).then_some(score)
    }
}

/// What a trial found.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Verdict {
    pub(super) defer: bool,
    /// Pairs compared, and of them those deferring won.
    pub(super) pairs: usize,
    pub(super) wins: usize,
    pub(super) other_wins: usize,
    /// Median over the pairs of the score with our threads over the score
    /// without (below 1: deferring better).
    pub(super) ratio: f64,
}

/// Decides from pairs of (deferring, not) windows.
pub(super) fn verdict(pairs: &[(Window, Window)]) -> Verdict {
    // The controller produces at most PAIRS observations. Keep the verdict
    // entirely in fixed storage rather than allocating on the present thread.
    let mut storage = [0.0; PAIRS];
    let mut n = 0;
    for (on, off) in pairs {
        let (Some(a), Some(b)) = (on.score(), off.score()) else { continue; };
        let (da, db) = (on.draws(), off.draws());
        if (da - db).abs() <= LIKE_DRAWS * da.max(db) && n < PAIRS {
            storage[n] = a / b;
            n += 1;
        }
    }
    let ratios = &mut storage[..n];
    let wins = ratios.iter().filter(|&&r| r < 1.0 - MARGIN).count();
    let other_wins = ratios.iter().filter(|&&r| r > 1.0 / (1.0 - MARGIN)).count();
    ratios.sort_unstable_by(f64::total_cmp);
    let ratio = if n == 0 { 1.0 } else if n % 2 == 1 { ratios[n / 2] } else { (ratios[n / 2 - 1] + ratios[n / 2]) / 2.0 };
    // Most pairs, and at least half the trial's (a trial of few usable
    // pairs keeps the title's threads).
    let defer = n * 2 >= PAIRS && wins * 2 > n && ratio < 1.0 - MARGIN;
    Verdict { defer, pairs: n, wins, other_wins, ratio }
}

#[derive(Debug)]
enum Phase {
    /// Trying: the window under way, deferring or not, and the windows so
    /// far (deferring's waits for its pair).
    Trying {
        since: Instant, defer: bool, window: Window, waiting: Option<Window>,
        pairs: [(Window, Window); PAIRS], count: usize,
    },
    /// Keeping a way until `until`.
    Keeping { until: Instant },
}

/// The controller: told of each presented frame, says which way to
/// translate.
#[derive(Debug)]
pub(super) struct Adapt {
    defer: bool,
    phase: Phase,
    last: Option<Instant>,
    last_ms: Option<f64>,
    drawn: Option<u64>,
    alternate_order: bool,
}

impl Adapt {
    fn fresh_trial(now: Instant) -> Phase {
        Phase::Trying {
            since: now, defer: true, window: Window::default(), waiting: None,
            pairs: [(Window::default(), Window::default()); PAIRS], count: 0,
        }
    }

    /// Starts trying at `now`, deferring first.
    pub(super) fn new(now: Instant) -> Self {
        Adapt {
            defer: true,
            phase: Self::fresh_trial(now),
            last: None,
            last_ms: None,
            drawn: None,
            alternate_order: false,
        }
    }
    fn worker(now: Instant) -> Self { Self { alternate_order: true, ..Self::new(now) } }

    /// Whether threads of ours translate now.
    pub(super) fn defer(&self) -> bool {
        self.defer
    }

    pub(super) fn calibrating(&self) -> bool { matches!(&self.phase, Phase::Trying { .. }) }

    /// A frame presented at `now`, with `drawn` draws counted so far. A
    /// verdict when a trial ends.
    pub(super) fn frame(&mut self, now: Instant, drawn: u64) -> Option<Verdict> {
        // Duplicate or out-of-order timestamps cannot advance a window.
        if self.last.is_some_and(|last| now <= last) { return None; }
        let previous = self.last.replace(now);
        let old_drawn = self.drawn.replace(drawn);
        let interrupted = previous.is_some_and(|last| now.duration_since(last) > MAX_SAMPLE_GAP)
            || old_drawn.is_some_and(|old| drawn < old);
        if interrupted {
            self.last_ms = None;
            if self.calibrating() {
                self.defer = true;
                self.phase = Self::fresh_trial(now);
                return None;
            }
        }
        let ms = previous.map(|last| now.duration_since(last).as_secs_f64() * 1000.0);
        let draws = old_drawn.and_then(|old| drawn.checked_sub(old)).map(|d| d as f64);
        match &mut self.phase {
            Phase::Keeping { until } => {
                if now >= *until {
                    self.defer = true;
                    self.phase = Self::fresh_trial(now);
                    self.last_ms = None;
                }
                None
            }
            Phase::Trying { since, defer, window, waiting, pairs, count } => {
                let into = now.saturating_duration_since(*since);
                // Both ends of the interval must be outside the settling
                // period. Never score jitter against a prior mode's frame.
                if let (Some(ms), Some(draws), Some(start)) = (ms, draws, previous)
                    && start.checked_duration_since(*since).is_some_and(|d| d >= SETTLE)
                {
                    let step = self.last_ms.map(|last| (ms - last).abs());
                    window.add(ms, step, draws);
                    self.last_ms = Some(ms);
                }
                if into < WINDOW {
                    return None;
                }
                let done = std::mem::take(window);
                if let Some(first) = waiting.take() {
                    pairs[*count] = if *defer { (done, first) } else { (first, done) };
                    *count += 1;
                    // Reverse the order of the next pair in worker trials to
                    // reduce systematic time-order bias. Default mode unchanged.
                    if !self.alternate_order { *defer = !*defer; }
                } else {
                    *waiting = Some(done);
                    *defer = !*defer;
                }
                *since = now;
                self.last_ms = None;
                self.defer = *defer;
                if *count < PAIRS {
                    return None;
                }
                let v = verdict(&pairs[..*count]);
                self.defer = v.defer;
                let next = if v.pairs * 2 < PAIRS { RETRY } else { hold_duration() };
                self.phase = Phase::Keeping { until: now + next };
                Some(v)
            }
        }
    }
}

// Compare each challenger against the current incumbent. A tie, short window,
// or inconsistent result is not evidence for persistent learning. The full
// pool is always the initial incumbent; do not compare unmatched scores across trials.
fn worker_candidates(full: usize) -> [usize; 2] {
    let half = (full / 2).max(1);
    let three_quarters = (full * 3 / 4).max(1);
    [half, if three_quarters == half || three_quarters >= full { 0 } else { three_quarters }]
}
// Retest the other supported counts against the current incumbent rather
// than discarding a previously selected count at every hold boundary.
fn worker_challengers(full: usize, incumbent: usize) -> [usize; 2] {
    let [half, three_quarters] = worker_candidates(full);
    let mut out = [0; 2];
    let mut i = 0;
    for count in [half, three_quarters, full] {
        if count != 0 && count != incumbent && !out.contains(&count) && i < out.len() {
            out[i] = count;
            i += 1;
        }
    }
    out
}

fn worker_winner(v: Verdict) -> Option<bool> {
    if v.pairs < 4 || !v.ratio.is_finite() { return None; }
    if v.wins * 3 >= v.pairs * 2 && v.ratio < 1.0 - MARGIN { Some(true) }
    else if v.other_wins * 3 >= v.pairs * 2 && v.ratio > 1.0 / (1.0 - MARGIN) { Some(false) }
    else { None }
}

pub(super) struct WorkerSearch {
    full: usize,
    incumbent: usize,
    candidates: [usize; 2],
    index: usize,
    comparison: Option<Adapt>,
    hold_until: Instant,
    complete: bool,
}
impl WorkerSearch {
    pub(super) fn new(now: Instant, full: usize, learned: Option<usize>) -> Self {
        let supported = worker_candidates(full);
        let learned = learned.filter(|&n| n == full || supported.contains(&n) && n != 0);
        let incumbent = learned.unwrap_or(full);
        let candidates = worker_challengers(full, incumbent);
        Self { full, incumbent, candidates, index:0,
            comparison: if learned.is_none() && candidates[0] != 0 { Some(Adapt::worker(now)) } else { None },
            hold_until: now + Duration::from_secs(60), complete: true }
    }
    pub(super) fn cap(&self) -> usize {
        if self.comparison.as_ref().is_some_and(Adapt::defer) { self.candidates[self.index] }
        else { self.incumbent }
    }
    pub(super) fn calibrating(&self) -> bool { self.comparison.is_some() }
    /// Some(Some(count)): all comparisons decisive. Some(None): completed,
    /// inconclusive. A provisional incumbent can still be used this session.
    pub(super) fn frame(&mut self, now: Instant, drawn: u64) -> Option<Option<usize>> {
        if let Some(comparison) = self.comparison.as_mut() {
            let v = comparison.frame(now, drawn)?;
            match worker_winner(v) {
                Some(true) => self.incumbent = self.candidates[self.index],
                Some(false) => {},
                None => self.complete = false,
            }
            self.index += 1;
            if self.index < self.candidates.len() && self.candidates[self.index] != 0 {
                self.comparison = Some(Adapt::worker(now));
                return None;
            }
            self.comparison = None;
            self.hold_until = now + if self.complete { hold_duration() } else { Duration::from_secs(30) };
            Some(self.complete.then_some(self.incumbent))
        } else {
            if now >= self.hold_until {
                self.candidates = worker_challengers(self.full, self.incumbent);
                self.index = 0;
                self.complete = true;
                if self.candidates[0] != 0 {
                    self.comparison = Some(Adapt::worker(now));
                } else {
                    self.hold_until = now + hold_duration();
                }
            }
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Frames of `ms` each (alternating `ms + jitter` and `ms - jitter`) with
    /// `draws` draws, deferring or not, for `secs` seconds from `at`.
    fn run(a: &mut Adapt, at: &mut Instant, drawn: &mut u64, secs: f64, frame: impl Fn(bool, u64) -> (f64, u64)) -> Vec<Verdict> {
        let end = *at + Duration::from_secs_f64(secs);
        let mut out = Vec::new();
        let mut n = 0;
        while *at < end {
            let (ms, draws) = frame(a.defer(), n);
            n += 1;
            *at += Duration::from_secs_f64(ms / 1000.0);
            *drawn += draws;
            out.extend(a.frame(*at, *drawn));
        }
        out
    }

    #[test]
    fn worker_search_requires_decisive_pairs_and_deduplicates_small_pools() {
        assert_eq!(worker_candidates(2), [1, 0]);
        assert_eq!(worker_candidates(3), [1, 2]);
        assert_eq!(worker_candidates(8), [4, 6]);
        for full in 2..=32 {
            let c=worker_candidates(full);
            assert!((1..full).contains(&c[0]));
            assert!(c[1]==0 || ((1..full).contains(&c[1]) && c[0]!=c[1]));
        }
        let v = Verdict { defer:true, pairs:6, wins:5, other_wins:0, ratio:0.9 };
        assert_eq!(worker_winner(v), Some(true));
        assert_eq!(worker_winner(Verdict { pairs:3, ..v }), None);
        assert_eq!(worker_winner(Verdict { defer:false, wins:0, other_wins:5, ratio:1.15, ..v }), Some(false));
        assert_eq!(worker_winner(Verdict { defer:false, wins:0, other_wins:0, ratio:1., ..v }), None);
    }

    #[test]
    fn worker_search_trials_both_counts_and_never_claims_ties() {
        let mut now = Instant::now();
        let mut drawn = 0;
        let mut search = WorkerSearch::new(now, 8, None);
        let mut result = None;
        for _ in 0..2500 {
            let ms = match search.cap() { 4 => 24, 6 => 20, _ => 30 };
            now += Duration::from_millis(ms);
            drawn += 6000;
            if let Some(r) = search.frame(now, drawn) { result = Some(r); break; }
        }
        assert_eq!(result, Some(Some(6)));
        assert_eq!(search.cap(), 6);
        let mut search = WorkerSearch::new(now, 8, None);
        let mut result = None;
        for _ in 0..2500 {
            now += Duration::from_millis(25); drawn += 6000;
            if let Some(r) = search.frame(now, drawn) { result = Some(r); break; }
        }
        assert_eq!(result, Some(None));
        assert_eq!(search.cap(), 8);
    }

    #[test]
    fn worker_challengers_exclude_incumbent_and_include_full_pool() {
        assert_eq!(worker_challengers(8, 8), [4, 6]);
        assert_eq!(worker_challengers(8, 6), [4, 8]);
        assert_eq!(worker_challengers(8, 4), [6, 8]);
        assert_eq!(worker_challengers(2, 1), [2, 0]);
        assert_eq!(worker_challengers(1, 1), [0, 0]);
        for full in 2..=32 {
            for incumbent in [full, worker_candidates(full)[0], worker_candidates(full)[1]] {
                if incumbent == 0 { continue; }
                let challengers = worker_challengers(full, incumbent);
                assert!(challengers.iter().all(|&n| n == 0 || (n <= full && n != incumbent)));
                if incumbent != full { assert!(challengers.contains(&full)); }
                assert!(challengers[1] == 0 || challengers[0] != challengers[1]);
            }
        }
    }

    #[test]
    fn worker_retrial_retains_incumbent_when_tied_and_can_recover_full_pool() {
        for (full_is_better, expected) in [(false, 6), (true, 8)] {
            let mut now = Instant::now();
            let mut drawn = 0;
            let mut search = WorkerSearch::new(now, 8, Some(6));
            now += Duration::from_secs(61);
            assert_eq!(search.frame(now, drawn), None);
            let mut result = None;
            for _ in 0..2500 {
                let ms = match (full_is_better, search.cap()) {
                    (true, 8) => 20,
                    (true, 4) => 35,
                    _ => 25,
                };
                now += Duration::from_millis(ms);
                drawn += 6000;
                if let Some(r) = search.frame(now, drawn) { result = Some(r); break; }
            }
            assert_eq!(search.cap(), expected);
            assert_eq!(result, Some(if full_is_better { Some(8) } else { None }));
        }
    }

    #[test]
    fn worker_seed_is_only_a_temporary_hold() {
        let now = Instant::now();
        let mut s = WorkerSearch::new(now, 8, Some(6));
        assert!(!s.calibrating()); assert_eq!(s.cap(),6);
        assert_eq!(s.frame(now+Duration::from_secs(61), 6000), None);
        assert!(s.calibrating()); assert_eq!(s.cap(),4);
    }

    #[test]
    fn interrupted_trials_discard_old_pairs_and_counter_resets() {
        let mut now = Instant::now();
        let mut drawn = 0;
        let mut a = Adapt::worker(now);
        assert!(run(&mut a, &mut now, &mut drawn, 7.0, |_, _| (25.0, 6000)).is_empty());
        now += Duration::from_secs(3);
        assert_eq!(a.frame(now, drawn), None);
        assert!(a.defer());
        assert!(matches!(&a.phase, Phase::Trying { count: 0, waiting: None, .. }));
        assert!(run(&mut a, &mut now, &mut drawn, 7.0, |_, _| (25.0, 6000)).is_empty());
        now += Duration::from_millis(25);
        assert_eq!(a.frame(now, 0), None);
        assert!(matches!(&a.phase, Phase::Trying { count: 0, waiting: None, .. }));
    }

    #[test]
    fn settling_and_duplicate_frames_do_not_contaminate_jitter() {
        let now = Instant::now();
        let mut a = Adapt::new(now);
        assert_eq!(a.frame(now, 0), None);
        assert_eq!(a.frame(now + Duration::from_millis(190), 6000), None);
        assert_eq!(a.frame(now + Duration::from_millis(210), 12000), None);
        assert_eq!(a.frame(now + Duration::from_millis(230), 18000), None);
        assert_eq!(a.frame(now + Duration::from_millis(230), 24000), None);
        assert_eq!(a.frame(now + Duration::from_millis(220), 24000), None);
        if let Phase::Trying { window, .. } = &a.phase {
            assert_eq!(window.frames, 1);
            assert_eq!(window.steps_n, 0);
            assert_eq!(window.draws, 6000.0);
        } else { panic!("expected active trial"); }
        assert_eq!(a.frame(now + Duration::from_millis(250), 24000), None);
        if let Phase::Trying { window, .. } = &a.phase {
            assert_eq!(window.frames, 2);
            assert_eq!(window.steps_n, 1);
            assert_eq!(window.steps, 0.0);
        } else { panic!("expected active trial"); }
    }

    #[test]
    fn deferring_is_kept_where_it_makes_frames_shorter() {
        let (mut at, mut drawn) = (Instant::now(), 0);
        let mut a = Adapt::new(at);
        let v = run(&mut a, &mut at, &mut drawn, 14.0, |defer, _| (if defer { 25.0 } else { 33.0 }, 6000));
        assert_eq!(v.len(), 1, "{v:?}");
        assert!(v[0].defer, "{v:?}");
        assert_eq!(v[0].pairs, PAIRS);
        assert!(a.defer());
    }

    #[test]
    fn the_titles_threads_are_kept_where_deferring_is_slower() {
        let (mut at, mut drawn) = (Instant::now(), 0);
        let mut a = Adapt::new(at);
        let v = run(&mut a, &mut at, &mut drawn, 14.0, |defer, _| (if defer { 52.0 } else { 48.0 }, 11_700));
        assert_eq!(v.len(), 1, "{v:?}");
        assert!(!v[0].defer, "{v:?}");
        assert!(!a.defer());
    }

    #[test]
    fn a_shorter_mean_with_frames_long_and_short_in_turn_loses() {
        // The 5900X + RTX 4090 report: deferring a little shorter on average
        // but each frame 35 ms off the one before.
        let (mut at, mut drawn) = (Instant::now(), 0);
        let mut a = Adapt::new(at);
        let v = run(&mut a, &mut at, &mut drawn, 16.0, |defer, n| {
            if defer { (if n % 2 == 0 { 30.0 } else { 62.0 }, 12_000) } else { (47.0, 11_800) }
        });
        assert!(!v[0].defer, "{v:?}");
    }

    #[test]
    fn a_shorter_mean_with_a_hitch_every_second_loses() {
        // jfm1894 on #3863: a mean ~19% shorter, but one 80 ms frame in each
        // window; without the tail in the score deferring would win.
        let (mut at, mut drawn) = (Instant::now(), 0);
        let mut a = Adapt::new(at);
        let v = run(&mut a, &mut at, &mut drawn, 16.0, |defer, n| {
            if defer { (if n % 30 == 0 { 80.0 } else { 25.0 }, 6000) } else { (33.0, 6000) }
        });
        assert!(!v[0].defer, "{v:?}");
    }

    #[test]
    fn a_tie_keeps_the_titles_threads() {
        // At a frame-rate cap both ways give the same frames.
        let (mut at, mut drawn) = (Instant::now(), 0);
        let mut a = Adapt::new(at);
        let v = run(&mut a, &mut at, &mut drawn, 14.0, |_, _| (16.7, 7000));
        assert!(!v[0].defer, "{v:?}");
    }

    #[test]
    fn menus_and_loading_screens_decide_nothing() {
        let (mut at, mut drawn) = (Instant::now(), 0);
        let mut a = Adapt::new(at);
        let v = run(&mut a, &mut at, &mut drawn, 14.0, |defer, _| (if defer { 10.0 } else { 16.0 }, 120));
        assert_eq!(v[0].pairs, 0, "{v:?}");
        assert!(!v[0].defer);
    }

    #[test]
    fn a_trial_in_the_menus_is_retried_soon_not_held() {
        // JokieDev on #3863: the menus' trial (no usable pairs) held the
        // title's threads for HOLD, about 33 s into the world.
        let (mut at, mut drawn) = (Instant::now(), 0);
        let mut a = Adapt::new(at);
        let menus = run(&mut a, &mut at, &mut drawn, 14.0, |defer, _| (if defer { 10.0 } else { 16.0 }, 120));
        assert_eq!(menus[0].pairs, 0, "{menus:?}");
        // In the world, well inside HOLD: a real trial has decided already.
        let world = run(&mut a, &mut at, &mut drawn, 20.0, |defer, _| (if defer { 25.0 } else { 33.0 }, 6000));
        assert_eq!(world.len(), 1, "{world:?}");
        assert!(world[0].defer && world[0].pairs == PAIRS, "{world:?}");
        assert!(a.defer());
    }

    #[test]
    fn windows_of_unlike_load_are_not_compared() {
        let on = Window { frames: 40, ms: 40.0 * 25.0, steps: 0.0, steps_n: 39, draws: 40.0 * 4000.0, worst: 25.0 };
        let off = Window { frames: 30, ms: 30.0 * 33.0, steps: 0.0, steps_n: 29, draws: 30.0 * 9000.0, worst: 33.0 };
        let v = verdict(&[(on, off); PAIRS]);
        assert_eq!(v.pairs, 0);
        assert!(!v.defer);
    }

    #[test]
    fn the_way_is_kept_for_the_hold_then_tried_again() {
        let (mut at, mut drawn) = (Instant::now(), 0);
        let mut a = Adapt::new(at);
        let v = run(&mut a, &mut at, &mut drawn, 14.0, |defer, _| (if defer { 25.0 } else { 33.0 }, 6000));
        assert_eq!(v.len(), 1);
        // Kept: no trial (no switching) until the hold ends.
        let mut switched = false;
        let end = at + HOLD - Duration::from_secs(1);
        while at < end {
            at += Duration::from_millis(25);
            drawn += 6000;
            assert!(a.frame(at, drawn).is_none());
            switched |= !a.defer();
        }
        assert!(!switched);
        // Then tried again, and the second trial ends with a verdict too.
        let v = run(&mut a, &mut at, &mut drawn, 16.0, |defer, _| (if defer { 40.0 } else { 33.0 }, 6000));
        assert_eq!(v.len(), 1, "{v:?}");
        assert!(!v[0].defer);
    }
}
