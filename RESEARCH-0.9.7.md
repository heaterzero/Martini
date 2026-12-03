# Foxhound Unified 0.9.7 — research preview

Source-only successor to 0.9.6. No Windows or GPU execution has been performed. No game data or shader binaries included. Use only with authorized inputs. This build is an experimental candidate, not an established performance improvement.

## Research and actual changes

- Microsoft distinguishes private commitment from physical working set (PROCESS_MEMORY_COUNTERS, PROCESS_MEMORY_COUNTERS_EX). D3D12 residency is separate. The earlier 26.26 GiB peak requires a reduction of more than 2.26 GiB to go below 24 GiB; idle pools alone cannot guarantee that. Once per existing sweep, log process commit and working set, idle snapshot and send pool capacities (unknown if locks busy), live mirror address spans, live staging capacity and spare scratch. These numbers can overlap and are not additive.
- Optional `VICTORY_PRIVATE_TARGET_MB=24576` activates a *soft* pool policy when sampled private commitment reaches 24 GiB and releases it at 23.5 GiB. While active, cap idle snapshot capacity to at most 128 MiB and retired send pool to at most 192 MiB, retaining stricter explicit user limits. Sweep trims existing idle pools via nonblocking mutex acquisition and releases objects outside locks. No GPU waits disabled, no live allocation refused, no pagefile/working-set manipulation. Can worsen allocation churn and stalls. No target by default.
- Foreground refresh worker chunk size independently configurable by `VICTORY_REFRESH_FRONT_CHUNK_SIZE` (1..32, default 32), retaining existing journal checks, updates and synchronization. Smaller chunks may reduce lock hold time but add dispatch overhead. Existing ahead chunk option unchanged.
- Fixed a source-level texture staging hash inconsistency: a partially mapped all-zero read previously set `last.hash` before skipping detile. That could make a subsequent complete identical zero read look uploaded when it was not. Keep old staging and its previous digest instead. Count skipped zero partial reads in memory inventory. This is not a demonstrated fix for black terrain. Optional `VICTORY_TEXTURE_PARTIAL_RETRY_FRAMES` (1..30, default 30) reduces existing partial-read throttle; earlier guard/immutable skips and descriptor scheduling remain unchanged. Increased refresh work can slow streaming. No zero substitute, no barrier bypass.
- Wave64: opt-in existing composition experiment now also attempts deep-skips then early-outs (reverse order), using ordinary emitter and existing host wave checks. Log original lowering result when `VICTORY_WAVE_WHY` is present. No new wave64 emulation, no forced divergent group barrier or approximate lowering. Compiler source fingerprint changes; reprepare once. The two previous failures require actual authorized shader inputs and GPU validation.

## Sources
- https://learn.microsoft.com/en-us/windows/win32/api/psapi/ns-psapi-process_memory_counters_ex
- https://learn.microsoft.com/en-us/windows/win32/direct3d12/residency
- https://learn.microsoft.com/en-us/windows/win32/direct3d12/fence-based-resource-management
- https://developer.nvidia.com/blog/advanced-api-performance-memory-and-resources/
- https://learn.microsoft.com/en-us/windows/win32/direct3d12/user-mode-heap-synchronization
- https://microsoft.github.io/DirectX-Specs/d3d/HLSL_SM_6_6_WaveSize.html
- https://learn.microsoft.com/en-us/windows/win32/direct3dhlsl/groupmemorybarrierwithgroupsync

## Test plan
1. Compile `powershell.exe -NoProfile -ExecutionPolicy Bypass -File .\Build-Unified.ps1 -OpenOutput`. Output `target\unified-0.9.7-research`; launcher file version 0.9.7.0. Back up both old executables and copy both new executables into a separate working installation with required dependencies. Use v0.9.6 baseline switches with shader preparation once and cached prep thereafter; no new experimental options for first baseline.
2. Replay identical route including artifact, same graphics settings and recording/logging. Compare private commit and working set, stalls, FPS, exact present-interval windows and inventory. Test `VICTORY_PRIVATE_TARGET_MB=24576` alone; monitor pool trims and private peak. A 24 GiB target is not a cap. If worse, remove it.
3. Test `VICTORY_REFRESH_FRONT_CHUNK_SIZE=16` alone (ahead size 32). Test ahead 16 separately. Compare severe stalls, p95/p99 windows, longest stall, average FPS. Lower batch size is not assumed faster.
4. Texture: replay beach first with corrected hash, default retry 30. Then independently test `VICTORY_TEXTURE_PARTIAL_RETRY_FRAMES=8`, `VICTORY_TEXTURE_NO_WAIT=0` and `VICTORY_WC_NO_BACK=0`, each with other settings restored. If needed test both correctness switches off. Record camera/location and lighting. A missing descriptor or compute pipeline may also be responsible.
5. Wave64: separate run using `VICTORY_WAVE_THREADED_RETRY=1`, `VICTORY_WAVE_RETRY_ALL_FORMS=1`, `VICTORY_WAVE_COMPOSE_FORMS=1`, `VICTORY_WAVE_LOCAL=idiom`, `VICTORY_WAVE_WHY=1`; reprepare. Send prepare.log and runtime log; search for 6b82bc7d22016cb5 and 6871d6e4b3ac9a10 and WAVE64-RETRY outcomes. Never treat successful compilation as proof of correct rendering. Existing shader fallback behavior otherwise unchanged.

## Validation
- Existing Python algorithm-model suites 0.9.5 and 0.9.6 passed. New Python model tests passed (10,000 randomized pool cases; 2,565 chunk coverage cases; threshold and texture transitions). They are not actual Rust or D3D12 execution.
- Added Rust hysteresis unit test, not run. Windows compiler/Rust toolchain and GPU unavailable in authoring environment. Build, runtime, memory reduction, frame pacing, terrain and shader fixes require local validation.
