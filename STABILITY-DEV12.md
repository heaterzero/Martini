# Wine 0.7.1 — Dev 12: Native Performance Architecture

Baseline: Wine Dev 11 `71c2e5999fe6af72f505d54503bdcf1f746400b0`. This is a source development candidate, not a tested Windows binary. Preserve the same scene, game settings, graphics quality, shaders, RT build flags, frame-generation setting, saves and mods. No FPS gain is claimed until hardware measurements exist.

## Implemented runtime changes

| Path | Change | Default / invariants |
| --- | --- | --- |
| `crates/larp-gpu/src/list.rs`, `host/sendprep.rs` | Up to four host-list references fit inline; the quick weight and queue paths avoid per-title-list allocation in common cases. | On; identical reference order; larger lists spill normally. |
| `host.rs:copy_spans` | Disjoint sorted destination groups skip active heap operations in the fallback planner. | On; overlapping groups still use last-writer-wins sweep. No new dropped bytes. |
| `host.rs:stale_under_flights` | Inline first eight refresh spans, indexed by exact held Arc identity for larger batches. | On; preserves first-seen order, range widening, pending-write checks and finite merge budget. |
| `host.rs:small_send` | Reuse homogeneous upload/readback vector rather than partitioning into newly allocated vectors. | On; mixed batches still use existing stable partition. Readback class is immutable for the shadow. |
| `host/copy_stream.rs` | Optional per-destination coalescing for interleaved, ordered, disjoint uploads (at most eight destinations, at least 16 entries). | OFF; merge only matching source/destination/class with exactly adjacent source AND destination bytes. Never bridge gaps, reorder overlapping writes, or cross a submission boundary. Existing disjoint planner requires immutable staging and nonaliasing destinations. |
| `rt.rs:size_job` | Borrow original geometry descriptors if no stand-in addresses are needed; copy on first substitution otherwise. | On; identical driver inputs, geometry signature, build flags and lifetimes. No refit/compaction policy change. |
| `host.rs:copy_send/copy_line`, `tools/Copy-Plan.mjs` | Diagnostic counters of input/output calls and bytes from successful copy-queue planner batches. | GPU timings only; mutex for coherent batch counters, not across GPU calls. Excludes compute scatter/other paths. Not PCIe bandwidth or GPU execution time. |
| `tools/Benchmark.mjs` | CLI refuses automatic tuning/recommendation without explicit matched settings/route and FG-off attestations and one identified build per group. | On; report metrics remain available. No automatic settings change. Existing profile import still requires same build and one policy difference. |

The grouped-copy experiment can reduce the number of CopyBufferRegion commands, but it may add CPU planning work. Its new Rust test expects 16 calls to become 2 in a constructed disjoint two-destination case. This is a test expectation, not a measured game result. Overlapping uploads retain existing semantics. `Copy-Plan` may report more output calls than inputs because an overwritten upload can split into multiple surviving ranges. Byte reductions represent planner-level overwritten ranges, not measured bandwidth or a new saving uniquely attributable to Dev 12.

## Run ordinary candidate first

Extract this kit separately; run `Start-Wine.cmd`. Use a copied save, Series S profile if that is the baseline, fixed output and internal resolution, texture and shadow settings, upscaler, frame cap, driver, no mods initially, frame generation off, adaptive texture quality off and matching other experimental policies. Do not overwrite another build. Follow Dev 11's PGO workflow only after the normal candidate compiles and passes tests. Profiles from Dev 11 cannot be reused for Dev 12 because the commit changes.

To compare the optional grouped-copy path, close all Wine launcher/game processes. From the extracted kit (PowerShell):

```powershell
$env:LARP_DEV12_INTERLEAVED_COPIES = '0'
.\Capture.cmd
$env:LARP_DEV12_INTERLEAVED_COPIES = '1'
.\Capture.cmd
Remove-Item Env:\LARP_DEV12_INTERLEAVED_COPIES -ErrorAction SilentlyContinue
```

The variable is read once in each runtime process; the existing launcher passes unknown `LARP_` variables through. No global environment or graphics setting is changed. Repeat separately with the same route and quality. Enable the existing Advanced GPU timings option for diagnostic runs. From `Source`:

```powershell
node .\tools\Copy-Plan.mjs 'D:\captures\launcher.log' 100 15000
node .\tools\Shader-Hotspots.mjs 'D:\captures\launcher.log' 100 15000
```

Replace the path and line numbers with one actual gameplay session. The analyzer weights totals by the number of frames in the reported nonempty windows. Do not compare different portions of a route or treat missing windows as zero. GPU timing and logging add overhead, so use matching instrumentation for diagnostics and separate runs with GPU timings off for release comparisons. For matched benchmark runs use `Benchmark.cmd`, updated manifest fields `matchedSettingsVerified`, `frameGenerationDisabled`, and `visualQualityVerified` (true only after checking). Run at least three warmed 120-second repeats, alternate order, use a second route. Record shader cache warm/cold state separately. Compare FPS, mean of slowest 1% inverted to FPS, p99, hitch rate at same threshold, dropped draws, pressure and minimum VRAM headroom. Note that window totals may not include the entire route; check coverage. The PGO workflow is inherited, not newly trained. No claim that enabling copy grouping is faster until measured.

## Research audit and decisions

The completed research provides a useful backlog, but its suggestions are not all new or safe for this compatibility layer. The source already has incremental root argument caching (`draw.rs:Sent`), heap/root/PSO invalidation on binding changes, descriptor versioning, per-list reuse, write-watch and feed/coalescing/overlap logic (`heapfeed.rs`, `host/copy_stream.rs`), persistent staging, opt-in mapped GPU upload paths (`heapfeed/direct.rs`, `bufobj`), copy/graphics/compute fences, submission splitting (`host/sendprep.rs`), scratch lifetimes, DXR update/compaction checks, and PGO build support. The Dev 11 TLAS size cache and shader hotspot analysis remain intact. RTX 5060 is Blackwell, not Ada. GPU upload heaps are GPU-local CPU-visible allocations where supported, not simply a larger CPU staging heap; require the device's actual OPTIONS16 capability and budget. Do not impose an arbitrary 7 GB cap on an 8 GB adapter. Whole-frame CPU or GPU utilization alone is insufficient to establish a critical path. A resource can legitimately be written multiple times in one frame. The benchmark's 1% low is not p99 inverted; they are distinct metrics.

| Research system | Dev 12 implementation | Remaining work / blocker |
| --- | --- | --- |
| A CPU command optimization | Inline host-list refs, refresh span indexing, homogeneous batch allocation removal. | Root/descriptor caching already implemented; more translation reuse needs command/resource generation trace and proof of dependency equivalence. |
| B Memory transfers | Disjoint fallback fast path, opt-in adjacent interleaved copy coalescing, counters. | Measure actual copy calls/bytes, queue waits and direct mapped heap capability; no new dirty tracking or forced VRAM policy. |
| C GPU shaders | Existing hotspot analyzer retained; no speculative shader edits. | PIX/Nsight capture needed for actual hot shader IR, register pressure, execution coherence, water and foliage. SER needs correct inline ray-query translator support and runtime/DXC capability. |
| D Scheduling | Less CPU planning work; fewer copy commands possible in grouped mode. | No barrier/fence elimination or new queue assignments. Only remove/overlap operations with proven dependency closure; compare PIX timelines and verify aliasing and GPU write ordering. |
| E Ray tracing | Copy-on-write geometry preparation; prior size cache unchanged. | Capture RT build/traversal cost; do not skip rebuilds merely on geometry count or transform ID. Need full content/generation proof and matching build/update/scratch/compaction rules. |
| F Intelligent performance | Copy-plan analysis and stricter benchmark acceptance. | Existing adviser and PGO retained; no trained executable or automatic worker/quality adjustments. Use measured critical path and rollback to Dev 11 if any regression. |

Microsoft documents root binding lifetime/invalidation, independent descriptor heap versioning, and UAV/aliasing barrier requirements. NVIDIA advises profiling queue overlap and descriptor CPU overhead, not deleting synchronization blindly. Microsoft documents that DXR prebuild reads CPU descriptors and GPU address nullness, not their contents. Rust PGO requires compatible compiler/profile data and representative training. References (retrieved for implementation audit):

- https://learn.microsoft.com/en-us/windows/win32/direct3d12/advanced-use-of-descriptor-tables
- https://learn.microsoft.com/en-us/windows/win32/direct3d12/using-resource-barriers-to-synchronize-resource-states-in-direct3d-12
- https://developer.nvidia.com/blog/advanced-api-performance-cpus/
- https://developer.nvidia.com/blog/advanced-api-performance-async-compute-and-overlap/
- https://learn.microsoft.com/en-us/windows/win32/api/d3d12/nf-d3d12-id3d12device5-getraytracingaccelerationstructureprebuildinfo
- https://devblogs.microsoft.com/directx/preview-agility-sdk-1-710-0/
- https://doc.rust-lang.org/rustc/profile-guided-optimization.html
- https://www.nvidia.com/en-us/geforce/graphics-cards/50-series/rtx-5060-family/

## Verification and release gates

129 Node tests and 23 Python tests passed locally (Node 22 with experimental TypeScript stripping and available TypeScript dependency; the normal project calls for Node 24). Native Rust tests were added but not run: no rustc/cargo or Windows D3D12 SDK in this environment. Neither Windows release compilation nor GPU execution was tested. No trained PGO, visual match, hardware performance, stability or mod compatibility claim. The new grouped copy policy is experimental and OFF. Before promotion, run the existing full Windows checks, debug-layer validation, matched city/night/highway scenes, readback and aliasing edge cases, long VRAM stress, mod/saves tests and repeated measurements. Revert the candidate or disable the grouped policy for any new artifact, crash or regression. Dev 11 remains the baseline.
