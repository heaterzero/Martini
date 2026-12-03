# Foxhound Unified 0.9.1 — recovery source preview

This is a corrective source revision of the supplied 0.9.0 archive, not a compiled or validated Windows release. It contains no game files. Keep the working installation and save-data backups. The earlier UNIFIED-PREVIEW.md describes 0.9.0, not the current behavior.

## Build and launch

1. Extract into a new folder. Open PowerShell in that extracted folder.
2. With Rustup, MSVC C++ Build Tools and Windows SDK already installed, run `powershell.exe -NoProfile -ExecutionPolicy Bypass -File .\Build-Unified.ps1`.
3. After a successful build, copy both executables from `target\unified-0.9.1-recovery` into a separate copy of the working launcher installation, retaining its required DLLs. Do not mix the new launcher with the old renderer or use an old diagnostics executable to test this revision.
4. Launch the new Foxhound-Combined.exe. Select Recovery (recommended first test), keep Further switches empty, choose Release build. Recovery forces Series S, title default frame rate, DLSS and frame generation off, all texture levels, conservative texture synchronization, no WC_NO_BACK, original lighting defaults, full info logs. It also overrides the relevant manual switches. The displayed graphics selections can differ from the actual forced recovery settings; the effective environment in the log is authoritative.
5. New settings file: `%LOCALAPPDATA%\foxhound\launcher-0.9.1.ini`. The old launcher.ini is untouched; only game/SDK/cache paths, selected numbered save profile and shortcut status are imported. Shared game data and caches are NOT isolated, and manually customized data directories are NOT migrated. Back up saves and don't run launchers concurrently. Logs stay in `%LOCALAPPDATA%\foxhound\logs`.
6. Record a comparable drive with frame generation off; compare fresh logs. Once Recovery works, use Foxhound comparison preset with all detail, DLSS off and FG off. Then try Combined without changing other options. Do not test all variables at once. Rebuild may trigger shader preparation; do not delete caches.

## Changes

- New recovery preset and settings migration; dangerous BAR/WC_BAR and oldest-first flags disabled at the launcher and/or runtime, even with manual overrides. No attempt to port the AMD driver.
- On detected NVIDIA cards with >=6 GiB, clamp explicit/auto planning ceiling below reported capacity. Recovery on 15+ GiB cards starts at <=12288 MiB. Runtime takes the smaller of configured ceiling and WDDM local budget minus up to 2 GiB (12.5%) when an upscaling or FG SDK is requested. This is a planning ceiling, not a hard residency cap, and not a guarantee of actual available VRAM.
- Track dedicated address-copy allocation reservations atomically; rollback failed allocations and release charges on final shadow drop. Still maintains existing CPU/GPU copy semantics. This is not a full deduplication or memory-leak fix.
- Restore weighted DirectStorage scheduling. If a preferred request cannot fit staging, permit a zero-staging read at the head of a different lane; no other compressed request consumes space reserved for the blocked request. Keep per-lane FIFO, running sequences and status completion behavior. Global oldest-first experiment removed. New regression test covers blocked compressed lane and raw bypass; existing priority/status tests retained.
- Latch DLSS status 39 (out of VRAM). Failed evaluations do not tag their inputs for FG. Sample real DXGI memory usage every 30 presents and request DLSS FG off for remainder of session after 95% budget pressure or DLSS OOM, without requesting retention on that transition. SDK may reject the options; logs report result. No promise that SDK frees memory immediately. FSR FG is disabled by Recovery, but does not have an equivalent independent runtime pressure guard.
- Native FidelityFX dispatch fallback on later frames only if the original context is not clamped and exact shipping 1280x720 -> 1920x1080 sizes match. Reset temporal history during fallback. The failed deferred frame itself cannot be repaired by this patch; arbitrary DLSS render/output sizes cannot safely use the shipping FSR tables. For other dimensions restart in Recovery mode.
- Recovery disables inherited risky non-waiting texture refresh and WC no-back shortcuts. Original texture recheck logic stays enabled. May reduce throughput in exchange for correctness. Disables Mandy exposure/reflection changes for baseline diagnosis, not an actual bloom/shader correction.
- Runtime-only BAR/streaming/texture sync flags excluded from shader preparation fingerprint.

## Not completed / limitations

- Full descriptor heap remapping across NVIDIA's supported shader-visible heap limit (cannot safely raise 1,000,000 constant).
- Unsupported shader translation, wave64 lowering, and missing D3D12.X pipeline methods.
- Same-frame universal fallback upscaler at arbitrary dimensions, and actual DLSS resource reclamation after OOM.
- Full memory-copy deduplication, verified texture coherency, real bloom/exposure correction, ReVIctory software page table, safe CPU-write-only GPU upload path.
- Windows compile/link, Rust unit tests, C# runtime tests, gameplay and performance tests were NOT run in the authoring environment; no Rust/MSVC/C# compilers available. Source review and archive integrity checks only. No FPS gains promised. Use the new logs and a controlled A/B test before any further changes.
