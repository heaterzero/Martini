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

## Checkpoint 2 — targeted implementation, December 17

- Actual common-ancestor runtime comparison: `8ae22b02f19c15bf0da60a8f0d4fb076004e88f7` to `6a4f304a73eb96a7ba3504a956ec93f4d6527614`, with Martini at `36691e0b002e76f1bdf51d2f8d8ccb687ec0351d`. All 132 copies of the 44 overlapping runtime paths were SHA-verified. A local three-way trial merged 13 overlapping files textually and left 146 hunks in 31 files. Textual success is not semantic acceptance; no mass merge or change to shader identities is part of this checkpoint. The conflict count excludes inherited launcher, packaging and documentation. Existing 0.7.7 work remains incomplete.
- Important policy: stock VODKA 0.7.7 times out some in-world pipeline waits and explicitly warns that omitted work can produce incorrect hair/lighting. Preserve Martini's required-work publication waits. Never solve a stall by dropping a draw or compute dispatch.
- Port the narrow non-blocking device-removal report and disk-acceptance telemetry from upstream pipeline blob handling, retaining Martini's no-copy payload path. Validate on-disk headers and lengths before allocation, limit reusable blobs to the existing 256 MiB queue-cap scale, use fallible allocation and keep content hash and driver validation. Bigger blobs fall back to ordinary compilation; cap/IO overhead should be checked against real cache sizes and load times. File format/key identity is unchanged.
- Independent System page: cached native DXGI hardware facts, recommendations that require manual selection, bounded read-only shader checks against all 182 stock hashes with explicit missing/mismatched/unreadable files. No replacement of custom files or migration, no Play privilege yet. Preserve the original dark-red interface.
- Lock the independent launcher dependency resolution from successful run 50006286492; add only required dependency edges to SHA-256/Windows packages already present in that lock. Native CI must verify this changed graph. The frontend test now exercises the native IPC contract through a mock.
- Extend the existing benchmark rather than duplicate its parser. Optional `upstream` group compares stock VODKA 0.7.7 to the same candidate run group used for Martini 0.4.1; require at least three distinct sessions in every group, explicit native resolution, profile, cache state, hardware, driver and exact distinct build IDs, no FG/warp/mods and manual visual/matched-settings attestations. Missing raw timing evidence is descriptive only; a three-build comparison never exports a runtime tuning profile. Both comparison results must pass before a case is a candidate for further confirmation.

### Bogdy-inspired backlog, not claims of delivered performance
1. P0: Improve the existing DXGI budget/heap policy on real 8 GB hardware, reclaim safe unused allocations before discussing visual tradeoffs; the current texture-pressure policy can thin textures, so verify actual fidelity.
2. P1: Audit existing alias-heap residency priority and async texture paging; preserve all fence/lifetime rules. Measure heap fragmentation/spare churn before changing caps.
3. P2: Only validate selective pipeline compilation with matched cold/warm tests; retain mandatory readiness and no skipped work. Reject unverified NVIDIA switches.
4. P0: Independently implement installed stock runtime repair under an installation lease (signed/pinned artifacts, staged verification, no automatic custom-file overwrite), authenticated version selection and recoverable rollback.
5. P0: Extend existing crash reporting/DRED with bounded local evidence and explicitly opt-in minidumps; never auto-upload.
6. Continue complete VODKA 0.7.7 reconciliation, ray tracing, shader execution, descriptors/CPU scheduling, DirectStorage and texture streaming, DLSS/RR lifecycle, PGO training and matched GPU/visual validation. Existing compiler training scripts are not proof of a trained candidate. No release packaging changes.


## Checkpoint 3 — independently reviewable upstream ports and stock restore

- CI run 50011211102 passed all three previous-checkpoint jobs (frontend, native launcher, runtime). New changes below require their own green CI and later GPU validation.
- Import VODKA v0.7.7's thread-local DirectStorage scratch pool (source blob 42408e0c2475b132d07c43d02c4d22235b068666), including its bounded reuse, failure, outlier and nested-buffer tests. The pool enforces thread ownership; no streaming priorities, staging limits, or decode paths change.
- Adapt the upstream contiguous data-write batching to Martini's existing persistent cache. Small neighboring records are coalesced up to 256 KiB, larger payloads are written directly, and cap rejection happens before CRC calculation. Preserve the existing CRC and serialized format, record/index ordering, and in-memory publication only after successful index writes. Added a counted-write/round-trip test and index-write failure recovery test. As the cache identity includes its source, a changed implementation may invalidate an old decoded cache; evaluate cold and warm workloads separately.
- Port the exact local pixel-shader discard cleanup from VODKA 0.7.7 as a three-way reconciliation preserving Martini's earlier optimizer code and the two upstream tests. Identical SSA predicates in the same pixel block and constant-false discards are the only cases removed. This changes the translator's source identity, so expect a translation-cache rebuild. No changes to the packaged replacement-shader source tree, manifest, graphic profile, or quality settings. No numerical native FPS claim before a real GPU comparison.
- Port the upscaler unavailable guard and suppress frame-reset requests from changes to the dormant host upscaler scale while OWN is selected. Preserve existing scale calculations and all resets for active host upscalers, and add a focused unit test. Existing RR/SR pressure/recovery protections are untouched.
- The independent launcher embeds the exact 182 CI-verified replacement files (about 6.6 MB), checks the embedded data, creates an isolated app-owned restoration directory without accepting an IPC-supplied destination, uses create-new writes and verifies all files after writing. Existing replacement directories, mods, saves, caches and profiles remain untouched. Explicitly selecting the restored folder changes only the draft; the user must save to persist it. Native tests cover two independent restores and corrupted embedded input; the browser mock checks adoption and preservation of the old path. Restore is a clean stock alternative, not an in-place repair or verified runtime update.
- Remaining release blockers: complete the full 0.7.7 runtime reconciliation including RT/VRAM/slab/streaming and linked scheduling changes; complete independent Play, native runtime dependency repair, automatic verified version selection/rollback and settings parity; validate the pipeline freeze root causes, GPU correctness, shader outputs and performance on real devices; execute representative PGO training and the matched three-build benchmark matrix. Keep the shipped launcher/package path unchanged until those are validated.

### Checkpoint 3 cache-guard correction

- Windows CI run 50013346602 compiled the runtime and passed its library/CLI tests, including grouped storage recovery, scratch reuse, dormant upscaler resets, discard cleanup and old-build shader cache isolation. Both launcher jobs passed. The only failed runtime assertion was the old translator source snapshot in `v072_cache_compat`; the pipeline keys, disk formats, replacement inputs and all 182 shipped replacement hashes passed.
- Compared checkpoint `fe9816e82b5f944733e79cae92e2f1bdc2c3f9ef` against the fully passing `1bd3d3b0e9354c291af811dfe360745afca9af6d`: the only changed translator input was `emit/bitcode/opt.rs`, with the three reviewed insertion hunks and two upstream regression tests. Pin the observed new framed source digest in the integration test. Do not change the actual cache key, entry digest, source hashing, replacement manifest or any other compatibility assertion. Old translations are regenerated as necessary; no save or cache deletion is required. A complete new CI run and real GPU validation are still required.


## Checkpoint 4 — bounded memory and independent profile recovery

- Local owned-copy slab cleanup only above the actual GPU memory budget, at most once per 120 frames. Only an idle allocator reference is relinquished; existing resource ownership and synchronization remain intact. No previously used heap range is recycled.
- Adapt the upstream submission allocation strategy to Martini's existing host-list interface with an inline list for common batches, preserving host submission order. Ray-tracing post-build request lists likewise use inline storage with heap spill; the request cap and compacted-size semantics are unchanged. These are CPU allocation improvements, not measured shader speedups.
- Independent launcher retains the previous distinct validated profile in app-owned storage, and loads it into an unsaved draft on explicit request. No game, save, mod, shader or runtime binary is changed. This is profile rollback, not runtime version rollback.
- CI and matched gameplay performance validation remain required. Full upstream reconciliation, GPU shader execution tuning and independent launcher runtime launch/version repair remain release blockers.
