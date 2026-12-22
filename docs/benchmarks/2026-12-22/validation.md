# Validation, correctness, and engineering decisions

The baseline is public source 10058174; private candidate 95ee8d8, with unchanged GPU code from f60178d. No production files, workflow, build output or third-party material are being published by this test-results branch.

## Verified tests

| Scope | Result | Exact provenance / limitation |
|---|---|---|
| Ordinary GPU library, fresh final acceptance |1187 pass,0 fail,61 ignored|candidate source95ee8d8 + test-only offscreen fixture; extra ignored is that fixture|
| Ordinary GPU control and Combined, earlier integrated |1187 pass,0 fail,60 ignored each|f60178d; GPU production source unchanged|
| Diagnostic GPU library |1209 pass,0 fail,60 ignored|f60178d, separate diagnostic binary; unchanged GPU source|
| Formats / pipeline |93 pass,0 fail,2 ignored /8 pass,0 fail|f60178d; same source in final candidate|
| Ordinary final HLE |437 pass,0 fail,4 ignored|95ee8d8, both Sol regressions checked|
| Targeted diagnostics DirectStorage |69 pass,0 fail|95ee8d8, both Sol regressions checked|
| Prior shader library |285 pass,0 fail,7 intentional ignores|7e64b741; shader source byte-equivalent at95ee8d8; prior test binary not blindly reused|
| Prior CPU command thin / sendprep |57 /13 pass|ordinary current GPU suite covers updated source; scheduling correctness, not retail stream replay|
| Prior RT exact-prefix |45 pass;17 other test matches|CPU preprocessing/table behavior and meshlet GPU preprocessing; not DXR traversal|
| Fresh exact physical acceptance |17/17 selected positive tests|dedicated processes, actual GPU readback for heap/descriptor/NR-related compute fixtures|
| Combined original vs candidate physical timing |240 samples earlier,96 fresh, all parity|actual CPU image, full GPU readback, compute checksum, device health; no game|
| Standalone physical DXR |93 timed dispatches2,666,496 rays;6 debug dispatches172,032 rays; all exact|physical DXR1.2 probe, not compatibility layer title|
| Readyheap lifetime soak |60s1287 rounds/40.22GiB each direction and120s2573 rounds/80.406GiB each direction|earlier isolated actual owned-slab/retirement/fenced readback, final live/kept zero, no universal leak claim|

Individual physical positive cases: A/B/A distinct heaps; reversed distinct submits; same-heap reverse, abandoned recording, replay; membership/reset; actual coalescing boundaries; mixed fallback/telemetry; publication replacement lifetime; actual gated compute writer/graphics reader; compact timing; two readyheap lifetime/fence cases; small heap demand timing; GPU framewarp rotation/identity, detile bytes, HDR RCAS output. Some prior shader parity fixtures use default D3D12 adapter rather than explicitly identified LUID. No ignored negatives run blindly.

### Confirmed correctness changes

- **DirectStorage budget accounting** (local2a252d6): larger two-stage intermediate included in reservation, scheduler regressions green. Prevents undercounting, not a guaranteed faster queue.
- **Texture shape cache canonicalization** (local18f4d09): losing concurrent builder retains canonical Arc, drops unused candidate outside lock. Negative/independent keys unchanged. Exact generic microfixture reproduced identity mismatch 4096/4096 old vs0/4096 new.
- **Distinct descriptor heap refresh** (local1a2784c): two real typed SRV cases returned stale bytes for second distinct heap using old frame-wide stamp. Candidate correct B values in both A→B→A and reverse submission. No stale byte shortcut as performance baseline.
- **Same-heap reverse/abandoned ownership** (localf8ff2d6 onward): original first recording could consume refresh stamp despite later reverse order or abandonment. Independent actual typed SRV negative checks reproduced; opt-in correctness reference repaired bytes, but naïve expansion was expensive. Semantic read-set unification (75f9a15), exact actual submission-occurrence key (1e54b8e), immutable marker (ee5bdee) and pending batch-only coalescing (c295182) preserve logical read and dependency semantics. Mixed/invalid ownership and nonempty planned card actions conservatively fall back. Copy/Run/GPU writes clear memo where needed. No cross-queue/submission or post-mutation skip. Cross-queue gated shader write returned exact bytes and retained wait.
- **Guarded large copy heap stock and retirement:** actual positive lifetime tests prove GPU-use fence retirement; telemetry quantifies callers/worker release, not underlying driver destruction. Optional stock memory-pressure guard; not on by default.
- **Texture row-band upload:** exact source from prior local branch7d9adb2, guard on eligible 2048² layouts, two retained CPU-image slots with leases, ordinary fallbacks. Fenced readback and odd/BC guard tests. Single-pass and row-band opt-in.
- **Sol post-checkpoint cache cap** local40015f1: pressure trim cannot be undone by a racing decode publishing using obsolete cap; reread current cap under shard lock without sampling Windows or acquiring another shard lock. Actual regression and matched HLE byte checks.
- **Sol staging wake** local07abec5: only return of genuine charged staging budget wakes waiters, not borrowed/already-refunded jobs; 960→0 failed rechecks on isolated worker test. Actual regression verifies exact bytes/status order. Both accepted in95ee8d8 with their regression tests, not performance-promised.

## Rejected or unproven experiments — not included

| Investigation | Observed evidence / decision |
|---|---|
| Range-summary cache (Dec21) | Rust production aggregation-body model: dense fresh0.14×, dense16 reuse0.73×; overlap2 reuse1.45×,16 reuse4.72×. Correctness oracle passed12 cases but blanket cache loses at dense/low reuse; no integration. Initial PowerShell parity8; no GPU/lock measurement. |
| Naive same-heap per-list expansion | 6400×51 admission median1.140 (incorrect shortcut)→65.029ms correct, 326,400 admissions; reject blanket expansion, use guarded compact candidate. |
| Compact marker without coalescing | debug total median56.947ms, correct expanded114.952ms, still above20; coalescing improves safe pending batch only. |
| Shader optimizer generic candidate | opt2 nine AB/BA pairs, large256.48→255.81ms/200 shaders, only5/9 wins; complex230.99→240.41ms/2000,1/9. reject. |
| Merge-body and fact-check candidate | fact-guard large256.22→256.19ms/200,4/9 wins; complex232.69→234.42ms/2000,5/9 wins. Full285 shader regressions and byte parity pass but no robust gain. |
| Shader proof memo and CSE hash-fold | proof memo rejected; CSE large254.75→253.81ms/200 (5/9), complex232.31→236.51ms/2000 (4/9). No optimizer change. |
| Row-band contiguous macro rows / tile-strips | exact baseline quiet3.640/loaded9.989ms median; candidate A3.608/10.117, B3.637/10.533. Both loaded p95 regressed, parity passed; reject both. |
| Native asynchronous copies, large | 16 textures CPU record .01655→.0131ms, GPU .0152→.015168;64 textures CPU .06735→.0539, GPU .095728→.101024 (slower). 120 paired samples, exact bytes, reject no meaningful total gain. |
| Native async small-copy |14 cases×30 pairs/840 measured samples, full byte parity. 64×4KiB texture complete medians.11915→.10730ms; best paired saving .0118ms in16KiB texture;64×64KiB texture p95.3842→.5455, worst.3858→.6658, paired median worsened .0061ms. Reject due tails. |
| Dense bitset descriptor selector | actual full passes 4096 slots .4280/.6877/.7273→.4142/.6194/.6320ms p50/p95/max;26869 2.8542/3.5220/3.6879→2.6883/3.0065/3.4070;83000 15.0953/19.5187/19.8228→16.7719/19.0565/19.3627. Correct slot parity but nonrobust benefit/large-case median regression. Reject; remaining sparse/overflow cold tests not represented as passed. |
| Paced used-root retirement | same 37 pairs: quiet full-stock total median129.392→134.294ms paced; loaded125.041→137.608. Used-root release quiet5.611→21.373, loaded5.542→21.061. Foreground p95/max no robust benefit, reject. |
| PSO scheduling changes | exact-key retention correct, 50ms lead helps first demand. Bumping one key earlier moved queue wait into service time, latest all-three publication ~45.05→44.91ms quiet/50.54→51.18 loaded; speculative order sensitive to predicted deadlines. No queue policy change. |
| Integrated HLE→GPU landing combined fixture | blocked/not completed; HLE completion and GPU upload separately validated, never sum them into combined real-title streaming. |

No new production candidate accepted after95ee8d8. Independent probes and rejected variants are not shipped. The private review retains full graphics quality; no promise of fewer building glitches in real title until matched visual capture. Sufficient evidence is correctness + scoped paired distributions, not a synthetic aggregate of unrelated "ms" metrics.
