# VODKA v0.7.6 selective integration audit

Baseline: upstream v0.7.3 (8ae22b02f19c15bf0da60a8f0d4fb076004e88f7). GitHub comparison reports 37 commits through v0.7.6. The comparison includes files for which line statistics were not returned; do not interpret those as unchanged. Upstream source: https://github.com/skuza-oss/vodka/compare/v0.7.3...v0.7.6. Both workspaces declare GPL-3.0-or-later; retain upstream credit and notices.

| Area | Initial finding | Gate before integration |
| --- | --- | --- |
| Command allocator retirement | Martini file matched upstream v0.7.3 blob exactly. Ported v0.7.6 allocator implementation with additional concurrent retirement claim test. Native Windows retains old default; Wine defaults to retirement after 600 resets. | Run regression and Windows build; test Wine resource lifetime and long-session memory separately. One retirement per frame is a rate limit, not proof that release is hitch-free. |
| DirectStorage | File matched baseline; upstream introduces per-queue batch locking, reused file readers, staging floor, request-age priority boosts and starvation escape. | Review lock ordering, completion/close/pager races, budget accounting, priority restore failures, queue fairness and short-read/cache recovery. Port as dependency group, not file replacement. |
| Batched GPU detile | Upstream groups disjoint scratch regions and moves dispatches before texture copies. | Verify aliasing and overlap fallback, barriers, state/lifetime consistency and prewarm memory cost; preserve original-order fallback. |
| Driver/PSO cache | Upstream adaptive cache trimming and startup probe. | Review mapped-view lifetime and driver-specific assumptions, startup cost, error/fallback path and pipeline wait handling. |
| Asynchronous logging | Bounded queue and shutdown/error fallback. | Test stalled output, producer preemption, queue saturation, crash handler and shutdown; verify what flush actually guarantees and report drops. |
| Resource advisor | Upstream F9/F10 advisor has sampling worker, sustain/recovery windows and memory thresholds. | Review stale/missing samples, frame caps and generated FPS, multi-cause classification, polling overhead and compatibility with Martini overlays. Advice is not proof of a root cause. |

The storage, GPU, logging and advisor issues listed are review targets, not confirmed upstream defects. Only allocator retirement has been imported at this checkpoint. Existing Martini-specific branding, telemetry fixes and public packages remain intact. No formal A/B toggling; run synthetic stress, Windows regressions, and real gameplay captures including high-speed traversal. No measured FPS improvements or successful compilation of this port yet.
