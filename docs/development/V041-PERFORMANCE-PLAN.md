# Martini v0.4.1 — native performance and launcher implementation plan

Scope: one integrated development milestone on the existing v0.4.1 branch. Keep the published v0.4.0 package unchanged. Preserve user-selected resolution, quality, saves, controls, mods, compatibility and verification safeguards. No automatic profile or quality changes.

## Baseline and evidence

The v0.4.0 4K Series X session (RTX 5060 Ti 16 GB, Ryzen 7 8700F, 32 GB DDR5) recorded 13.23 average native FPS and 14.34 GiB peak sampled VRAM. Sampled headroom reached 169 MiB; median CPU preparation was 8.6 ms. Ray Reconstruction was enabled, FG was off in the selected window. See [native baseline](../native-performance-baseline.md). This observational session is not matched to the 1080p or 1440p tests. Memory pressure and GPU execution are investigation leads, not established causes.

The launcher audit identified main-thread filesystem work, overlapping startup discovery, repeated hardware detection, frequent history eviction, expensive DOM work, shared installation paths and insufficient validation of automatic sidecar repair. The audit measured isolated JS buffering, not total launcher delay.

## Implementation order and gates

| Priority | Work | Acceptance gate |
| --- | --- | --- |
| P0 | Verify exact stock DXIL and sidecar hashes before automatic bundled repair; retain no-clobber and link guards | Correct stock repairs; altered parents and custom packs unchanged; manifest missing => no repair |
| P1 | Move read-only filesystem IPC to a bounded background pool | Identical successful IPC payloads and failure semantics; settings/update lock ordering unchanged |
| P1 | Defer secondary save discovery until readiness; skip it on ordinary Play startup; retain first-run discovery and explicit refresh | No stale scan replacing a new browse or data-folder change |
| P1 | Reuse launch-local hardware snapshot when selecting NVIDIA profile | Identical profile decisions including missing GPU information; fresh detection on each actual launch |
| P1 | Fixed-capacity log history with constant-time eviction and indexed rendering | Ordering, counts, clipboard, search, oversized batches, scroll and absolute indices preserved |
| P0 | Separate Martini installation identity, defaults and automatic writes | Explicit legacy import, read-only old data, clean-install/upgrade/portable/custom path tests; no silent migration or loss |
| P1 | Native Windows pagefile, disk-space and process checks; startup/request consolidation, log viewport virtualization, targeted settings/DOM refresh | Stepwise Windows/WebView2 profiling; accessibility and navigation tests |
| P1 | Profile GPU queue and per-pipeline occupancy, PSO/cache stalls, descriptor work and command submission | Repeated matched captures; identify bottlenecks before changing scheduling or compilation |
| P1 | Investigate 4K memory headroom, VRAM residency, feature lifetimes, texture streaming and DirectStorage | No premature release, fence regression, missed uploads, visual defects or memory growth |
| P2 | Evaluate shader execution, register pressure, RT execution, pipeline caching, GPU scheduling and DLSS/RR/Reflex initialization | One change at a time with quality-matched A/B, explicit opt-in for experimental behavior |
| Gate | Full Windows build, runtime/launcher tests, package identity and matched hardware benchmarks | Successful CI plus manual hardware acceptance before release |

Do not reinterpret inherited compatibility identifiers as safe migration targets without tracing all path owners (including Linux wrappers, installer, runtime, updater and saves). In particular, do not automatically import an old runtime/shader directory or move legacy data.

## Measurement and regression protocol

Use the same executable identity, driver, scene/route, resolution, profile, RR and other effects, texture quality, cap, and warm/cold state. Disable FG when measuring rendered FPS. Repeat at least three runs, preserve every capture, compare medians and frame-time tails, and record shader-cache state. Test 4K Series X separately from the 1080p and 1440p baselines. Log native FPS, CPU preparation, GPU timings (including coverage), VRAM use/budget/headroom, hitch count, and visual anomalies. Run the diagnostic profiler separately from normal benchmark captures. Do not treat FPS-window percentiles as frame-level 1% lows.

Launcher targets (engineering goals, not achieved results): cold interactive <= 2.5 s; warm <= 900 ms; navigation <= 75 ms; cached hardware <= 100 ms; warm stock verification <= 150 ms; Play to process creation <= 500 ms; visible idle CPU <= 0.5%; minimized gameplay CPU <= 0.25%; idle private memory <= 250 MiB; large-log input responsiveness <= 100 ms. Measure on an actual Windows WebView2 build, with timestamps from process start, first render, handler completion and child process creation; report platform and device.

## Checkpoint scope

First tranche implements the first five rows. The four-permit query pool covers path checks, game-path resolution/inspection, settings and bindings loads, save discovery, mods listing and extra-mod-directory validation. Existing synchronous writers and PC-check operations are not migrated; a synchronous write may still contend with a read lock. The ring stores all 8,000 retained rows and avoids shifting/copying on incremental paint, but does not virtualize the DOM.

Repeat the isolated history benchmark with `node launcher/tests/log-buffer.bench.mjs` (Node 24+). It compares identical generated records and verifies their final stored history, indexes and counters. It is not a WebView2 or gameplay benchmark.

Second tranche replaces normal pagefile, disk-space and process inventory utility subprocesses with native Windows API calls. Explicit user-approved system fixes still use the existing elevation path. Failing native reads produce unknown status, not an assertion that the machine is healthy. Native compilation, real startup measurements, further hardware checks, cross-install migration, viewport virtualization and rendering optimizations remain separate acceptance work. No native FPS or end-to-end startup gain may be claimed from isolated buffer benchmarks.


Third tranche changes the Tauri app ID to `app.heaterzero.martini`, isolates portable launcher state under `martini-state/`, and separates default Linux XDG state and wrapper prefixes. Upgrade import is explicit; Windows copies small INI preferences and discovers old saves for user-selected import without overwriting the source. Custom runtime, shader, DLL and mod paths must be reviewed and reselected instead of trusting the old installation. Linux retains launch preferences but re-resolves managed paths and prefixes. Explicit shared paths or environment overrides remain supported, and low-level compatibility identifiers stay unchanged. The direct standalone runtime's own legacy fallbacks and the historical profile-backup helper are not migrated in this checkpoint; launch through Martini to obtain the isolated paths. Native upgrade and link/alias testing is required before publishing.


Fourth tranche implements command-list submission allocation reduction: a range represents repeat locations in an uncut entry and earlier parts are consumed directly, with upload and descriptor-state ownership still on the final part. Validated disk PSO reads now pass the original payload slice to synchronous creation rather than allocate/copy into an Arc; queued writes still use shared Arcs; hash, length, vendor rejection and uncached recreation paths remain. DirectStorage calculates the ordinary winner and the fitting bypass candidate in one lane traversal under the existing scheduler lock (the existing wait, fairness, capped-bypass and completion rules are retained). It does not change texture quality or staging budget. The launcher skips overlapping periodic settings reads and compares actual settings keys and values rather than serialized object order; explicit refreshes still supersede previous reads.

For the native 4K Series X workload, the memory policy is automatic rather than an opt-in experiment. The existing effective DXGI budget and card-memory target signal pressure. The 256 MiB critical boundary is unchanged. At target pressure only never-requested speculative SR features are candidates; at critical pressure an idle previously requested SR feature may also be reclaimed. Both cases require the slot to be the sole Arc owner and a fresh confirming budget sample. No GPU wait is inserted. The budget query is outside the slot mutex, with eligibility rechecked afterward. Failed/zero/changed budget reads cannot authorize an earlier trim. The existing 2 GiB prewarm allowance is now measured above the card-memory target, so prewarming cannot consume that margin. Actual SR requests are still allowed; creation/refusal history, explicit user preferences, rendering quality and outstanding GPU references remain intact. An actual fallback may still need to recreate SR after critical reclamation, so measure recreation hitches and headroom at the same RR/FG settings and route.

The frontend has 194 passing regression tests and a successful production build from the fourth tranche. Native compilation and regression execution are delegated to the existing Windows CI, with actual GPU and WebView2 timing still pending. Wider GPU shader execution optimization, full standalone/CLI state isolation, and log DOM viewport virtualization remain open work; neither the command-list nor cache changes prove an FPS gain.


Fifth tranche optimizes Martini's internal RR G-buffer conversion shader automatically, without a user experiment switch. Exact same-size mapping uses the output pixel directly; exact half-size in both axes uses an integer shift instead of per-pixel multiplication/division; odd, mixed and other sizes retain the old clamped integer mapping. Conditions use the shader resource's actual dimensions, not the selected output resolution. No title replacement shader is changed. The optimized shader is compiled once; a compiler or driver pipeline failure selects the baseline variant automatically. A separate GPU timestamp zone identifies the guide conversion, distinct from NGX evaluation. Both variants have native shader-compilation tests and a coordinate-equivalence regression test; the Windows CI toolchain must execute them. This is a correctness-preserving optimization, not a measured improvement. Validate matched 4K gameplay, guide output and fallback transitions before public release.

The earlier new experimental environment switches have been removed, not simply enabled unconditionally. Regression coverage explicitly distinguishes absent and recovered pressure, target and critical boundaries, in-flight Arc ownership, first use of the fallback, and concurrent requests during budget confirmation. These native tests must pass on Windows. See Microsoft's [DXGI budget guidance](https://learn.microsoft.com/en-us/windows/win32/api/dxgi1_4/ns-dxgi1_4-dxgi_query_video_memory_info) and [residency guidance](https://learn.microsoft.com/en-us/windows/win32/direct3d12/residency).
