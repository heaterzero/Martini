# Wine Dev 18 — indexed dependency checks and measured graphics trials

Source candidate based on Dev 17 (`bd9fd915202e3bd896942fa72bd8346979a986d6`). The default Automatic/Manual behavior, save and binding handling, upstream license, icon and existing protections are retained. New runtime optimization switches and graphics trials are opt-in. This is not a precompiled executable or a hardware-validated performance claim.

## Runtime experiments

Run from a fresh kit after `Start-Wine.cmd` has built it. Close the launcher before changing environment variables. Test one policy at a time with the same graphics, save, route, cache state and FG off.

```powershell
$env:VODKA_DEV18_DEP_INDEX = 'verify'
.\Start-Wine.cmd
```

The dependency planner builds a local index for prefixes with at least 32 joined write ranges. A binary search plus two distinct-owner maxima answers the existing cross-owner overlap query. Verify mode computes both answers, logs disagreement and uses the original answer. `1` uses the indexed answer. Default/off uses the original linear check. No relaxed fences, changed resource states, or new cross-queue overlap are enabled. The index is not a persistent translation cache. Cost of rebuilding the index versus saved scans must be measured.

```powershell
Remove-Item Env:\VODKA_DEV18_DEP_INDEX -ErrorAction SilentlyContinue
$env:VODKA_DEV18_LIVE_RANGE = '1'
.\Start-Wine.cmd
```

An optional shader IR pass sinks a single-use 32-bit constant AND/OR/XOR to just before its one same-block body consumer, when the source remains used there or later. It excludes cross-block/phi, memory, floating-point, lane and metadata-dependent moves; it does not move into another movable integer mask. It changes the optimization mask used for shader cache identity. Explicit `LARP_SHADER_OPT` masks take precedence and can select bit 16384. This is a limited SSA live-range optimization, not a physical-register allocator or measured occupancy improvement. Warm the new shader variant cache before comparison. Disable the switch to restore the ordinary policy.

## Graphics calibration: one launch-only variable at a time

Remove other `LARP_` and `VODKA_` overrides first. Choose a normal automatic preset (Automatic, Quality, Balanced, Performance); Manual is not eligible. Use a copy of your existing save/profile and a repeatable route. Do not change title settings during the trial. Use clean exits, not forced stops. Explicit trials refuse unknown hardware, a development build identity, inaccessible runtime/asset metadata or adapter mismatch. The fingerprint is a local SHA-256 of configuration and metadata (not a content hash of all assets). Flat directories with more than 256 entries, subdirectories or symlinks may be refused. Changes to game/mod/SDK/shader replacement files, settings or hardware should invalidate the profile; manually discard it if you changed file contents without changing metadata. The launcher budget is a screening hint; runtime memory reports determine acceptance.

```powershell
$env:VODKA_DEV18_GRAPHICS_TRIAL = 'baseline'
.\Start-Wine.cmd
```

| Value | Isolated startup change |
|---|---|
| `baseline` | Series S with fixed seeded quality |
| `series-x` | Series X, requires known vendor, >=16 GiB dedicated VRAM, >=14 GiB launcher budget, >=32 GiB RAM and <=1440p pixel count |
| `sun-medium` | request medium directional shadow quality through existing title control |
| `local-medium` | request medium local shadow quality through existing title control |
| `reflection-medium` | request medium reflection quality; restart-only, never a live adjustment |
| `draw-90` | request 90% draw-distance scale through existing object/grass/culling control |
| `rr` | request fixed-scale DLSS with Ray Reconstruction on NVIDIA; FG off |
| `fg` | request fixed-scale DLSS FG 2x on NVIDIA; RR off; not eligible for native-FPS learning |
| `auto` | use one previously approved, matching, unexpired candidate; otherwise ordinary automatic seed/controller without persistent learning for this explicit override |

All trials (including baseline) freeze voluntary scale/texture/worker trials and turn on frame sampling. Emergency memory recovery stays enabled. INT8 SDK and MFG unlocker are not used. Actual runtime support checks can refuse RR/FG or fall back; a request is not evidence that a feature was enabled. Shadow and reflection fields are still upstream-marked untested, and Medium is not necessarily lower than the current title value. Verify the actual settings and visual direction, including whether the candidate really changes a control. `series-x` must be visually assessed and may have higher memory cost. No automatic population changes. No continuous DRS is introduced. The saved graphics preferences are not rewritten by these environment overrides.

The launcher emits a context/adapter/candidate marker and a clean-exit marker to its play log. Preserve each log before another run. A clean marker requires successful exit, matching runtime adapter, and unchanged persisted title settings. For each of at least two distinct representative scenes (e.g. city and nighttime water), capture three or more baseline and three or more candidate runs of equal 65–600 second routes, with matching warmup, output, shader cache and actual settings except for the requested control. Avoid menus/loading in the measured window. FG must be off for every learning run. Watch for flicker, missing shadows, geometry and stalls; confirm in screenshots or video and actual runtime logs.

Copy `tools/Graphics-Calibration.example.json` to a manifest and replace placeholder log paths, session indices and route durations. Set attestations to true ONLY after verifying them. The example contains no measured results. Run from Source:

```powershell
node .\tools\Graphics-Calibration.mjs .\manifest.json
```

The selector requires identical build/context/adapter/target, 2–8 scenes and 3–12 runs per group, complete raw timing samples, matching hitch thresholds, zero dropped draws, nonnegative minimum VRAM headroom, clean exits and visual/user attestation. It compares repeated native-FPS ranges, tail frame times and pressure. Every candidate must achieve >=98% of target (60 cap tolerance), worst-run 1% low >=80% of target, p99 <=1.5 frame budgets, and no greater maximum pressure/hitch rate. A quality reduction requires a baseline below target and nonoverlapping FPS ranges with no worse median low/p99. A Series X/RR quality increase requires confirmed visual improvement. These thresholds are proposed conservative policies, not empirical hardware limits. Generated frames are excluded by requiring FG off. Do not compare two changes at once.

A `hold` or error never recommends a new setting. A `candidate-for-confirmation` result can be manually approved. To install the result, substitute the actual profile directory printed in the launcher log (not the save directory):

```powershell
$profileDir = 'REPLACE_WITH_PRINTED_PROFILE_DIRECTORY'
$result = node .\tools\Graphics-Calibration.mjs .\manifest.json
if ($LASTEXITCODE -eq 0) {
    [IO.File]::WriteAllText((Join-Path $profileDir 'wine-graphics-calibration.json'), ($result -join "`n"), (New-Object Text.UTF8Encoding($false)))
}
```

Then close the launcher, set `$env:VODKA_DEV18_GRAPHICS_TRIAL = 'auto'`, and start again. Reuse is opt-in, one candidate only, seven-day expiry and rechecks the context and eligibility. This local JSON is user-attested, not signed benchmark evidence. Abnormal trial exits quarantine that candidate in `wine-graphics-rejection.json` for seven days (cause unknown); the next `auto` falls back instead of retrying it. Explicit trials can still be manually requested. No automatic restart or in-process GPU device recovery is implemented. Remove `Env:\VODKA_DEV18_GRAPHICS_TRIAL` and the two experimental runtime variables to return to ordinary behavior; no save changes are required.

## Validation and outstanding work

Local validation: 103 launcher JS tests, 35 diagnostic/tool JS tests, 23 Python tests; 100,000 independent Python interval-model queries matched a linear oracle. New Rust tests cover index equivalence, shader move and calibration gates but have not been compiled or executed here. Windows release build, real adapter/SDK tests, GPU captures, shader ISA/register/occupancy measurements, matched-quality FPS and visual correctness remain unverified. No speedup is claimed. Existing Dev16/17 worker/PGO workflows remain available. Do not publish as a stable binary until Windows and gameplay validation pass.

Still outstanding: persistent command translation cache; new async dependency scheduling/queue overlap; full register-pressure and occupancy overhaul; Blackwell SER; continuous DRS; adaptive RR/FG transition compatibility; autonomous multi-setting graphics governor; new geometry LOD implementation; nighttime water/shadow/vegetation shader corrections; full GPU-device recovery. Existing workarounds are retained. These require exact game shader/resource identification, SDK capabilities, safe resource lifetimes, capture-driven validation, and for some features title integration not exposed by current hooks. The trial framework is not those rendering implementations.

References: Microsoft D3D12 fence-based resource management (https://learn.microsoft.com/en-us/windows/win32/direct3d12/fence-based-resource-management); NVIDIA Streamline RR and DLSS-G integration guides (https://github.com/NVIDIA-RTX/Streamline/blob/main/docs/ProgrammingGuideDLSS_RR.md and https://github.com/NVIDIA-RTX/Streamline/blob/main/docs/ProgrammingGuideDLSS_G.md). RR does not support continuous DRS in the documented integration; DLSS-G requires correctly supplied per-frame resource extents. Preserve the existing fixed-scale/reset path until a compatible title and SDK integration is verified.
