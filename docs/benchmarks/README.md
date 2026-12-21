# Martini benchmark evidence

[Project README](../../README.md) · [Documentation index](../README.md) · [Visual checks](../visual-regression.md)

| Evidence type | What it can show | What it cannot show |
| --- | --- | --- |
| Gameplay capture | Frame delivery for one build, machine, route and settings combination | A speedup without matched baseline runs |
| D3D12 hardware lab | Timing and byte correctness for a specific GPU upload workload | FPS or how often the path runs in a game |
| Offline CPU timing | Relative cost for a modeled workload with controlled inputs | GPU, frame pacing, or scheduling impact |
| Windows CI | Whether the named tests and checks passed for that commit | GPU coverage, rendering fidelity, or FPS |

## Gameplay observations

- The [v0.4.0 native rendering baseline](../native-performance-baseline.md) records separate 1440p Series S, 1080p Series X, and 4K Series X sessions. These were not matched across profiles or resolutions.
- The [historical Dev19 and v0.5.0 benchmark notes](../history/BENCHMARK-NOTES.md) preserve earlier overlay observations and the v0.5.0 comparison protocol. Do not use the older indoor 60 FPS observation as a release average.
- The [published v0.6.0 Alpha](https://github.com/heaterzero/Martini/releases/tag/0.6.0) has diagnostic and runtime changes. There is no verified matched gameplay win here for v0.6.0 or the row-band candidate against VODKA. Do not infer it from different scenes or settings.

## D3D12 hardware lab

The [row-band review](https://github.com/heaterzero/Martini/blob/7d9adb22a3f9c52637d5d5ff9eff4fa48828e43d/docs/martini-row-band-upload.md) targets a narrow 2048 × 2048 top-mip layout. This is opt-in development code, not a feature in the published v0.6.0 ZIP. The [integrated Windows CI run](https://github.com/heaterzero/Martini/actions/runs/50828976669) and [portable package run](https://github.com/heaterzero/Martini/actions/runs/50834063716) are separate from these hardware measurements.

Developer lab: GeForce RTX 5060 Ti 16 GB, Ryzen 7 8700F, 32 GB DDR5. Warm synthetic data, real mapped D3D12 upload heap, GPU readback correctness checked outside timing. Numbers are milliseconds **per benchmark batch**.

| Condition | Guarded single detile, median | Row bands, median | Row bands, p95 | Row bands under 5 ms |
| --- | ---: | ---: | ---: | ---: |
| Quiet | 8.184 | 3.530 | 3.659 | 30/30 |
| Two competing memory workers | 19.439 | 8.960 | 9.478 | 0/30 |

Both paths matched on readback. The synthetic CPU image and held-lease checks also passed. This verified a quiet-machine lab target, not a universal below-5-ms result or a native FPS gain. The test does not establish how often eligible uploads occur in game, coverage on other GPUs, or a fix for building glitches.

## Offline CPU timing

- [Range aggregation harness](https://github.com/heaterzero/Martini/blob/5b0a143ea36c0dd7f332d3ef8ffd066c50472fa0/scripts/martini-range-timing.rs): 12 parity cases. In the tested overlapping scenario, two reuses brought the median from 4.72 to 3.21 μs per modeled submission, including summary creation and destruction. Fresh summaries lost time; dense inputs did not win through 16 reuses. No real submission lock, GPU, or game measured.
- [Top-mip timing example](https://github.com/heaterzero/Martini/blob/350978fa50db23e41920d791e667cf4c536b99cf/crates/larp-formats/examples/top_mip_timing.rs): synthetic inputs through Martini's detile layout in ordinary CPU RAM, not a D3D12 upload heap. Seven valid cases matched bytes and ten rejected inputs preserved the destination. Keep these results separate from the hardware lab.

To repeat the range harness, check out its pinned commit and run `rustc --edition=2024 -C opt-level=3 .\scripts\martini-range-timing.rs -o .\MartiniRangeTiming.exe`, then `.\MartiniRangeTiming.exe`. For the top-mip example, use its pinned commit and run `cargo test --locked -p larp-formats --example top_mip_timing` followed by `cargo run --locked --release -p larp-formats --example top_mip_timing`. Neither launches the game.

## Run a matched gameplay comparison

1. Record each build's source commit, executable hash, and shader pack; note driver, GPU/VRAM, CPU/RAM, OS, and display mode. Keep caches per build and measure warmed runs separately from cold starts.
2. Match the save, route, scene/weather, duration, Series profile, internal and output resolution, upscaler, graphics, mods, cap, and VSync. For native measurements, disable Frame Generation and hold RR, Neural Rendering, and Frame Warp off across builds. If an exact condition cannot be matched, report the difference rather than declaring a winner.
3. Alternate baseline/candidate for at least three distinct warm runs each. Use the same capture method for both and compare equivalent route segments. Record build-level medians and repeat ranges, native FPS, frame-time p95/p99, 1% lows, hitches at 65/100 ms per minute, drops, and VRAM headroom. State how any 1% low was calculated. Label displayed/generated and app-native results separately.
4. Check the same scenes for missing geometry, texture pop-in, and other visual regressions in a separate pass. Crash, dropped work, or changed fidelity invalidates a performance win. A result inside normal repeat variation is inconclusive.
5. Use the [v0.6.0 graphics guide](../development/V060-GRAPHICS.md) and [offline Frame Report](../../tools/Frame-Report.html) for compatible logs; use `node tools/Benchmark.mjs your-benchmark.json` with a compatible manifest as described in the [historical tool notes](../history/BENCHMARK-NOTES.md#martini-050-three-build-release-comparison). Diagnostic tracing can affect timing: run it separately or hold it identical and say so. Do not upload raw logs or personal paths.

Until the same route and settings are verified across builds, report descriptive results only.
