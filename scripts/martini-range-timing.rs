// SPDX-License-Identifier: GPL-3.0-or-later
//! Offline CPU timing only. The production blocks below are from
//! heaterzero/Martini de6d437582eb95215063d5a9b8d8357a4d405fd2.
//! HostList/Shadow/Planned fixtures stand in for D3D12 objects; there is no
//! write-watch syscall, actual game data, submission lock or GPU work.
#![allow(dead_code)] // unused fields preserve the relevant variant shapes

use std::{cell::RefCell, collections::{BTreeMap, HashMap}, hash::Hasher,
    hint::black_box, sync::Arc, time::Instant};

#[derive(Default)]
pub(crate) struct KeyHasher(u64);

impl Hasher for KeyHasher {
    fn finish(&self) -> u64 {
        self.0
    }
    fn write(&mut self, bytes: &[u8]) {
        for &b in bytes {
            self.write_u64(u64::from(b));
        }
    }
    fn write_u64(&mut self, x: u64) {
        let h = (self.0 ^ x ^ (x >> 32)).wrapping_mul(0x9E37_79B9_7F4A_7C15);
        self.0 = h ^ (h >> 29);
    }
    fn write_usize(&mut self, x: usize) {
        self.write_u64(x as u64);
    }
    fn write_u32(&mut self, x: u32) {
        self.write_u64(u64::from(x));
    }
    fn write_u8(&mut self, x: u8) {
        self.write_u64(u64::from(x));
    }
}

pub(crate) const KEEP_BYTES: usize = 256 << 10;

/// The per-list maps' and sets' hasher: their keys are pointers,
/// addresses and small numbers the layer makes, each mixed once
/// (`KeyHasher`) in place of SipHash.
pub(crate) type FastHash = std::hash::BuildHasherDefault<KeyHasher>;
pub(crate) type FastMap<K, V> = std::collections::HashMap<K, V, FastHash>;
pub(crate) type FastSet<K> = std::collections::HashSet<K, FastHash>;

/// Emptied for the next use, with its capacity kept up to [`KEEP_BYTES`].
/// The elements are dropped in the same order either way.
pub(crate) trait Reuse {
    fn reuse(&mut self);
}

impl<T> Reuse for Vec<T> {
    fn reuse(&mut self) {
        if self.capacity().saturating_mul(std::mem::size_of::<T>()) > KEEP_BYTES {
            *self = Vec::new();
        } else {
            self.clear();
        }
    }
}

impl<K, V, S: Default> Reuse for std::collections::HashMap<K, V, S> {
    fn reuse(&mut self) {
        if self.capacity().saturating_mul(std::mem::size_of::<(K, V)>()) > KEEP_BYTES {
            *self = Self::default();
        } else {
            self.clear();
        }
    }
}

mod shadow {
    pub struct Shadow(pub bool);
    impl Shadow {
        pub fn unwatched(&self) -> bool { self.0 }
    }
}
use shadow::Shadow;
type Range = (usize, usize);
type Summary = Vec<(usize, Range)>;

enum Step {
    Other([usize; 3]),
    Refresh(Arc<Shadow>, usize, usize, usize),
}
struct Deferred { copies: Vec<Step> }
struct List(Deferred);
impl List {
    fn deferred(&self) -> &Deferred { &self.0 }
}
enum Planned {
    Copy(Arc<Shadow>, Arc<Shadow>, usize, usize, Vec<(Arc<Shadow>, usize, usize)>),
    Refresh(Vec<(Arc<Shadow>, usize, usize)>),
    Fill(Arc<Shadow>, (), u64, u64, usize, usize, usize),
    Wait(usize, usize, usize),
}
thread_local! {
    static PLANNED: RefCell<HashMap<usize, Planned>> = RefCell::new(HashMap::new());
    static SUBMIT_SPANS: RefCell<FastMap<usize, Range>> = RefCell::new(FastMap::default());
    static SUBMIT_RANGES: RefCell<Vec<Range>> = const { RefCell::new(Vec::new()) };
}

// The body up to end_refresh_scan is copied from host.rs. The candidate
// inserts pre-aggregated entries and scans only tail lists, plus live PLANNED.
// The baseline instantiation has no seed path (SEEDED=false).
fn scan<const SEEDED: bool>(runs: &[List], summary: &[(usize, Range)], emit: impl FnOnce(&[Range])) {
    let mut spans = SUBMIT_SPANS.take();
    spans.reuse();
    if SEEDED {
        spans.extend(summary.iter().copied());
    }
    let mut add = |shadow: &std::sync::Arc<crate::shadow::Shadow>, a, b| {
        if !shadow.unwatched() {
            let span = spans.entry(std::sync::Arc::as_ptr(shadow) as usize).or_insert((a, b));
            *span = (span.0.min(a), span.1.max(b));
        }
    };
    for list in runs {
        for step in &list.deferred().copies {
            if let Step::Refresh(shadow, address, len, _) = step {
                add(shadow, *address, *address + *len);
            }
        }
    }
    // The sources of steps done on the card ([`copy_late`],
    // [`refresh_late`]): whether the title wrote them under the
    // flights' writes is told by this asking.
    PLANNED.with(|p| {
        for planned in p.borrow().values() {
            match planned {
                Planned::Copy(source, _, src, len, _) => add(source, *src, *src + *len),
                Planned::Refresh(pieces) => {
                    for (shadow, a, b) in pieces {
                        add(shadow, *a, *b);
                    }
                }
                Planned::Fill(shadow, _, _, _, _, from, to) => add(shadow, *from, *to),
                Planned::Wait(..) => {}
            }
        }
    });
    let mut ranges = SUBMIT_RANGES.take();
    ranges.clear();
    ranges.extend(spans.values().copied());
    SUBMIT_SPANS.set(spans);
    emit(&ranges);
    SUBMIT_RANGES.set(ranges);
}

fn build(prefix: &[List]) -> Summary {
    let mut map = FastMap::default();
    for list in prefix {
        for step in &list.deferred().copies {
            if let Step::Refresh(shadow, a, len, _) = step {
                if !shadow.unwatched() {
                    let b = *a + *len;
                    let span = map.entry(Arc::as_ptr(shadow) as usize).or_insert((*a, b));
                    *span = (span.0.min(*a), span.1.max(b));
                }
            }
        }
    }
    map.into_iter().collect()
}

struct Fixture {
    name: &'static str,
    runs: Vec<List>,
    split: usize,
    plans: HashMap<usize, Planned>,
}
impl Fixture {
    fn prefix(&self) -> &[List] { &self.runs[..self.split] }
    fn tail(&self) -> &[List] { &self.runs[self.split..] }
    fn with_plans<T>(&mut self, f: impl FnOnce(&Self) -> T) -> T {
        let old = PLANNED.replace(std::mem::take(&mut self.plans));
        debug_assert!(old.is_empty());
        let result = f(self);
        self.plans = PLANNED.take();
        result
    }
}

fn fixture(name: &'static str, prefix_steps: usize, keys: usize, tail_steps: usize, offset: usize) -> Fixture {
    let shadows: Vec<_> = (0..keys).map(|k| Arc::new(Shadow(k % 17 == 16))).collect();
    let make_lists = |steps: usize, n: usize, twist: usize| {
        (0..steps.div_ceil(64)).map(|list| {
            let copies = (list*64..(list*64+64).min(steps)).map(|i| {
                if i % 11 == 10 { return Step::Other([i, n, twist]); }
                let k = (i + n) % keys;
                let a = 4096 + (k << 18) + ((i * 31 + n + offset) % 65536) + twist;
                Step::Refresh(shadows[k].clone(), a, 128 + i % 377, 0)
            }).collect();
            List(Deferred { copies })
        }).collect::<Vec<_>>()
    };
    let mut runs = make_lists(prefix_steps, 0, 0);
    let split = runs.len();
    runs.extend(make_lists(tail_steps, 19, 65536));
    let mut plans = HashMap::new();
    if tail_steps != 0 {
        for i in 0..(tail_steps / 4).max(4) {
            let k = i % keys;
            let s = &shadows[k];
            let a = (k << 18) + 1024 + offset;
            let plan = match i % 4 {
                0 => Planned::Copy(s.clone(), shadows[(k + 1) % keys].clone(), a, 700, Vec::new()),
                1 => Planned::Refresh(vec![(s.clone(), a + 10, a + 500)]),
                2 => Planned::Fill(s.clone(), (), 0, 0, 0, a, a + 600),
                _ => Planned::Wait(0, a, a + 800),
            };
            plans.insert(i, plan);
        }
    }
    Fixture { name, runs, split, plans }
}

fn oracle(runs: &[List], plans: &HashMap<usize, Planned>) -> Vec<Range> {
    let mut pieces = Vec::new();
    for list in runs {
        for step in &list.0.copies {
            if let Step::Refresh(shadow, start, len, _) = step {
                pieces.push((shadow, *start, *start + *len));
            }
        }
    }
    for plan in plans.values() {
        match plan {
            Planned::Copy(s, _, a, len, _) => pieces.push((s, *a, *a + *len)),
            Planned::Refresh(p) => pieces.extend(p.iter().map(|(s, a, b)| (s, *a, *b))),
            Planned::Fill(s, _, _, _, _, a, b) => pieces.push((s, *a, *b)),
            Planned::Wait(..) => {}
        }
    }
    let mut groups = BTreeMap::<_, Vec<Range>>::new();
    for (shadow, a, b) in pieces {
        if !shadow.0 {
            groups.entry(Arc::as_ptr(shadow) as usize).or_default().push((a, b));
        }
    }
    let mut ranges: Vec<_> = groups.values().map(|v| {
        (v.iter().map(|x| x.0).min().unwrap(), v.iter().map(|x| x.1).max().unwrap())
    }).collect();
    ranges.sort_unstable();
    ranges
}

fn parity(f: &mut Fixture) {
    let expected = oracle(&f.runs, &f.plans);
    f.with_plans(|f| {
        let seed = build(f.prefix());
        let verify = |r: &[Range]| {
            let mut r = r.to_vec();
            r.sort_unstable(); // compare unordered range multisets, not HashMap order
            assert_eq!(r, expected, "{}", f.name);
        };
        scan::<false>(&f.runs, &[], verify);
        scan::<true>(f.tail(), &seed, verify);
    });
}

fn check_prefix_mutation() {
    let shadow = Arc::new(Shadow(false));
    let mut f = Fixture {
        name: "prefix mutation on the same shadow",
        runs: vec![List(Deferred { copies: vec![Step::Refresh(shadow, 2048, 512, 0)] })],
        split: 1,
        plans: HashMap::new(),
    };
    parity(&mut f);
    let old = build(f.prefix());
    if let Step::Refresh(_, start, len, _) = &mut f.runs[0].0.copies[0] {
        *start = 1024;
        *len = 4096;
    }
    let new = build(f.prefix());
    assert_ne!(old, new, "in-place prefix mutation invalidates the snapshot");
    parity(&mut f);
}

fn timed(f: &mut Fixture, alt: &mut Fixture, reuse: usize, cycles: usize, candidate: bool) -> f64 {
    SUBMIT_SPANS.set(FastMap::default());
    SUBMIT_RANGES.set(Vec::new());
    let mut pair = [f, alt];
    let mut run = |groups: usize| {
        for group in 0..groups {
            let f = &mut *pair[group % 2];
            f.with_plans(|f| {
                let runs = black_box(f.runs.as_slice());
                if candidate {
                    let (prefix, tail) = runs.split_at(f.split);
                    let summary = build(black_box(prefix));
                    for _ in 0..reuse {
                        scan::<true>(tail, black_box(&summary), |v| { black_box(v); });
                    }
                    drop(summary);
                } else {
                    for _ in 0..reuse {
                        scan::<false>(runs, &[], |v| { black_box(v); });
                    }
                }
            });
        }
    };
    run(4);
    let start = Instant::now();
    run(cycles);
    start.elapsed().as_secs_f64() * 1e6 / (cycles * reuse) as f64
}

fn median(mut samples: [f64; 9]) -> f64 {
    samples.sort_by(f64::total_cmp);
    samples[4]
}

fn main() {
    let cycles = std::env::args().nth(1).map(|s| s.parse::<usize>().ok())
        .unwrap_or(Some(64)).filter(|n| (8..=1024).contains(n)).unwrap_or_else(|| {
            eprintln!("Expected cycles in 8..=1024 (default 64).");
            std::process::exit(2)
        });
    let workloads = [("small", 64, 48, 24), ("dense", 2048, 1536, 128),
        ("overlap", 2048, 48, 128), ("tail-heavy", 512, 48, 1024)];

    for (name, prefix, keys, tail) in workloads {
        parity(&mut fixture(name, prefix, keys, tail, 0));
        parity(&mut fixture(name, prefix, keys, tail, 73));
    }
    parity(&mut fixture("empty", 0, 1, 0, 0));
    parity(&mut fixture("tail-only", 0, 5, 16, 0));
    check_prefix_mutation();
    println!("Parity: 12 cases passed (both paths vs oracle, including prefix mutation).");
    println!("Production aggregation body + hasher from de6d437. Synthetic inputs, no game/GPU.");
    println!("Alternating 9 repeats; median microseconds per submission. Candidate includes rebuilding and dropping the summary.");
    println!("Ranges vary between batches. Live planned ranges are always processed, never cached.");
    println!("{:<12} {:>5} {:>12} {:>12} {:>10} {:>6}", "pattern", "reuse", "baseline", "candidate", "paired x", "wins");
    for (name, prefix, keys, tail) in workloads {
        let mut f = fixture(name, prefix, keys, tail, 0);
        let mut alt = fixture(name, prefix, keys, tail, 73);
        let mut first_win = None;
        for reuse in [1, 2, 4, 8, 16] {
            let mut base = [0.0; 9];
            let mut cand = [0.0; 9];
            for i in 0..9 {
                for candidate in [i % 2 == 1, i % 2 == 0] {
                    let value = timed(&mut f, &mut alt, reuse, cycles, candidate);
                    if candidate { cand[i] = value; } else { base[i] = value; }
                }
            }
            let wins = (0..9).filter(|&i| cand[i] < base[i]).count();
            let paired = median(std::array::from_fn(|i| base[i] / cand[i]));
            if first_win.is_none() && wins >= 7 && paired >= 1.05 {
                first_win = Some(reuse);
            }
            println!("{name:<12} {reuse:>5} {:>12.2} {:>12.2} {paired:>9.2}x {wins:>4}/9",
                median(base), median(cand));
        }
        match first_win {
            Some(n) => println!("  First tested reuse with >=7/9 wins and >=1.05x: {n}"),
            None => println!("  No tested reuse met the win threshold."),
        }
    }
}
