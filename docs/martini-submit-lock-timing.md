# Submission-lock timing review

This patch does not change rendering, queue order, or synchronization. It is off by default. `LARP_HOST_SUBMIT_TRACE_MS=10` is a reporting threshold in milliseconds, not a speed setting. Confirm the runtime actually sees the setting. Leave it off for final FPS comparisons.

- `host submission trace` reports lock wait only if the submission acquired the lock itself. With `inherited_lock=true`, the field is absent, not zero.
- `host submission caller lock trace` is emitted once after the caller's planning and submission complete and the guard is released. It reports the original caller acquisition and planning separately, even for a planner fallback, if their combined time clears the threshold. Split groups never repeat the caller wait.
- These are elapsed times, not exclusive CPU costs. Known settles and refresh scan are already inside submission prep. Never add overlapping events or blame the SSD/GPU from a single timer. Missing events may be below the threshold. Use frames and queue for context, not as a unique cross-event ID.

## Offline Windows checks

From this checkout in PowerShell:

```powershell
cargo test --locked -p larp-gpu --lib host::sendprep::
cargo test --locked -p larp-gpu --lib
```

No game, assets, or FPS capture is needed for these tests. On hardware, compare a short matched warm route with tracing off and on before trusting the trace. If a wait or scan lines up repeatedly with native frame-time spikes, validate its CPU scheduling or queue dependency before changing it. Compare performance after any fix with tracing off and image quality held constant.
