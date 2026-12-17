//! One counter per failed indirect command. Derive the total from the
//! drained buckets so a concurrent drop cannot be counted in two windows.
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

#[derive(Clone, Copy, Debug)]
pub(crate) enum Reason {
    MissingSignature,
    UnsupportedSignature,
    MeshArguments,
    InvalidBuffers,
    MissingList,
    SkippedPipeline,
    BuilderPipeline,
    MissingPipeline,
    PipelineMismatch,
    ArgumentLookup,
    CounterLookup,
    UnalignedOffset,
    ClampFailed,
    HostSignature,
    PrepareFailed,
}

use Reason::*;
const REASONS: [Reason; 15] = [
    MissingSignature, UnsupportedSignature, MeshArguments, InvalidBuffers, MissingList,
    SkippedPipeline, BuilderPipeline, MissingPipeline, PipelineMismatch, ArgumentLookup,
    CounterLookup, UnalignedOffset, ClampFailed, HostSignature, PrepareFailed,
];

#[derive(Default)]
struct Counters([AtomicU64; REASONS.len()]);

impl Counters {
    fn record(&self, reason: Reason) {
        self.0[reason as usize].fetch_add(1, Relaxed);
    }

    fn drain(&self) -> Counts {
        Counts(self.0.each_ref().map(|value| value.swap(0, Relaxed)))
    }
}

static DROPS: Counters = Counters([const { AtomicU64::new(0) }; REASONS.len()]);

pub(crate) fn record(reason: Reason) {
    DROPS.record(reason);
}

pub(crate) fn take() -> Counts {
    DROPS.drain()
}

pub(crate) struct Counts([u64; REASONS.len()]);

impl Counts {
    pub(crate) fn total(&self) -> u64 {
        self.0.iter().copied().fold(0, u64::saturating_add)
    }
}

impl std::fmt::Display for Counts {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let mut separator = "";
        for (reason, n) in REASONS.iter().zip(self.0) {
            if n != 0 {
                write!(f, "{separator}{reason:?}={n}")?;
                separator = ",";
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exact_counts_are_independent_of_signature_warning_suppression() {
        let counters = Counters::default();
        for (i, reason) in REASONS.into_iter().enumerate() {
            assert_eq!(i, reason as usize);
            counters.record(reason);
        }
        assert_eq!(counters.drain().total(), REASONS.len() as u64);
        counters.record(MissingList);
        counters.record(PrepareFailed);
        counters.record(PrepareFailed);
        let interval = counters.drain();
        assert_eq!(interval.total(), 3);
        assert_eq!(interval.to_string(), "MissingList=1,PrepareFailed=2");
        assert_eq!(counters.drain().total(), 0);
    }

    #[test]
    fn concurrent_drains_do_not_lose_or_recount_drops() {
        let counters = Counters::default();
        let mut total = 0;
        std::thread::scope(|scope| {
            let writers = [MissingList, HostSignature, MissingList].map(|reason| {
                let counts = &counters;
                scope.spawn(move || {
                    for _ in 0..4096 {
                        counts.record(reason);
                    }
                })
            });
            for _ in 0..256 {
                total += counters.drain().total();
            }
            for writer in writers {
                writer.join().unwrap();
            }
        });
        assert_eq!(total + counters.drain().total(), 3 * 4096);
    }
}
