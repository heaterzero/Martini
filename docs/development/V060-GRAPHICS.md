# Martini v0.6.0 graphics and performance checks

The [loader](../../crates/larp-loader/src/lib.rs) maps the title's x86-64 code for native execution. [Instruction handlers](../../crates/larp-loader/src/console_insn.rs) cover selected CPU instructions missing on a host. The [runtime](../../crates/larp-hle/src/lib.rs) implements console imports such as xgameruntime, forwards supported Windows APIs and reports unresolved imports.

## What the GPU must support

| Stage | Check | Effect |
| --- | --- | --- |
| [Adapter selection](../../crates/larp-gpu/src/host.rs) | Hardware D3D12 device at feature level 12.0, Shader Model 6.6, enhanced barriers and the Device10 and CommandList7 interfaces | Martini tries the next adapter if a check fails. The [executable](../../apps/larp/src/agility.rs) selects the Agility SDK. |
| [Mesh pipeline creation](../../crates/larp-gpu/src/pipeline/host.rs) | Mesh shader support on the selected adapter | An unavailable mesh pipeline is refused. Device startup alone cannot certify complete rendering. |
| [Host ray tracing](../../crates/larp-gpu/src/rt.rs) | Builder hooks, DXR tier 1.1 or higher, device interfaces, compute passes and allocations | A shader expecting host ray queries can lose dispatches while setup is unavailable. An empty acceleration structure with `LARP_RT=off` changes rendering. |

The [shader translator](../../crates/larp-shader/src/lib.rs) reads Xbox containers and can translate GFX10 instructions to desktop DXIL. Selected shaders use inline ray queries. Martini also implements [individual BVH node tests](../../crates/larp-shader/src/emit/intersect.rs). The [builder interface](../../crates/larp-gpu/src/bvh.rs) supplies host sizes and records builds, updates and copies of bottom-level and top-level structures.

The [buffer synchronization code](../../crates/larp-gpu/src/shadow.rs) tracks changed pages, updates host copies and copies GPU writes back as needed. The adapter can use discrete or unified memory. Dedicated memory capacity and the current residency budget are different measurements.

## Reading a run

Enable `LARP_LOG_FRAME_SAMPLES=1` for a timing session and open its launcher log in [Frame Report](../../tools/Frame-Report.html). GPU vendor and device IDs describe a model. Record driver and hardware separately. A failed capability query stays unknown. The session's ray tracing setup status is independent of the DXR tier and does not prove that every frame used ray tracing.

The [benchmark](../../tools/Benchmark.mjs) holds comparisons on conflicting GPU models, broken device records, explicit mesh pipeline refusals or disabled or failed host ray tracing. A startup query dropped before successful setup affects its own timing window. Older logs can identify a GPU and report mesh or DXR support separately. They leave the combined startup check blank. A legacy zero tier or negative mesh result can also mean the driver query failed, so the report marks it unknown.

## Validating the DXR changes

The scratch lookup uses consecutive addresses for ordered builds and falls back to the next strictly greater address for duplicates and reordered batches. The range still ends at the buffer boundary if it comes first. Barrier descriptions are reused only within one recording. Every dependency break still emits its barrier.

1. Use the same save, driver and stock replacements. Test Series X at 1920×1080 and Series S at 2560×1440 with native internal resolution. Disable frame generation and Frame Warp. Keep cache state and visual settings matched.
2. Compare at least three repeats on each build for the same route. Separate cold starts, warm highway driving and resolution changes. Check visual parity, missing geometry, command losses, VRAM pressure and device removal.
3. Compare title frame intervals, 1% lows, p99 and the 65 ms and 100 ms hitch rates. Use a CPU/GPU capture to attribute differences. Unit tests verify address boundaries and synchronization decisions. They cannot establish a frame-rate gain.
