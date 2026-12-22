# Martini 0.6.0 — December 21–22, 2026 test review

## Status: private runtime review, public test evidence only

This directory records offline engineering and hardware results. It **does not release or merge runtime changes**. The public baseline is [10058174c23aa4ac98884630b6580af5f9d35b33](https://github.com/heaterzero/Martini/commit/10058174c23aa4ac98884630b6580af5f9d35b33), the Dec 18 v0.6.0 packaging commit. A later private review candidate, local source SHA 95ee8d8a1ed6671c556e1d66a95bb98bad454649, build identifier 95ee8d8a1ed6-20261222195634, preserves the earlier local f60178d49a7f65f937ff0f9d3d1c1c1d2cd5b7dd runtime and incorporates two verified HLE correctness fixes. These **local** SHAs are identifiers, not links to published source or releases. The public tag SHA 3b571732a117e1cbec85876e62a1903dc98f1f35 has an older v0.4.0 commit subject; it is not the controlled v0.6.0 baseline.

**Hardware:** AMD Ryzen 7 8700F (8C/16T), NVIDIA GeForce RTX 5060 Ti 16 GB (driver 621.47), 32 GB DDR5, Windows; NVMe active SSD, SATA HDD for archives. Results apply to this PC and exact fixtures, not every system.

**Main acceptance result:** an actual combined offscreen batch, two 2048² RGBA8 texture uploads (32 MiB), eight production command lists of 256 immutable mirror ranges each, real D3D12 copy, compute checksum, and fenced submission, measured end-to-end on the same machine:

| Trial | Original p50 | Review p50 | Original p95 | Review p95 | Original p99 | Review p99 | Original worst | Review worst | Under 20 ms (A/B) |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| Initial 10 process pairs, 120 each |17.570|7.639|21.366|8.119|25.327|8.468|25.388|8.537|108/120, 120/120|
| Fresh acceptance 4 process pairs, 48 each |17.319|7.430|18.164|7.844|18.258|8.195|18.258|8.195|48/48, 48/48|

All measured batches checked complete CPU image bytes, full GPU readback, compute checksum and D3D12 device health. Initial paired median saving 9.8773 ms, 2.306× speedup for that **specific combined workload**. No game was launched. This is not whole-frame or FPS improvement, not a guarantee of sub-20 ms for real scenes, not a timing of HLE streaming or title PSO first-use.

## Contents

- [Latency scorecard](latency.md): actual comparable component tests, hardware/system measurements, tails, rejected cases, and unmeasured areas.
- [Correctness, stability and decisions](validation.md): regression gates, physical readback proofs, HLE corrections, rejected alternatives.
- [Reproduction and gameplay acceptance](reproduction.md): source identity, commands, workload scope, evidence boundaries.
- [Original/combined numeric samples](combined-batches.csv) (336 timed observations; A original, B review; initial and acceptance kept separate).
- [Row-band numeric sample comparison](rowband-comparison.csv) (180 matched batches with three source component paths; archived RC4 is secondary and not a full competitor benchmark).
- [Recalculate combined statistics](summarize-combined.py) (standard Python, no private inputs or dependencies).

## Release gate

The sub-20-ms goal is an engineering target for **individual stated operations/batches**, not a rendering guarantee. 30 native FPS gives a full-frame budget of 33.33 ms; stages can overlap and must not be added indiscriminately. The project has already rejected candidates that have negligible, adverse, or unproven gains. No further candidate was accepted after 95ee8d8. Keep new row-band, mirror refresh, compact marker/coalescing, and ready-copy stock controls opt-in; existing guarded exact-key first-use PSO policy remains.

Before a public runtime release or FPS claim, compare matched native gameplay: same save, route, time/weather, graphics and effective output/internal resolution, driver, hardware and cache warm state; turn off frame generation, neural rendering, Frame Warp and adaptive quality, repeat at least three alternating runs. Record frame p50/p95/p99, worst, hitch counts, visual fidelity and device loss. Diagnostics separate from normal FPS capture. No game data, title binary, cache, screenshots, private logs, third-party code, executable payloads, or upstream copies are published here. The report records results, not a runtime release.
