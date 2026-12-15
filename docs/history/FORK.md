# Wine — VODKA v0.7.3 stability fork

Branding modified December 14, 2026. Wine is an independent fork of VODKA by skuza, not WineHQ. The launcher and shared default overlay palette are wine red; compatibility identifiers and executable names are unchanged. See LICENSE and README.md for upstream attribution.

The branch `fork/stability` extends `fork/frametimes`, which starts at tag `v0.7.1`, commit `0585b4086b34ce767e0e2e16274ddab240ceba9a` from [skuza-oss/vodka](https://github.com/skuza-oss/vodka/releases/tag/v0.7.1). The reference Windows launcher and runtime both report `0585b4086b34-20261214002053`. This is an independent source fork. The upstream readme describes the original release.

## Dev 19 handoff checkpoint: exact ancestry and evidence safety

This is a partial port, not a complete implementation of the handoff. See `PORT-RESULTS-DEV19.md` and `TEST-RESULTS-DEV19.md`. The previous Wine Windows launcher remains; the upstream modular migration and hardware validation are pending. Automatic graphics profile reuse and dependency fast decisions are disabled pending validation.

## Dev 19: VODKA 0.7.3 integration and evidence correctness

Read [STABILITY-DEV19.md](STABILITY-DEV19.md) first for the merged upstream runtime, retained Windows Wine launcher, optional Neural Rendering, corrected calibration, validation and limitations. Prior Dev guides describe historical behavior.

## Dev 18: indexed dependency checks and measured graphics trials

Read [STABILITY-DEV18.md](STABILITY-DEV18.md) for opt-in indexed dependency checks, shader live-range shortening, isolated graphics candidates and evidence-gated local profile reuse. Native compilation and GPU validation remain pending.

## Dev 17: bounded worker search and persistent calibration

Read [STABILITY-DEV17.md](STABILITY-DEV17.md) for opt-in multi-candidate worker comparison and conditional local learning, expanded BLAS size cache with verification, integer mask folding, and validation limits.

## Dev 16: execution calibration

Read [STABILITY-DEV16.md](STABILITY-DEV16.md) for experimental worker-count and placement comparisons, BLAS sizing cache, shader integer simplification, interrupted-trial quarantine, worker sweep and guided PGO. Windows validation remains pending.

## Dev 15: bounded automatic quality search

Read [STABILITY-DEV15.md](STABILITY-DEV15.md) for multi-step quality search, positive local learning, hardware probes, CPU deferral calibration, experimental cross-vendor steps and limitations. Windows build and gameplay validation remain pending.

## Dev 14: automatic configuration

Read [STABILITY-DEV14.md](STABILITY-DEV14.md) for the five presets, conservative hardware seeds, native-FPS targets, fallback, experimental learning, icon integration, and limitations. Automatic is the default; select Manual for matched-quality benchmarking.

## Start with the texture controls

Read [the stability guide](VODKA-Stability-Guide.md) for all ten priorities, provenance, test settings, backup scope and caveats. The new profiles are opt-in. Compare **Settings → Graphics → Texture stability → Streaming** with Off. Balanced and Soft add bias limits and history resets. Relaunch after changing a profile. **Advanced → Background shader workers** controls in-game background compilation.

For direct runtime launches, set `VODKA_TEXTURE_STABILITY` to `off`, `streaming`, `balanced` or `soft`. The launcher supplies its saved value. It leaves `LARP_IN_WORLD_PIPELINE_WORKERS` alone in Auto. An explicit 1, 2 or 3 overrides that cap.

## First experiment

Drive the same busy city route in the stock release and this branch. Use a copy of the same save, one console profile, one output size, the same upscaling mode, a fixed cap, matching game and driver versions, and no mods. Warm the shader cache separately for each build. Run three matched pairs, alternating which build runs first. Start with frame generation off. Repeat separately with 2× enabled.

Use a repeatable 120-second stretch after loading. Record when you start driving. In the report, select each session and adjust the skip and length fields to cover that stretch. Check the actual duration after trimming to full windows. Compare FPS, hitches per minute at the same threshold and the worst frame. For detailed captures, also compare 1% lows and p99 between two instrumented builds. Use the same capture setting on both sides for a scored comparison.

A useful first target is 30% fewer logged hitches per minute on the median warm run, with stable frame rate, no new dropped draws, no added crashes and no visible loss of detail. If the baseline has no hitches, compare the window p99 values and use a more demanding route. These are targets. There are no gameplay measurements in this package.

## Read a log now

Open `tools/Frame-Report.html` in a browser and load a plain-text launcher log from **Console → Open Logs Folder**. For two runs in one log, use **Use A’s log** and choose the desired sessions. The report runs locally. The tool reads complete intervals between title presents, excluding generated display frames. It ignores partial windows at shutdown. Load screens and menus count until trimmed.

Stock v0.7.1 stores summary statistics. There is insufficient information to reconstruct a single 1% low for the full session from those summaries. In a fork build, set `LARP_LOG_FRAME_SAMPLES=1` before opening the launcher to log an ordered batch of microsecond intervals at each regular report. This also records the effective hitch threshold and dropped draw count. Logging can add overhead. Leave the option unset during ordinary play. The new variable uses the existing runtime-only `LARP_LOG_` prefix and does not change pipeline settings.

The report validates the sample count and sum against the stock timing line. For 100 or more intervals with complete samples, the 1% low equals one million divided by the mean duration in microseconds of the slowest 1%, rounded up to a whole number of intervals. The p99 follows the runtime's nearest-index rule. Hitch timings can overlap across threads. The largest counter suggests a test and cannot establish a cause. A DLSS pause record marks a transition. Memory summaries are less frequent than timing reports.

## What changed on December 14, 2026

- The frame meter reuses the buffer for differences between adjacent intervals. With hitch reporting disabled via `LARP_HITCH_MS=0`, each present skips the hitch timer exchanges and the extra draw-counter scan. Default hitch reporting remains at 65 ms.
- Each logged hitch records the current texture pressure level. Optional per-frame data goes into the existing log in one batch per report. No new per-frame file writes or GPU queries.
- The offline viewer compares two logs or sessions. Tests cover stock and sampled windows, incomplete logs, split files, encodings, and cross-session boundaries.

This branch adds optional texture, VRAM and temporal policies. It preserves the upstream save format, mod loading, key bindings and launcher updater. The Windows binaries retain upstream names. Keep a test build separate and skip the upstream updater in it, since installing an upstream version would replace the fork.

## Where to optimize next

| Evidence in matched runs | Next experiment | Check before keeping it |
| --- | --- | --- |
| Repeated pipeline waits in the same area | In `pipeline/make.rs`, test the in-world worker cap one step above or below the logged default with `LARP_IN_WORLD_PIPELINE_WORKERS`. Compare cold and warm runs separately. | Check for missing draws, longer loading, and higher CPU preparation time. |
| Texture pressure and low VRAM headroom near the same long frames | Log where GPU copies spill to system memory in `cardmem.rs` and `mips`. Check compaction and copy stalls before touching placement limits. | Preserve complete texture updates, near detail, and device stability. |
| Stalls only with frame generation active | Compare the same transition at off and 2×. Trace pause reasons and the first successful generated frame after a menu, camera reset or cutscene in `dlssfg.rs`. | Verify HUD, camera motion, controls, timing and recovery across multiple transitions. |
| Failure on long runs | Record a repeat with GPU crash details enabled, then retest with them off. Compare device removal data and memory summaries. | Never treat a crash as a completed fast run. Validate saves and controls after restart. |

All paths in the table are under `crates/larp-gpu/src`. In this version `placement_cap` uses approximately 80% of the effective VRAM budget for a copy-placement limit. When the budget is below 10 GiB and the runtime reports Ray Reconstruction ready or a nonzero frame-generation count, it reduces that limit by another 512 MiB. This limit determines where copies go. Actual memory use varies. Measure the cost of spills on 8 GB cards before experimenting with the reserve. Use the project's existing visual regression and CPU/GPU replay guides in `docs` to check proposed fixes.

## Development

Run `node --test scripts/tests/frame-report.test.mjs scripts/tests/backup-profile.test.mjs` for the report and backup tests. On Windows use the upstream prerequisites and commands under **Build from source** in README.md. For an isolated portable package, run `scripts/check.ps1` followed by `scripts/build-release.ps1 -SkipInstaller` from a clean checkout. Copy the resulting ZIP outside the source tree before play.

The project remains GPL-3.0-or-later with upstream notices intact. See LICENSE and the release checklist in README.md. Preserve the exact corresponding sources and build scripts when sharing a binary.

## Dev 11

See [STABILITY-DEV11.md](STABILITY-DEV11.md) for the opt-in live texture governor, ray-tracing prebuild cache and resource deduplication, shader hotspot analyzer, profile-guided compilation workflow and remaining research blockers. All experiments are separate from the regular portable build. Do not publish unvalidated binaries.

## Dev 12

See [STABILITY-DEV12.md](STABILITY-DEV12.md) for the exact runtime changes, opt-in grouped-copy experiment, diagnostic counters, matched-quality benchmark gate, and remaining hardware validation. No measured FPS claim.

## Dev 13

See [STABILITY-DEV13.md](STABILITY-DEV13.md) for dark red styling, default automatic launch policies, the opt-in one-step native FPS governor, relocated diagnostic controls and validation limits. Use Manual for matched-quality comparisons.
