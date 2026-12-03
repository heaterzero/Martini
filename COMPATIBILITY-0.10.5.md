# Foxhound Unified 0.10.5 — compatibility preview

Base: 0.10.4 recovery source. This is a diagnostic and correctness revision, not a verified graphical fix. No game assets or compiled executables are included.

## Changes

- Descriptor tables: static spans outside guest bounds are routed to the checked snapshot path. Unaligned view tables and invalid fresh spans are refused instead of falling through to a resident binding. Validate the entire final descriptor record against integer overflow. The optional `VICTORY_DESCRIPTOR_SAFE_HASH=1` uses checked title-memory reads for the snapshot hash; unreadable records refuse the draw. The guarded profile also enables existing root-index remapping. This does not implement arbitrary shader-computed bindless descriptor virtualization, solve all unaligned buffer backing cases, or guarantee the identity of every resource. Refusing draws can introduce missing geometry; guarded hashing can increase CPU cost.
- Reflection history: `VICTORY_REFLECT_MAX` is an optional positive absolute luminance ceiling (renderer units, 0 disables). It acts on the existing packed R9G9B9E5 history UAV, independently of shared radiance, without sampling depth. The existing format/view checks remain. Packing quantization may exceed the requested ceiling by a fraction of a shared-exponent step. This is a global reflection diagnostic, not phone-specific emissive reconstruction. It cannot restore missing phone texture content and may darken other reflections.
- Wave64: `VICTORY_WAVE_DEEP_THREAD=1` tries deep skip removal followed by existing constant-edge threading and the base emitter, with fresh structure, IO and resource analyses. The retry does not introduce a new general cross-wave algorithm. A failed final threaded attempt reports its error but returns the original error. The new option participates in both shader cache fingerprint and launcher preparation stamp. The 26 previously failing shaders are not proven fixed.
- BVH: `VICTORY_BVH_PREFLIGHT=1` with builder/resolve disabled attempts creation of observed builder pipeline objects and reports ready/missing hashes. It does not run builder dispatches. The list is copied before compilation, so the builder mutex is not held during PSO creation. This may cause CPU stalls while compiling. Only observed pipelines are counted; successful PSO creation does not validate BVH sizes, memory addressing, output, synchronization, or ray traversal. Full ray tracing remains disabled by default and unsupported as a verified feature.

## Test procedure

Build on Windows: `powershell.exe -NoProfile -ExecutionPolicy Bypass -File .\Build-Unified.ps1 -OpenOutput`. Add `-ShaderTests` to run native translator library and lighting shader creation tests before build. Verify launcher version 0.10.5.0 and the runtime marker `foxhound renderer 0.10.5.0`; use both new executables.

Start with Rendering-Baseline-Switches.txt. Use the same scene, console and lighting settings; keep the 0.10.4 backup. Then test each profile independently:

| Profile | Difference from baseline |
| --- | --- |
| Phone-Absolute-Switches.txt | REFLECT_MAX=0.25 |
| Descriptor-Guarded-Switches.txt | ROOT_INDEX_REMAP=1, DESCRIPTOR_SAFE_HASH=1 |
| Wave-Exact-Retry-Switches.txt | WAVE_DEEP_THREAD=1 |
| BVH-Preflight-Switches.txt | BVH_PREFLIGHT=1; builder and resolve remain off |

Allow shader preparation to finish after changing translation options. Compare the phone screen, reflection brightness, missing or stretched geometry, shader error hashes, and preflight counts. Do not merge profiles until their effects are measured. Existing lighting and geometry isolation profiles remain available.

## QA scope

50 Python unittest model/source-integration checks passed, including 20,000 descriptor range model samples and 10,000 packed-reflection model samples. These checks do not execute the production Rust/HLSL/C# on Windows. One inherited ResourceWarning in faultbook.py was emitted, with no failing tests. Rust/C# compiler and D3D12 GPU validation unavailable in the packaging environment; new native helper and parser tests are included in Build-Unified.ps1. The optional shader creation test covers the new reflection PSO on Windows. Do not treat this preview as a release validated on actual hardware.
