# Wine Dev20 performance and stability roadmap

Implementation must be based on measured bottlenecks, not projected gains. See DEV20.md for current status.

| Priority | Work | Acceptance criteria |
| --- | --- | --- |
| P0 | FG presentation, frame ordering, safe mode changes and lifetimes | No ordering errors or pacer timeouts in controlled validation; preserve supported modes |
| P0 | First-fault diagnostics and D3D12 SDK initialization | Retain earliest relevant fatal fault; validate SDK dependencies and configuration |
| P1 | Command preparation and thin_wait | Attribute critical-path work and synchronization; retain ordering and barriers |
| P1 | Pipeline preparation and caching | Deduplicate requests, prioritize imminent draws, preserve valid cache entries, measure warm/cold starts |
| P1 | Rendering correctness and RR/NR/FG compatibility | Valid resource tracking, descriptors and indirect commands; safe fallbacks |
| P1 | Memory and texture residency | Reduce redundant allocations and copies; no visual regressions |
| P2 | Shader translation, tuning and recovery | Profile before modifying; reversible policies, Quality Lock, no silent quality reductions |

Preserve verified Dev19 improvements and the stock replacement set. Test enabled regression cases, build on Windows and run repeatable matched-scene native-FPS benchmarks separately from generated FPS. Use isolated commits, preserve existing saves/mods/settings/caches, and document all limitations. The goal is consistent native 60 FPS where feasible, improved low-percentile frame rates and fewer hitches at identical graphics settings. No improvement is claimed until measured.
