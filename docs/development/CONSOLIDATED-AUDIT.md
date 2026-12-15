# Consolidated source audit — working ledger

Baseline: Signature commit `3d7e28e2a90dc32a83bdb367861f51d756a03348`. The recursive repository tree contained 1,629 entries (files and directories, including vendored assets and stock shader fixtures). An inventory is not a complete source review. This branch stages fixes without issuing a portable release for each change.

## Initial confirmed findings

| ID | Area and evidence | Repair staged | Validation |
| --- | --- | --- | --- |
| A01 | `launcher/src/pages/play.ts`: observer ran even when `updateFrameMetrics` rejected a log record, counting stale values as fresh pressure or frame evidence. | Gate observations on a successful parse; require memory summary rather than arbitrary memory text. | Integration regression added; CI pending. |
| A02 | `launcher/src/preparation.ts`: completion checked paths but not current tracked shader settings; a missing summary could still auto-launch. | Require matching preparation inputs and a complete current summary, consume auto-play request on rejection; allow manual launch. | Regression for changed effects/mode, progress-only, absent summary and all-cached success added; CI pending. |
| A03 | `launcher/src/actionbar.ts`, `shell.ts`: launch UI omitted the mod-operation lock enforced by launch execution and the preparation control did not own its path guard. | Align launch/footer/process button guards with operation and import locks; recheck after pending writes. | Footer regression added; CI pending. |
| A04 | `tools/Benchmark.mjs`: textual path dedup could count hardlinks or symlinks as independent benchmark sessions. | Resolve canonical path and use available filesystem identity plus session index. | Hardlink regression added; CI pending. |

## Review coverage and remaining tasks

| Subsystem | Initial review | Remaining checks |
| --- | --- | --- |
| Launcher TS/CSS | Targeted review of shell, action bar, motion, preparation, logs/metrics, settings persistence, paths and mods. | Full page/dialog/keyboard/RTL/high-DPI review; pending path/write races, bootstrap failure paths, dependency/update contracts, focus, visual parity, executable names. |
| Tauri/Rust launcher | Targeted review of launch planning, shader preparation outcome, runner, Windows paths and environment setup. | Audit all commands, path confinement, updater archive extraction and rollback, config transactions, save import/backup and mods lifetimes. |
| GPU/runtime | Targeted review of residency, copy planner, frame clock and report sorting. No new runtime defect is asserted from this sampling. | Read all first-party GPU/HLE/loader/shader/pipeline/game/core modules; inspect unsafe contracts, queue ordering, resource lifetime, device removal, feature toggles, cache invalidation, format limits and error propagation. |
| Diagnostics and tooling | Targeted review of benchmark, calibration and backup helpers. | Review frame report parser, replay and visual tools, script failure modes and log privacy; verify native vs presented metrics. |
| CI and release | Prior two failures fixed in Signature; current baseline still requires verification through CI. | Run all applicable tests, static checks, package identity checks and update/migration scenarios. |
| Dependencies and shaders | Inventory only. | Review dependency/security notices and exact stock shader provenance; do not edit verified replacements without a separately justified test. |

## Hardware validation gates

The supplied Series X snapshots show 99–100% GPU load, 20–30 instantaneous FPS, 11.3–11.6 GB VRAM and varying frame-time tails at 1968×1104 internal / 2560×1440 output. These are different scenes, not controlled comparisons. Prioritize GPU profiling and pacing, not unmeasured CPU or memory optimizations. Capture identical routes with FG off/on, RR/NR/Frame Warp combinations, camera motion, nighttime water, transitions, shader cold/warm cache and repeat runs on 8 GB and 16 GB hardware. Do not infer a universal FPS gain.

## Workflow

1. Finish source inventory and classify each finding as confirmed, suspected or hardware-only.
2. Repair confirmed findings with focused tests in this branch, using isolated commits for bisectability.
3. Run test-only checks and review each remaining risk; no portable build per fix.
4. Integrate the complete milestone into one versioned candidate and run full Windows packaging once; repeat only when a gate fails.
5. Obtain hands-on validation, then publish a verified archive if approved.

Do not describe this initial pass as a complete audit. No final portable build or GPU validation has been performed for this branch.
