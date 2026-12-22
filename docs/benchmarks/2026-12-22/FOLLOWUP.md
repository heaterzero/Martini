# Follow-up hardware investigations — Dec 22, 2026

This is a follow-up to the [test evidence index](README.md), not an additional release or production change. Exact retained private runtime source: local SHA 95ee8d8a1ed6671c556e1d66a95bb98bad454649, build 95ee8d8a1ed6-20261222195634. Public baseline remains [10058174](https://github.com/heaterzero/Martini/commit/10058174c23aa4ac98884630b6580af5f9d35b33). The new observations use separately isolated synthetic hardware/scheduler fixtures; they are not the title workload, whole-frame timings, or FPS claims. No changes were accepted into the current private review, and no live game/install/save/cache was modified.

Hardware: RTX 5060 Ti 16 GB, NVIDIA driver 621.47, Windows, pinned official Agility 1.620.2 for the relevant GPU experiments. Timings below in milliseconds. Nearest-rank p99 equals the largest observation for n<100; these are descriptive empirical tails, not population estimates.

## 1. Explicit pipeline-state database (PSDB): replicated cold mechanism

Physical device reports explicit PSDB feature support, Device16 and device-statistics interfaces, and a matching driver-specific shader-cache ABI. Official SODB API and installed NVIDIA compiler created usable synthetic compute PSOs; no default database registration or global shader/driver-cache flushing. Three independent sets of 12 distinct locally generated synthetic DXIL compute pipelines. Each pair used the same DXIL; first explicit before legacy in sets 1 and 3, reversed in set 2. **12/12 legacy total cache misses vs 0/12 explicit PSDB/total/unknown misses in each set**, actual counters, not inferred from cache files. All 72 dispatches and 4,608 output dwords matched.

| Metric per pipeline, n=36 each | Legacy p50 / p95 / p99=max | Explicit PSDB p50 / p95 / p99=max |
|---|---:|---:|
| Creation | 6.60735 / 11.4695 / 12.8111 | 0.29085 / 0.3758 / 0.3908 |
| First use including actual dispatch/fence/readback | 7.7654 / 13.7468 / 15.9482 | 1.03165 / 2.7760 / 2.8253 |

Process setup plus 12 PSOs/dispatches total, legacy→explicit: 345.093→276.939; 333.245→210.797; 301.171→293.405. Legacy totals include saving generated blobs. SODB + offline compiler separately cost 411.3398, 391.1335 and 391.0606 ms (compiler approximately 340–367 ms plus SODB overhead). Earlier warm creation comparison .2781→.2174ms median, much smaller than the cold improvement. Therefore compiling a fresh database every launch is not justified by this tiny workload; use of a reusable cache needs actual amortization, safe driver/ABI compatibility and invalidation. Prior pilot also proved exact output parity but remained synthetic compute only.

**Decision:** research option only. Existing retained warm PSO objects and legacy per-pipeline blob behavior remain. Before considering an opt-in implementation, validate representative graphics and RT state objects, cold/warm/invalid database scenarios, actual cache counters, exact output, preparation and storage costs, startup/critical-path p95. Do not silently equate a driver cache hit with an explicit PSDB hit. No game or graphics/RT pipeline replay performed.

## 2. Residency dependency scope: unrelated artificial wait

Actual physical D3D12 copy/graphics queues, buffer and texture readbacks, real fences, but controlled **artificial** readiness delays of 0/5/15ms, not actual MakeResident or paging latency. Compare existing global-style wait with a constrained test candidate that bypasses only a proved-unrelated texture readiness wait for independent buffer copy; actual texture, unknown operands, pending buffer and tile dependency still require their original waits. 30 paired rounds per delay, 5 each of three negative controls; 195/195 rounds passed (799,500 exact readback bytes, zero debug/device errors).

| Artificial hold | Copy p50/p95/max old→candidate | Graphics p50 old→candidate | Candidate copy before texture signal |
|---|---|---|---|
| 0ms | 1.594/1.797/1.918 → 1.599/1.980/2.124 | 2.176→2.211 | 0/30 |
| 5ms | 5.735/5.865/5.930 → 1.590/2.054/2.102 | 6.365→6.048 | 30/30 |
| 15ms | 15.818/16.584/16.746 → 1.564/1.746/1.801 | 16.615→16.310 | 30/30 |

Unknown operand proof 15.731/16.033/16.033, pending used buffer 15.613/15.829/15.829, explicit tile dependency 15.820/15.913/15.913 (p50/p95/max); none completed before actual contract in any control (0/5 each). Texture still cannot finish early. Zero-delay tail is slightly worse. This establishes the mechanics of excluding a demonstrably unrelated artificial wait, not how frequently opportunity exists in real runtime. Capture exact real wait key/queue/fence and actual buffer-only eligibility first; unknown/invalid proof must retain conservative gate. No real paging, deliberate VRAM pressure or title optimization was tested.

A separate deterministic fake budget-notification provider modeled a 1s background poll and demand wakes. Five artificial changes had delays 450/225/400/unobserved/250ms under polling+demand; an **assumed** 3ms notification observed all five after 3ms. This is not measured DXGI event latency. Notification could wake existing policy to re-query, with unregister/fallback if implemented; no actual notification registration, eviction, quality reduction or guard relaxation. Events may coalesce.

## 3. Direct owned-buffer file read: component and valid mip lifecycle

First isolated fixture: actual Windows seek_read from new deterministic ~16MiB file, warm cached file, scratch-copy or direct held ordinary destination, same staging charge. 4 fresh processes, 40 warm alternating pairs per size, six sizes; excluded first two pairs per process. No OS cache flushing, no disk-cold claim. All source/tail bytes, terminal status, pending-before-completion and tracking cleanup checked. Direct avoids one N-byte scratch copy, not proven peak-RAM/read-throughput improvement.

| Bytes | Scratch p50/p95/max | Direct p50/p95/max | Paired wins |
|---|---|---|---:|
| 4096 | .00620/.01150/.01490 | .00590/.01140/.01520 |24/40|
| 262144 | .02400/.03400/.03830 | .01790/.02140/.02350 |39/40|
| 1048576 | .07645/.09280/.12570 | .05240/.06760/.07230 |35/40|
| 4194304 | .58090/.73000/.77980 | .48350/.59010/.71740 |32/40|
| 8388608 | 1.21940/1.54310/1.80030 | .97730/1.29240/1.33950 |40/40|
| 16777216 | 3.92130/4.25700/4.39790 | 1.73915/1.90210/1.93880 |40/40|

Failure case with synthetic cached-length mismatch beyond actual EOF shows why this is not a drop-in change: both report terminal EOF and drop registry, but original leaves private memory unchanged while direct writes actual prefix before failure. Production locks out file writers, but device/I/O failures can still give partial output.

Follow-up exercised real HLE scheduler/charge, legitimate private mip buffer, actual detile/publication and fenced texture readback with a valid synthetic 64×64 RGBA8 (16KiB) image. **72 successful and 72 failed cases in three independent processes**, exact success CPU/GPU image bytes and failed status/returned staging/empty pending operations/no published texture/CPU image. Failure direct prefix semantics remain distinct; no proof of exclusive ownership for every possible title request. No previous-valid texture growth retention, split/overlap, or release-before-completion checked in this specific fixture.

| 16KiB, 33 matched pairs excluding initial device pair | Scratch p50/p95/max | Direct p50/p95/max | Paired wins |
|---|---:|---:|---:|
| Successful run_job/landing | .0898/.1026/.1029 | .0897/.1049/.1185 |20/33|
| Successful through full GPU readback | .3662/.7127/.7777 | .3594/.6652/.6865 |16/33|
| Failed run_job | .0199/.0249/.0348 | .0200/.0262/.0300 |15/33|
| Failed total | .0201/.0251/.0350 | .0202/.0263/.0302 |15/33|

**Decision:** no integration. Large warm buffer synthetic savings show an opportunity; actual matched valid-mip result is effectively tied and safety proof is incomplete. Require exclusive destination ownership, all failure/overlap/cancel/growth cases, realistic eligible request size/frequency and complete streaming→GPU result first. Keep small/failure paths conservative. No arbitrary adaptive worker/budget/quality change.

## 4. Legal DXR BLAS in-place update (refit) vs full rebuild

Physical standalone simple dynamic geometry. Debug smoke and 124 normal timed dispatches, 5,079,040 exact ray results; per-triangle shift toggles expected hits, so stale geometry cannot pass. Both arms fixed topology with ALLOW_UPDATE + PREFER_FAST_TRACE, source/destination same on update, independent scratch sized for maximum build/update, actual UAV barriers. TLAS rebuilt in both, no compaction. First build and 30 subsequent runs per arm per size, ordered groups rather than paired AB/BA; compare distributions as scoped observations.

| Triangles / instances / rays | BLAS p50 rebuild→update | Traversal p50 rebuild→update | Record-to-fence p50/p95/max rebuild→update |
|---|---:|---:|---|
|128 / 32 / 16,384| .07496→.02728 | .003840→.003856 | .2168/.2223/.2374 → .16695/.1922/.1948 |
|4096 / 64 / 65,536| .131024→.053504 | .009360→.009264 | .2873/.3157/.3239 → .2029/.2235/.2294 |

Large CPU vertex upload .0213ms median both arms, measured separately. No traversal deterioration observed for toy geometry; large deformation can worsen acceleration-structure quality. Existing 95ee8d8 runtime already respects title-authorized update compatibility and guarded vendor behavior; do not force refit, change build flags or disable compaction/barriers based on this probe. Actual title update frequency, deformation and trace/build cost unknown.

## 5. Direct GPU_UPLOAD vs staged transfer

Actual OPTIONS16 support confirmed; CPU mapped VRAM writes and typed compute output, no CPU read of write-combined upload. Sequential memcpy+sfence, staged mode uses real copy queue and direct queue Wait. Fenced before reuse; separate exact parity readback excluded from timed completion. Debug smoke passed, 90 alternating pairs, 180 timed samples, all outputs exact. Direct uses n local mapped bytes; staged uses n local DEFAULT + n system UPLOAD bytes (shared output/readback excluded); sets allocated simultaneously, so no per-path peak-VRAM attribution.

| Size | CPU write p50 staged→direct | Total p50/p95/max staged→direct | Wins |
|---|---:|---|---:|
|4KiB|.0001→.0001|.1124/.1154/.1202 → .0748/.0923/.1324|29/30|
|64KiB|.0009→.0044|.12235/.1363/.1645 → .08130/.1114/.1127|30/30|
|1MiB|.0145→.09585|.23305/.2502/.2818 → .17865/.2082/.2308|30/30|

4KiB p99/worst slightly worse, and 1MiB CPU write takes 6.6× as long direct. No meaningful compute execution gain; transfer+fence latency changes. Serialized micro-submissions don't establish game feed throughput with overlapping copy and graphics or CPU contention. Existing 95ee8d8 opt2 final GPU acceptance includes **10 production heapfeed::direct guard tests passed**; these CPU guards alone do not run the physical transfer, and physical fixture does not exercise production guard logic. Existing direct GPU upload is guarded opt-in (LARP_HEAP_DIRECT), not a newly accepted path. Keep off by default until cut/fence/overlap and matched gameplay validate safety and end-to-end benefit.

## Decision and next gate

No production change, default flag change, cache registration, executable publication, or game FPS claim. Distinguish existing opt-in direct upload, existing title-authorized DXR update behavior, and actual new research hypotheses (explicit PSDB, dependency-specific residency, owned file read). Measured sub20ms synthetic hot path is not an automatic adaptation policy. Preserve budget/quality/fence/dependency invariants; use measured workload eligibility and p95/p99 tails before an opt-in trial. Verified game-route/native frame and visual-quality testing remains outstanding.

## Primary resources

- [Microsoft Explicit PSDB specification](https://microsoft.github.io/DirectX-Specs/d3d/ExplicitPSDBs.html)
- [Microsoft State Object Database specification](https://microsoft.github.io/DirectX-Specs/d3d/StateObjectDatabase.html)
- [Microsoft Shader Compiler Plugin specification](https://microsoft.github.io/DirectX-Specs/d3d/ShaderCompilerPlugin.html)
- [Microsoft D3D12 device cache statistics](https://microsoft.github.io/DirectX-Specs/d3d/D3D12DeviceCacheStatistics.html)
- [Microsoft DXGI budget-change notification](https://learn.microsoft.com/en-us/windows/win32/api/dxgi1_4/nf-dxgi1_4-idxgiadapter3-registervideomemorybudgetchangenotificationevent)
- [Microsoft D3D12 residency](https://learn.microsoft.com/en-us/windows/win32/direct3d12/residency)
- [Microsoft DXR specification](https://microsoft.github.io/DirectX-Specs/d3d/Raytracing.html)
- [Microsoft D3D12 hardware feature support](https://learn.microsoft.com/en-us/windows/win32/api/d3d12/ns-d3d12-d3d12_feature_data_d3d12_options16)
- [AMD GPUOpen GPU upload heaps](https://gpuopen.com/learn/using-d3d12-heap-type-gpu-upload/)

These documents support API requirements and measurement methodology, not the numerical experiment results. No private paths, raw cache databases, executable payloads, title assets, third-party source, or device identifiers are included.


## 6. Final repository review and graphics PSDB replication

Additional results from the same retained private source 95ee8d8a1ed6671c556e1d66a95bb98bad454649. The public default remains 10058174. No new production candidate was accepted and none of these findings changes the shipped private executable or existing defaults.

### Repository-wide automated acceptance and root signature creation

The separate final source review recorded an inventory of 586 source/configuration paths. Inventory is not the same as a line-by-line manual audit: individual workstreams inspected differing subsets and exercised different automated coverage. The reported aggregate is:

| Automated category | Passed |
|---|---:|
| GPU library | 1,187 |
| Other Rust libraries | 1,004 |
| CLI | 72 |
| Tauri | 309 |
| Frontend | 194 |
| ZIP/package validation | 3 |
| **Total** | **2,769** |

Zero reported failures. This is the sum of the reported suite counts, not a new measurement of 2,769 distinct runtime behaviors, nor evidence that every inventoried file has been manually reviewed. No full-title rendering or gameplay validation is implied.

Root signature duplicate-creation work was investigated with exact keys available after shader translation. An isolated correctness proof reduced six duplicate creations to one. In actual optimized opt2 timing, the proposed path reduced creation attempts 946→240, but performance still regressed:

| Metric | Existing | Proposed |
|---|---:|---:|
| p50 |14.2µs|30.75µs|
| p95 |33.7µs|53µs|
| p99 |89µs|64.5µs|

Worst latency worsened and CPU cycles increased. A favorable p99 and fewer creation attempts do not justify the slower median, p95 and worst. **Rejected; no merge.** Exact root-signature identity and shader-translation ordering remain mandatory; no premature deduplication or speculative keying.

### Replicated actual graphics PSDB pilot

Three independent cold sets of twelve unique synthetic **graphics** PSOs, with actual observed legacy misses and explicit PSDB hit/miss counters. Equivalent rendered output verified: 216 draws and 55,296 UINT pixels matched exactly. This normal hardware fixture did not run the D3D12 debug layer. No title pipeline, game draw, or compatibility-layer integration was executed.

| Cold metric (ms) | Legacy p50 / p95 / max | Explicit PSDB p50 / p95 / max |
|---|---|---|
| PSO creation |5.46915 /14.1589 /14.3701|.3476 /.5777 /.6139|
| First use |6.48485 /16.8496 /17.53|1.01605 /2.7902 /3.5541|

Warm creation medians .4082→.35545ms; first-use medians 1.092→1.0257ms. Only 2/6 warm full-process comparisons favored PSDB. Offline preparation approximately390–402ms, PSDB 106,496 bytes versus 27,800–27,816 bytes for legacy cached blobs. The cold graphics result supports the previously observed compute mechanism, but warm benefit is small and the preparation/storage trade-off is real. Preserve existing legacy and retained-object paths. Before an actual opt-in implementation, require title-safe exact keys, bounded reusable cache, driver/ABI invalidation, verification of graphics and RT state coverage, and amortized end-to-end startup and critical-path evidence. **No integration or default change.**

### GPU_UPLOAD resource creation legality — separate from transfer tests

The follow-up exact GPU_UPLOAD heap/placed resource creation probe returned S_OK and zero D3D12 debug errors for the tested creation cases. **No GPU commands were performed in this creation-only probe.** Successful heap/resource creation does not establish safe CPU-write ordering, resource state transitions, fences, queue use, lifetime or subsequent GPU access. This is distinct from the earlier timed physical transfer/compute fixture above, and from the ten production direct-path guard tests. Keep the existing guarded opt-in path off by default until actual integrated workload and dependency correctness are verified.

Additional primary documentation: [Microsoft root signatures](https://learn.microsoft.com/windows/win32/direct3d12/root-signatures), [Microsoft creating a root signature](https://learn.microsoft.com/windows/win32/direct3d12/creating-a-root-signature), [Microsoft D3D12 placed resources](https://learn.microsoft.com/windows/win32/api/d3d12/nf-d3d12-id3d12device-createplacedresource), [Explicit PSDB specification](https://microsoft.github.io/DirectX-Specs/d3d/ExplicitPSDBs.html). These references explain the APIs, not the measurements. No game assets, private caches, raw logs, executable payloads, or local system identifiers are published.
