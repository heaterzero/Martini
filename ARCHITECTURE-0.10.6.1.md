# Foxhound Unified 0.10.6.1 — architecture backport candidate

Source-only derivative of the supplied 0.10.6 archive. This candidate changes generic renderer bookkeeping and the build system only. It does not include title assets or new title-specific patches. Original configuration and runtime switch defaults are preserved; the launcher writes a separate `launcher-0.10.6.1.ini` and migrates selected paths/profile from 0.10.6 if present. Existing caches and data directories are otherwise unchanged, so back them up before comparative tests. Close the original launcher before opening this build.

## Changes
- `host.rs`: remember a GPU write even when no refresh preceded it. Subsequent refreshes of that resource must not be hoisted before the write. Filter empty/uninitialized spans. Added native regression test for write-before-refresh, normal refresh-before-write, write-only, empty range, and refresh-only sequences.
- `shader_cache.rs`: encode absence vs empty settings separately. Added native test for distinct cache keys. Existing shader translations may need rebuilding; this is expected. Compare warm-cache runs, not first starts.
- `Build-Unified.ps1`: optional `-ArchitectureTests` runs the two native test groups before packaging; optional `-CpuTarget x86-64` uses a generic compiler target. Default remains x86-64-v3. Generic target does not remove the renderer's existing runtime AVX2 requirement or other feature requirements. No CPU/GPU capability bypass.
- Renderer and launcher identify as 0.10.6.1. Output directory is separate from original 0.10.6.
- Portable log analysis scripts and five utility tests from the 0.10.8 work. Three existing test modules updated only for new version/output labels.
- Existing allocation optimization in 0.10.6 is already present and not duplicated. Worker scheduling, readback policy, descriptors and shader lowering are unchanged.

## Windows build
Extract into a short directory, e.g. `C:\fh1061`, then in PowerShell:

```powershell
cd C:\fh1061
powershell.exe -NoProfile -ExecutionPolicy Bypass -File .\Build-Unified.ps1 -ArchitectureTests -OpenOutput
```

For generic compiler target, add `-CpuTarget x86-64`. Requirements remain the existing Rust toolchain, MSVC and Windows SDK. The optional `-ShaderTests` can be added separately. Launch `target\unified-0.10.6.1-architecture\Foxhound-Combined.exe` only after the build succeeds. Do not overwrite the original installation.

## Historical comparison
The supplied 0.9.3 log dated Dec 1 17:38 and 0.10.6 log dated Dec 2 14:44 were analyzed over seconds 180–480 relative to each first FPS sample. These are different workloads, not a controlled benchmark. 0.9.3 vs 0.10.6: median interval FPS 18.9 vs 18.3; median prepare time 41.4 vs 50.2 ms; translated calls/frame 30,584.5 vs 62,994; GPU busy estimate 82% vs 80%. Counts and workloads may differ. Readback counter missing from older log, not zero. Earlier scheduling source has the same 8-worker default and zero quantum; later smart yield affects nonzero quantum only. No evidence yet that replacing the scheduling implementation would recover FPS. Do not enable synchronization shortcuts by default.

Use matched, authorized graphics workloads and identical settings; collect warm-cache repeated runs. The scripts accept explicit elapsed windows:

```powershell
python .\scripts\compare_runs.py baseline.log candidate.log --baseline-start 180 --baseline-end 480 --candidate-start 180 --candidate-end 480
python .\scripts\profile_hotspots.py candidate.log --start 180 --end 480
```

Interval statistics do not measure true 1% lows. Compare visually and use per-frame instrumentation before claiming a speedup.

## Validation and limitations
58 Python tests passed in the provided Linux environment; several are static source checks, not runtime GPU tests. Existing faultbook utility emitted an unclosed-file ResourceWarning. Native Rust and C# tests/builds could not be run because the required Rust/Windows toolchains were not available. No GPU validation or FPS gain has been established. This is a correctness-oriented foundation, not the full architectural overhaul. No changes to proprietary assets or title-specific settings were made.
