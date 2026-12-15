# Wine Dev 17 — repeatable worker calibration and verified sizing candidates

Development source candidate from Dev 16 (`02a854f5c8626533f79fd1fba04db97ef40ee693`). Retains the default 30 native FPS target (45/60 optional), existing multi-step DLSS quality search and graphics-learning policy, original rendering safeguards, approved burgundy W icon, dark-red launcher, and upstream GPL attribution. No generated frames are counted toward the native target. No claim of a measured performance improvement or a guaranteed frame rate.

## Actual changes

- The opt-in `VODKA_DEV16_WORKER_SWEEP=1` now compares the full translator pool with half and three-quarters of its workers (rounded down, duplicate counts removed). Each challenger is evaluated against the incumbent over six paired, roughly one-second windows; alternating pair order reduces time-order bias. At least four comparable pairs, a two-thirds majority and a median score margin greater than 3% are required for a decisive result. The score includes mean frame time, unevenness and worst-frame penalty. Similar draws/frame are a coarse workload proxy, not proof of matched scenes. An inconclusive comparison keeps the incumbent and cannot create a persistent result. Only idle workers are parked; ownership and ordering of existing recordings are unchanged. Ordinary automatic deferral is unchanged for valid samples.
- With the worker experiment selected in the launcher, DLSS adaptive quality changes are disabled for that run to avoid comparing differing rendering loads. Existing VRAM recovery remains in force. The experiment falls back to full workers and discards current evidence during compilation, texture relief, dropped draws, gaps over two seconds, unavailable/changed rendering context or active RR/FG/warp. It does not change population, draw distance or saved settings. Retest on representative scenes; the winner is not proof of globally optimal worker count.
- Worker learning uses a distinct context in `wine-auto-learning.json`. Two clean sessions with the same decisive result are needed before provisional startup reuse; a different result restarts the count. Matching hardware/adapter/driver hint, CPU topology, output, title settings, game and mod metadata and Wine build are required, and other inherited LARP/VODKA overrides suppress persistence. The runtime checks the actual adapter and full pool size; persistence is DLSS-only until other backend fingerprints are validated. The runtime must observe the expected fixed upscaler scale and output. A learned worker cap is held for up to 60 seconds of eligible runtime before re-evaluation. A qualifying abnormal exit quarantines the experiment for seven days, without assigning causation. Cancelled sessions and conflicting outcomes do not contribute. Old records expire after seven days; a new build changes the key. No cross-build or universal hardware claim.
- BLAS prebuild-size cache (`VODKA_DEV16_BLAS_CACHE=1`): extends the opt-in 2048-entry cache from single triangle geometries to ordered batches of 1–4 triangle descriptions. Every geometry's CPU-visible fields, build flags, and GPU-address nullness are keyed; unsupported layouts, types, counts, invalid results, full cache or contended locks fall back to driver queries. No BVH build/refit skipped; no flags or shadow quality changed. `VODKA_DEV17_BLAS_VERIFY=1` additionally compares cached hits against the driver, returns actual driver sizes and disables this cache for the process on a mismatch. Verification mode is diagnostic, not a speed optimization. Validate it before trusting ordinary cache hits.
- Shader translator: exact 32-bit integer mixed-mask simplification, removing an inner bitwise operation when the outer mask provably overwrites all its affected bits, or folding a fully known constant. Examples: `(x | 0xffffff00) & 0xff` becomes `x & 0xff`; `(x ^ 0xff) | 0xff` becomes `x | 0xff`. No change to floating-point math, shader quality or wave semantics. Existing translator/driver optimizers may already do this; hardware instruction counts, occupancy and FPS effects are unknown. Existing shader identity hashing includes translator source, so allow shader cache warmup.
- Removed a redundant nested `unsafe` from host adapter identification, corresponding to the compiler warning in the Dev16 Windows log.

## Usage and tests

Start with the ordinary build (all optional experiments off): extract to a fresh directory, run `Start-Wine.cmd`, select Automatic and your output resolution. Keep saves separate from earlier builds. For matched visual comparisons choose Manual, identical console/upscaler/resolution/quality/driver/mod settings, FG off, warm shader caches and use three repeated route runs. The built-in 60 cap is independent of the adaptive target.

Optional worker comparison from PowerShell in the kit directory, with all previous launchers and game processes closed:

```powershell
$env:VODKA_DEV16_WORKER_SWEEP = '1'
.\Start-Wine.cmd
# After closing game and launcher:
Remove-Item Env:\VODKA_DEV16_WORKER_SWEEP -ErrorAction SilentlyContinue
```

Choose Automatic and do not set other LARP/VODKA environment overrides. Observe `wine-worker result full=... selected=...` in the log; it means the two-arm comparisons had decisive outcomes, not that FPS gains are verified. A 2–3-worker pool may have only one distinct challenger. `wine-worker invalid` clears provisional session evidence. Close normally, not via the Stop button, to count a qualifying session. If no conclusive result is emitted, the system has no new evidence. The previous offline `Worker-Sweep.mjs` remains available for stronger matched-route comparisons. See STABILITY-DEV16.md.

For BLAS cache validation separately:

```powershell
$env:VODKA_DEV16_BLAS_CACHE = '1'
$env:VODKA_DEV17_BLAS_VERIFY = '1'
.\Start-Wine.cmd
# After closing game and launcher:
Remove-Item Env:\VODKA_DEV16_BLAS_CACHE, Env:\VODKA_DEV17_BLAS_VERIFY -ErrorAction SilentlyContinue
```

Verification always calls the driver. A cache mismatch is a failure; do not use the acceleration cache until investigated. No mismatch in one session is not universal validation. Only after separate visual/device stability and sizing checks, run the same route with cache on, verify off, then compare against the ordinary build. Do not combine this with the worker experiment.

The PGO workflow from Dev16 remains in `scripts/train-pgo.ps1`. Train on Windows using separate copied saves; do not compare the instrumented executable to a release build. No trained executable or profiles shipped.

## Status of remaining research objectives

| Objective | Dev17 status |
|---|---|
| Persistent worker-count learning and multi-candidate calibration | Implemented in opt-in source; conservative DLSS-only reuse; Windows validation pending |
| Hybrid CPU affinity | Dev16 experiment retained |
| Persistent command translation cache / dependency-aware scheduling | Existing baseline caches retained; full overhaul pending |
| PGO | Guided workflow retained; actual training and optimized build pending |
| Automatic Series S/X selection | Pending; compare title pools and launch-time compatibility first |
| Continuous DRS and automatic RR/FG | Pending; existing discrete title reset and safety exclusions retained |
| Independent shadows/reflections/LOD/draw distance | Pending; title-specific hooks and correctness tests required |
| Hardware-specific RT and advanced BVH lifecycle | Bounded CPU-side sizing cache expanded and verify mode added; GPU build/refit work unchanged |
| Shader register pressure, occupancy, Blackwell SER | Integer bitmask reduction only; actual register counts, shader captures and capability-specific implementation pending |
| Advanced async compute | Existing queue synchronization retained; no new unsafe overlap |
| Night water, shadow and vegetation flicker | No dedicated correction; need actual shader-specific temporal captures |
| GPU device recovery | Experimental worker/quality crash quarantine; not in-process GPU reconstruction |

Do not remove fences, cache recorded commands across resource lifetimes, or change RT flags based only on a report. Microsoft documents allocator reset only after GPU execution has completed. Streamline's RR guide excludes continuous DRS; FG has separate dynamic-resolution and swapchain rules. Those are implementation constraints, not proof that a particular SDK path works in Wine. The prior Dev16 audit report was internally inconsistent: Dev15/16 already has bounded multi-step quality search and positive DLSS history. The actual Git source, not that report's approximate source locations, controls the implementation here.

## Verification

- Local Node.js 22.16 with experimental type stripping and installed TypeScript: 103 launcher tests and 29 diagnostic tool tests passed. 23 Python regression tests passed. New Rust tests cover worker candidate bounds, decisive and tied trials, provisional hold, persistence/expiry/quarantine, log acceptance, ordered BLAS keys and mixed-mask folding. They were **not executed** (no Rust toolchain/Windows D3D12 environment here). Independently checked 100,000 generated 32-bit inputs against six new algebraic identities in Python; this does not validate generated DXIL or run Rust tests.
- User-supplied Dev16 Windows log showed 845 GPU tests, 242 shader tests and 388 HLE tests passing, zero failures in those suites, with hardware-dependent tests ignored. It did not prove final release packaging or Dev17 validation. The Dev17 package is source, not a precompiled or hardware-certified executable.
- References: https://developer.nvidia.com/blog/advanced-api-performance-cpus/ ; https://learn.microsoft.com/en-us/windows/win32/direct3d12/recording-command-lists-and-bundles ; https://learn.microsoft.com/en-us/windows/win32/api/d3d12/nf-d3d12-id3d12device5-getraytracingaccelerationstructureprebuildinfo ; https://github.com/NVIDIA-RTX/Streamline/blob/main/docs/ProgrammingGuideDLSS_RR.md ; https://github.com/NVIDIA-RTX/Streamline/blob/main/docs/ProgrammingGuideDLSS_G.md ; https://doc.rust-lang.org/rustc/profile-guided-optimization.html .

Preserve GPL-3.0-or-later corresponding source and upstream VODKA attribution. Keep development and stock installations separate.
