# Foxhound Unified 0.9.3 — scheduling and compatibility preview

Base: complete 0.9.2 performance source archive. No game assets or compiled executables included. This is an incremental preview, not a complete solution to the four requested renderer problems. Keep your 0.9.2 installation and back up saves.

## Build

Extract into a new folder. From that folder run:

```
powershell.exe -NoProfile -ExecutionPolicy Bypass -File .\Build-Unified.ps1
```

The build outputs `target\unified-0.9.3-scheduling`. Copy `Foxhound-Combined.exe` and `victory-combined.exe` to a separate copy of the working runtime installation, retaining its DLLs. Launcher settings are isolated in `launcher-0.9.3.ini`, with only path/profile/shortcut settings imported from 0.9.2 when present. Game saves and shader caches are still shared. The shader source fingerprint changes in this revision; allow preparation to finish, and compare warmed sessions, not the first launch.

## Changes

- `host.rs`: collect only wanted fetch-piece keys from the existing flags iterator, preserving sorted deduplication and the OR-across-ranges behavior. Avoid building useless earlier-fetch coverage maps on the separate copy queue, which cannot establish coverage for later drawing flights (its ahead value is zero). Reuse the temporary address vector across runs within a landing job. **No GPU transfer, dirty check, merge, or fence is omitted by these changes.** These reduce CPU overhead; they do not yet reduce the volume of necessary GPU readbacks. Existing `LAND_SKIP` remains off; the latest log sample reports zero duplicate and previously fetched bytes.
- `list/thin.rs`: add optional bounded FIFO worker turns (`VICTORY_THIN_QUANTUM`, 0 = original drain-all, 1–64 = chunks per turn). A recording remains scheduled while requeued, with a single worker translating it at once. Queue order within each recording and submit/fence ordering stay intact. Default 0; try 2 separately. Existing `THIN_THREADS` remains adjustable; do not assume more is faster. A real Rust test exercises quantum 1 and ordered multiple-chunk completion using the existing single-worker fixture.
- `draw.rs`: include CPU-evaluable root-constant descriptor indices when checking whether a table requires a snapshot into dynamic slots. Previously only static resource offsets were checked. Use the same wrapping byte arithmetic for both the check and the remap. If a required fresh span exceeds the supported size or title range, signal draw refusal rather than silently use the original table. This is a **limited root-table remap fix** using the existing dynamic allocator; not arbitrary GPU-computed bindless index remapping. It may render previously incorrect/missing descriptors correctly or drop unrepresentable draws. A Rust test covers the shared arithmetic including wraparound.
- `descriptor/host.rs`: log requested and usable title slots, dynamic capacity, null slot and omitted count explicitly, plus rate-limited cumulative CPU out-of-range mirror attempts. These are not measurements of all shader accesses. Physical host heap capacity and shader clamps remain unchanged.
- `victory-shader/src/emit/mod.rs`: opt-in `VICTORY_WAVE_THREADED_RETRY=1` retries the existing full lowering sequence after constant-edge threading on wave64 compute programs on 32-lane hardware; one extra pass only. Previously this path used only the base emitter. This honors existing wave policies (including approximation if allowed); test with `VICTORY_WAVE_LOCAL=idiom` to refuse approximate half-wave lowering. It does not guarantee any particular unsupported shader translates or executes correctly. Do not force 64-lane execution or remove bounds checks. Default off. Shader cache key includes the switch and changed source hash.
- Launcher: bump file version, isolate settings, log the quantum switch, avoid rebuilding shaders for the runtime-only thread/quantum switches. Preserve all 0.9.1 Recovery safeguards, including BAR and FIFO streaming off, 12 GiB planning ceiling for 16 GiB cards, all-detail textures, DLSS/FG off.

## A/B test

Use Recovery, Release, full logging, 1080p, 12 GiB budget, same route, warmed caches and no frame generation. First compare the new baseline (Further switches empty) to 0.9.2 Recovery with the same settings. Then set only:

```
VICTORY_THIN_QUANTUM=2
```

Repeat the route. Set to 0 to restore old worker drain policy. If it helps, separately try `VICTORY_THIN_THREADS=6` (instead of 8), not simultaneously with other changes. Thread settings are hypotheses, not verified recommendations.

Separate shader experiment (not a performance baseline):

```
VICTORY_WAVE_THREADED_RETRY=1
VICTORY_WAVE_LOCAL=idiom
VICTORY_WAVE_WHY=1
```

This changes shader compilation policy and triggers cache preparation. Compare the remaining failed shader hashes and graphical correctness. Remove the switches if compilation, rendering or stability regresses. No actual game shader binary is included in this archive.

## Evidence and limitations

Latest v0.9.2 representative diagnostic interval: 42.6 ms preparing, 23.1 ms landing, 9.58 ms descriptor synchronization, 39.2 MiB changed readback pages per frame, 29,454 translated calls (240.9 ms aggregate across workers), 0.0 MiB duplicate or previously fetched pieces. These timings overlap. A full bindless remapper must coordinate GPU-visible index indirection, descriptor lifetime and fence retirement with shader lowering; it is not safe to raise the host limit or modulo-map indices. Larger readback reductions require proving CPU visibility, aliasing and synchronization semantics; none are assumed here. The two observed wave64 compute failures (6b82bc7d22016cb5 and 6871d6e4b3ac9a10) remain unverified. No Windows compiler/Rust toolchain or D3D12 hardware is available here. Rust tests are added/updated but not run. No speedup, shader success or Windows compilation is claimed.
