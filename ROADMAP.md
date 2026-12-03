# Foxhound Unified roadmap — revised after 0.10.6.2

Revised 2026-12-02. This replaces percentage targets with bottlenecks measured on the critical path. Every target below is either measured from a log or derived from an objective (30 fps means 33.3 ms per frame). The rest are set from controlled benchmark baselines before a release starts, not guessed.

## Objectives

1. Reach a stable native 30 fps without frame generation.
2. Eliminate the late-session freezes.
3. Reduce CPU and GPU work per frame without sacrificing graphical fidelity.
4. Reduce unnecessary RAM and VRAM consumption.
5. Restore missing graphical effects and improve rendering correctness.
6. Improve compatibility and scalability on lower-end hardware.

## Rules for every release

- **Critical path first.** Work that is not on the path a frame waits for does not raise the frame rate. Before optimising something, show that a frame waits for it.
- **Preserve every necessary synchronization and rendering operation.** No skipped passes, disabled waits, stale-data shortcuts or lowered settings counted as gains. The 0.9.x shortcuts (`VICTORY_WC_NO_BACK=1`, `VICTORY_TEXTURE_NO_WAIT=1`) are not part of any target.
- **Every change is switchable.** The previous behaviour stays behind a switch, so each release can be A/B tested against the one before (tags `v0.10.6.1`, `v0.10.6.2`, and so on).
- **One change per benchmark run.** No unrelated changes in a release.
- **A gain counts only outside the noise band**, measured as the difference between two baseline runs (A against A).
- **Correctness is checked with performance.** Screenshots along a fixed camera path, the count of dropped draws and the WARN counts must not get worse.

## Measured baseline: 0.10.6.1

One 53-minute session (`foxhound-20261202-161448`), on a Ryzen 7 8700F (8 cores), 31.7 GiB RAM, an RTX 5060 Ti 16 GB, the Foxhound preset with DLSS Performance (scene at 960x540) and no frame generation. It is a single run on one route, so these are starting values, not the benchmark baseline. That comes from the protocol below.

| Area | Metric | Value | Where it comes from |
|---|---|---|---|
| Frame rate | frame time, median of 1-s window medians | 46.5 ms (about 21.5 fps while it runs) | `frame_times` lines |
| | frame time, median of the 5-s frame-rate lines | 53.5 ms (about 18.7 fps, hitches included) | `victory_gpu::host` "fps, ms/frame" |
| Submission path | our line's thread (`victory-submit`) working per frame | p50 42.2 ms, p90 58.6 | `queue::behind` "that thread worked" |
| | the submitting thread in its submissions per frame | p50 40.9 ms, p90 56.9 | "preparing per frame, the submitting thread" |
| | preparing in the frame-rate line | p50 32.3 ms, p90 44.1 | 5-s frame-rate line |
| | correlation of frame median with preparing, per window | 0.92-0.96 | cross-log comparison |
| GPU | our work queued on the card ("busy" by the card clock) | p10 18 %, p50 66 %, p90 81 % | card clock line |
| | real GPU execution time per frame | **not measured** | needs timestamp queries |
| Freezes | windows with a frame of 500 ms / 1 s / 2 s or more | 230 / 122 / 37 | `frame_times` |
| | of the 500 ms ones: in the first 25 min / after | 14 / 216 | |
| Memory | private bytes | 26-29 GiB on a 31.7 GiB PC | memory inventory |
| | soft private target (24 GiB) | on from about 5 min, never off | `private_pressure` |
| | working set | trimmed from about 19 to 13 GiB around t = 1,500-1,860 s | launcher memory lines |
| Residency | MakeResident calls and summed time per second | about 1,709 calls, 434 ms; longest wait 514.6 ms | `residency_window` |
| | calls per second when the private target turns on | about 1,350 → 2,200 (0.10.6.0 run: 1,150 → 1,900) | |
| Other CPU work | descriptor sync per frame | median 9.6 ms, but submissions waited only about 0.26 ms for it | descriptor lines |
| | readback pieces per frame | median 576 | buffer transfers line |
| | refresh checks known to copy nothing | 85.6 % of 20.4 million | preparing line |
| Correctness | draws per frame | about 4,650 | 5-s frame-rate line |
| | draws dropped per frame, not on purpose (no host pipeline) | about 516 (11 % of draws) | 5-s frame-rate line |
| | draws left out on purpose (ray tracing without the structure builder) | about 666 per frame | 5-s frame-rate line |
| | unimplemented pipeline creation methods | device slot `0x1c8` (15 distinct pipelines, 16,384+ calls) and `0x218` (13 distinct pipelines, 2,048+ calls) | `victory_gpu::device` WARN |
| | shaders that do not translate | 1 compute shader (`6b82bc7d22016cb5`, wave64 with no wave32 lowering) | `victory_gpu::pipeline` WARN |
| | other gaps | command-queue method `0xb8` not implemented; no stand-in for the indirect light's Miss table | WARN lines |
| | texture coherency | most WARN lines: "a texture picked by index changed after its upload with nothing to tell of it" | `victory_gpu::draw` WARN |

What the baseline cannot say yet:

- what the title's threads do during the freezes (the 0.10.6.2 watchdog answers this);
- whether paging causes them (hard faults are measured from 0.10.6.2 on);
- how much of the card's "busy" time is real GPU execution and how much is queued work waiting;
- which visible effects the dropped draws and unimplemented methods remove.

## What 30 fps requires

A frame has 33.3 ms. Both sides must fit, with margin.

- **Submission path.** `victory-submit` works a median of 42.2 ms per frame (p90 58.6). Holding 30 fps needs its p95 at about 30 ms or below: a reduction of about a third on that one thread, not across the whole CPU. Other threads matter only where this thread waits for them.
- **GPU.** Our work stays queued on the card about 66 % of a 53.5 ms frame, about 35 ms. That is an upper bound: queued work includes waits. If real execution is near it, the GPU becomes the 30 fps limit as soon as the submission path is fixed. So GPU timestamps are measured in 0.10.6.4, before the 30 fps target is final. If they show the GPU blocks 30 fps, the needed GPU work moves ahead of the order below, and this document is revised.
- **Freezes.** For the objective: no window with a frame of 500 ms or more after minute 25 of a 60-minute run, and every freeze that remains explained by a stall report.

## Benchmark protocol

- **Fixed:**
  - the same save, route and camera path;
  - the Foxhound preset with the Further-switches baseline block in `STUTTER-0.10.6.2.md`;
  - frame generation off;
  - the same DLSS mode on both sides of a comparison (at least one pair with DLSS off for the "native" objective);
  - the same driver and Windows build;
  - warmed shader caches;
  - nothing else heavy running.
- **Length:** 45-60 minutes a run, because the freezes began after 25-27 minutes. Compare identical elapsed spans, for example 180-2,700 s.
- **Order:** A, B, A, repeated at least once. The two A runs give the noise band.
- **Tools:**
  - `python scripts/stall_report.py <log>` for the freezes, the card's clock split, memory and stall reports;
  - `python scripts/compare_runs.py base.log cand.log --baseline-start 180 --baseline-end 2700 --candidate-start 180 --candidate-end 2700`.
- **Metrics:**
  - frame time p50/p95/p99 and the 1 % low;
  - windows with frames of 100 ms, 500 ms and 1 s or more, per 10 minutes, before and after minute 25;
  - `victory-submit` work per frame and the submitting thread's preparing;
  - card idle and its split;
  - MakeResident calls and time per second;
  - private bytes, working set and available memory;
  - hard faults per second and the OS video-memory budget and use (watchdog `this second:` lines);
  - DirectStorage queue wait and latency;
  - dropped draws per frame and WARN counts.
- **Correctness:** screenshots at fixed points of the route, compared by eye and by difference. A change that adds dropped draws, black or late textures, missing effects or new WARN kinds fails, whatever it does for speed.

## Releases

### 0.10.6.2.1 — Diagnostic refinement (in progress)

Launcher shortcut defaults off, warning-wait and per-severity log drops, watchdog suspension accounting with guaranteed resume, version 0.10.6.2.1. No rendering change.

**Exit:** builds and tests pass. Then three benchmark runs: A, A again, and A without the soft private target (`STUTTER-0.10.6.2.md`, "Recommended A/B order", step 2). These give the noise band, the first stall reports and the data that sets 0.10.6.3's design.

### 0.10.6.3 — Memory allocation churn

*Why first:* the strongest measured lead.
- When the 24 GiB soft private target turns on, idle pools are freed and remade. MakeResident calls jump by about 60 %, and the frame median rose from 44.9 to 49.8 ms at the same work.
- The target never turns off, because most private bytes are the title's own.
- The working-set trim came shortly before the freeze storm.

*Scope:*
1. **Decide the private-target policy from the A/B.** If running without the target helps and memory stays safe, replace it with one that:
   - counts only our own pools, not the title's commit;
   - has hysteresis (separate on and off levels);
   - trims only memory idle for several seconds;
   - never frees scratch, list uploads or exact copies that are reused within the next frames.
2. **Find who pays for MakeResident:** which threads, how often on the submission path, and how often during freezes. Then keep reused allocations resident instead of making them again.
3. **Measure our own share of private bytes** (mirrors, staging, pools) against the title's, and remove duplicate copies where it is safe.
4. **If the stall reports show paging in the freezes,** reduce our working-set pressure; this becomes 0.10.6.3's main target.
5. **Asynchronous residency (`EnqueueMakeResident`) and OS-budget-driven texture budgets** only if the data shows MakeResident or VRAM pressure on the critical path or in the freezes.

*Exit,* against the baseline noise band:
- after the target's point, MakeResident calls per second and the frame median at equal work return to their earlier level;
- private bytes and hard faults do not rise;
- freezes after minute 25 are reduced, or explained as not memory;
- the old policy stays behind a switch.

### 0.10.6.4 — Submission-thread optimisation

*Why:* frame time follows `victory-submit`'s work (42.2 ms median), and 30 fps needs it at about 30 ms at p95.

*Scope:*
1. **Break the thread's frame down** with the existing per-frame lines, plus spans where they are missing: write-watch questions, refresh flushes, the lists' steps, copies, waits for the submission lock, waits for descriptor records, and the present.
2. **Attack the largest items in order.** Candidates, each kept only if a frame really waits for it:
   - a cheaper path for refreshes known to copy nothing (85.6 % of the checks), for example change-generation tracking;
   - fewer or batched write-watch questions;
   - readback coalescing on the critical path (first find out why the existing `VICTORY_BATCH_BUFFER_TRANSFERS` is forced off by the launcher);
   - descriptor sync, only where submissions wait for it.
3. **Add GPU timestamp queries** to measure real GPU time per frame, to settle the GPU half of the 30 fps requirement.

*Exit:* a measured fall in `victory-submit`'s p50 and p95 work outside the noise band; image and dropped draws unchanged; every change switchable. The 30 fps condition is p95 at about 30 ms or below.

### 0.10.6.5 — Graphical correctness: what is missing and why

*Why:* about 516 draws per frame (11 %) are dropped because they have no host pipeline. Two device methods that create pipelines are not implemented, and one compute shader does not translate. Which effects they remove is unknown, and one warning is not one effect.

*Scope:*
1. **Identify the two unimplemented pipeline-creation methods** (device vtable slots `0x1c8` and `0x218`) from the title's D3D12.X interface, and what their descriptions hold.
2. **Count dropped draws per pipeline key**, and map each key to its pass and render target (and so to the effect it feeds) with a frame capture.
3. **Do the same for:**
   - the compute shader that does not translate (`6b82bc7d22016cb5`);
   - the command-queue method `0xb8`;
   - the missing indirect-light Miss stand-in;
   - the texture-coherency warnings.
4. **Keep the ray-tracing passes separate.** They are left out on purpose (about 666 per frame) because there is no structure builder; that is its own decision.
5. **Write an inventory of visible effects:** which effect, how visible, which warnings feed it, and the cost to fix. Group warnings that feed the same effect.
6. **Fix in order of visibility,** each fix behind a switch, with captures and screenshots before and after.

*Exit:* the inventory is complete, the first fixes land with before/after evidence, dropped draws fall, and frame time does not regress beyond the noise band.

### 0.10.6.6 — GPU and shader efficiency

After correctness, so that efficiency work runs on the final shader set. This moves earlier only if 0.10.6.4's GPU timestamps show the GPU blocks 30 fps.

*Scope:* by measured GPU cost per pass, in this order: redundant copies, barriers that synchronise more than needed (correctness first), register pressure and instruction count in translated shaders, and state changes.

*Exit:* lower measured GPU time per frame with identical images.

### 0.10.6.7 — Lower-end hardware and scalability

*Scope:*
- active-worker limits driven by queue depth and the watchdog's ready-but-not-running counts, replacing fixed pool sizes;
- memory budgets from the OS video-memory budget, with hysteresis;
- feature paths chosen by `CheckFeatureSupport`, not by GPU name;
- a hardware matrix: 4-6 cores with 16 GB RAM and 8 GB VRAM; the 8700F reference machine; and at least one AMD and one Intel GPU.

*Exit:* no regression on the reference machine, and measured improvement on the smaller tiers.

### 0.11.0 — Consolidation

Validated defaults chosen from the A/B results, old paths kept behind switches, and full benchmark and correctness runs on the hardware matrix.

## Decided by data, not in advance

- Whether the freezes are paging, CPU contention, DirectStorage or our own locks. The 0.10.6.2.x stall reports decide this, and it can reorder 0.10.6.3.
- Whether `VICTORY_CORE_PLAN` stays opt-in, becomes the default, or gives way to adaptive limits.
- Whether the GPU limits 30 fps after 0.10.6.4.
- Which effects the dropped draws remove.
