# Martini performance development build — capture specification

Status: design and source-backed implementation plan; not a compiled or validated build. Target branch: martini-performance-dev. Keep this build separate from public release packages. Capture locally only; never upload automatically or include private paths, usernames, raw memory, input contents, or game assets in the default report.

## Measurement design

Use a single session identity, schema version, build ID, monotonic QPC clock/frequency, configuration snapshot (console profile, render/output resolution, frame cap, upscaler, frame generation, ray reconstruction, driver/runtime versions, selected adapter) and a sequence number. Preserve separate IDs for game frames, presents, queue submissions and storage requests; events may span frames. Record clock calibration and missing-data reasons, not fabricated zeros.

| Area | Collection mechanism | Interpretation and safety |
| --- | --- | --- |
| CPU | QPC spans around existing translator enqueue/start/end, locks, preparation, submit, wait and present paths; periodic GetThreadTimes deltas by thread role; optional Windows ETW context switches/ready-thread and disk events via an external trace | CPU time is not wall time; ready-but-unscheduled and blocked waits are distinct. Avoid blanket thread pinning or priority changes. |
| GPU | D3D12 timestamp queries at selected existing queue boundaries, per-queue GetTimestampFrequency and GetClockCalibration | Feature-check queue types (copy timestamps optional). Resolve only initialized queries; reuse slots only after the associated fence completes; read delayed results without blocking render or adding mandatory waits. Treat overlapping queues as intervals, not additive frame cost. |
| Presentation | QPC spans around the actual app Present and Streamline calls; frame IDs, results and swapchain generations; supported SDK-reported generated frame counts; optional external PresentMon capture | App frames, present calls and displayed frames are different. FrameType availability depends on instrumentation. No multiplication of native FPS to infer actual displayed FPS. |
| Upscalers | Track context creation/release, render/output dimensions, frame token, tag extent/state/lifetime, feature transitions, status and resource generation | Audit against the exact installed SDK version; use opaque IDs, not pointers or raw buffers. No changes to quality or SDK behavior during diagnostic collection. |
| Memory | In-process IDXGIAdapter3::QueryVideoMemoryInfo local/nonlocal usage/budget; RAM available, process working set and commit; existing pool/residency/eviction/alloc-failure counters | Separate guest allocation from host commit/residency; do not sum overlapping categories. Tag samples with age and adapter/node. Below-budget samples do not exclude transient stalls. |
| Storage | Existing DirectStorage stats plus bounded request events (enqueue, worker start, read, decode, destination write, completion), bytes, queue age/depth, cache and staging outcomes; optional ETW disk I/O | Separate queue delay, service time and decompression. File reads can hit OS cache; app read latency is not physical disk latency. No destructive benchmarks, no paths. |
| GPU faults | DRED breadcrumbs/page-fault data when supported and enabled before device creation, device removal reason and last queue/frame IDs; optional vendor crash tool | DRED and detailed tracing can add overhead; use separate crash-repro configuration, not default performance measurement. No TDR registry changes or ignored errors. |

## Output and overhead

Development-only capture, no public experimental toggles. Reuse existing instrumentation in host, framewaits, overlay/perf and dstorage/stats rather than polling hardware from the launcher. Provisional implementation defaults: bounded preallocated event buffers, nonblocking producer operations, sampled resource counters around 1 Hz, fixed-size records, a background writer, explicit dropped-event counters, and capped rolling files. Never block render/streaming threads on I/O, allocate a query slot over outstanding GPU work, or wait for GPU solely for profiling. Avoid enabling stable-power mode or debug-layer validation in normal performance captures. Capture disabled for public builds. No external ETW session by default; disclose privileges and potentially identifying contents before optional use. Export one local session bundle containing manifest, frame/queue/storage records, samples, hitch summary, and sanitized crash metadata; incomplete/aborted sessions must be marked as such. Use incremental output to survive a crash; tolerate truncated tail and report gaps. No automatic graphics changes or new sibling-build imports.

## Implementation order and acceptance

1. Shared clock, session schema, bounded producer/writer and reader with version/error handling; synthetic overflow, concurrent producer, disk-full, denied access, truncated output, shutdown and missing-data tests.
2. Instrument existing CPU frame, translator and storage paths. Preserve ordering and error behavior. Record hitches at proposed 50 ms threshold and retain context; distinguish startup, loading, menu and gameplay when reliably known (otherwise unknown).
3. Add asynchronous per-queue GPU timestamp readback. Test unsupported queues, failed calibration, wrap/invalid intervals, delayed fences, in-flight ring exhaustion and device removal. Cross-check with PIX or vendor profiler on hardware.
4. Add presentation/SDK transition events and independent frame accounting. Validate against PresentMon where frame classification is available; mark unsupported classification unknown.
5. Compile Windows development package in CI; run unit/regression tests, then collect real hardware sessions across walking, indoor, driving, dense scenes, and settings transitions. User wants no formal A/B toggling. Validate overhead with bounded instrumentation microbenchmarks and profiling of capture costs; do not claim zero overhead or FPS improvements.
6. Use evidence to prioritize scheduling, submission and SDK resource lifecycle fixes. Quality Lock remains mandatory. No public release until validation.

## Primary references (reviewed 2026-12-15)

- Microsoft PIX timing captures and context switches: https://devblogs.microsoft.com/pix/timing-captures-new/ and https://devblogs.microsoft.com/pix/analyzing-stalls-and-context-switches-in-timing-captures/
- Microsoft D3D12 timing and clock calibration: https://learn.microsoft.com/en-us/windows/win32/direct3d12/timing and https://learn.microsoft.com/en-us/windows/desktop/api/d3d12/nf-d3d12-id3d12commandqueue-getclockcalibration
- Microsoft readback: https://learn.microsoft.com/en-us/windows/win32/direct3d12/readback-data-using-heaps
- Microsoft DXGI budgets: https://learn.microsoft.com/en-us/windows/win32/api/dxgi1_4/nf-dxgi1_4-idxgiadapter3-queryvideomemoryinfo
- Microsoft DRED: https://learn.microsoft.com/en-us/windows/win32/direct3d12/use-dred
- NVIDIA Nsight Systems analysis: https://docs.nvidia.com/nsight-systems/AnalysisGuide/
- NVIDIA Streamline resource contracts: https://github.com/NVIDIA-RTX/Streamline/blob/main/docs/ProgrammingGuide.md and https://github.com/NVIDIA-RTX/Streamline/blob/main/docs/ProgrammingGuideDLSS_G.md (match actual SDK revision before implementing).
- AMD Radeon GPU Profiler, Memory Visualizer and GPU Detective: https://gpuopen.com/rgp/ , https://gpuopen.com/rmv/ , https://gpuopen.com/radeon-gpu-detective/
- Intel PresentMon CLI and frame-type support: https://github.com/GameTechDev/PresentMon/blob/main/README-ConsoleApplication.md

These sources establish measurement methods and constraints, not the cause of Martini's performance problems. No implementation, compilation, vendor SDK verification against the installed binaries, or hardware validation is claimed by this document.
