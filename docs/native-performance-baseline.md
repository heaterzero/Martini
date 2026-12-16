# Martini v0.4.0 — native rendering baseline

These preliminary gameplay measurements were collected on the developer's PC. Both tests used 100% internal resolution and Frame Generation disabled during the selected measurement windows.

| Metric | Series S profile · native 1440p | Series X profile · native 1080p |
|---|---:|---:|
| Average measured FPS | 32.15 | 37.93 |
| Median reported FPS | 30.7 | 37.2 |
| Middle 80% of reported FPS windows | 27.1–38.4 | 29.0–47.9 |
| Median CPU frame preparation | 5.5 ms | 5.9 ms |
| Median draw calls per frame | 4,071 | 5,663 |
| Peak sampled VRAM | 9.36 GiB | 8.92 GiB |
| Reported VRAM budget | 14.92 GiB | 14.92 GiB |
| Selected performance windows | 331 | 219 |

**Takeaway:** The two sessions demonstrate a preliminary baseline of roughly 32 rendered FPS at native 1440p using the Series S profile and 38 rendered FPS at native 1080p using the Series X profile. No generated frames are included. The sessions were not matched: the profile, resolution, scenes, and some settings differed. Series X values refer to the selected period after Frame Warp initialization and before Neural Rendering activation. Do not use this table to claim one profile is faster at equivalent settings or that Martini has improved over earlier releases. The observed window percentiles are not frame-level 1% lows.

## v0.4.1 development candidate

The existing asynchronous GPU timestamp profiler can be enabled for diagnostic captures by launching from PowerShell in the extracted Martini directory:

```powershell
$env:LARP_CARD_TIMES = '1'
.\martini-launcher.exe
```

Exit the launcher and remove the environment variable with `Remove-Item Env:LARP_CARD_TIMES` before normal benchmarking. Check the runtime log for the profiler enabled message and timestamp coverage. This diagnostic mode may alter performance; graphics and compute durations can overlap, and missing samples are not zero GPU work. The profiler excludes some work, including copy-queue timestamps and frame-generation work. Existing pipeline/shader reports can guide optimization; no measured performance improvement is claimed.

Remaining engineering work: shader execution, PSO stall prevention, command translation, scheduling, descriptors, ray tracing, DirectStorage, graphics-feature transitions, and memory management. Preserve visual quality, saves and mods; validate matched native FPS and frame pacing with profiling disabled.
