//! DirectStorage numbers for the stall watchdog: how many requests wait and
//! run, how long they waited and took, and how long title threads waited for
//! room in a queue. Fed by [`crate::modules::dstorage`]; read lock-free.
//!
//! 0.10.6.2 interface. The bodies are filled in by the DirectStorage
//! instrumentation; until then every reader sees zeros.

/// Since the last call of [`storage_window`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct StorageWindow {
    /// Requests whose status the title can see as done.
    pub completed: u64,
    /// Bytes those requests delivered.
    pub bytes: u64,
    /// From submit to a worker taking the request: p50, p99, longest (µs).
    pub queue_wait_us: [u64; 3],
    /// From submit to the status written: p50, p99, longest (µs).
    pub latency_us: [u64; 3],
    /// Title threads that found a queue full and waited for room.
    pub lane_full_waits: u64,
    /// Their time waiting (µs).
    pub lane_full_wait_us: u64,
}

/// The window's numbers, set back to zero. One reader only (the watchdog).
pub fn storage_window() -> StorageWindow {
    StorageWindow::default()
}

/// Requests submitted and not yet taken by a worker, and requests running.
pub fn storage_depth() -> (u64, u64) {
    (0, 0)
}

/// How long the oldest running request has been running (µs); 0 when none.
pub fn storage_oldest_us() -> u64 {
    0
}
