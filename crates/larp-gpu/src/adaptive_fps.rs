// SPDX-License-Identifier: GPL-3.0-or-later
//! Bounded native FPS quality search. Each step uses the title's reset path.
use std::{sync::OnceLock, time::{Duration, Instant}};
static ADAPTER: OnceLock<String> = OnceLock::new();

/// Actual selected D3D12 device, not the launcher's preferred adapter.
/// UMA is a capability query, never inferred from dedicated VRAM size.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum MemoryArchitecture { Unknown, Discrete, Uma, CoherentUma }

pub(crate) fn memory_architecture(query: Option<(bool, bool)>) -> MemoryArchitecture {
    match query {
        Some((true, true)) => MemoryArchitecture::CoherentUma,
        Some((true, false)) => MemoryArchitecture::Uma,
        Some((false, false)) => MemoryArchitecture::Discrete,
        _ => MemoryArchitecture::Unknown,
    }
}

static MEMORY_ARCHITECTURE: OnceLock<MemoryArchitecture> = OnceLock::new();
pub(crate) fn set_memory_architecture(query: Option<(bool, bool)>) {
    let _ = MEMORY_ARCHITECTURE.set(memory_architecture(query));
}

/// Passive observations, not a claim about hardware occupancy or root cause.
/// This separate detector never requests a quality change or a scheduler switch.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Signal {
    #[default]
    Unknown,
    TargetMet,
    TexturePressure,
    CompilationActive,
    QueueWait,
    SubmissionIdle,
    HighQueuedWork,
}
#[derive(Clone, Copy)]
struct Observation {
    seconds: f64, fps: f64, target: f64, ms: f64, busy: f64,
    behind: f64, queue_wait: f64, draws: f64,
    clock_observed: bool, native_context: bool, pressure: u32, compiling: bool, dropped: u64,
}
fn passive_signal(s: Observation) -> Signal {
    if !s.native_context || s.dropped != 0 || !(0.75..=2.5).contains(&s.seconds)
        || ![s.fps,s.target,s.ms,s.draws].into_iter().all(f64::is_finite)
        || s.fps <= 0. || s.target <= 0. || s.ms <= 0. || s.draws < 500. {
        return Signal::Unknown;
    }
    if s.pressure != 0 { return Signal::TexturePressure; }
    if s.compiling { return Signal::CompilationActive; }
    if s.fps >= s.target * 0.98 { return Signal::TargetMet; }
    // An empty clock sample also looks like 100% queued work. Never turn
    // missing counters into a GPU diagnosis. Positive time is only a clue.
    if !s.clock_observed { return Signal::Unknown; }
    match classify(s.fps,s.target,s.busy,s.ms,s.behind,s.queue_wait) {
        Bottleneck::QueueWait => Signal::QueueWait,
        Bottleneck::SubmissionIdle => Signal::SubmissionIdle,
        Bottleneck::GpuQueued => Signal::HighQueuedWork,
        _ => Signal::Unknown,
    }
}
#[derive(Default)]
struct Detector {
    last: Option<Instant>,
    context: Option<(u64,u32,u32,u64)>,
    pending: Signal,
    streak: u8,
    published: Signal,
}
impl Detector {
    fn observe(&mut self, now: Instant, context: Option<(u64,u32,u32,u64)>, signal: Signal) -> Option<Signal> {
        if self.last.is_some_and(|last| now <= last) { return None; }
        let reset = self.last.is_some_and(|last| now.duration_since(last) > Duration::from_millis(2500))
            || self.context != context || context.is_none();
        self.last = Some(now);
        self.context = context;
        if reset || signal == Signal::Unknown {
            self.pending = Signal::Unknown;
            self.streak = 0;
            if self.published != Signal::Unknown {
                self.published = Signal::Unknown;
                return Some(Signal::Unknown);
            }
            return None;
        }
        if signal == self.pending {
            self.streak = self.streak.saturating_add(1).min(3);
        } else {
            self.pending = signal;
            self.streak = 1;
        }
        if self.streak == 3 && self.published != signal {
            self.published = signal;
            return Some(signal);
        }
        None
    }
}

/// Reuses existing one-second counters. Fixed storage, no waits or driver
/// queries; skip the sample on contention. Only state transitions are logged.
pub(crate) fn passive_second(fps:f64, target:f64, busy:f64, ms:f64, behind:f64,
    queue_wait:f64, seconds:f64, draws:f64, clock_observed:bool, dropped:u64) {
    static DETECTOR: std::sync::Mutex<Detector> = std::sync::Mutex::new(Detector {
        last: None, context: None, pending: Signal::Unknown, streak: 0, published: Signal::Unknown,
    });
    let context = crate::dlss::worker_context().map(|(mode,w,h)| (mode,w,h,target.to_bits()));
    let signal = passive_signal(Observation {
        seconds, fps, target, ms, busy, behind, queue_wait, draws, clock_observed, dropped,
        native_context: context.is_some() && !crate::pipeline::startup_active()
            && !crate::list::thin_calibrating(),
        pressure: crate::cardmem::pressure_level(), compiling: crate::pipeline::making() != 0,
    });
    let changed = DETECTOR.try_lock().ok().and_then(|mut d| d.observe(Instant::now(),context,signal));
    if let Some(signal) = changed {
        let architecture = MEMORY_ARCHITECTURE.get().copied().unwrap_or(MemoryArchitecture::Unknown);
        tracing::info!(?signal, ?architecture, "Martini intelligence: sustained passive bottleneck signal");
    }
}

pub(crate) fn set_adapter_identity(identity: String) {
    println!("wine-auto adapter={identity}");
    let _ = ADAPTER.set(identity);
}
pub(crate) fn learned_workers(full: usize) -> Option<usize> {
    let id = ADAPTER.get()?;
    if std::env::var("VODKA_WORKER_ADAPTER").as_deref() != Ok(id.as_str()) { return None; }
    if std::env::var("VODKA_WORKER_FULL").ok()?.parse::<usize>().ok()? != full { return None; }
    std::env::var("VODKA_WORKER_SELECTED").ok()?.parse::<usize>().ok().filter(|&n| n > 0 && n <= full)
}
pub(crate) fn persisted_veto() -> bool {
    static VETO: OnceLock<bool> = OnceLock::new();
    *VETO.get_or_init(|| ADAPTER.get().is_some_and(|id| std::env::var("VODKA_AUTO_REJECT_ADAPTER").as_deref() == Ok(id.as_str())))
}

/// Reuse only on the actual adapter, with exactly the seed supplied by the launcher.
pub(crate) fn learned_scale(seed: u32) -> Option<f32> {
    let adapter = ADAPTER.get()?;
    if std::env::var("VODKA_AUTO_LEARN_ADAPTER").as_deref() != Ok(adapter.as_str()) { return None; }
    if std::env::var("VODKA_AUTO_LEARN_SEED").ok()?.parse::<f32>().ok()?.to_bits() != seed { return None; }
    scale(std::env::var("VODKA_AUTO_LEARN_LEVEL").ok()?.parse::<usize>().ok()?)
}

// Lowest to highest. Do not invent arbitrary render sizes or use Ultra Performance.
const SCALES: [f32; 5] = [0.5, 0.58, 2.0 / 3.0, 0.77, 1.0];
pub(crate) fn index(scale: f32) -> Option<usize> {
    SCALES.iter().position(|s| (*s - scale).abs() < 0.0001)
}
pub(crate) fn scale(i: usize) -> Option<f32> { SCALES.get(i).copied() }
fn edge(from: usize, to: usize) -> u32 { 1u32 << (from*5+to) }
pub(crate) fn persisted_edges() -> u32 {
    static MASK: OnceLock<u32> = OnceLock::new();
    *MASK.get_or_init(|| {
        if ADAPTER.get().is_some_and(|id| std::env::var("VODKA_AUTO_EDGE_ADAPTER").as_deref() == Ok(id.as_str())) {
            std::env::var("VODKA_AUTO_REJECT_EDGES").ok().and_then(|v| v.parse::<u32>().ok()).unwrap_or(0) & 0x01ff_ffff
        } else { 0 }
    })
}
/// Classification of the existing queued-work accounting, not actual SM
/// occupancy or a complete CPU/GPU critical path. A wait-heavy frame is
/// not evidence that reducing pixel count will help.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Bottleneck { Unknown, TargetMet, GpuQueued, SubmissionIdle, QueueWait }
pub(crate) fn classify(fps:f64, target:f64, busy:f64, ms:f64, behind:f64, queue_wait:f64) -> Bottleneck {
    if ![fps,target,busy,ms,behind,queue_wait].into_iter().all(f64::is_finite)
        || fps<=0. || target<=0. || ms<=0. || !(0. ..=100.).contains(&busy) || behind<0. || queue_wait<0. { return Bottleneck::Unknown; }
    if fps>=target*0.98 { return Bottleneck::TargetMet; }
    if queue_wait>=ms*0.25 { return Bottleneck::QueueWait; }
    if busy>=95. { return Bottleneck::GpuQueued; }
    if busy<80. && behind>=ms*0.1 { return Bottleneck::SubmissionIdle; }
    Bottleneck::Unknown
}
// Interim conservative gate: a completely empty clock cannot support active
// quality learning. A separate coverage heartbeat is still required to admit
// valid fully occupied zero-idle intervals.
pub(crate) fn classify_observed(observed: bool, fps:f64, target:f64, busy:f64, ms:f64, behind:f64, queue_wait:f64) -> Bottleneck {
    if !observed { Bottleneck::Unknown } else { classify(fps,target,busy,ms,behind,queue_wait) }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Action {
    Change(usize),
    Rollback { previous: usize, failed: usize },
    Stable { level: usize, fps: f64, draws: f64 },
}
#[derive(Clone, Copy)]
struct Trial { from: usize, to: usize, fps: f64, draws: f64, requested: Instant }
#[derive(Default)]
pub(crate) struct Governor {
    key: Option<u64>,
    level: Option<usize>,
    last: Option<Instant>,
    since: Option<Instant>,
    direction: i8,
    sums: (f64, f64, u32),
    trial: Option<Trial>,
    blocked: u32,
    reported: bool,
}
impl Governor {
    fn clear_window(&mut self) { self.since = None; self.direction = 0; self.sums = (0., 0., 0); }
    fn reset(&mut self, key: u64, level: usize) {
        *self = Self { key: Some(key), level: Some(level), ..Self::default() };
    }
    /// Return to the last completed level, not necessarily the startup seed.
    pub(crate) fn reject(&mut self, key: u64, level: usize) -> Option<Action> {
        self.clear_window();
        if self.key != Some(key) { return None; }
        let trial = self.trial.filter(|t| t.to == level)?;
        self.trial = None; self.blocked |= edge(trial.from, trial.to); self.clear_window();
        Some(Action::Rollback { previous: trial.from, failed: trial.to })
    }
    /// `sample`: native FPS, queued GPU-work %, target FPS, average draws/frame.
    /// Busy is NOT a hardware occupancy or complete CPU critical-path measurement.
    pub(crate) fn observe(&mut self, now: Instant, key: u64, level: usize,
        sample: Option<(f64, f64, f64, f64)>, highest: usize, veto: u32) -> Option<Action> {
        if level >= SCALES.len() || highest >= SCALES.len() { return None; }
        if self.key != Some(key) { self.reset(key, level); }
        if self.level != Some(level) {
            // A request is only a trial after the title actually applies it.
            if self.trial.is_some_and(|t| t.to != level) { self.trial = None; }
            self.level = Some(level); self.reported = false; self.clear_window(); self.last = None;
        }
        if self.last.is_some_and(|last| now <= last) { return None; }
        if self.last.is_some_and(|last| now.duration_since(last) > Duration::from_millis(2500)) { self.clear_window(); }
        self.last = Some(now);
        let Some((fps, busy, target, draws)) = sample.filter(|(fps,busy,target,draws)|
            fps.is_finite() && *fps > 0. && busy.is_finite() && (0. ..=100.).contains(busy)
                && target.is_finite() && (24. ..=120.).contains(target) && draws.is_finite() && *draws >= 500.) else {
            self.clear_window(); return None;
        };
        if self.trial.is_some_and(|t| t.to == level && now.saturating_duration_since(t.requested) >= Duration::from_secs(120)) {
            return self.reject(key, level);
        }
        // A coarse draw-count proxy is not a matched-scene or image comparison.
        let comparable = self.trial.is_some_and(|t| (draws-t.draws).abs() <= t.draws*0.2);
        let bad = self.trial.is_some_and(|t| comparable && if t.to > t.from {
            // A quality increase is successful if it still meets the target;
            // giving up surplus FPS is intentional, not a regression.
            fps < target*0.98
        } else {
            fps < t.fps*0.95 || (fps < target && fps < t.fps*1.02)
        });
        let headroom = if target >= 60. { target*0.95 } else { target*1.10 };
        let blocked = self.blocked | veto;
        let direction = if bad { -2 }
            else if self.trial.is_none() && level>0 && blocked & edge(level,level-1)==0 && fps<target*0.98 && busy>=95. { -1 }
            else if self.trial.is_none() && level<highest && blocked & edge(level,level+1)==0 && fps>=headroom && busy<=75. { 1 }
            else if self.trial.is_some() && comparable { 2 }
            else if fps>=target && !self.reported && self.trial.is_none() { 3 }
            else { 0 };
        if direction == 0 { self.clear_window(); return None; }
        if self.direction != direction { self.clear_window(); self.direction = direction; }
        self.sums.0 += fps; self.sums.1 += draws; self.sums.2 += 1;
        let since = *self.since.get_or_insert(now);
        let seconds = match direction { -2 | -1 => 15, 2 => 20, _ => 60 };
        if now.duration_since(since) < Duration::from_secs(seconds) { return None; }
        let (f,d,n) = self.sums; let mean = f/f64::from(n); let mean_draws = d/f64::from(n);
        self.clear_window();
        match direction {
            -2 => self.reject(key, level),
            -1 | 1 => {
                let to = if direction<0 { level-1 } else { level+1 };
                self.trial = Some(Trial { from: level, to, fps: mean, draws: mean_draws, requested: now });
                Some(Action::Change(to))
            }
            2 => { self.trial = None; None } // accept provisionally; require a fresh sustained window
            3 => { self.reported = true; Some(Action::Stable { level, fps: mean, draws: mean_draws }) }
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn run(g: &mut Governor, t: Instant, start: u64, end: u64, level: usize, fps: f64, busy: f64) -> Option<Action> {
        let mut action = None;
        for i in start..=end {
            let a = g.observe(t+Duration::from_secs(i), 1, level, Some((fps,busy,30.,1000.)), 4, 0);
            if a.is_some() { assert!(action.is_none()); action = a; }
        }
        action
    }
    #[test] fn memory_architecture_is_capability_based_and_unknown_is_preserved() {
        assert_eq!(memory_architecture(None), MemoryArchitecture::Unknown);
        assert_eq!(memory_architecture(Some((false,false))), MemoryArchitecture::Discrete);
        assert_eq!(memory_architecture(Some((true,false))), MemoryArchitecture::Uma);
        assert_eq!(memory_architecture(Some((true,true))), MemoryArchitecture::CoherentUma);
        assert_eq!(memory_architecture(Some((false,true))), MemoryArchitecture::Unknown);
    }

    fn observation() -> Observation {
        Observation { seconds:1.,fps:25.,target:60.,ms:40.,busy:100.,behind:0.,
            queue_wait:0.,draws:6000.,clock_observed:false,native_context:true,
            pressure:0,compiling:false,dropped:0 }
    }
    #[test] fn passive_detector_does_not_infer_gpu_limit_from_missing_clock() {
        let s = observation();
        assert_eq!(passive_signal(s), Signal::Unknown);
        assert_eq!(passive_signal(Observation { clock_observed:true,..s }), Signal::HighQueuedWork);
        assert_eq!(passive_signal(Observation { clock_observed:true,queue_wait:12.,..s }), Signal::QueueWait);
        assert_eq!(passive_signal(Observation { clock_observed:true,busy:60.,behind:8.,..s }), Signal::SubmissionIdle);
        assert_eq!(passive_signal(Observation { pressure:2,..s }), Signal::TexturePressure);
        assert_eq!(passive_signal(Observation { compiling:true,..s }), Signal::CompilationActive);
        assert_eq!(passive_signal(Observation { seconds:5.,pressure:2,..s }), Signal::Unknown);
        assert_eq!(passive_signal(Observation { native_context:false,pressure:2,..s }), Signal::Unknown);
        assert_eq!(passive_signal(Observation { dropped:1,pressure:2,..s }), Signal::Unknown);
    }
    #[test] fn passive_detector_requires_consecutive_fresh_context_matched_windows() {
        let t=Instant::now(); let mut d=Detector::default();
        let context=Some((1,2560,1440,60f64.to_bits()));
        let q=Signal::QueueWait;
        assert_eq!(d.observe(t,context,q),None);
        assert_eq!(d.observe(t+Duration::from_secs(1),context,q),None);
        assert_eq!(d.observe(t+Duration::from_secs(1),context,q),None);
        assert_eq!(d.observe(t+Duration::from_secs(2),context,q),None);
        assert_eq!(d.observe(t+Duration::from_secs(3),context,q),Some(q));
        assert_eq!(d.observe(t+Duration::from_secs(7),context,q),Some(Signal::Unknown));
        for i in 8..10 { assert_eq!(d.observe(t+Duration::from_secs(i),context,q),None); }
        assert_eq!(d.observe(t+Duration::from_secs(10),context,q),Some(q));
        let new_context=Some((1,1920,1080,60f64.to_bits()));
        assert_eq!(d.observe(t+Duration::from_secs(11),new_context,q),Some(Signal::Unknown));
        assert_eq!(d.observe(t+Duration::from_secs(12),new_context,Signal::Unknown),None);
    }

    #[test] fn quality_search_can_descend_more_than_once() {
        let t=Instant::now(); let mut g=Governor::default();
        assert_eq!(run(&mut g,t,0,15,3,22.,99.),Some(Action::Change(2)));
        assert_eq!(run(&mut g,t,16,36,2,26.,99.),None);
        assert_eq!(run(&mut g,t,37,52,2,26.,99.),Some(Action::Change(1)));
    }
    #[test] fn quality_can_rise_above_seed_and_bad_trial_rolls_back() {
        let t=Instant::now(); let mut g=Governor::default();
        assert_eq!(run(&mut g,t,0,60,2,45.,60.),Some(Action::Change(3)));
        assert_eq!(run(&mut g,t,61,76,3,26.,99.),Some(Action::Rollback{previous:2,failed:3}));
        assert_eq!(run(&mut g,t,77,150,2,45.,60.),Some(Action::Stable{level:2,fps:45.,draws:1000.}));
    }
    #[test] fn higher_quality_may_spend_surplus_fps() {
        let t=Instant::now(); let mut g=Governor::default();
        assert_eq!(run(&mut g,t,0,60,2,45.,60.),Some(Action::Change(3)));
        assert_eq!(run(&mut g,t,61,81,3,34.,90.),None);
        assert_eq!(run(&mut g,t,82,142,3,34.,90.),Some(Action::Stable{level:3,fps:34.,draws:1000.}));
    }
    #[test] fn stable_history_requires_a_full_window() {
        let t=Instant::now(); let mut g=Governor::default();
        assert_eq!(run(&mut g,t,0,59,2,32.,92.),None);
        assert_eq!(run(&mut g,t,60,60,2,32.,92.),Some(Action::Stable{level:2,fps:32.,draws:1000.}));
        assert_eq!(run(&mut g,t,61,140,2,32.,92.),None);
    }
    #[test] fn missing_samples_and_low_gpu_work_do_not_downscale() {
        let t=Instant::now(); let mut g=Governor::default();
        assert_eq!(run(&mut g,t,0,100,2,20.,50.),None);
        assert_eq!(run(&mut g,t,101,115,2,20.,99.),None);
        assert_eq!(g.observe(t+Duration::from_secs(116),1,2,None,4,0),None);
        assert_eq!(run(&mut g,t,117,130,2,20.,99.),None);
    }
    #[test] fn empty_clock_cannot_drive_active_scale_search() {
        let t=Instant::now();
        let mut g=Governor::default();
        for i in 0..16 {
            let bottleneck=classify_observed(false,30.,60.,100.,33.333,0.,0.);
            let sample=(!matches!(bottleneck,Bottleneck::Unknown|Bottleneck::QueueWait))
                .then_some((30.,100.,60.,5000.));
            assert_eq!(g.observe(t+Duration::from_secs(i),1,3,sample,4,0),None);
        }
        assert_eq!(classify_observed(true,30.,60.,100.,33.333,0.,0.),Bottleneck::GpuQueued);
        assert_eq!(classify_observed(false,60.,60.,100.,16.667,0.,0.),Bottleneck::Unknown);
    }
    #[test] fn queue_waits_are_not_gpu_saturation_evidence() {
        assert_eq!(classify(25.,30.,99.,40.,0.,12.),Bottleneck::QueueWait);
        assert_eq!(classify(25.,30.,99.,40.,0.,1.),Bottleneck::GpuQueued);
        assert_eq!(classify(25.,30.,60.,40.,6.,1.),Bottleneck::SubmissionIdle);
        assert_eq!(classify(35.,30.,99.,28.,0.,1.),Bottleneck::TargetMet);
        assert_eq!(classify(25.,30.,f64::NAN,40.,0.,1.),Bottleneck::Unknown);
    }
    #[test] fn floor_and_dropped_draws_rollback() {
        let t=Instant::now(); let mut g=Governor::default();
        assert_eq!(run(&mut g,t,0,80,0,20.,99.),None);
        assert_eq!(run(&mut g,t,81,96,1,20.,99.),Some(Action::Change(0)));
        assert_eq!(g.reject(1,0),Some(Action::Rollback{previous:1,failed:0}));
        assert_eq!(index(f32::NAN),None); assert_eq!(index(0.71),None);
    }
}
