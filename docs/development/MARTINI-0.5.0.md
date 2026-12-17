# Martini 0.5.0 — integrated development plan

## Baseline and release boundary

- Existing Martini candidate: `5708e1599fdbd9b7152f9e71b9646bca431158a8` (0.4.1).
- Upstream target: [VODKA 0.7.7](https://github.com/skuza-oss/vodka/tree/v0.7.7), `6a4f304a73eb96a7ba3504a956ec93f4d6527614`.
- Comparison anchor: VODKA 0.7.6 `0f331e0875b1fec4acfb663a098a4d4bd7bc0fdc`.
- One integrated 0.5.0 release. Temporary development branch only; do not change the canonical branch, publish a release, or switch production packaging until validated.
- Preserve Martini improvements, user files, profile behavior, full quality and GPL attribution. Keep experimental features disabled. Do not claim native FPS gains without matched evidence.

The repository is not a GitHub fork network member. The three pinned recursive Git trees were inspected: 264 paths differ between 0.7.6 and 0.7.7; 148 match the comparison anchor in Martini (including new paths), 108 are overlapping edits, 7 are absent in Martini, and 1 is an add/add conflict. See [the inventory](v050-upstream-inventory.json). These are blob classifications, not merge-conflict counts or approval to auto-import. Some Martini files intentionally differ, others may simply omit earlier upstream commits. Resolve subsystem dependencies against the target; reconstruct the v0.7.7 baseline and selectively replay proven Martini changes rather than blindly overwriting either side.

## Initial checkpoint

1. The NVIDIA DXCache warm-map and proactive re-trim portion of [upstream a40d8cf](https://github.com/skuza-oss/vodka/commit/a40d8cf88db5111b23307c80a08b53cc585e12f3) is staged against the existing runtime to isolate the correctness and compatibility risk. Before this change, Martini's drivercache.rs was identical to that commit's parent. Martini's pipeline scheduler differs and lacks the upstream priority donation infrastructure. Keep its existing synchronous claim and publication wait policies; omit the timeout path that can drop required work. Retain startup watchdog feeding through the warm-map; diagnose the in-world long waits at 5 s, 10 s, 20 s, 40 s, etc. rather than first at 60 s. No modified game shader or selection setting. Upstream cache probe can add startup time (up to its 15 s driver-call wait plus scanning), and not every freeze has this root cause. Require native cold/warm measurements and visual verification before release. The existing manifest continues classifying driver-cache trimming as a runtime-only setting.
2. New separate Martini-owned launcher foundation in `launcher-next`. No changes to the shipped launcher or implicit data migration. The new profile editor's native persistence path is isolated, with bounded asynchronous reads/writes and validation. Play and native hardware/shader features are explicitly not wired yet. Existing production launcher remains available.
3. A dedicated CI workflow validates the frontend, current runtime and independent Tauri shell; it neither packages nor publishes a release. Commit the independent Rust and frontend development lockfiles after CI and before shipping.

## Order for the remaining implementation

| Priority | System | Acceptance |
|---|---|---|
| P0 | Complete target runtime integration | Review all overlapping runtime files and shader/cache identity changes; preserve the distinct runtime, RR lifecycle protections, save paths and build provenance. |
| P0 | Gameplay freezes | Reproduce with verified official runtimes, trace prelaunch/driver pipeline waits, Frame Warp separately; preserve mandatory GPU dependencies and reject visual defects. |
| P0 | Original launcher | Replace legacy frontend/backend only after verified feature parity, security, accessibility, and local configuration migration/rollback. |
| P0 | Native profiling | Compare stock 0.7.7 and Martini 0.4.1 against candidate using repeatable GPU and CPU timings, not differences in presets or upscalers. |
| P1 | Ray tracing, scheduling, resource lifetimes | Profile actual bottlenecks; use upstream lifetime and descriptor safeguards only with source review, tests and matched GPU rendering. |
| P1 | Streaming, DLSS and RR | Keep jobs ordered and enforce lifetimes; avoid redundant reinit only when compatible inputs are proven. |
| P1 | Logging | Separate ordinary slow-frame cadence from severe stalls; retain counts and evidence, rate-limit repetitive logs, virtualize visible rows. |
| P2 | Allocator, cache, DirectStorage | Benchmark allocation/loader improvements independently. No promise of sustained FPS improvements. |
| P2 | PGO | First reproduce upstream training and profile provenance, verify identical settings and benefit with independent matched workloads. |

## Release gates

- Three or more matched native runs for Series S and Series X at 1080p, 1440p and 4K, using the same save/route, time of day, exact binary/driver/SDK identity, output/internal resolution at 100%, no scaling, no Frame Generation, no Frame Warp, no third-party DLLs or mods. Keep graphics/RR settings identical within each comparison; complete cold-cache and warm-cache experiments separately. Log settings and recognized shader/cache identities.
- Compare average native FPS, frame-time median/p99, 1% lows, number and duration of stalls, VRAM and budget, CPU/GPU critical path timing. Keep nested/overlapping queue spans separate. Track startup and input responsiveness separately; use `tools/Benchmark.mjs` and existing evidence schema/tests, add measurements where unsupported. Do not interpret generated frame counts as native.
- Require no missing draws/lighting/hair defects, save loss, texture degradation, device removal, or synchronization weakening. Separate Frame Warp/reinitialization and mod-compatibility tests from clean baseline. Preserve shader verification/repair; test corrupted/missing cache, wrong installation, cancellation, low disk and memory pressure.
- CI compilation and tests alone do not establish GPU stability, shader parity or FPS improvements. No production packaging or release until the required runs on actual Windows GPU hardware have been reviewed.

## Local validation at creation

Source blob identities and upstream inventory were checked; six JavaScript profile tests passed. Rust compiler and a functioning browser binary were unavailable in the local environment; native compilation and the browser smoke test are assigned to CI. No gameplay performance measurement has been made for this checkpoint.
