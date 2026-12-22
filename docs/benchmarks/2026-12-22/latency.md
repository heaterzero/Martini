# Latency measurements and limitations

Units below are ms unless marked. p50 is median; p95/p99 nearest rank if available. A dash means not collected, not zero. For n<100, nearest-rank p99 ordinarily equals maximum. Distinguish component service time from end-to-end demand and full resource lifecycle. The isolated original baseline or same correct reference is specified for each row; older incorrect shortcuts cannot be a fair speed baseline.

## GPU command preparation and upload

| Scope / condition | Original/correct reference p50 / p95 / p99 / worst | Review p50 / p95 / p99 / worst | Verdict |
|---|---|---|---|
| Combined actual GPU batch, initial n120 each |17.570 /21.366 /25.327 /25.388|7.639 /8.119 /8.468 /8.537|120/120 new under20|
| Combined actual GPU batch, fresh n48 each |17.319 /18.164 /18.258 /18.258|7.430 /7.844 /8.195 /8.195|48/48 new under20|
| Correct expanded 6400 keys ×51 lists vs compact+coalesce, opt2 fresh |21.832 /— /— /22.370|.362 /— /— /.552|real record+submit+wait, plan build +.082 ms|
| Same workload earlier 3 fresh runs, 9 pairs/run |expanded medians28.709/28.666/22.620; marker-only7.489/10.188/7.562|coalesced .502/.530/.349 median; worst .549/.566/.471|plan build .129/.119/.131 separate|
| 64 ranges ×51 lists, fresh opt2 |.238 /— /— /.433|.029 /— /— /.032|plan build .006|
| 6400 ranges ×1 list, fresh opt2 |.365 /— /— /.510|.147 /— /— /.164|plan build .082|
| Naive per-list reference, debug admission only |incorrect shortcut1.140 /— /— /1.834|65.029 /— /— /80.726|rejected as default; unequal correctness|
| Marker-only debug record+submit, 6400×51|114.952 /— /— /144.666|56.947 /— /— /80.427|fails sub20 alone; coalescing needed|
| Occurrence key synthetic map, 6400 entries |.3904 /— /— /.4819|.4898 /— /— /.9565|small correctness cost, not frame gain|
| Compact telemetry debug off/on |OFF p50 8.282/8.572, worst12.191/8.853|ON p50 8.212/8.447,worst12.229/12.072|no meaningful median penalty, tails vary; OFF by default|
| Actual cross-queue gated shader writer/readers |reference ~2001.9|marker2013.7,coalesced2011.8; fresh2012.995|artificial 2s watchdog; correct readback, do not remove dependency|

Compact fixture tests retain 326,400 logical range actions with 51 markers and zero explicit keys; verified 320,000 redundant pending admissions skipped in the relevant separate fixture. Actual dependency hazards, write ordering and lifetime remain. Mixed, invalid, prior-generation, PLANNED and diagnostic cases fall back conservatively. Timing one stress shape is not a title-wide performance claim.

### Single-pass and row-band top mip

Earlier physical D3D12 staged upload pairs (two-pass vs one-pass, medians, exact byte parity):

| Batch | Two-pass | One-pass |
|---|---:|---:|
| RGBA 63×59 (48) |.840|.500|
| RGBA 511×317 (12)|3.384|.944|
| RGBA 2048² (2)|8.812|8.335|
| BC1 1021×773 (12)|2.196|.566|
| BC7 2045×1533 (4)|9.086|5.005|

Exact integrated source, two 2048² RGBA8 mips (32 MiB), 30 paired samples, mapped D3D12 UPLOAD + fenced GPU parity. No actual render; timed allocation, detile/mapped write and retained image.

| Load | Guarded single p50/p95/worst | Row-band p50/p95/worst |
|---|---|---|
| Quiet |8.962 /9.553 /9.593|3.811 /4.458 /4.571|
| Two memory workers |19.129 /28.760 /29.208|11.104 /13.304 /15.002|

All quiet row-band samples under5ms; none of the loaded samples under5. Exact same source, 90 paired samples per condition in three fresh runs, three implementation paths (see CSV):

| Load | Guarded single p50/p95/worst | Row-band p50/p95/worst | Archived RC4 component p50/p95/worst |
|---|---|---|---|
|Quiet|9.118/9.668/10.336|4.046/4.537/4.722|9.226/9.975/10.626|
|Two workers|19.675/28.070/30.222|10.545/13.189/14.021|20.172/27.138/30.529|

Row-band won 90/90 pairs vs the archived RC4 component in each condition. The comparator was an existing adapted archived component, not verified current upstream source; this is **not** a comparison with VODKA 0.9.0 stable or entire runtime. No third-party source or data included. Guarded single and row-band switches OFF at runtime unless requested. Pool prewarm plus first batch 9.445/9.587/9.754ms; outside steady measurements. CPU-only prior tests also passed valid/rejected layout parity and odd compressed rows. Under actual synthetic libdeflate contention, row-band medians quiet3.910, one decoder4.622, two5.005, four6.364; throughput scales, latency trades off. Do not globally cap workers without real workload evidence.

### Heap allocations, first use and retirement

| Scope | Reference | Trial | Interpretation |
|---|---|---|---|
| 37 pairs 1–8MiB, full stock, 40 samples quiet/light |median27.5, worst29.3|median.3, worst.5|whole stock replenishment is separate|
| Same heavier load |41.9/56.1|.3/.5|fully stocked only|
| Dry third batch light/heavy |27.5/29.3;41.9/56.1|11.5/12.7;17.3/20.1|heavy tail >20|
| Retiring as pass starts light/heavy |27.5/29.3;41.9/56.1|26.5/30.0;42.3/47.6|fails20|
| Four small heaps, 24 paired samples, 16MiB heap+1MiB resource each, RTX5060Ti |demand2.554/2.724/2.946/2.946; total same|demand.036/.044/.045/.045; prep2.511/2.751/2.769/2.769; total2.550/2.788/2.808/2.808|cost moved earlier|
| Fresh six-pair small heap recheck |demand2.575/2.738/2.738/2.738|demand.020/.023/.023/.023; prep2.351/2.690/2.690/2.690; total2.373/2.710/2.710/2.710|unchanged scope|

Ready-copy pool stays OFF by default. Stock memory has a real cost (up to 256 MiB GPU +256 MiB CPU on well-provisioned adapter); guarded cap and retirement tests retained. Earlier production session found some long heap passes without any eligible large allocations, so pool does not establish cause. Refill during simultaneous textures raised median .4→.7ms, heavier .6→1.1ms per texture.

PSO exact three-key retention, guarded Auto policy; real offscreen device (no draws). Earlier ready demand18.404→.0576ms median, preparation40.847→65.439ms. Intentional lead trials (three alternating pairs per condition, not game):

| Lead/load | Demand p50 off/on | Demand worst off/on | Total wall median off/on |
|---|---|---|---|
|25ms quiet|18.75/18.68|247.47/19.38|44.34/44.60|
|25ms+2 decoders|22.05/22.28|29.78/23.40|48.17/48.19|
|50ms quiet|15.11/.067|236.49/.071|66.34/50.60|
|50ms+2 decoders|19.16/.082|20.49/.088|70.03/50.95|
|75ms quiet|14.84/.064|15.20/.067|91.67/75.74|
|75ms+2 decoders|18.00/.056|18.32/.067|94.21/75.71|

50/75ms lead 9/9 ready before demand, 25ms none ready. Not a reason to withhold draws or broaden prediction; total preparation/wall >20. No new queue policy accepted. First-use and thin translation timing traces are attribution only (nested timing). Descriptor pass diagnostics observed 73.064ms actual long pass, 26,869 slots; model broad26,869 slots6.822ms, 83,00023.459ms vs sparse .002ms; no causal inference. No unconditional broad pass optimization accepted.

## CPU and storage

Current hardware acceptance: Ryzen7 8700F, 8C/16T; 32GB DDR5, RTX5060Ti16GB/driver621.47, healthy NVMe C and SATA HDD D. Idle GPU ~27°C; CPU thermal state not measured by a trustworthy sensor. Synthetic copy bandwidth is logical data copied, not physical DRAM rate. Nine timed samples per worker count with 64MiB per worker; full byte parity checked outside interval.

| CPU/memory workload | p50/p95/p99/worst ms | Median GiB/s |
|---|---:|---:|
| 1 worker ×64MiB copy |1.935/2.189/2.189/2.189|32.303|
| 2 workers ×64MiB |3.841/4.295/4.295/4.295|32.544|
| 4 workers ×64MiB |7.804/7.960/7.960/7.960|32.033|
| SHA256 16MiB |6.712/6.766/6.766/6.766|2.328|

Earlier 1/2/4/8 memory copy median30.19/32.99/32.82/30.91GiB/s; SHA2562.31/4.49/8.96/17.94GiB/s. Memory throughput plateaus, compute hashes parallelize. Do not extrapolate to game CPU execution.

Verified Microsoft DiskSpd read-only scratch testing, 256MiB disposable C file, 1s warmup+5s data; no raw device. Max is actual observation.

| Storage workload | MiB/s | p50/p95/p99/worst per read |
|---|---:|---|
| NVMe 1MiB seq QD1 |3406.07|.285/.358/.404/10.434|
| NVMe random4KiB QD1 |68.44|.055/.064/.089/.448|

256MiB durable write+flush0.154s/1659.56MiB/s (single short test, not sustained). Earlier 2GiB scratch, 3×8s runs: sequential1MiB QD1 2643.49MiB/s avg latency.378ms p99 1.696; QD4 4217.28MiB/s .948/p99 1.994; random4KiB QD1 51.13MiB/s .076/p99 .122; random64KiB QD16 3196.74MiB/s .305/p99 .623. No fresh D throughput benchmark. Healthy status and fast isolated C reads do not rule out real game queueing/decoding/writeback interaction.

### Shader and HLE paths

- Shader decode+IR: 200 synthetic shaders ×2000 instructions,170.96ms total/.85482ms average per shader; optimizer complex 2000 modules238.59ms total/.11930ms each; large 200 shaders268.37ms total/1.34185ms each. No per-shader tails captured. CPU shader crate identical to tested prior revision; see validation.
- Texture shape cache microfixture exact current generic function and adapted old insert body: warm 32,768 samples/variant p50/p95/p99/max .0001/.0002/.0002/.0336→.0001/.0001/.0002/.0070; cold .0001/.0003/.0004/.0510→.0001/.0003/.0004/.0557. Forced 8,192 calls/variant .0005/.0096/.0135/.0555→.0019/.0099/.0149/.0277; paired +.0009 median, no material speed claim; old4096/4096 duplicate identity, new0/4096.
- DirectStorage accounting corrects a too-small intermediate reservation. No comparable original throughput claim. Diagnostic-only completion traces, synthetic 1MiB raw/zlib/invalid: ordinary medians .075/.239/1.919; diagnostics .086/.262/1.941 (integrated .117/.279/3.084); exact bytes and status, no measured GPU mip landing. Do not interpret as a gain.
- Decoded-cache cap fix: exact optimized 32 cold64KiB entries, batch p50/p99 1.750/2.363→1.793/2.617ms, 13,440 timed batches across regimes, 430,080 byte checks. Correctness, not speed claim.
- Staging refund wake fix: actual worker two rounds; borrowed decode p50/p95/p99 .0098/.0118/.0160→.0069/.0101/.0119; repeat .0098/.0126/.0159→.0069/.0100/.0118. Full mixed batch .10035/.1245/.1622→.09885/.1414/.1644; repeat .10065/.1467/.1643→.09830/.1354/.1593. Refund-to-landing medians .0291→.0309 and .0296→.0308ms, slightly slower. 960→0 failed rechecks across two rounds, byte/status parity. Both HLE fixes accepted for correctness, not FPS.

## Standalone physical DXR

Actual physical RTX5060Ti, DXR1.2, SM6.5 inline RayQuery, Agility620.2. Separate debug smoke6 dispatches/172,032 ray checks; normal 93 dispatches/2,666,496 ray checks exact. No debug errors, failed fence/device removal or stale readback. Each case first fresh allocation build then30 rebuilds on reused allocations; GPU stage timestamps distinct from CPU submission. No original runtime comparison.

| Triangles/instances/rays | BLAS warm p50 | TLAS warm p50 | RayQuery warm p50| CPU record p50 | Submit-fence p50 | First record-fence | Warm p50/p95/p99=max |
|---|---:|---:|---:|---:|---:|---:|---|
|1/1/4096|.033088|.018080|.002624|.0200|.1328|11.9521|.15290/.1702/.1725|
|128/32/16384|.079872|.033920|.003872|.0207|.1989|.2498|.21945/.2717/.2822|
|4096/64/65536|.139456|.037392|.009312|.0223|.2732|.3324|.29570/.3095/.3407|

First tiny invocation 11.7508ms submit-fence, compute PSO creation8.8117ms separately. GPU stage timestamps not additive to overlapping CPU fence times. This is hardware capability/isolated traversal proof, not title ray tracing performance or proof of the compatibility-layer full RT path.
