# Historical Martini benchmark notes

> Preserved from the former benchmark page. These observations and workflows describe earlier builds and are not current release claims. See the [current benchmark index](../benchmarks/README.md).

## Developer capture — December 2026

These are preliminary observations from the developer's RTX 5060 Ti testing of the Dev19-era development line. They are not controlled averages, not a comparison against VODKA, and not proof of performance on other hardware or on the v0.1.1/Dev20 candidates.

| Metric | Observed value |
| --- | ---: |
| Indoor native frame rate (developer confirmed) | 60 FPS |
| Outdoor gameplay (approximate observed range) | 42–49 FPS |
| Indoor displayed frame time | 16.7 ms |
| Displayed 1% low | 29 FPS |
| Displayed 0.1% low | 18 FPS |
| Longest displayed frame | 87.7 ms |
| Internal render resolution | 1472 × 832 |
| Output resolution | 1920 × 1080 |
| Indoor GPU utilization | 75% |
| Indoor CPU utilization | 55% |
| RAM usage shown | 11.8 GB |
| VRAM usage shown | 8.5 GB |
| DXGI budget shown | 14.9 GB |

Source: developer-supplied indoor performance overlay photograph, outdoor gameplay observations, and the December 15 development brief. The indoor metrics were independently transcribed from the supplied photograph; the outdoor FPS range is approximate. Exact binary hash, route, complete settings, cache state and sampling window were not established for this observation. Outdoor Frame Generation status was not independently verified. No raw gameplay images, game files or private logs are included.

## Reproducible benchmarking

Compare the same save/route, driver, game version, resolution, graphics settings and cache state. Record three or more warm runs per build, separately measure cold starts, and measure native FPS with frame generation disabled before testing generated output. Report each run, median and range, frame-time percentiles, 1%/0.1% lows, severe hitches, memory usage, crashes and visual regressions. Do not claim a speedup without matched measurements.

The next development goals are smoother traversal, fewer severe hitches and consistent native 60 FPS where hardware permits; these are goals, not results.

## Martini Performance Intelligence — development scope

Use only Martini builds as the baseline and candidate. No sibling-project installations, benchmarks, or downloads are required. Retain the last validated Martini release as the reference. Record matched build identities, hardware and driver, settings, route, weather, cache state, and at least three separate sessions per group. Frame generation stays off for primary comparisons. Preserve the selected graphics quality; visual correctness and matched settings require human confirmation.

The benchmark gate now also recognizes a pacing improvement at unchanged or improved median FPS, if the repeat ranges demonstrate better 1% low, p99 or hitch rate, the other pacing medians do not regress, and both groups report zero dropped records, nonnegative memory headroom and no increase in maximum texture pressure. A zero/missing hitch threshold is not valid evidence. This is a conservative candidate-for-confirmation, not statistical proof, an automatic runtime change, or a release decision. Confirm in another scene; measure cold starts separately.

Development sequence: (1) offline evidence gate and tests; (2) bounded passive telemetry and correlation with optional PresentMon; (3) hardware/driver-scoped calibration for existing quality-preserving policies, with safe-boundary application and last-known-good rollback; (4) capability-gated memory, pipeline cache, streaming and shader experiments. Unknown, stale or contradictory data cannot authorize a change. Heavy GPU crash diagnostics remain development-only. Do not change graphics settings, bypass resource dependencies or automatically upload telemetry.

The first change extends the existing benchmark rather than adding another advisor. Runtime integration, hardware validation, and measured FPS improvements remain unverified.

### Scheduler fast-path changes

The deferred-list calibration now stores its six paired windows and verdict ratios in fixed-size arrays. Samples that cross the settling boundary, duplicate or out-of-order frame timestamps, counter resets, and pauses longer than two seconds are excluded; interrupted trials restart instead of comparing across a pause. Single-chunk worker notification avoids waking the entire pool when all workers are eligible. Restricted pools still broadcast to avoid lost eligible-worker wakeups, and every cap transition broadcasts under the existing READY lock. These changes do not alter GPU submission order, resource dependencies, quality settings, or the manual override. They target calibration overhead and worker contention; the gameplay impact requires matched measurements. The branch runs scheduler and governor tests without packaging a new release.

### Passive bottleneck detection and actual adapter capabilities

The selected D3D12 device's UMA and cache-coherent UMA flags are queried once at startup, and reported separately from dedicated/shared capacity. Unknown or contradictory flags stay unknown. Existing CPU topology and placement detection are retained, not duplicated. The passive detector reuses native frame and queued-work counters once per existing one-second report, uses fixed storage and try_lock, and emits only transitions after three consecutive valid context-matched observations. Pause, context changes, unknown/invalid inputs, dropped draws and ineligible calibration windows invalidate evidence. Empty clock observations cannot justify a GPU limit; positive queue-time observations remain estimates, not hardware occupancy or a causal diagnosis. No new runtime optimization is selected from these signals; no graphics quality, queue ordering or memory lifetimes change. Logging remains on the existing reporting path, so its real cost still needs measurement. The existing experimental adaptive-quality governor is unchanged. Initial detection is restricted to verified native upscaler context (no FG, RR or warp), with wider support and actual hardware profiling still pending.

## Martini 0.5.0 three-build release comparison

The previous Martini-only tuning workflow remains supported. For the v0.5.0 release gate, add an `upstream` run list for stock VODKA 0.7.7 to the same manifest that uses Martini 0.4.1 as `baseline` and Martini 0.5.0 as `candidate`. Use at least three distinct sessions **per build and per case**. Run `node tools/Benchmark.mjs your-benchmark.json`. The engine rejects reused sessions, unequal requested durations, invalid evidence and mixed build IDs. The optional release case requires exact IDs from the log and these additional fields:

```json
{
  "nativeResolutionVerified": false,
  "frameGenerationDisabled": false,
  "frameWarpDisabled": false,
  "stockRuntimesVerified": false,
  "modsDisabled": false,
  "matchedSettingsVerified": false,
  "visualQualityVerified": false,
  "releaseCase": {
    "profile": "series-x",
    "resolution": "1920x1080",
    "internalResolution": "1920x1080",
    "cacheState": "warm",
    "hardware": "record actual hardware",
    "driver": "record actual driver",
    "baselineBuild": "exact Martini 0.4.1 log build ID",
    "upstreamBuild": "exact stock VODKA 0.7.7 log build ID",
    "candidateBuild": "exact Martini 0.5.0 log build ID"
  }
}
```

Keep all attestations false until the setup and visual comparisons are actually verified. If a reference lacks compatible raw intervals and safety evidence, report descriptive metrics only; use matched native frame capture and validate the capture method before a release claim. The gate does not infer internal resolution or visual fidelity from FPS alone, and passing a single case is not release approval. Use both profiles at each resolution (1080p, 1440p, 4K), with separate cold/warm evidence. No runtime tuning output is generated by a three-build comparison.
