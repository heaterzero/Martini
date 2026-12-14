# VODKA 0.7.1 Stability Dev 10 — combined Dev 8 / 9 / 10 candidate

This cumulative source kit starts at Dev 6 `ee415b67f2b64b7a93820f52a91013a0c66b9ccd`.
There was no separately validated Dev 7; no intervening memory overhaul is implied.
Original launcher layout, mods, bindings, runtime manager, update protection and build
checks remain. Keep a known working build (Dev 2 compiled on the user's machine).

## Rendering (Dev 8 track)

Settings > Graphics > Anisotropic filtering minimum (experimental): Auto (default),
4x, 8x, 16x. This is a real runtime override `LARP_ANISOTROPY_FLOOR`, applied in
`crates/larp-gpu/src/mip_bias.rs` to existing ordinary dynamic anisotropic samplers
only. It never converts point, comparison, reduction or static samplers, never
reduces a stronger existing filter, and preserves invalid/flat LOD ranges. It does
not affect every texture and does not itself fix mip flicker or night water.
Increasing the floor can make angled surfaces more legible or cost GPU time.
Try 8x only as a controlled A/B change; Auto preserves title filtering. Restart
required. Managed launcher environment and config validation prevent old overrides
leaking. Crash isolation and recommended stability preset restore Auto. Local A/B
slots migrate missing fields to Auto; new benchmark manifests must explicitly
include `anisotropyFloor` to avoid claiming a measured policy from old evidence.
Existing experimental title controls for shadow, water and reflection quality remain
under Advanced > Experimental graphics; their host effects are unverified. Do not
promote them or enable them by default. Water resolve and RR validation from earlier
builds are retained. Do not advertise water, reflection, hair, fog, shadow or LOD
artifact fixes without paired frame captures. NVIDIA's RR integration guide expressly
states that its documented RR integration does not support DRS; do not blindly
change internal dimensions across frames. Dynamic resolution requires a separate
capability and resource-lifetime validation for each actual upscaler/backend.

## GPU processing (Dev 9 track)

* `draw.rs`: sort and compact descriptor-change ranges in the original vector;
  retains the exact old union algorithm and avoids a second allocation. A regression
  test checks storage identity, overlap, adjacency, empty input and maximum endpoint.
* `barriers.rs`: keep split barrier entries and insert FULL in-place in the existing
  fast path; preserves split order, duplicates, and all old barrier semantics.
* `pipeline/blobs.rs`: scan directory metadata into the final per-prefix hash set;
  move it into the index rather than growing a second set. Merge case-distinct
  aliases if present. Cache identity, content validation, driver rejection fallback,
  and NVIDIA static sampler order are unchanged.
* Existing fat LTO, GPU upload paths, prewarming, parallel command translation,
  adaptive cache management and ray-tracing structure management remain; no new
  Blackwell-specific shader compiler, PGO, ReBAR changes, BVH overhaul or speculative
  asynchronous compute changes. Evaluate those with real GPU timing/occupancy traces.

## Intelligent performance (Dev 10 track)

Play page has a Performance advisor using only existing valid native frame-window
and DXGI memory reports. A sustained signal needs three consecutive observations;
invalid, stale or repeated timestamps are not treated as fresh samples. Memory is
flagged at >=95% of reported budget or texture pressure >=2. Native FPS below 90%
of an explicit target, and p99 >= max(2x mean frame time, 40 ms), are advisory
heuristics only. Stale memory (120 s) and frame (30 s) evidence expire. Auto FPS has
no explicit target. A low FPS is NOT proof of CPU or GPU limitation; compare a lower
render resolution with fixed settings and use PIX Timing Captures to attribute it.
No live settings, resolution, mods, saves or GPU clocks are automatically changed.

The existing repeated-run offline tuning tool now also rejects new/increased
dropped draws and clearly higher pressure and holds candidates which newly exceed
the reported VRAM budget. It retains visual verification, identical hitch thresholds,
matching build IDs, one varied policy and explicit user import safeguards. Missing
metrics remain unknown. Reported memory pressure is not proof of a memory bottleneck.
For the automatic-next-run profile workflow, use the existing A/B slots and
Benchmark.cmd, then import the result into B and load B explicitly if appropriate.
Older benchmark results lacking the new filtering field are rejected on import;
repeat measurement with the current example manifest. The user must attest matched
route/settings and visual quality. There is no autonomous live graphics controller.

## Validate on Windows

1. Extract to a fresh directory. Run Start-VODKA.cmd with the existing prerequisites.
   Do not skip full native tests or replace an existing installation. The native
   compiler and D3D12 hardware were not available in this development environment.
2. Compare Dev 6 versus this candidate (Auto anisotropy, same cache warm state,
   settings and route; FG off). Compare the same 120-second city route at least 3
   times, alternating order. Keep a copied save. Check normal play and save reload.
3. Within this build, A = Auto, B = 8x anisotropy, with every other setting fixed.
   Compare inclined roads, signs, fences, nighttime water, distant textures and
   shadows using visual capture separately from performance captures. Reject new
   artifacts, missed draws, crashes or unacceptable frame-time regression.
4. Use Capture.cmd and Benchmark.cmd per STABILITY-DEV6.md. The advisor is a hint,
   not a substitute for captures. Use a separate PIX Timing Capture or Nsight trace
   to inspect CPU/GPU overlaps, occupancy, residency, descriptor changes and waits.
   Use Visual-Test.cmd for matching frames; keep traces/captures private.
5. Test 2x FG, menu transitions, alt-tab, resolution changes and mods separately.

## References used

* D3D12 sampler limits: https://learn.microsoft.com/en-us/windows/win32/api/d3d12/ns-d3d12-d3d12_sampler_desc
* NVIDIA descriptor guidance: https://developer.nvidia.com/blog/advanced-api-performance-descriptors/
* NVIDIA barrier guidance: https://developer.nvidia.com/blog/?p=33064
* Driver/adapter cache rejection: https://learn.microsoft.com/en-us/windows/win32/api/d3d12/ns-d3d12-d3d12_cached_pipeline_state
* DXGI memory budget: https://learn.microsoft.com/en-us/windows/win32/api/dxgi1_4/ns-dxgi1_4-dxgi_query_video_memory_info
* RR integration limitations: https://github.com/NVIDIA-RTX/Streamline/blob/main/docs/ProgrammingGuideDLSS_RR.md
* FG resource/transition requirements: https://github.com/NVIDIA-RTX/Streamline/blob/main/docs/ProgrammingGuideDLSS_G.md
* PIX timing: https://learn.microsoft.com/en-us/windows/pix/timing-captures/timing-captures-overview

## Verification

117 Node tests (launcher plus report, backup, benchmark) and 23 Python tests passed;
targeted strict TypeScript check passed for edited standalone helpers/controls/types.
New Rust sampler and range regression tests, extended launcher config/environment
checks and existing native suite require Windows execution. English fallback strings
are provided in the non-English catalogs. No Windows release binary, gameplay trace,
visual fix verification or measured FPS improvement is supplied. Other Dev 6
limitations continue to apply.
