//! The log writer's routing with real events (0.10.6.2.1). victory-core makes
//! the writers but cannot make an event (it does not depend on `tracing`);
//! this crate can. [`log_writer::routing_probe`] puts the very writers
//! `log_writer::init` gives the fmt layer behind a subscriber for this thread,
//! so every event below reaches them with its real metadata.

use std::time::Duration;

use crate::log_writer;

const NONE: Duration = Duration::ZERO;
const MS_10: Duration = Duration::from_millis(10);
const MS_250: Duration = Duration::from_millis(250);

/// Each level's line has its severity: an error's waits 250 ms for room, a
/// warning's `VICTORY_LOG_WARN_WAIT_MS` (10 ms when not set), the rest none.
#[test]
fn each_level_reaches_its_severity_and_wait() {
    let probe = log_writer::routing_probe(None);
    tracing::error!("an error");
    tracing::warn!("a warning");
    tracing::info!("information");
    tracing::debug!("a detail");
    tracing::trace!("a finer detail");
    assert_eq!(
        probe.seen(),
        [("error", MS_250), ("warn", MS_10), ("info", NONE), ("info", NONE), ("info", NONE)]
    );
    drop(probe);
    // The target does not matter, only the level.
    let probe = log_writer::routing_probe(None);
    tracing::warn!(target: "victory_hle::stall", "a warning of the watchdog");
    tracing::error!(target: "victory_gpu::host", "an error of the renderer");
    assert_eq!(probe.seen(), [("warn", MS_10), ("error", MS_250)]);
}

/// `VICTORY_LOG_WARN_WAIT_MS=250` gives a warning 0.10.6.2's wait, `0` none;
/// errors keep 250 ms and info lines none whatever it says.
#[test]
fn the_warning_wait_follows_the_switch_and_nothing_else_does() {
    for (value, warn) in [(Some("250"), MS_250), (Some("0"), NONE), (Some("999"), MS_250), (Some("soon"), MS_10)] {
        let probe = log_writer::routing_probe(value);
        tracing::warn!("a warning");
        tracing::error!("an error");
        tracing::info!("information");
        assert_eq!(probe.seen(), [("warn", warn), ("error", MS_250), ("info", NONE)], "{value:?}");
    }
}

/// Only this thread's events, and only while the probe lives.
#[test]
fn the_probe_sees_only_its_threads_events_while_it_lives() {
    let probe = log_writer::routing_probe(None);
    std::thread::spawn(|| tracing::error!("another thread's error")).join().unwrap();
    tracing::warn!("this thread's warning");
    assert_eq!(probe.seen(), [("warn", MS_10)]);
    let seen = probe.seen().len();
    drop(probe);
    tracing::error!("after the probe");
    assert_eq!(seen, 1);
}
