# Foxhound Unified 0.10.2 — rendering isolation preview

This source-only preview preserves v0.10.0 range/digest changes and v0.10.1 descriptor ownership and lighting guards. It is not a verified visual fix. Native Windows compilation, D3D12/HLSL creation, and gameplay have not been run in the authoring environment.

## Evidence and scope

- The 22:27 v0.10.0 retest (`foxhound-20261201-222720-802-4c6f9ff8.log`) reports estimate-only indirect lighting enabled. Power-of-two counters establish at least 1,024 recorded Resolve, Air and Radiance fallbacks, and 2,048 recorded Miss fallbacks; Miss also reported at least 1,024 skipped calls. Recording is not GPU execution or correctness. There are still 26 shader translation failures and an unaligned buffer view. No v0.10.1 runtime log is available.
- The new screenshots/reports show black tiles, triangles, heavy indoor haze, and a dark phone. The upstream README documents a prior phone capture in which the picture was sampled correctly but the glass reflection overwhelmed the image. This is a candidate explanation, not proof for this session.

## Changes

- Optional `VICTORY_AMBIENT_AIR_MAX` caps the luminance of the scattering volume without reading historical probe values in that branch. Zero disables the absolute cap; the fog test uses 0.05 in native linear scattering units, not a physical density. Negative and nonfinite scattering inputs are sanitized. The cap preserves RGB ratios for nonnegative finite values. This only acts if the appropriate volume pass and validated binding are available. The shared Alpha path cannot activate this absolute cap.
- The radiance and air fallbacks no longer bind their UAV placeholder as a depth SRV. The resolve and reflection-miss passes still bind the depth SRV they read.
- The async submission decision is logged explicitly. In this implementation thin recording automatically requests asynchronous submission, even if `VICTORY_ASYNC_SUBMIT=0`; the synchronous profile therefore disables both. This does not prove that every GPU queue or transfer is synchronous, or that any race is fixed.
- New launcher file version 0.10.2.0 and separate configuration file. Helper priority 0 in each profile, consistent with the recovery safety override. No new general Wave64 translation or descriptor virtualization. Geometry, phone, terrain and water correctness remain unresolved.

## Build on Windows

Extract the source into its own folder. In that folder:

```powershell
powershell.exe -NoProfile -ExecutionPolicy Bypass -File .\Build-Unified.ps1 -OpenOutput
(Get-Item -LiteralPath '.\target\unified-0.10.2-rendering\Foxhound-Combined.exe').VersionInfo.FileVersion
```

Expected version 0.10.2.0, after successful build. Keep prior installation intact; replace both executables together in a separate test installation. To build the optional diagnostics executable as well, add `-Diagnostics` to the build command. It is built after the normal release executable has been copied. Native range and switch-parser tests gate the build. No automatic disabling of security software or changes to machine GPU timeouts.

## Controlled test sequence

In the launcher select Foxhound preset, Series S, saved lighting settings, normal water, DLSS and frame generation off, full logs. Let preparation complete. Load the same save and repeat the same short route/viewpoint. Each file below is a complete Further switches field, not additional lines. Return to the baseline between profiles.

1. `Rendering-Baseline-Switches.txt` — stable starting settings; `Stability-Switches.txt` is identical. Record shop, bar and phone results.
2. `Fog-Isolation-Switches.txt` — independent scattering ceiling 0.05. Look for `absolute volumetric cap recorded (history independent)`; absence means the test cannot establish cap effect. Compare fog at the same viewpoint, not in a different room. This is a diagnostic approximation and may make normal fog too dark.
3. `Diffuse-Isolation-Switches.txt` — fixed diffuse estimate `constant:0.35` rather than probe-derived diffuse. It also bypasses the normal history-dependent Air limiter as a consequence of constant mode; judge tiles in the shop rather than fog. This does not reproduce correct indirect lighting.
4. `Geometry-Isolation-Switches.txt` — both THIN and ASYNC_SUBMIT set to 0. Look for `effective asynchronous submission policy` with `thin=false enabled=false`. Can be significantly slower.
5. `Phone-Isolation-Switches.txt` — turns off the estimated specular fallback; the title's sky/reflection behavior remains. It may improve or worsen the phone. Compare the same phone screen in shade and in bright light. No global emissive multiplier or guessed texture rebinding.
6. `Lighting-Switches.txt` — estimate-only diffuse option retained for comparison, not recommended as baseline.

With an optional diagnostics build, the existing Diagnostics mode and F2 capture are available for local analysis. Captures may be several GB and can include proprietary game data; do not upload or share raw captures. Screenshots and ordinary runtime logs are sufficient for the first comparisons. Do not combine experimental profiles before evaluating separately.

## Validation limits

34 Python tests passed (models and source-wiring checks), including 10,000 random absolute-cap cases and 20,000 earlier descriptor/range model cases. This does not validate the actual GPU shader or prove synchronization. Windows build and GPU playtest required. The 0.10.2 native build script tests actual Rust range helpers and C# parser before compiling. A pre-existing Python faultbook test produced a nonfatal unclosed-file ResourceWarning.
