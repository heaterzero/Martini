# Reproduction protocol (offline, no title required)

## Scope and provenance

Public base current at documentation branch creation: [10058174](https://github.com/heaterzero/Martini/commit/10058174c23aa4ac98884630b6580af5f9d35b33). Private review local source95ee8d8a1ed6671c556e1d66a95bb98bad454649 and predecessor f60178d49a7f65f937ff0f9d3d1c1c1d2cd5b7dd are **not published by this test documentation branch**. Do not assume a checkout of the public base provides later private hooks/tests. New test cases named below are reproducible in the corresponding authorized development checkout if available; no claim that all exist on public default. The fully integrated source/executable and private caches are deliberately not attached. Only sanitized numeric observations and recalculation script are here.

Hardware RTX5060Ti16GB, Ryzen7 8700F, 32GB DDR5; NVIDIA driver621.47, Windows. GPU test binary for original SHA256 654f48680c024f90b38e07773aab1d00435efb6e922ca165f4e58d7bb49cc72a and candidate 466602261ee454f5c1293cca36be382502aa25622b964cb44aa5ca8b5d3bfd06; these identify private offline test executables, not public binaries. The retained private runtime build ID is 95ee8d8a1ed6-20261222195634. Test executables were compiled from the identified source with a test-only fixture; candidate and baseline binaries had distinct hashes and fresh compilation was explicitly verified. When a shared target erroneously reported candidate fresh with original hash, that artifact was rejected and exact source recompiled.

## Test commands for applicable checkouts

Run with no game, no competing workload, at least 30 GiB disk reserve, private scratch data/cache and no active saves or shader cache paths. Use process-local environment flags; do not change execution policy permanently. Full ordinary suites (no broad ignored tests):

```powershell
cargo test --locked --offline -p larp-gpu --lib -- --test-threads=1
cargo test --locked --offline -p larp-hle --lib -- --test-threads=1
cargo test --locked --offline -p larp-formats --lib
cargo test --locked --offline -p larp-pipeline --lib
cargo test --locked --offline -p larp-shader --lib
cargo test --locked --offline -p larp-gpu --lib --features diagnostics -- --test-threads=1
cargo test --locked --offline -p larp-hle --lib --features diagnostics dstorage:: -- --test-threads=1
cargo test --locked --offline -p larp-gpu --lib list::thin::
cargo test --locked --offline -p larp-gpu --lib host::sendprep::
cargo test --locked --offline -p larp-gpu --lib rt::
```

Actual tests used optimized level2 for paired GPU/CPU timing, no debug info and no incremental; test assertions retained. Diagnostic and ordinary build identities separate. Unit-test wall duration is never per-frame latency. For known ignored positive cases, select the actual single test exact name in a dedicated process/adapter, only after inspecting its prerequisites and backing data. Example for available candidate checkout:

```powershell
$env:LARP_TEST_D3D12 = '1'
$env:LARP_DRIVER_CACHE_TRIM = '0'
$env:LARP_HEAP_REFRESH_PER_LIST = '1'
$env:LARP_HEAP_COMPACT_MARKER = '1'
$env:LARP_HEAP_COMPACT_COALESCE = '1'
cargo test --locked --offline -p larp-gpu --lib draw::heap_refresh_tests::compact_marker_record_submit_cost -- --ignored --exact --nocapture
cargo test --locked --offline -p larp-gpu --lib draw::heap_refresh_tests::compact_marker_cross_queue_inflight_shader_write -- --ignored --exact --nocapture
```

Clear these environment variables afterward or close this process. HLE race tests (new candidate only): modules::dstorage::inflate_cache::tests::completed_pressure_trim_cannot_be_undone_by_a_waiting_decode and modules::dstorage::queue_tests::only_a_staging_refund_wakes_workers_during_mixed_completion. Physical readyheap cases require private dedicated process and D3D12 debug layer. Do not bypass prerequisites or install debugging layers automatically.

### Reproduce the combined offscreen workload

Fixture design (no game data):
1. Create two deterministic RGBA8 2048x2048, single-slice, one-mip 64KiB-swizzled images, 32MiB output total; tile known CPU image using the formats library. Original uses two actual Layout::detile calls (mapped upload, retained CPU image), candidate guarded eligible row-band actual staging. Separate pool prewarm outside timer.
2. Register an ordinary mirrored title-model buffer of 256 u32 values. Eight actual production HostLists each consume 256 immutable four-byte ranges; original explicit DeferredRefreshBatch, candidate exact HeapReadPlan/try_heap_read_plan. No intervening write or wrong-result comparison. Candidate requires per-list/compact/coalesce flags and single/row-band flags ON. Ready-copy stock OFF; no diagnostic traces during timing. Plan creation inside timer.
3. Actual host upload allocations, CopyBufferRegion to separate READBACK, and synthetic compute checksum reading all 256 words on final list. Keep resources/PSO/root signature until execution finishes; close all lists. Time one interval from before plan/allocations/recording through synchronous Host::execute return; no sum. Check full mapped CPU image, fenced GPU readback bytes, expected checksum and device health outside timed interval before releasing.
4. Ten fresh AB/BA alternating process pairs, 3 warmup+12 timing samples per process; repeat four fresh pairs for acceptance. Each comparison uses identical setup, allocations/size/output/lifetime, exact source binary identity and actual adapter. No shared live cache. Candidate check admits both marker and row-band. The copied numeric samples are paired by process (not each sample index across processes); summarize paired process medians. Calculate p95,p99 by nearest rank, p50 by median; report max and <20ms counts.

The CSV can be analyzed without any GPU or executable, using:

```sh
python summarize-combined.py combined-batches.csv
```

The original/private test harness is not included here; this documents the actual method without publishing unpublished runtime source. Reproducing title-specific timing requires a verified checkout/compatible synthetic fixture, not merely these sample numbers.

### Component checks

- Row-band tests: actual physical D3D12 mapped upload of two 2048² RGBA8 top mips, 30 alternating paired observations per load. Independent 90-pair comparison used three source components rotated equally. Quiet vs two independent 32MiB memory worker sweeps. Output bytes, padding/guards and retained CPU image validated by fenced COPY/readback. Allocation/CPU detile and mapped write included; readback parity/initial prewarming outside timer. Archived RC4 comparator not current upstream/release.
- Heap stock: 37 synthetic pairs on physical device; record preparation, demand, actual object/root release and total lifecycle separately; cap/headroom and eventual fence release tests, not disabling waits. Small heap test 4×16MiB with one 1MiB placed buffer/heap. No GPU execution in small timing test.
- Shader/PSO: first use measures actual usable PSO, not disk blob; three exact keys, private disposable cache, actual headroom checks, early lead on worker and decode contention, compare retained vs not; do not use live pipeline/cache history. Compiler synthetic byte parity required, independent paired process timings. No game assets/data published.
- DirectStorage: actual scheduler admission/refund/status, synthetic decoded data/parity; completion attribution distinguishes queue wait, read, decompress, intermediate write, staging refund, landing, status. No verified end-to-end physical landing fixture.
- DXR: actual standalone D3D12 BLAS/TLAS and inline RayQuery synthetic rays, expected hit/miss parity, GPU timestamps per stage and fence wall time. First resource build and 30 warm rebuilds separately; no compatibility layer render comparisons.
- SSD: official Microsoft DiskSpd signed executable, disposable C file, read-only mode -Su -L -n -d5 -W1 -C0 -w0, sequential 1MiB QD1 and random4KiB QD1. Never target raw device or data files; remove scratch only. Memory worker results logical data copied vs elapsed, byte parity outside timing. No D archive writes.

## Actual gameplay acceptance (outstanding)

Use independent portable test installs with matching copied save/settings/cache, same route/time/weather/driver/host, effective display/render resolution and native visual settings. Explicitly disable FG, NR, Frame Warp and adaptive quality. Use 3+ alternating runs per group, warm and cold separately, no other heavy processes. Route data includes native FPS, frame-time distribution p50/p95/p99/max, hitch counts, visual correctness, device errors, CPU/GPU busy/idle, memory residency. Diagnostics separate from FPS runs; never add nested timestamps or infer bottleneck from whole utilization alone. The 20ms per-component target is not a frame guarantee.

Series S provisional: historical upstream reference on RTX3070 8GB at1080p DLSS Quality, FG off and hardware RT on, median city30.4 FPS; not a current Martini minimum. 12GB safer provisional native target. Series X 16GB recommended provisional, 12GB at1080p unverified. Runtime gate FL12_0, Shader Model6.6, enhanced barriers. Launcher automatic Series X test gate ≥15GiB dedicated/14GiB budget, ≥30GiB RAM and ≤1440p; not manual requirement. Series S native requires supported DLSS/output through1440p. Historical v0.4.0 developer overlays on RTX5060Ti16GB: S1440p native32.15 average, peak9.36GiB; X1080p native37.93, peak8.92GiB; X4K native13.23, peak14.34GiB with RR. Not matched settings/routes, no profile speed inference. New review not benchmarked at lower VRAM and no guaranteed hardware FPS.

## Primary technical references

- [Microsoft D3D12 command list synchronization](https://learn.microsoft.com/windows/win32/direct3d12/executing-and-synchronizing-command-lists)
- [D3D12 resource binding flow](https://learn.microsoft.com/windows/desktop/direct3d12/resource-binding-flow-of-control)
- [D3D12 fence-based resource management](https://learn.microsoft.com/windows/win32/direct3d12/fence-based-resource-management)
- [D3D12 upload/readback textures](https://learn.microsoft.com/windows/win32/direct3d12/upload-and-readback-of-texture-data)
- [DXR specification](https://microsoft.github.io/DirectX-Specs/d3d/Raytracing.html)
- [D3D12 timing](https://learn.microsoft.com/windows/win32/direct3d12/timing)
- [D3D12 pipeline state management](https://learn.microsoft.com/windows/win32/direct3d12/managing-graphics-pipeline-state-in-direct3d-12)
- [Microsoft PIX DirectStorage timing](https://learn.microsoft.com/en-us/windows/pix/timing-captures/directstorage)
- [Microsoft DiskSpd](https://github.com/microsoft/diskspd)
- [libdeflate](https://github.com/ebiggers/libdeflate)
- [Rust Instant](https://doc.rust-lang.org/std/time/struct.Instant.html)

These references explain the APIs and measurement method; measured performance is from the project experiments, not from those sources.
