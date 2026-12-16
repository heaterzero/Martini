# Martini Runtime Optimization — research and validation gates

Status: research and initial source changes; not a measured performance release. Work on martini-overlay-redesign, preserve public downloads. Formal per-optimization A/B testing is excluded at owner request.

## Reproduction notes
Owner reports Series S profile at 1440p output, approximately 380p internal needed for stable 30 FPS; approximately 720p internal sustained 30 FPS walking but dropped during fast driving. Exact dimensions, configuration, binary and frame-generation state require capture. Driving is a regression case, not the primary or sole benchmark.

## CPU efficiency
Existing DirectStorage workers already account for logical parallelism, installed memory and E-core placement, with burst helpers on smaller hosts. Do not blindly add threads. Measure runnable/blocked CPU threads, queue age, depth, decode time by codec, staging refusals, lock waits and per-frame command preparation. Audit worker scheduling and cache hits before changing the worker policy. Preserve priority fairness, ordered completion, staging limits, cancellation and worker-spawn failure handling.
Console BCPack/DEFLATE are not interchangeable with PC GDeflate/Zstd. GPU decode needs a compatible implementation and byte-exact tests, plus GPU contention and upload measurements; no forced conversion of game assets.

## GPU efficiency
Trace graphics/compute/copy queues, CPU submission gaps, fence waits, upload bytes, shader creation/cache misses and present waits. Existing submitahead is opt-in and requires late submission; GPU timing may change the available path. Record the active path. Do not remove required barriers, reorder dependent commands, or change resource lifetimes without validation. Batch only independent work; async compute must show useful overlap rather than contention. Separate output-resolution costs from internal-resolution costs and native frames from generated presents.

## Dynamic resource measurement and management
Reuse cardmem/pager/hostmem counters; track DXGI budget and usage, streaming target, refused allocations, resident and staged bytes, system RAM/commit pressure, cache misses and evictions. Budget is not installed VRAM; it changes during gameplay.
Design a passive classifier with timestamped windows, missing-data/low-confidence state, multiple simultaneous bottlenecks and sustained evidence. Never infer a bottleneck from FPS or utilization alone. Only later connect bounded actions, with cooldown, hysteresis, user opt-in for quality reductions and safe fallbacks. Existing far-texture pressure thinning and optional quality governor are separate policies: audit both before claiming Quality Lock, retain a safe failure path under hard memory exhaustion.

## Capture and tests
- Opt-in bounded trace with monotonic times and frame/request/submission IDs where available; count dropped telemetry, export off the hot path, avoid private data, disable by default. Existing diagnostics report aggregated storage phases and frame waits; these are not a complete per-frame causal trace.
- Synthetic tests: bursts, slow reads, mixed codecs, worker starvation, failed spawn, queue order, dependency chains, delayed fences, allocation failure, budget oscillation, invalid/stale samples, overflow and concurrent shutdown.
- Windows regression tests and D3D12 validation for resource state, queue ordering and lifetime changes. Use PIX timing captures or Nsight Systems on compatible hardware, validate capture compatibility and overhead; never use debug-layer timing as normal performance.
- Gameplay captures: indoors, walking, fast driving, dense scenes and menus; record settings, build, driver, cache state, native frame-time percentiles, GPU queues, memory, crashes and artifacts. 30 FPS requires ~33.3 ms per frame; 60 requires ~16.7 ms. No formal A/B toggling; no improvement claims without suitable measured evidence.
- Launcher: suspend nonessential motion and polling during gameplay, retain lifecycle and recovery monitoring. F10 redesign first, F9 second; static/opaque first, animations undecided, optional translucency toggle/opacity later with opaque fallback.
- Initial commits reduce F9 median and DirectStorage diagnostic percentile sorting; regression tests added but Windows compilation and runtime validation are outstanding. No FPS gains claimed.

## Technical references
- https://learn.microsoft.com/en-us/windows/win32/direct3dtools/pix/articles/timing-captures/pix-timing-captures
- https://docs.nvidia.com/nsight-systems/AnalysisGuide/
- https://learn.microsoft.com/en-us/windows/win32/api/dxgi1_4/ns-dxgi1_4-dxgi_query_video_memory_info
- https://learn.microsoft.com/en-gb/windows/win32/direct3d12/residency
- https://learn.microsoft.com/en-us/gaming/gdk/docs/features/console/storage/directstorage/directstorage-overview
- https://github.com/microsoft/DirectStorage/blob/main/Docs/DeveloperGuidance.md

## Reviewed technical guidance and implementation decisions (2026-12-15)

| Evidence | Application to Martini |
| --- | --- |
| [Windows CPU Analysis](https://learn.microsoft.com/en-us/windows-hardware/test/wpt/cpu-analysis), [Intel VTune threading analysis](https://www.intel.com/content/www/us/en/docs/vtune-profiler/user-guide/2026-0/threading-analysis.html) | Distinguish ready, running, blocked and spinning threads; worker count alone is not CPU efficiency. |
| [PIX timing captures](https://devblogs.microsoft.com/pix/timing-captures/), [NVIDIA Nsight Systems analysis guide](https://docs.nvidia.com/nsight-systems/AnalysisGuide/index.html) | Correlate submission, execution, file I/O, residency and presentation; account for HAGS visibility limitations and capture overhead. |
| [AMD RDNA performance guide](https://gpuopen.com/learn/rdna-performance-guide/), [Radeon GPU Profiler](https://gpuopen.com/rgp/) | Audit async overlap, occupancy, cache/bandwidth contention and barriers on supported hardware. Do not assume queue overlap always speeds execution. |
| [D3D12 multi-engine synchronization](https://learn.microsoft.com/en-us/windows/win32/direct3d12/user-mode-heap-synchronization), [queue clock calibration](https://learn.microsoft.com/en-us/windows/win32/api/d3d12/nf-d3d12-id3d12commandqueue-getclockcalibration) | Keep fences and dependencies correct; use calibrated GPU/CPU clocks, queue-specific timestamps and supported query types before correlating durations. |
| [DXGI budget structure](https://learn.microsoft.com/en-us/windows/win32/api/dxgi1_4/ns-dxgi1_4-dxgi_query_video_memory_info), [residency](https://learn.microsoft.com/en-us/windows/win32/direct3d12/residency) | Distinguish installed memory from changing process budget; observe residency events, not just allocation totals. |
| [Console DirectStorage](https://learn.microsoft.com/en-us/gaming/gdk/docs/features/console/storage/directstorage/directstorage-overview), [PC DirectStorage guidance](https://github.com/microsoft/DirectStorage/blob/main/Docs/DeveloperGuidance.md) | Maintain codec compatibility; optimize existing request queues before attempting new decode paths. |
| [PSO cache sample](https://learn.microsoft.com/en-us/samples/microsoft/directx-graphics-samples/d3d12-pipeline-state-cache-sample-win32/) | Evaluate existing cache and driver/device compatibility before changing caching policy. |

### Latest implementation checkpoint
- Fence timing diagnostics now explicitly count and report discarded pending samples on overflow; the bounded buffer and existing runtime scheduling remain unchanged. Added regression case for overflow and retention of the latest signal.
- The F9 median and storage latency percentile selection changes preserve their existing definitions. These are diagnostic-cost improvements, not evidence of faster gameplay.
- Rust toolchain is unavailable in the current editing environment; added tests require CI or a compatible local compiler. Do not certify Windows execution or hardware improvements until validated.
- Next implementation: bounded passive capture and reliable sample correlation, followed by measured CPU/GPU scheduling and resource policy changes. No formal A/B testing, no silent quality reductions, no changes to public releases.

## Owner priorities: native performance, Series X fidelity and 1440p scalability

- Primary goals: improve native rendered FPS and frame pacing while preserving the selected game's graphics quality, and reduce avoidable Series X compatibility-layer overhead relative to Series S. Identical FPS across the profiles is an aspirational outcome, not an established requirement feasible on every GPU: Series X may request more genuine rendering work.
- Source inspection: `crates/larp-gpu/src/console.rs` exposes Series X title memory as 10 GiB GPU-optimal plus 3.5 GiB standard, versus Series S's 7,776 MiB standard range. These are console-facing allocations, not the PC's available VRAM. Audit their translation into host allocations and streaming demands without spoofing budgets or removing required resource lifetimes.
- `launcher/src/graphics-presets.ts` bundles different console, upscaling, texture, draw and crowd settings. The Quality preset selects Series X, native upscaling mode and 125% draw scale, whereas Balanced selects Series S, quality upscaling and 100% draw scale. Measure these effective settings separately from console identity; do not silently substitute a lower preset for an optimization.
- Hardware coverage: RTX 5060/5060 Ti, 5070-class, 5080-class, then representative RTX 30- and 20-series cards, especially lower-VRAM variants. Record actual GPU, VRAM budget, driver, CPU and feature support; do not infer compatibility or achievable FPS from GPU family alone.
- Target 2560x1440 output, clearly distinguish internal rendering resolution, selected upscaler mode and generated presentation FPS. Native FPS means genuine rendered frames, not generated frames; it does not imply native-resolution rendering. Evaluate 1440p native-resolution separately when supported.
- Aim for stable 30 FPS (33.3 ms frame budget) where feasible and 60 FPS (16.7 ms) where hardware permits, not a guaranteed target for every card. Track average FPS, 1%/0.1% lows, severe hitches, streaming stalls and visual artifacts. Driving remains one regression case among varied gameplay.
- Preserve textures, shadows, ray tracing, draw distance, population and selected resolution unless the user explicitly changes them. Investigate existing emergency texture reductions separately, expose any intervention and provide safe handling of memory exhaustion. Do not label reduced quality or generated frames as native performance gains.
- Profile both console paths, account for necessary differences in GPU work, prioritize shared efficiency improvements and then Series X-specific costs. Keep formal per-optimization A/B testing excluded; retain synthetic tests, instrumentation, real gameplay captures and Windows validation.
