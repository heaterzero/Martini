# Wine Dev 11 — native performance research implementation

Baseline: Wine Dev 10, `3dd755f02cf2f47b56a6421d31a06917e407a551`. The independent VODKA fork keeps its Wine Red palette, original launcher layout, executable names, previous Dev 1–6/8–10 changes and GPL notices. This is an experimental source kit; no Windows compilation, GPU capture or FPS gain is established for this version.

## What actually changed

| Research track | Implementation and status |
|---|---|
| Live graphics adjustment | Opt-in one-level transient texture floor using real pressure evidence. No automatic resolution, draw distance or population changes. |
| Blackwell shader optimization | Existing translator's raw-buffer Blackwell clamp retained. No SER implementation or SM upgrade. |
| Water at night | Existing water resolve and RR guide protections retained. Targeted capture plan; no new water shader. |
| Shadow and foliage | Existing filtering and shadow behavior retained. No new shader-specific correction. |
| Geometry LOD | Existing controls retained. No guessed object IDs or LOD selection hooks. |
| Dynamic resolution | Existing title reset and scale functions retained. No true DRS. |
| Ray tracing | Exact, per-device bounded TLAS prebuild-size cache (opt-in); first-seen resource deduplication in build and UAV-barrier preparation. No unsafe BLAS flag promotion. |
| Occupancy | New offline shader-hash hotspot ranking using existing GPU timing instrumentation. No occupancy measurements or shader rewrites. |
| PGO | Instrumented and profile-use portable build modes, training identity and profile receipts, explicit orderly shutdown profile flush. No trained binary yet. |
| Device recovery | Prior device-loss detection and DRED/crash isolation retained. No in-process reconstruction or automatic restart. |

## Start with fixed-quality testing

Build normally using Start-Wine.cmd. Keep the known working Dev 2 and Wine Dev 10 installations separate. Use a copied save and independent portable data/cache folders; do not use upstream updater. Set the same console profile, resolution, internal scale, upscaler, RR, texture detail, draw distance, crowd/traffic, driver and game version in each. Leave FG and mods off. The two new controls default off, are reset off by stability/crash presets, and are stored in the A/B slots. English fallback labels are supplied for non-English locales.

Run three matched warm 120-second city drives per build, alternating order, plus a second route. Capture native FPS, 1% lows, p99, hitch rate, texture-pressure events, VRAM headroom, dropped draws and visual regressions. Keep the same detailed timing options in each group; use a separate diagnostic run for GPU timing (it can alter performance). Compare stock and Dev 2 where complete metrics exist, but do not invent unavailable sample tails. Confirm any gain in another route at matching quality. If adaptive quality is enabled it is a separate quality/performance trade-off experiment, not a matched-quality FPS win. The profile importer refuses adaptive-quality winners. Old local slots migrate with new toggles off; old benchmark manifests need the new fields and remeasurement.

### Adaptive texture quality

Settings → Graphics → Adaptive texture quality (experimental). Relaunch to activate the policy. `VODKA_ADAPTIVE_QUALITY=1` is the direct runtime opt-in. `cardmem.rs` consumes the existing per-title-frame memory and streaming pressure sample. `quality_governor.rs` waits for 12 consecutive seconds at or above the effective card budget, at least 90% stream pool fill and pressure level ≥2. It may then impose a temporary one-level floor on the existing title band choice, never overriding a higher manual or emergency reduction. It restores after 45 seconds with no refusals, pressure zero, pool below 85% and card use below target by an additional budget/32. Missing/gapped evidence breaks a qualifying streak; missing evidence does not restore quality. Restart clears the temporary floor, and no persistent game setting is changed. Only works where the upstream title band hook is active. F10 texture status and log identify activation. These thresholds are initial experimental policy, not measured optimum. Check visual quality and oscillation during long city drives. No low-FPS-only inference or population changes.

### Ray-tracing size cache

Settings → Advanced → Ray-tracing size cache (experimental). Relaunch. `VODKA_TLAS_CACHE=1` opts in. `rt.rs` caches successful nonzero TLAS prebuild size queries keyed by exact effective flags, descriptor count, layout and nullness of InstanceDescs within the existing Ready/device. 1024 entries, no unbounded growth, no lock held during driver query; contention/misses use original path. BLAS is unchanged. Test with identical quality on/off. This reduces repeated CPU sizing calls, not ray count or GPU traversal cost. The source also replaces repeated resource identity scans in large build/barrier batches with inline-first membership and hashed overflow, preserving first-seen order and holds.

The existing `fast_trace_flags` comment documents that promoting all static BLAS builds enlarged allocations ~1.47x on NVIDIA in upstream investigation and left missing RT shadows in the guest's fixed pool. Do not enable that globally as a supposed optimization. Any new flags need matched sizing/build/update/copy and guest address/layout tests. No new compaction or refit policy is advertised here.

### Shader hotspot analysis

Enable the existing GPU timings option, collect a diagnostic log, then run from the Source folder:

```powershell
node .\tools\Shader-Hotspots.mjs 'D:\captures\launcher.log' 100 15000
```

Select line bounds for one warmed gameplay session (example line numbers only). The JSON ranks reported shader hashes by observed contribution; compute dispatches and graphics pipeline last-stage attribution are separate. The original timing output is top-N truncated, can lose marks, and may overlap across queues. Missing entries are unknown; graphics timing covers whole draws, not isolated pixel-shader cost. This is not an occupancy profiler. Use the hashes to locate the existing translated shaders and inspect them in Nsight Graphics or PIX; check register count, divergence, spills, memory stalls, queue waits and actual pass time. Do not indiscriminately change workgroup size, shader precision, barriers or alpha testing. Capture timing and image quality independently.

### PGO workflow (experimental Windows build mode)

Start with a normally validated clean Source checkout. Install the compiler-matched tools from that directory:

```powershell
rustup component add llvm-tools-preview
powershell -NoProfile -ExecutionPolicy RemoteSigned -File .\scripts\build-release.ps1 -PgoMode Generate -PgoSession city
```

The separate training package is `Source\dist\pgo-generate-city\vodka-win64.zip`. Extract it to a **new** folder outside Source, e.g. `D:\Wine-PGO-Training`, never over the normal installation. Create an empty `vodka-portable.txt` and `data` and `cache` directories there. Configure the launcher with your copied save and required runtimes. From the Source folder, with other game/launcher copies closed:

```powershell
$Raw = Join-Path (Get-Location).Path 'target\pgo\city\raw'
$Previous = $env:LLVM_PROFILE_FILE
try {
    $env:LLVM_PROFILE_FILE = Join-Path $Raw '%m-%p.profraw'
    Start-Process 'D:\Wine-PGO-Training\vodka-launcher.exe' -WorkingDirectory 'D:\Wine-PGO-Training' -Wait
} finally { $env:LLVM_PROFILE_FILE = $Previous }
Get-ChildItem -LiteralPath $Raw -Filter '*.profraw'
```

Use your actual training path. Train with city driving, highway traversal, nighttime and indoor scenes, then close the game normally; repeat to cover representative workloads. Verify the runtime log `Wine PGO: final profile write (0 means success)` and nonempty raw profiles. The instrumented runtime has overhead; do not benchmark it. Do not force-kill or use a crash as valid training. Keep raw data private and do not commit it. The profile runtime must be linked correctly on MSVC; this has not been exercised in this environment. If no profiles are generated, stop and use the normal build instead.

Once all training processes are closed, from the same clean Source directory:

```powershell
powershell -NoProfile -ExecutionPolicy RemoteSigned -File .\scripts\build-release.ps1 -PgoMode Use -PgoSession city
```

The script checks commit/compiler/target/base flags identity and merges nonempty raw profiles with rustc's matching llvm-profdata. It keeps optimized output under `dist\pgo-use-city`, separate from Generate and Normal. A SHA256 receipt records which merged profile was used. Extract that candidate separately and compare with the normal Dev 11 binary, same hardware, driver, settings, cache warmup and saves. If the profile is unsuitable, use Normal or train a new named session. No prior profiles are deleted automatically. The existing release identity checks still run; `scripts/check.ps1` remains the normal test gate. Do not publish a PGO candidate before full Windows regression and matched-quality tests.

## Rendering and recovery work still requiring evidence

* SER: current shader translator uses inline ray queries (`emit/rayquery.rs`), not the ordinary raygen `TraceRay` path in the research sample. A feature-gated DXR/SM path needs compatible translator IR, DXC/runtime capability queries, cache separation and verified semantic equivalence. Keep the existing Blackwell out-of-bounds clamp. GPU name alone is not a capability check.
* DRS: vary the internal render grid, not the swapchain or HDR metadata. Existing `dlss.rs` asks the title for scale via frame reset. Do not continuously resize attachments or enable DRS with RR (documented Streamline restriction). Need checked valid rectangles and history, resource lifetime, HUD and presentation behavior for each backend.
* Water, shadows, foliage: capture same scene at day/night and fixed/moving camera, FG off, then native/SR/RR separately. Inspect water dispatch and guide buffers, motion/depth, coverage, cascade projection and material alpha. Identify the first wrong intermediate and hash before changing a shader. Avoid global blur/clamps or arbitrary wave, alpha and shadow changes. `draw/water.rs`, `emit/by_hash`, `rr.rs`, `dlss/bias_mask.rs` are existing investigation points, not proof of a fault.
* LOD: identify stable guest object identities and title LOD selection before adding hysteresis or dither. Do not duplicate or drop arbitrary draws. Validate silhouettes, occlusion, shadows, RT geometry, object motion and residency.
* Full recovery: existing GPU device state is spread through global caches and guest/host resources. Complete recovery would need an explicit device generation, quiescing every worker, invalidating/rebuilding all resource mappings and SDK contexts, and restoring guest-visible GPU state. Do not resume on a removed device or force saves from a GPU-failure path. Existing DRED and crash isolation are the safer current fallback. Test controlled recovery from known valid saves.

## Verification and primary references

126 Node regression tests and 23 Python tests were run locally (see final package verification); targeted TypeScript checks, clean checkout and archive validation. Native Rust unit tests added but not executed; Windows release, PGO linking/profile output, hardware captures and actual performance remain unverified. No numerical gain is promised. Official references:

- https://doc.rust-lang.org/rustc/profile-guided-optimization.html
- https://learn.microsoft.com/en-us/windows/win32/api/d3d12/nf-d3d12-id3d12device5-getraytracingaccelerationstructureprebuildinfo
- https://learn.microsoft.com/en-us/windows/win32/api/d3d12/ne-d3d12-d3d12_raytracing_acceleration_structure_build_flags
- https://github.com/NVIDIA-RTX/Streamline/blob/main/docs/ProgrammingGuideDLSS_RR.md
- https://developer.nvidia.com/blog/improve-shader-performance-and-in-game-frame-rates-with-shader-execution-reordering/
- https://docs.nvidia.com/nsight-graphics/UserGuide/shader-profiler.html
- https://learn.microsoft.com/en-us/windows/win32/direct3d12/use-dred
- https://learn.microsoft.com/en-us/windows/win32/direct3d12/residency
