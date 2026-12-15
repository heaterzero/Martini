# Wine Dev 16 — execution calibration and bounded optimizations

Source development candidate based on Dev 15 (`5664ac3c1de74509f993965ded5c6913289d732a`). The 30+ native FPS goal is a target, not a guarantee. No measured gameplay performance claims. The existing Automatic/Quality/Balanced/Performance/Manual presets, W icon, dark-red theme, hotfix, and memory/temporal safeguards are retained.

## New runtime code

- `VODKA_DEV16_WORKER_SWEEP=1`: experimental in-game comparison of half versus all available translation workers, using the existing adaptive paired-window pacing comparison. Only idle workers are parked; ownership of submitted work is unchanged. Existing explicit deferral policy takes precedence. Both trial configurations use deferred recording. The full count wins ties/insufficient evidence; compilation, texture relief and dropped draws invalidate a trial. DLSS calibration is suspended during a worker comparison. Results are session-local, not a persistent worker-count profile. Off by default.
- `VODKA_DEV16_HYBRID=1`: in hardware-auto mode, experimentally applies the existing frame-thread placement callback to translation workers. Explicit `LARP_THIN_CORES` and upstream `LARP_CORES=free` policy still take precedence. This reuses the existing CPU-placement system, not a new scheduler. Off by default.
- `VODKA_DEV16_BLAS_CACHE=1`: bounded per-device cache (2048 entries) of CPU prebuild-size queries for a single triangle geometry in array layout. Exact flags, formats, counts, stride and address-nullness are included. On contention, unsupported geometry, full cache or invalid size, query the driver. Never skips a BVH build/refit or alters its flags. Off by default.
- Shader IR: fold consecutive 32-bit wrapping integer multiplications by constants into one equivalent multiplication. Floating-point operations are untouched. Existing compiler/driver optimizers might already remove this work. Shader-cache warmup may be required. No measured instruction-count/occupancy benefit.
- Adaptive resolution: hold settings when timing classification is unknown, including when GPU busy appears high. Existing quality levels, title-reset path, and RR/FG exclusions remain.
- Learning: an abnormal, non-cancelled exit during a provisional learned-settings trial on the matched adapter quarantines the learned setting and clears successful history, using the existing seven-day rejection window. This does not diagnose the crash or reconstruct the GPU device. Explicit worker/placement/cache experiments do not contribute to normal automatic learning.

## Start and test

Extract a fresh kit and run `Start-Wine.cmd`. Build the ordinary configuration first. For an optional experiment, close all Wine launchers and game processes, then open PowerShell in the kit directory. Test only one switch at a time:

```powershell
$env:VODKA_DEV16_WORKER_SWEEP = '1'
.\Start-Wine.cmd
# After closing the game and launcher:
Remove-Item Env:\VODKA_DEV16_WORKER_SWEEP -ErrorAction SilentlyContinue
```

Use Automatic with no explicit deferral or worker override for the live trial. The same procedure works with `VODKA_DEV16_HYBRID` or `VODKA_DEV16_BLAS_CACHE` instead. These are experiments, not performance promises. Disable a switch on any regression. Preserve an untouched normal baseline and separate saves.

## Multi-candidate offline worker sweep

For a controlled benchmark use Manual, FG off, the same build, driver, game, console profile, graphics, resolution, route and save copy. Warm shaders. Enable frame timing. Disable adaptive quality and do not set Dev16 experimental switches. Vary only the translator worker count. Capture at least three complete matched runs per candidate; alternate order. Copy `Source/tools/worker-sweep.example.json`, fill the profile and log paths, session IDs, skip and duration for each run, and set the four verification fields true only after actually checking them. Relative logs resolve from the manifest folder. Use 2–8 distinct worker profiles. From `Source` run:

```powershell
node.exe tools/Worker-Sweep.mjs worker-sweep.json | Set-Content -Encoding UTF8 worker-result.json
```

A hold means no uniquely superior candidate met the comparison gate. A candidate-for-confirmation result needs another representative route and visual/stability check before adopting the reported profile. The `tuning` object has the existing profile-import shape; the tool does not alter launcher settings. Missing diagnostic evidence is not proof of safety. Inspect frame times, dropped draws, memory pressure, texture quality and actual logs. Full end-to-end gameplay benchmarks have not been run.

## Guided PGO

After ordinary Windows compilation succeeds, in `Source` install the pinned toolchain's LLVM tools (`rustup component add llvm-tools-preview`). Use the separate training copy, never your live saves. Close all other Wine/VODKA processes. The wrapper delegates to the existing build and PGO verification infrastructure:

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File .\scripts\train-pgo.ps1 -Phase Prepare -Session city
powershell -NoProfile -ExecutionPolicy Bypass -File .\scripts\train-pgo.ps1 -Phase Train -Session city
powershell -NoProfile -ExecutionPolicy Bypass -File .\scripts\train-pgo.ps1 -Phase Optimize -Session city
```

During Train configure separate copied test saves and normal game/runtimes paths. Play representative city, highway, interior and nighttime scenes; exit normally. Repeat Train for more representative data. Verify final profile-write logs and clean exits before accepting Optimize's prompt. The instrumented build is not for performance comparisons. The resulting candidate archive is under `Source/dist/pgo-use-city/`; extract separately and compare with the normal build at identical settings. No trained executable is shipped. The wrapper is not yet tested on Windows.

## Remaining engineering work

| Objective | Status / prerequisite |
|---|---|
| Automatic worker count benchmarking | Two-count live trial plus offline multi-candidate comparison; cross-scene persistence and hardware validation pending |
| Hybrid CPU affinity | Existing placement reused experimentally for translation; topology and affinity performance validation pending |
| Persistent command translation caching and dependency-aware scheduling | Existing upstream caches/queue mechanisms retained; no new full cache or scheduler |
| Trained PGO | Guided build/training scripts only; requires Windows gameplay |
| Automatic Series S/X | Not enabled; requires separate memory, workload and compatibility comparisons |
| True continuous DRS and automatic RR/FG | Not implemented; existing discrete quality/reset behavior retained; runtime compatibility gates required |
| Independent shadows/reflections/geometry LOD/draw distance | Not implemented; source flags some settings untested or unsafe live; need safe title-specific hooks |
| Hardware-specific ray tracing / advanced BVH lifecycle | Limited CPU prebuild-size cache; no new hardware-specific GPU traversal/build optimization; preserve shadow correctness workaround |
| Occupancy, register pressure, Blackwell SER | Small integer IR simplification only; profile actual shaders first; no architecture-specific variant |
| Advanced async compute | Existing queue support retained; dependency and fence proof needed before overlap changes |
| Night water, shadow and vegetation flicker | Not fixed; use matched captures and GPU replay/shader attribution; compare temporal sequences |
| Complete device recovery | Learning quarantine only; resource recreation and safe process/session recovery not implemented |

## Validation and references

103 launcher JavaScript tests, 29 diagnostics/tool JavaScript tests (3 new worker sweep tests), 23 Python tests passed locally. Rust tests were added but not executed; Windows compilation, PowerShell PGO workflow, GPU rendering and performance tests are pending. This is a development source kit, not a validated executable.

Official references used to constrain changes:
- D3D12 acceleration structure prebuild size: https://learn.microsoft.com/en-us/windows/win32/api/d3d12/nf-d3d12-id3d12device5-getraytracingaccelerationstructureprebuildinfo
- CPU sets: https://learn.microsoft.com/en-us/windows/win32/procthread/cpu-sets
- Rust PGO: https://doc.rust-lang.org/rustc/profile-guided-optimization.html
- NVIDIA Streamline RR guide: https://github.com/NVIDIA-RTX/Streamline/blob/main/docs/ProgrammingGuideDLSS_RR.md
- NVIDIA asynchronous compute guidance: https://developer.nvidia.com/blog/advanced-api-performance-async-compute-and-overlap/
- Microsoft DRED: https://learn.microsoft.com/en-us/windows/win32/direct3d12/use-dred

For capture work, see the repository's `docs/visual-regression.md`, `docs/gpu-replay.md`, `docs/cpu-replay.md` and `tools/Shader-Hotspots.mjs`. DRED diagnostics do not themselves recover a device. Keep upstream VODKA attribution and GPL-3.0-or-later licensing.
