# VODKA 0.7.1 Stability Dev 6 — city CPU optimization

## Scope

Dev 6 is a CPU-focused development candidate on top of Dev 5 commit
`198be67598e09415435583165dde4cb2559c0094`. It retains the original
VODKA launcher, graphics features, device-loss handling, mods and save
protections. No game content is included. No graphics setting is lowered
by the new automatic CPU defaults. Native FPS improvement is not yet
measured. The previous full Windows release success in this conversation
was Dev 2, not Dev 5 or Dev 6.

## Runtime implementation

| Path | Change | Correctness boundary |
| --- | --- | --- |
| `crates/larp-gpu/src/host.rs` — `release` | Borrow the original declaration list if no additional card-copy ranges need merging. | Retains exact per-flight release accounting and the diagnostics check. The old merge still runs when closed ranges exist. |
| `host.rs` — `relay_land` | Use the existing grouped declaration list directly for one flight. For multiple flights, index shadow identity by hash instead of linearly scanning the accumulated shadow list. | Keep first-seen order, exact duplicate handling and per-flight release. No GPU fence or wait is removed. The linear range lookup within each shadow remains. |
| `host.rs` — `relay_hand_back`, `hand_back` | Reuse temporary range storage across shadows; sort and merge in place instead of creating a second range vector. | Preserve disjoint gaps, ordering and original synchronous/relay filtering behavior. |
| `host.rs` — `flights`, `relay_land`, `card_before` | Inline small flight/plan lists (eight entries, heap spill for larger batches); scan eligible compute flights without collecting an extra vector. | No capacity-based truncation. Same queue ordering and unknown-touch handling. |
| `host.rs` — `relay_card_back`, `relay_card_inflight` | Stream compare flags into a set; use existing ticket keys directly for in-flight readback. | A flag on any overlapping range still applies to the entire piece; ticket checks remain unchanged. |
| `crates/larp-gpu/src/shadow.rs` — `find_pieces` | For one job, bypass shared result bookkeeping. For multiple jobs, write each result to its own slot, then merge in job order instead of appending under a single lock and sorting. | Keep the same 64 KiB compare boundaries, 1 MiB job grouping, bytes, ordering and worker completion/panic semantics. Never consume results until the pool joins. Per-job slots are not a lock-free implementation. |

These changes target runtime work performed while translating or landing
rendering submissions. The reduction in allocations, reference-count
operations, result-lock contention and sorting is structural; the benefit
on a particular workload could be small or could regress (for example,
slot overhead for many tiny parallel jobs). No GPU queue ordering,
texture publication, synchronization, scene complexity, shader or
rendering-quality policy is intentionally altered by these CPU changes.

## Launcher integration

Settings > Advanced > Engine & Performance Tuning now contains:

- **Command translation workers**: Auto, 1, 2, 4, 6, 8, 10, 12, 16.
  This sets `LARP_THIN_THREADS` only for Play when explicitly selected.
  Auto leaves the existing runtime default and any inherited expert
  override intact. Do not confuse this with background shader workers
  or the existing title rendering threads control.
- **CPU submission strategy**: Auto, Unsplit, Up to 2 groups, Up to 3 groups.
  Auto retains inherited overrides or the original policy. Unsplit sets
  `LARP_SEND_AS_PREPARED=off`; grouped choices set that switch to `1`
  and `LARP_SEND_AS_PREPARED_PARTS` to 2 or 3. Existing dependency checks,
  readback vetoes and minimum-work thresholds are retained. A grouped
  choice allows splitting, but does not guarantee it on every submission.
  Neither setting changes shader preparation. Restart the game to apply.

Both options are persisted, validated, included in the A/B stability
profiles and reset to Auto by recommended/crash-isolation presets.
Legacy saved local slots migrate missing CPU choices to Auto. Older
benchmark import files lacking those fields are rejected; regenerate a
manifest with the current example. Benchmark-driven profile import still
requires identical build IDs and one varied policy, with manual quality
and matched-setting verification. Non-English catalogs currently use
English fallback for the new strings. No registry, affinity, overclock,
BIOS, scheduler-priority or driver setting is changed by this addition.

## City benchmarking and tuning

1. Compile Dev 6 in a fresh extraction. Do not overwrite a working build.
   Use a copied test save, matching game settings, console profile,
   resolution, upscaler and visual quality. Turn FG and mods off for this
   test. Warm shaders before measuring. Leave all unrelated settings fixed.
2. First compare Dev 5 and Dev 6 using Auto for both CPU options. Use
   Capture.cmd on each build; drive exactly the same 120-second route
   after loading. Run at least three independent passes per build, alternating
   their order. The diagnostic threshold must match. Inspect native title FPS,
   1% low, p99 frame time, hitches, dropped draws, texture pressure and visual
   correctness. Do not count generated frames as native rendering speed.
3. Then tune within Dev 6. On a 12-logical-thread CPU compare Auto to 4 or
   6 workers; on a 16-logical-thread CPU compare Auto to 6 or 8. These are
   starting test candidates, not measured optimal settings. Auto in the
   underlying source uses half of available logical cores, clamped to 2–8.
   More translators can compete with the title and background shader workers.
   After selecting a worker count, compare Auto vs Unsplit vs Up to 2 groups,
   testing only one setting at a time. Do not simultaneously alter shader
   worker count or resolution. Verify runtime logs for the actual `threads`
   and `send as prepared` settings; remove inherited experimental overrides
   before starting if you used any outside the launcher.
4. Use Benchmark.cmd with the updated example manifest and actual sessions.
   A cross-build comparison can report metrics, but only a within-build
   verified one-policy comparison may export a tuning profile. Import into
   slot B and explicitly load it. Repeat in another scene before retaining.
   If median FPS rises but p99, dropped draws, stability or image quality
   regresses, reject the change. Keep diagnostic settings identical between
   runs, and verify normal play without diagnostic overhead.
5. If a major city bottleneck persists, collect a separate CPU sampling
   trace in Windows Performance Recorder or NVIDIA Nsight Systems. WPR:
   in an elevated PowerShell with no other active WPR recording, run
   `wpr -start CPU.light -filemode`, play a short matched route, then
   `wpr -stop "$env:USERPROFILE\Desktop\vodka-city.etl"`. Open the ETL
   in Windows Performance Analyzer and inspect CPU Usage (Sampled) for
   `vodka.exe`, especially the submitting thread, larp-list workers and
   relay/scan workers. PIX Timing Captures or Nsight Systems can correlate
   D3D12 queue activity, CPU work and GPU idle intervals. ETLs are system-wide
   traces and can contain private paths/process information; keep them
   private and export only the relevant call-stack summaries if sharing.
   Do not mix trace-enabled runs with ordinary performance runs.

The existing Benchmark.mjs hitch breakdown reports observed phase counters,
not mutually exclusive CPU wall-time shares. A long GPU wait is not evidence
that CPU command translation is the bottleneck; GPU utilization alone is
also insufficient. CPU-side improvements only increase native FPS when
those paths are on the frame's limiting critical path. Real traces are needed
to optimize the remaining translation, descriptor, driver and title-thread
costs safely.

## Research references

- Microsoft Direct3D 12 command queue/list philosophy and synchronization:
  https://learn.microsoft.com/en-us/windows/win32/direct3d12/design-philosophy-of-command-queues-and-command-lists
  https://learn.microsoft.com/en-us/windows/win32/direct3d12/executing-and-synchronizing-command-lists
- Microsoft multithreaded command-list sample:
  https://learn.microsoft.com/en-us/samples/microsoft/directx-graphics-samples/d3d12-multithreading-sample-win32/
- NVIDIA CPU and descriptor optimization guidance:
  https://developer.nvidia.com/blog/advanced-api-performance-cpus/
  https://developer.nvidia.com/blog/advanced-api-performance-descriptors/
- Microsoft Rust hot-path guidance:
  https://microsoft.github.io/rust-guidelines/guidelines/performance/
- PIX timing captures:
  https://devblogs.microsoft.com/pix/timing-captures/
- WPR command syntax and Nsight Systems analysis:
  https://learn.microsoft.com/en-us/windows-hardware/test/wpt/wpr-command-line-options
  https://docs.nvidia.com/nsight-systems/AnalysisGuide/

## Verification / remaining work

112 JavaScript tests and 23 Python tests passed in the local environment.
Targeted strict TypeScript check passed for the controls, types and preset/
profile helpers. Native Rust compiler and D3D12 hardware are unavailable
here. Three new GPU-library Rust tests and one new native launcher test,
plus the extended native configuration test, must run on Windows. The
new GPU-library tests cover flag union with overlapping ranges, indexed
range aggregation against the old linear reference, and parallel scan
results against a scalar oracle with empty, small, multi-job and unaligned
scans. They are included in the normal build check, not claimed as passed.
No compiled executable or gameplay trace is included. Do not bypass the
full build checks. No FPS gain, complete city optimization, or performance
regression-free behavior is claimed. All other Dev 5 limitations remain.
