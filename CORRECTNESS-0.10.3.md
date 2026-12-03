# Foxhound Unified 0.10.3 — correctness preview

This resumes the source changes started before the user reported the return of stretched triangles. The base is 0.10.2. There is no new 0.10.2 runtime log or GPU capture to attribute that regression to a particular pass. Do not describe this release as a verified visual fix.

## Changes
- Checked rectangle source span and expanded vertex view size; optional direct indexed draw rejection (`VICTORY_GEOMETRY_STRICT=1`). Index range logging is sampled even when strict mode is off. A valid index range does not prove that individual indices or skinned vertices are correct. Indirect draws are not covered by this guard.
- Validate actual lighting SRV/UAV view format, dimension, base mip and plane/slice coverage rather than just texture size. Rejections are reported with binding diagnostics. Stricter rejection can leave a title pass uncorrected.
- Compile the optional absolute fog ceiling and flat diffuse diagnostic as distinct shader entry points without shared lighting history reads. Failure to create either optional PSO no longer prevents creation of the original lighting passes. Flat diffuse is intentionally an approximation, not a finished GI solution.
- Validate reflection history mean before limiting it; optional Phone-History profile uses the existing reflection-history limiter. This is not a targeted emissive phone shader fix.
- Try composed IR candidates within the existing wave-wide lowering policy, only when the existing retry settings allow them; report native compute group shape, wave width, VGPR count and code length on translation failure. No general divergent Wave64 implementation or guarantee of recovering any of the 26 failed shaders.
- Block explicit ray resolve when the builder is disabled or its pipeline readiness gate fails. Readiness is not proof that BVH construction completed or that ray tracing is correct. Both remain disabled by default.

## Build and validation
From the extracted directory, run `powershell.exe -NoProfile -ExecutionPolicy Bypass -File .\Build-Unified.ps1 -OpenOutput`. Add `-ShaderTests` to run the native shader translator and lighting pipeline creation tests (requires a working D3D12 adapter). The default build still runs the standalone native range tests and C# parser tests. The optional lighting test now fails if it cannot initialize a GPU or create the new PSOs. Tests do not validate an actual gameplay scene.

Expected output folder `target\unified-0.10.3-correctness`, launcher file version `0.10.3.0`. Use matching launcher and renderer, keep earlier installation backed up.

## Test one profile per launch
Use Foxhound, Series S, saved lighting settings, normal water, full logging, no DLSS/FG; allow shader preparation to complete. Replace Further switches with the entire selected file.

1. `Rendering-Baseline-Switches.txt` (first, reference run).
2. `Fog-Isolation-Switches.txt` (absolute luminance ceiling 0.05; may make haze too dark).
3. `Flat-Diffuse-Switches.txt` (constant packed diffuse, no depth or probe history; may look flat).
4. `Geometry-Isolation-Switches.txt` (thin and asynchronous submission off; expected slowdown).
5. `Index-Guard-Switches.txt` (reject direct indexed draws outside declared view; may omit objects).
6. `Phone-Isolation-Switches.txt` (disable specular fallback) or `Phone-History-Switches.txt` (limit packed reflection history); test separately, not together.

Record identical scenes with each profile; inspect logs for the effective settings, lighting rejection/recording messages, direct indexed draw warnings and failed translation hashes. If an optional pass does not record, its visual result cannot be interpreted as a test of that pass.

## QA limits
Python regression/model/static wiring checks were run in the Linux environment. Rust, C#, Windows SDK and native GPU shader execution were unavailable. No Windows binary was built here; no in-game defect is confirmed fixed. Cross-queue synchronization, descriptor capacity, missing compute shader outputs, correct phone rendering and full ray tracing remain open. Source archive excludes generated Python caches and compiled binaries.
