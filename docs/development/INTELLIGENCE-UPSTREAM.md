# Intelligence selective upstream ports — development only

Baseline Martini: `b6fdfa7887d094c0d108008163917c85ca0d424f`.
Source: [VODKA v0.7.6](https://github.com/skuza-oss/vodka/tree/0f331e0875b1fec4acfb663a098a4d4bd7bc0fdc), pinned exact source files.
Each of these five Martini files matched the common v0.7.3 ancestor blob before replacement. No local differences were overwritten.

| Area | Original upstream commits (skuzadev and upstream contributors) | Imported paths |
|---|---|---|
| Query heap chunk pooling, bounded reuse after completed list reset | [3f1f5ef0](https://github.com/skuza-oss/vodka/commit/3f1f5ef0b625c9fe0b32136827f2479e39a6f307) | `crates/larp-gpu/src/query.rs` |
| Batched cached-RAM staging of sharded uploads | [3f1f5ef0](https://github.com/skuza-oss/vodka/commit/3f1f5ef0b625c9fe0b32136827f2479e39a6f307) | `crates/larp-gpu/src/heapfeed.rs` |
| Audio topology, DSP worker sizing and scheduling | [3ab56a90](https://github.com/skuza-oss/vodka/commit/3ab56a90fc554748dab31d3db40547e46ae4e51e), [4d323f03](https://github.com/skuza-oss/vodka/commit/4d323f030ada36bbcb08f5d457782ef880849122), [db5079b1](https://github.com/skuza-oss/vodka/commit/db5079b1e99e78f282b86707e9a32b5e66f5f1a2) | `crates/larp-hle/src/modules/placement.rs`, `apu/workers.rs`, `audio.rs` |

These are selective file-level ports, not a wholesale merge. Existing Martini resource guards, shader replacements and cache identifiers are retained. Query warmup from upstream's host integration is not imported in this change. Audio MMCSS remains opt-in upstream. Native runtime tests, D3D12 validation, audio correctness and matched GPU/CPU benchmarks are required; no measured uplift has been established. Existing GPL notices and upstream credits remain applicable. 

## Bounded storage retry and budget accounting

From [19c68e65a6e15afc6266d1edb721d3fd12d00022](https://github.com/skuza-oss/vodka/commit/19c68e65a6e15afc6266d1edb721d3fd12d00022) (skuzadev; archive recovery cases credit Elijah-J, PR #2619): adopt read retry once on Windows resource exhaustion, resume only at the unread suffix, and release disposable decoded cache entries while preserving active Arcs. Retain Martini's RAM hysteresis. Add admitted-copy accounting to heap growth, ignore zero-budget samples for pressure inference, and preserve guarded mip publication. No stream-yield/translator scheduler coupling or mip iterator rewrite is included here. Tests imported; hardware validation pending.

## Asynchronous logging and crash reporting

Port bounded asynchronous logging and native exception/exit handling from [VODKA 3f1f5ef0](https://github.com/skuza-oss/vodka/commit/3f1f5ef0b625c9fe0b32136827f2479e39a6f307), pinned at 0f331e0875b1fec4acfb663a098a4d4bd7bc0fdc. Four imported files matched the common ancestor blob in the Martini baseline. Integrate flush/exit hooks into Martini's CLI and lifecycle without removing its PGO final profile writer or build identity. Upstream bounded error draining and crash-safe output tests are retained. Native crash and pipe backpressure validation remain required.

## Descriptor publication and hot-path reuse

Port the coordinated draw/descriptor group from pinned VODKA 0.7.6, including [placeholder and generation correctness](https://github.com/skuza-oss/vodka/commit/b3fd72215214ec8db28e6ca8864eac633f7f73b3) and [CPU preparation caching](https://github.com/skuza-oss/vodka/commit/3f1f5ef0b625c9fe0b32136827f2479e39a6f307). The three descriptor files matched the ancestor. The local draw delta (in-place joined range union and regression test) is preserved exactly, rather than silently replacing it with the upstream alternative. Full compile and resource lifetime/visual verification are required before release.

## Windows integration correction

Run [49759694892](https://github.com/heaterzero/Martini/actions/runs/49759694892) failed at Rust compilation with three E0425 errors in `placement.rs`: upstream audio/topology code called `larp_gpu::list::set_stream_topology`, which belongs to the upstream stream-yield controller not ported into Martini. Remove those three notifications, retaining physical-core detection, audio worker sizing, affinity selection and the existing Martini translator scheduler. Do not introduce an inert compatibility stub or enable unvalidated stream yielding to hide the missing dependency. All preceding packaging and benchmark checks passed in that run. Full Windows validation is required again.
