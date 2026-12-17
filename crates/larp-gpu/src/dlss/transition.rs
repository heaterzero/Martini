//! CPU observations only. The normal path reads flags without taking the
//! transition lock. No GPU queries, extra waits or changes to reset requests.
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::{Acquire, Release}};

#[derive(Default)]
struct Timeline {
    request: Option<(u64, u64)>, // packed selection and first request time
    next_id: u64,
    pending: Option<Reset>,
}

#[derive(Debug)]
struct Reset {
    id: u64,
    start: u64,
    request_ms: Option<u64>,
    callback_ms: u64,
}

impl Timeline {
    fn select(&mut self, choice: Option<u64>, now: u64) {
        if self.request.map(|(value, _)| value) != choice {
            self.request = choice.map(|value| (value, now));
        }
    }

    fn reset(&mut self, choice: u64, start: u64, end: u64) -> u64 {
        self.next_id = self.next_id.wrapping_add(1).max(1);
        self.pending = Some(Reset {
            id: self.next_id,
            start,
            request_ms: self.request.take().and_then(|(value, when)| {
                if value == choice { start.checked_sub(when) } else { None }
            }),
            callback_ms: end.saturating_sub(start),
        });
        self.next_id
    }

    fn finish(&mut self, id: u64) -> Option<Reset> {
        if self.pending.as_ref()?.id != id { return None; }
        self.pending.take()
    }
}

static TIMELINE: Mutex<Timeline> = Mutex::new(Timeline { request: None, next_id: 0, pending: None });
static REQUESTED: AtomicBool = AtomicBool::new(false);
static ACTIVE: AtomicU64 = AtomicU64::new(0);

pub(super) fn select(choice: Option<u64>) {
    if choice.is_none() && !REQUESTED.load(Acquire) { return; }
    let mut timeline = TIMELINE.lock().unwrap_or_else(|e| e.into_inner());
    timeline.select(choice, crate::host::now_ms());
    REQUESTED.store(choice.is_some(), Release);
}

pub(super) fn reset(choice: u64, start: u64) {
    let mut timeline = TIMELINE.lock().unwrap_or_else(|e| e.into_inner());
    let id = timeline.reset(choice, start, crate::host::now_ms());
    REQUESTED.store(false, Release);
    ACTIVE.store(id, Release);
}

/// Snapshot before acquiring the presenter. A present already in flight
/// when a reset begins must never finish the new reset's measurement.
pub(crate) fn current() -> u64 {
    ACTIVE.load(Acquire)
}

/// Only a plain successful swap-chain return confirms a direct present.
/// A delegated FG call provides a counted frame but no such confirmation.
pub(crate) fn presented(id: u64, direct: bool) {
    if id == 0 { return; }
    let now = crate::host::now_ms();
    let reset = {
        let mut timeline = TIMELINE.lock().unwrap_or_else(|e| e.into_inner());
        let Some(reset) = timeline.finish(id) else { return };
        ACTIVE.store(0, Release);
        reset
    };
    let request = reset.request_ms.map_or_else(|| "unknown".to_string(), |ms| ms.to_string());
    let kind = if direct { "direct" } else { "delegated" };
    tracing::info!(
        "upscaler transition v1: id={id} present={kind} request_to_reset_ms={request} callback_ms={} reset_to_present_ms={}",
        reset.callback_ms, now.saturating_sub(reset.start),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_first_request_for_the_final_choice_starts_the_clock() {
        let mut t = Timeline::default();
        t.select(Some(8), 1);
        t.select(Some(5), 4);
        t.select(Some(5), 6);
        let id = t.reset(5, 8, 11);
        let r = t.finish(id).unwrap();
        assert_eq!((r.request_ms, r.callback_ms), (Some(4), 3));
        assert!(t.finish(id).is_none());
    }

    #[test]
    fn cancellations_and_superseded_presents_do_not_complete_the_wrong_transition() {
        let mut t = Timeline::default();
        t.select(Some(3), 0);
        t.select(None, 1);
        let first = t.reset(3, 2, 2);
        assert_eq!(t.pending.as_ref().unwrap().request_ms, None);
        t.select(Some(4), 3);
        let second = t.reset(5, 3, 3);
        assert!(t.finish(first).is_none());
        assert_eq!(t.finish(second).unwrap().request_ms, None);
        let other = t.reset(6, 3, 3);
        assert_ne!(second, other);
    }
}
