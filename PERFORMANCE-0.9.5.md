# Foxhound Unified 0.9.5 — performance preview

Source-only fork of the 0.9.4 diagnostics preview. No game executables, proprietary game assets or shader bytecode are provided. Keep the working v0.9.3/v0.9.4 installations and caches. The changes below are candidates, not a measured FPS improvement.

## Build

From the extracted root on Windows with the same Rust/MSVC/Windows SDK setup that built 0.9.4:

```powershell
powershell.exe -NoProfile -ExecutionPolicy Bypass -File .\Build-Unified.ps1 -OpenOutput
```

Output: `target\unified-0.9.5-performance`. Verify both executables exist and launcher `FileVersion` is `0.9.5.0`. Close the running launcher/runtime, then copy the two executables to a separate copy of the working installation, retaining required supporting DLLs. The new launcher uses `launcher-0.9.5.ini` and imports paths/profile/shortcut only from the previous settings. Do not delete the old shader cache. The translator fingerprint changes; allow preparation to finish once, then relaunch with cached preparation for repeatable benchmarks.

## Evidence and design

From the 0.9.4 run `foxhound-20261201-181009-316-475eb84e.log`, 211 per-frame preparation reports after 120 seconds have median 9,010 buffer refresh requests, 7,816 identified as requiring no copy, and 39 flushes per frame. Summing reported per-frame request averages across these windows (unweighted by their frame counts), 86.96% of refreshes were recognized as no-copy. This is not a measured byte reduction. The two named unsupported compute shader hashes (6b82bc7d22016cb5 and 6871d6e4b3ac9a10) remain unsupported on the 32-lane host. The 1,000,000-view cap is unchanged. No new GPU readback bypass or fence removal is introduced.

## Changes

- `descriptor/host.rs`: 32-word stack bitmap for up to 2,048 32-byte records; larger scans use the original Vec path. Same fault-safe reader, per-record bits, and change order. `VICTORY_DESCRIPTOR_STACK_BITS=0` restores heap scratch. `descriptor.rs`: empty scan rounds skip copied-cache locking/initialization only after old deferred descriptors are processed. Aggregate the already-tabled count once per job, not once per descriptor. `VICTORY_DESCRIPTOR_ADAPT_JOBS=1` experimentally groups 48+ pages into jobs of at least 4, and 128+ pages into jobs of at least 8, maintaining page coverage and existing fine jobs on small rounds. Off by default.
- `watch.rs`: an empty dirty-page list returns immediately. First observations always consume a full page; no part-mask Vec or second journal read is needed when all observations are first visits or partial-page tracking is disabled. Old page-version checks, partial-range behavior and publication semantics are preserved.
- `shadow.rs`: zero/single-job wide refresh dispatch avoids heap job/Arc allocation for the already synchronous single-job case (`VICTORY_REFRESH_INLINE_ONE=0` rolls back the single-job path). `host.rs`: optional `VICTORY_REFRESH_AHEAD_CHUNKS=1` batches the existing clean-range checks into 32-range groups under one journal read lock, releasing it before updates; does not affect the separate front-refresh path and is off by default. No clean-range decision or GPU fence has been removed. Timing benefit depends on which path is active.
- `shadow.rs`: snapshot scratch pool maintains sorted capacities, searches by binary partition and inserts in order, rather than scanning then sorting the whole pool on return. Allocation on a miss happens after releasing the pool mutex. `VICTORY_SNAPSHOT_SORTED=0` restores old lookup/sort policy; same capacity preference and default legacy 512 MiB retention rule (which permits a single oversize buffer). New optional `VICTORY_SNAPSHOT_POOL_MB` strictly caps idle CPU snapshot capacity, including oversize buffers; 0 disables idle retention. Live snapshots are not trimmed. Reducing cap may increase allocation churn.
- `host/send.rs`: idle submission send-buffer eviction computes the total once and releases completed GPU buffer objects outside the pool mutex. Same largest-first eviction order. `VICTORY_SEND_POOL_MB` optionally sets the idle byte cap; unset keeps 768 MiB CPU-upload / 256 MiB card-upload policy. Only buffers already returned by completed submissions are evicted. Smaller caps may increase allocations and stutter. `VICTORY_TRIM_BATCH_PRESSURE=1` optionally drops emptied CPU-only batch scratch when existing host-pressure logic is active (off by default). These controls are not a cap on total game RAM or VRAM.
- `emit/mod.rs`: optional `VICTORY_WAVE_RETRY_ALL_FORMS=1` retries alternate already-allowed wave-wide compiler IR forms rather than only the first structurally available form. Existing wave-wide authorization gates, active-loop restrictions and lowering checks remain. Does not force wave-wide translation for arbitrary shaders and does not add new approximate half-wave semantics. `shader_cache.rs` includes this policy in the key. No claim that either failing kernel now compiles. To attempt separately, also use `VICTORY_WAVE_THREADED_RETRY=1`, `VICTORY_WAVE_LOCAL=idiom`, `VICTORY_WAVE_WHY=1`; prepare again and collect prepare.log and runtime log. Do not force global WAVE_WIDE on unvalidated programs (upstream source documents GPU device-loss risks). Some programs may not meet the existing retry gates.
- `host.rs`: a separate `victory_gpu::benchmark` line records count, sum and mean of actual measured present intervals per window, retaining the legacy median/p95/p99/longest report. This makes aggregate FPS calculations more accurate; frame-generation settings must still be recorded. It does not alter timing or cap FPS.

## First benchmark — isolate default changes

Foxhound preset, same Series S setting, 12 GiB VRAM budget, full textures, full logs, eight workers, quantum zero, DLSS/FG off. Preserve v0.9.4 switches. Add:

```
VICTORY_DESCRIPTOR_STACK_BITS=1
VICTORY_DESCRIPTOR_ADAPT_JOBS=0
VICTORY_REFRESH_INLINE_ONE=1
VICTORY_SNAPSHOT_SORTED=1
VICTORY_TRIM_BATCH_PRESSURE=0
VICTORY_REFRESH_AHEAD_CHUNKS=0
```

No pool caps or shader experiments in this baseline. Keep both old reuse switches off. The three prior performance shortcuts (HELPER_PRIORITY=1, TEXTURE_NO_WAIT=1, WC_NO_BACK=1) preserve the adjusted test baseline but the last two can weaken correctness. Use Recovery if graphical corruption occurs. Test the same save, route, weather/time, resolution, and recording settings for v0.9.4 and v0.9.5. Repeat runs with shader prep cached. Analyze both throughput and tail stalls.

Then test one change at a time: adaptive descriptor jobs; ahead-chunk refreshes; snapshot cap 256 MiB; send pool cap 384 MiB; batch scratch trim under pressure. Shader retry is a separate correctness test, not part of the performance baseline. Revert if textures, models, lighting, stability, or frame pacing regress.

## Validation and limits

Four Python model tests in `scripts/test_performance_095.py` exercised 20,000 pool iterations, 10,000 send-buffer eviction cases, 10,000 dirty-mask and job-coverage cases, and 11 bitmap boundaries. All passed in the authoring environment. Added an actual Rust test for snapshot retention, not executed. Model tests are not a substitute for compiling or testing Rust, D3D12, concurrency, or shader correctness. No Windows compiler, Rust compiler, or GPU is available in the authoring environment. The next Windows build is unverified. The fundamental scan bandwidth, active game memory, actual GPU readback transfer volume, descriptor heap remapping, and the two wave64 lowering failures remain open engineering work. No FPS or RAM improvement is guaranteed.
