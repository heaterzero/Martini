# Darner as a reference project

> **Review status (2026-12-03).**
> - Independently reviewed once: verdict "fit after corrections", with 25 corrections.
> - Each correction was checked against the code and the log before it was applied.
> - One was applied only in part: the count of wait sites (see "Darner `host.rs`" below the table of files).
> - Three were overtaken by later evidence and applied in updated form:
>   - the XCL source commit and authors, now established by separate provenance work;
>   - the remediation branch, which now exists;
>   - 7(e), on which tests belong to the derived code: applied for the decoder's tests; `console_insn.rs`'s tests have no counterpart at `6b9f2ba` per the provenance work.
> - A QA pass followed (25 points). Each was checked before it was applied. Where the check gave a different line or figure, the checked one is used. The point on whether ROADMAP.md and the provenance record land with this document is applied in its "not yet landed" form (finding 1, "Status").
> - Awaiting review by the owner and outside reviewers.
> - Nothing from Darner has been imported.

**What.** Darner (https://codefloe.com/TrustNo1/Darner), snapshot `Darner-main.zip` of 2026-12-02, GPL-3.0-or-later.
- The revision of the snapshot is not recorded here (not established). Check the zip comment, for example `unzip -z Darner-main.zip`, which for git-archive zips holds the commit ID.
- Darner's history was restarted on 2026-12-01 (Darner `CREDITS.md:3-5`).
- Its contributors are listed in its `CREDITS.md`.

**Relationship.**
- Darner says it moved onto `readmet3xt-lab/foxhound` commit `02fc18a` on 2026-11-26 (Darner `README.md:2083-2087`).
- `02fc18a` is not in our local history, whose root is `e736ab1` of 2026-12-02. It is also not in a partial clone of `readmet3xt-lab/foxhound` (main, next and tags) made for the licence check.
- So neither the common ancestor nor the direction of the code the two trees share is established here.
- Seven of the eight files studied exist only in Darner. `residency.rs` exists in both: ours has 271 lines and Darner's 1,017. About 200 of our lines also appear in Darner's file; the exact count depends on the matching method.

**Method.** A read-only comparison:
- six readers compared the files with our code at branch `v0.10.6.2.1-diagnostic`;
- a synthesizer ranked the candidates;
- an independent skeptic tried to refute each recommendation;
- an independent reviewer then checked the whole document (see "Review status").

Nothing was built or run, and nothing from Darner has been imported. Every adoption below still needs its own switch, regression tests and controlled A/B (`REFERENCES.md`, `ROADMAP.md`).

**Citations.**
- **Our code:** paths at commit `c3d0319` (branch `v0.10.6.2.1-diagnostic`).
- **Darner:** "Darner" followed by a path in the snapshot.
- **The log:** `log.txt:<line>` is the 0.10.6.1 session log of 2026-12-02/03 (launcher 0.10.6.1, 23:14:49 to 00:08:15 UTC, 53.4 minutes). It is not in the repository.
- **"Reproduced":** the figure was recomputed for this version from that log, or for `bc7dict.py` from `bcpack-tables.bin`, with the reviewer's scripts (`split14.py`, `eqwork.py`, `resid.py`, `due.py`, `spare.py`, `mapped.py`, `bc7dict.py`, and from the QA pass `resid_ext.py` and `hostlists.py`; not in the repository).

## The eight files

| Darner file | What it does there | Our equivalent | Verdict |
|---|---|---|---|
| `crates/darner-gpu/src/host/uav_pool.rs` | A pool of device-local scratch buffers in power-of-two size buckets. It retires buffers after the card has finished with them, trims by window, and is on by default (`DARNER_UAV_POOL`). It is used only for "overwrite before read" consumers, because pooled buffers keep stale bytes. | No general pool. `Host::uav_buffer` (`host.rs:12422`) makes a committed resource, then waits for MakeResident and the mapping. Some consumers have pools of their own (`BATCH_POOL`, card steps' `POOL`). | **Conditional.** Only if per-call-site counters (0.10.6.3) show that `uav_buffer` churn matters. |
| `crates/darner-gpu/src/host/recycle.rs` | An opt-in recycler of list upload and shared buffers, switched on by `DARNER_BUFFER_POOL=1` (Darner `host/recycle.rs:1-2, 24-28`). It keeps one lock per kind (`POOLS[3]`, `recycle.rs:67`) and checks reference counts under it (`recycle.rs:85`). It takes effect only when `DARNER_UPLOAD_POOL_MB=0` (Darner `host.rs:14514-14538`). | Our list-upload and send pools. | **Skip.** |
| `crates/darner-gpu/src/host/sweeper.rs` | An opt-in sweep (`DARNER_SWEEP_OFF_THREAD=1`, off by default) on a thread of its own. It has a mailbox where the newest request wins, cooperative 5 ms slices, and per-step and per-lock timing. | `sweep()` (`host.rs:453-515`) runs inline on the submitting thread, under the submission lock, before a submission starts (`host.rs:7122-7145`), at most once a second (`host.rs:460-469`). It relies on nothing being in flight (comment at `host.rs:7124-7127`). | **Adopt the per-step timing now** (candidate 3). Moving the sweep off the thread is deferred until that timing shows it matters. The log has no timing of the sweep alone (see candidate 3 for the nearest figure, an upper bound). |
| `crates/darner-gpu/src/cardledger.rs` | Additive accounting of every host D3D12 allocation in 32 kinds (Darner `cardledger.rs:49-120`), compared with DXGI's local and non-local use. Lifetimes are tracked through a COM private-data notice. It only counts and decides nothing; it writes a summary every 5 s. What the driver, DLSS and Streamline hold is not counted (`cardledger.rs:23-26`). | `MADE`/`ALIVE` counters, the memory inventory line, the 0.10.6.2 video-memory figures. No per-kind VRAM split. | **Port the counting core** for ROADMAP's "VRAM by subsystem" (0.10.6.3). Churn counters and our call sites are new code. The watchdog reads it from atomics; it is not formatted on `victory-submit`. |
| `crates/darner-gpu/src/compilemem.rs` | Measures driver memory per pipeline compile by sampling private bytes while compiles run, and learns an expected cost per compile (first guess 1 GB). Its admission gate starts a compile only if the commit the PC can still promise, less the running compiles times that cost, stays above the commit floor. Under the free-RAM floor, compiles go one at a time (Darner `compilemem.rs:1-30, 110-119`, with `memguard.rs`). | None. Every compile starts at once. | **Admission gate, with a cost estimate:** reimplement it for the 16 GB tier in 0.10.6.7 (candidate 7, high risk). **The meter as a separate report:** not adopted; its cost estimate becomes part of candidate 7. The earlier claim that it measures almost nothing with warm caches is not established: our log has no compile-memory data. |
| `crates/darner-gpu/src/residency.rs` | Commit growth from the page file, texture-prefetch pressure from commit only, host-RAM classes, idle host-texture sweeping by headroom, and a placement ledger. It has **no** private target. Asynchronous residency and residency priority are not in this file but in Darner's `host.rs` (note below). | **Exists in both trees.** Ours has 271 lines, about 200 of them also in Darner's 1,017-line file. Ours adds the soft private target (`residency.rs:10-54`; Darner has no private target anywhere in `darner-gpu`). `allocation_error` is in both files (ours `residency.rs:78-82`, Darner `residency.rs:185-189`). `RESIDENT_FAILURES` and the 0.10.6.2 stall marker (`stall::making_resident()`) are in our `host.rs` `resident()` (`host.rs:349-353, 373`), not in `residency.rs` (all kept). | **Ideas for the private-target redesign** (0.10.6.3 scope 1): texture prefetch should not follow our private target (finding 4). |
| `crates/darner-gpu/src/host/frame_log.rs` (with `crates/darner-gpu/src/bench.rs`) | A per-frame benchmark record: one CSV row per presented frame. It has 110 documented columns, of which 11 are reserved second-phase columns written empty (`bench.rs:214-326`; `PHASE_TWO` at `bench.rs:330-342`). Rows are built from atomics and written on a thread of their own. Off by default (`DARNER_BENCH_CSV`). Darner's `cardmeter.rs` adds GPU timestamps per kind of list. | Per-window lines (1 s and 5 s) and the 0.10.6.2 `this second:` line. `compare_runs.py` cannot give true per-frame percentiles. | **Adopt the idea** for the benchmark protocol (0.10.6.3). `cardmeter` is the reference for 0.10.6.4's GPU timestamps. |
| `crates/darner-formats/src/bcpack_goldens.rs` | Runs 1,076 synthetic BCPack cases (BC1-BC7) and checks each output's length and FNV-1a hash (`bcpack_goldens.rs:6-11, 37-45`). They come from Mandy's synthetic fixture (Darner `docs/bcpack.md:56-61`): <br>- 950 streams from an independent symbol encoder, with expected bytes from GDK `BCPackDecompress`; <br>- 126 GDK compressor/decompressor round trips of synthetic blocks. <br>So the hashes are GDK output. | `victory-formats` BCPack unit tests, including `bc7_dictionary_indices_line_up` (`bcpack.rs:1702-1712`). An ignored test, `reference_chunks`, compares with reference outputs kept outside the repository (`bcpack.rs:1675-1699`, `VICTORY_BCPACK_CASES`). | **Use for 0.10.6.5 texture correctness only after the owner changes the asset policy** (`REFERENCES.md` rule 6). Our decoder differs from Darner's base `829188e` in the BC7 dictionary read (finding 2). |

**Darner `host.rs`, not `residency.rs`.**
- **`DARNER_RESIDENT_LATER`** (asynchronous residency, off by default, Darner `host.rs:700-712`): **skip**. Darner has not measured it (Darner `README.md:731`: "Not measured."). It needs about 14 wait sites:
  - 3 calls of `host::settle()`: `compose.rs:323`, `descriptor/host.rs:6739` and `draw.rs:6692`;
  - 11 calls of `before_send()`.

  The review counted 17, including Darner `fence.rs:208, 233, 251`. Those three call a local closure that calls `host::settle_for_fence()` (`fence.rs:201-205`), not `host::settle()`, so they are not counted here.
- **Residency priority** (`DARNER_RESIDENCY_PRIORITY`, Darner `host.rs:524-600`): an idea for 0.10.6.7. Darner's README marks it as risky with little RAM (Darner `README.md:730`).

## The seven verified candidates

Each is a separate change behind a `VICTORY_*` switch. The old behaviour is kept, and the ROADMAP benchmark protocol is run before the change becomes a default. None is part of 0.10.6.2.1. "Expected benefit" is a hypothesis to be measured, not a result.

### 1. Low-water trimming of spare pools (0.10.6.3, scope 1)

- **What.** Keep pooling under pressure. Trim only the bytes nobody took during a whole window, and keep a warm floor.
  - In Darner the window is 1 s under pressure. It is 10 s only with `DARNER_ALLOCATOR_TRIM=1`.
  - Darner has no private target: its trims follow system pressure.
  - Darner credits the mechanism to skornuta's memory stack (Darner `host.rs:2922-2923, 3951-3953`).
- **Expected benefit (hypothesis).** Less allocation churn after our soft private target turns on.
  - **MakeResident calls** rose from about 1,350 to about 2,200 a second in the windows right after that point in the 0.10.6.1 log (`STUTTER-0.10.6.2.md:97`). Reproduced: a median of 1,327 over the last 60 windows before. The 2nd to 10th windows after had 2,094 to 2,351 (the first window after had 1,093).
  - **That level did not last.** The median of the first 60 windows after was 2,010 a second, and of all 2,672 windows after, 1,828 (reproduced).
  - **Frame median.** `STUTTER-0.10.6.2.md:97` (and `ROADMAP.md:156`) gives 44.9 to 49.8 ms. That figure compares 60 one-second windows either side, at about 45,000 translated list calls per frame. The 49.8 ms was not reproduced; its filter is not recorded.
  - **Recomputed for this document:** 44.9 to 48.9 ms without a filter. With the windows filtered to 40,000-50,000 calls or a narrower band, 43.4-43.8 to 48.5-48.9 ms.
  - Either way this is a correlation in time (the scene may have changed too), as STUTTER says.
  - Whether the change also reduces the bury-aside fallbacks (finding 3) is not established.
- **Risk.** Low for rendering: pool policy only. But the change keeps memory under the very pressure that triggers trimming.
  - **Current caps.** We allow 128 MiB of spare scratch chunks (`SPARE_MOST`). With `VICTORY_KEEP_FREED` we allow 1 GiB (`SPARE_KEPT`, `host.rs:2371-2374`), and that switch is on by default (`host.rs:383-390`).
  - **The 0.10.6.1 log (reproduced).** `spare_scratch_bytes` averaged 117.9 MiB in the 258 memory-inventory samples without pressure. It was 0 in 2,372 of the 2,373 samples with pressure.
  - **The change must state the most it keeps under pressure.** Proposed: a warm floor never above `SPARE_MOST` (128 MiB), lower if the low-RAM run calls for it.
- **Dependencies, licence and attribution.**
  - Reimplement it in our `Spare` (`host.rs:2391`) rather than port it.
  - Credit both Darner and skornuta (`skornuta/victory-memory-stack` `57fb136`, which Darner records as "GPL-3.0"; its repository location is not recorded by Darner). Confirm "-or-later" before copying any line (`REFERENCES.md` rule 1).
  - It must follow the private-target A/B (`STUTTER-0.10.6.2.md`, A/B step 2).
- **Validation.**
  - **Unit tests:** take/give/trim sequences; bytes taken in the window are never trimmed; the floor holds and never exceeds the stated cap under pressure; a full trim at critical commit.
  - **A/B:** on/off against the baseline. Compare:
    - MakeResident calls per second after the target's point;
    - the frame median at equal work, stating the call-count filter;
    - frame p95 and p99;
    - windows with a frame of 100, 500 and 1,000 ms or more;
    - `victory-submit` p95;
    - `spare_scratch_bytes` and private bytes;
    - minimum available memory and commit headroom;
    - working-set trims and hard faults;
    - bury-aside fallbacks (finding 3).
  - **Then a run on the 16 GB matrix PC.**

### 2. Card ledger counting core (0.10.6.3, memory accounting)

- **What.** Count every host D3D12 allocation by kind as a partition: each byte is counted once and moves between kinds. Kinds include textures, host copies, list scratch, uploads and render targets. Compare the sum with DXGI's local and non-local use.
- **Expected benefit (hypothesis).** ROADMAP's "VRAM by subsystem", and the data to decide where memory goes before cutting anything. It does not answer "who pays MakeResident"; that needs per-thread counters (0.10.6.3 scope 2).
- **Risk.** Low for rendering, because it only counts. The overhead is more than one atomic per allocation. For each committed resource, Darner:
  - calls `GetHeapProperties`, `GetDesc` and `GetResourceAllocationInfo`;
  - makes a `QueryInterface` (`cast`);
  - allocates a boxed notice and calls `SetPrivateDataInterface` (Darner `cardledger.rs:878-890, 936-970`).

  MakeResident calls, only a rough proxy for allocations, had a median of 1,206 a second over all windows before the private target and 1,828 over all windows after it in our log, with single windows up to 3,327 (reproduced). So the cost must be measured, not assumed.
- **Dependencies, licence and attribution.**
  - Port Darner's `Ledger`, `Row`, `Kind` and lifetime notice (GPL-3.0-or-later), with the header in `REFERENCES.md`.
  - Our call sites and kinds are new code. Darner's pool kinds (SMALL, PARKED, UPLOADS, SHARED) do not exist in ours.
  - The 0.10.6.2 watchdog reads it from atomics; it is not formatted on `victory-submit`.
- **Validation.**
  - **Unit tests:** partition sums, moving bytes between kinds, saturating subtraction. A device test (WARP) that makes and frees resources and returns to zero.
  - **The DXGI comparison in a real run, with a pass/fail rule.** Proposed, to be confirmed with the owner:
    - The ledger's local sum never exceeds DXGI's local usage by more than the allocations made between the two reads.
    - The remainder, DXGI minus the ledger, is what the driver, DLSS, Streamline and uninstrumented sites hold (`cardledger.rs:23-26`). Measure it in a baseline run with DLSS on and off.
    - A later run fails if the remainder leaves that baseline range, or grows steadily in a steady scene.
  - **An A/B for overhead only:** `victory-submit` work and frame time within the noise band, at the measured allocation rate.

### 3. Per-step timing of the sweep (0.10.6.3, before any background sweep)

- **What.** Time each step of our once-a-second `sweep()` (`host.rs:453-515`) and how long it holds each lock. Separately, time the settle made for the sweep on the late-free-present path (`host.rs:7135-7139`). Darner times steps only on its optional sweep thread; we add the timing to the inline path.
- **Expected benefit (hypothesis).** Decides with data whether the sweep should leave the submitting thread.
  - **The only figure today is an upper bound.** It is the submitting thread's stage "the heaps' records and what is swept" (`SPLIT[14]`, `host.rs:9451-9455`), booked between `host.rs:7085` and `7156` and logged by `host.rs:9558-9596`.
  - Besides the sweep, that span contains the descriptor heaps' records, the two-queue probe and, when it happens, the settle made for the sweep (`host.rs:7121, 7135-7139`). So the upper bound already includes the settle that this candidate times separately.
  - **Averaged per frame over each 1-s window** (2,946 windows, reproduced): p50 0.3 ms, p90 0.4, p99 about 4.5 (4.5-4.6 depending on the percentile method).
  - **Its maximum** is 15.3 ms per frame, about 260 ms over a 17-frame window (`log.txt:27687`). That is the window of the one-time trim at the private target's onset, whose longest frame was 313.8 ms (`log.txt:27661`).
  - **The 313.8 ms is a frame, not the trim's duration.** The trim's own log lines are about 235 ms apart (23:19:41.447 to 23:19:41.683, `log.txt:27656-27658`).
- **Risk.** Very low: measurement only.
- **Dependencies, licence and attribution.** None from Darner beyond the idea. Credit it in the commit message.
- **Validation.** Accounting unit tests. An A/B for overhead only. In a real run, name the step that dominates the onset trim, and report the settle made for the sweep separately.

### 4. Per-frame benchmark record (0.10.6.3, measurement)

- **What.** One CSV row per presented frame, holding:
  - frame time;
  - `victory-submit` work;
  - preparing;
  - the card-clock split;
  - memory every few frames.

  Rows are built from atomics and written on a thread of their own, to a file outside the repository. Off by default (for example `VICTORY_BENCH_CSV=<path>`).
- **Expected benefit (hypothesis).** True per-frame p50/p95/p99 and 1 % lows, and per-frame critical-path figures for every later A/B. The 1-s and 5-s lines cannot give these (`compare_runs.py` says so).
- **Risk.** Low. One more atomic per counter swap. When the writer is behind, rows are dropped rather than waited for, and the drops are counted.
- **Dependencies, licence and attribution.**
  - The idea and the column documentation come from Darner's `host/frame_log.rs` and `bench.rs` (110 columns, 11 reserved). Credit Darner.
  - Our counters need monotonic totals beside the per-window swaps, so that the record and the window lines do not take each other's numbers.
- **Validation.** A column-documentation test, delta arithmetic, and lost-row counting. An A/B for overhead only. Then a cross-check against the window lines in one run.

### 5. BC7 dictionary index read, then BC2 and omitted-flush-zero handling (graphical correctness, 0.10.6.5)

- **What.**
  - Our decoder skips the 16-bit word after the widths in each BC7 dictionary record and reads 31 indices (`crates/victory-formats/src/bcpack.rs:225-230`).
  - Darner reads 32 and takes that word as pixel 0's index. Darner's comment attributes this reading to Microsoft's decoder (Darner `crates/darner-formats/src/bcpack.rs:522-528`).
  - Darner says its base `829188e` already read 32 indices, "fixed in `f9de61c5`" (Darner `docs/bcpack.md:10-13`).
  - Darner also adds BC2 support, an output budget per lane, and acceptance of omitted flush zeros (Darner `docs/bcpack.md:15-25`).
- **Expected benefit (hypothesis).**
  - **BC7.** This applies only if the GDK reading is right.
    - Then the BC7 blocks that take their index reference from the dictionary (`pick()`, `bcpack.rs:493-497`, used at `bcpack.rs:834`) decode with a reference misaligned by one pixel. Ours is one pixel early relative to the GDK reading.
    - Ours also uses the first stored index for pixel 0, where the GDK reading uses the widths word. And ours places the 16th stored index in set 0, where the GDK reading spills it into set 1, which no entry uses.
    - The reference is combined with residuals (`add_index`, `bcpack.rs:848`). So the result is wrong index values in those blocks, not a uniform shift of whole textures.
    - Whether the title uses such blocks at all is not established.
  - **BC2: none observed in the 0.10.6.1 log.** Every DirectStorage decode failure, including "unsupported BC format" (`bcpack.rs:262`), is logged as WARN "dstorage: request failed" (`crates/victory-hle/src/modules/dstorage.rs:1503-1515, 1546-1548`). The log has none.
- **Risk.** Medium. The change alters texture bytes, and it is wrong if the 32-index reading is wrong. Finding 2 gives the evidence on both sides; nothing is imported before it is resolved.
- **Dependencies, licence and attribution.** All of the following are as Darner records them:
  - **The 32-index read.** Darner (GPL-3.0-or-later). `f9de61c5` precedes Darner's base `829188e` (Darner `docs/bcpack.md:10-12`). It is presumably in the VIctory-NVIDIA lineage (inferred from Darner `docs/copy-bridges.md:257, 267-270`, which never names `f9de61c5`). Its repository and content are not inspectable here. Its licence is GPL-3.0-or-later as stated by Darner, not independently verified.
  - **The lane scheduler and the BC2 reconstruction** are adapted from Mandy pull request #2567 at revision `cb947eac0d1b46ac8a5938d06a17fe7bd95cfe12` (https://github.com/ProjectLeonida/mandy/pull/2567). GPL-3.0-or-later per Darner `docs/bcpack.md:37-40`.
  - **The lane scheduling algorithm** originates in Microsoft `silicon-rans` (https://github.com/microsoft/silicon-rans) `mdu_minirans.v` at revision `2f6827d`: MIT, "Copyright (c) Microsoft Corporation." (Darner `docs/bcpack-third-party.md:6-7, 34-41`). Its notice must be carried.
  - **The BC2 constants and reconstruction** come from Xbox2Windows pull request #3293 (https://github.com/R0Y00/Xbox2Windows/pull/3293, Darner `docs/bcpack.md:43`) at revision `d049001ab9a906588f47868277b77e9a00e27053`: MIT, "Copyright (c) 2026 Xbox2Windows contributors" (Darner `docs/bcpack-third-party.md:3-32`, `bcpack_bc2_tables.rs:1-3`). Carry the copyright and permission notice; `LICENSE-MIT` is an allowed file name in our repository policy (`xtask/src/policy.rs:27`).
  - **How it was written.** Darner says the work is not presented as strict clean-room, and that its research included inspecting a developer implementation (Darner `docs/bcpack.md:48-49`). It also says: "Implementation and review were AI-assisted with Codex" (Darner `docs/bcpack.md:40`).
  - **The goldens.**
    - What they are: 950 encoder streams whose expected bytes are GDK `BCPackDecompress` output, plus 126 GDK compressor/decompressor round trips (Darner `docs/bcpack.md:56-61`). So the hashes are GDK output, and 126 of the inputs are SDK compressor output.
    - What the policy allows: only "synthetic test data generated by our own code" (`docs/asset-policy.md:24`), with one stated exception, the format tables. It adds that nothing else of that kind is accepted (`docs/asset-policy.md:26-35`).
    - So the goldens need the owner to change the policy, not just a decision.
- **Validation.**
  - **First, find out whether any texture is affected.** In a real run, log decode counts per BC format and per use of a dictionary index reference, before any before/after capture.
  - **The goldens as a hash ratchet:** no case that passes may start failing. They store only a length and an FNV-1a hash per case (Darner `bcpack_goldens.rs:6-11, 44`).
  - **Byte-for-byte comparison needs the expected outputs.** Darner says they are in Mandy's fixture `tests/fixtures/bcpack-standalone.txt` at `cb947eac` (Darner `docs/bcpack.md:63-65, 95-103`; not inspected here). Without them, our decoder can still be checked against the 334 BC7 hashes outside the repository (finding 2, first step).
  - **Update or replace `bc7_dictionary_indices_line_up`** (`bcpack.rs:1702-1712`) explicitly, with the reason, if the read changes.
  - **Decoder unit tests updated.** Before/after captures of affected textures, if there are any. Rendering regression frames.

### 6. GPU timestamps per list kind (0.10.6.4, item 3)

- **What.** Timestamp queries around our lists, booked by kind a little later, as Darner's `cardmeter.rs` does.
- **Expected benefit (hypothesis).** The real GPU execution time per frame that ROADMAP needs before the 30 fps target is final. The card clock only gives an upper bound (about 35 ms queued per 53.5 ms frame, DLSS run; `ROADMAP.md:101`).
- **Risk.** Low for rendering: measurement only. Three costs and limits:
  - Copy-queue timestamps need `D3D12_FEATURE_DATA_D3D12_OPTIONS3` support (`ROADMAP.md:50`). Without it, only the direct queue can be measured.
  - Lists on the two queues overlap, so per-kind sums can exceed the frame time.
  - Darner uses two queries and a resolve per list (Darner `cardmeter.rs:22-24`), and our log shows a median of about 216 new host lists per frame (p10-p90 198-233) over the session's 2,946 windows (reproduced; for example `log.txt:27642`). Query heaps, resolves and readback therefore add measurable GPU and CPU work.
- **Dependencies, licence and attribution.** The idea from `cardmeter.rs`; credit Darner. Our queues and list kinds differ.
- **Validation.**
  - Timestamp arithmetic and query-heap reuse tests.
  - A capability check for copy-queue timestamps.
  - An overlap rule: report per-queue totals and the union of busy intervals, never a plain sum across queues.
  - Native and DLSS runs, cross-checked against the card clock.
  - An A/B for overhead that counts resolves per frame.

### 7. Compile admission gate (0.10.6.7, lower-end hardware)

- **What.** Before a driver pipeline compile starts, check two things:
  - the commit the PC can still promise, less the running compiles times an expected cost per compile, against a commit floor;
  - free RAM against a soft floor.

  Then allow, throttle or defer the compile, and retry a deferred compile later.
  - The expected cost is learned, as Darner does: private bytes are sampled during compiles, with a first guess of 1 GB (Darner `compilemem.rs:16-21, 110-119`). A fixed guess is the alternative.
  - A gate on the floors alone is not enough: a dozen workers would all pass the floor at the same moment.
- **Expected benefit (hypothesis).** Fewer out-of-memory failures and less paging on 16 GB PCs, with cold caches and in `victory warm`. The 0.10.6.1 log had no out-of-memory refusals on the 32 GB reference PC, so nothing is expected there.
- **Risk.** High.
  - A deferred compile must never be stored as failed.
  - In Darner, a deferred pipeline's draws are dropped until it is retried (Darner `pipeline/make.rs:517-534`). So deferral itself can leave geometry missing for a while.
- **Dependencies, licence and attribution.** Reimplement; do not port. Credit Darner for the idea. Darner's version depends on:
  - `memguard.rs`: the floors, `Verdict`, and the per-thread deferred flag (Darner `memguard.rs:58-99, 146-150`);
  - its call sites in `pipeline/library.rs:985, 1047`;
  - a deferral path through `make.rs`, `refused.rs` and `pipeline/host.rs`.

  Our pipeline maker must first treat a deferred or out-of-memory build as retryable.
- **Validation.**
  - Admission decisions over synthetic figures.
  - Proof that a deferred compile is retried and never stored as failed.
  - Dropped draws per frame (no host pipeline) and pipeline waits.
  - A warm-cache no-regression A/B on the 32 GB PC.
  - On the 16 GB matrix PC with cold caches: compiles refused or deferred, out-of-memory errors, and time to first frame.

### Measurement steps that need no Darner code

The comparison suggested two:

- **NVIDIA card memory in private bytes.** Before deciding the private-target policy, check whether the card memory we hold through the driver counts in our private bytes. Our diagnostics build already has the memory map (`copystat.rs`, `log_memory_map`) that Darner measured with.
- **Pool lock time.** Before any change modelled on Darner's freeing outside the lock (`Pool::reclaim`, `take_from_with_growth`), measure how long the texture pool's lock is held.

## Deferred or conditional

| Mechanism | Why not now |
|---|---|
| Device-local UAV pool (`uav_pool.rs`) | Only if per-call-site counters show that `uav_buffer` churn matters. Pooled buffers keep stale bytes, so it suits only overwrite-before-read consumers. Shadow copies need zeros. |
| The whole sweep on its own thread (`sweeper.rs`) | Breaks our sweep's "nothing in flight" invariant (`host.rs:7124-7127`). Instrument first (candidate 3). |
| A cap on the list-upload pool, as a switch | Under the private target our code refuses and wipes scratch chunks every sweep, but only caps list uploads at 16 MiB (`host.rs:2471, 2500-2516, 2952, 2965-2968`; called from the sweep at `host.rs:502-505`). Which one dominates the churn is not measured (0.10.6.3 scope 2). Revisit with candidate 1. |
| A driver out-of-memory error leaves a pipeline retryable (no fallback without the geometry stage on OOM) | The facts hold, but the 0.10.6.1 log has no out-of-memory refusals. A robustness item for later. |
| `store_later` (pipelines made during a library save go to draws at once) | No measured benefit. Our log does not time the library save's lock. The nearest bound is about 164 ms between the "host pipelines all made" and "library saved" lines of one save (`log.txt:110479-110481`). 66 of the 71 saves wrote 0 bytes. |
| `catch_unwind` around pipeline builds | Our shader translator's thread-local flags are not unwind-safe. A caught panic could change later translations, which are cached on disk. Needs drop guards first. |
| Residency priority (`SetResidencyPriority`, Darner `host.rs:524-600`) for small cards | Darner's README (Darner `README.md:730`) reports it faster on 8 GB cards past their memory budget in one test (3.4 to 14.9 fps), and a device removed on a laptop with 16 GB of RAM. It calls it risky with little RAM. |
| Live flicker / black / frozen detector (`host/flicker.rs`), unattended exit timer | Promising for the rendering regression harness and unattended benchmarks. Needs its own review. |

## Not adopted

| Mechanism | Reason |
|---|---|
| `recycle.rs` | It is behind its own switch (`DARNER_BUFFER_POOL=1`), takes effect only on a fallback path (`DARNER_UPLOAD_POOL_MB=0`), and checks reference counts under a lock per kind. |
| Shared `mapped()` flush (`MappedBarrier`) | `mapped()` cost about 2.0-2.6 ms per second, summed over threads, in our log. Per-window rates had a median of 1.97 and a mean of 2.62; the whole session averaged 2.57 (`mapping_us` in the residency window lines; reproduced). The first pass found it absent from the freezes; that was not re-checked for this version. |
| Upload and shared buffers from 64 MiB placed heaps | No source was given for the earlier reason ("does not cover the allocations behind our MakeResident calls"), so it is not established. Not adopted for now; revisit with candidate 2's per-kind figures. |
| Compile memory meter as a separate report | Its cost estimate becomes part of candidate 7. The earlier claim that it measures almost nothing with warm caches is not established: our log has no compile-memory data. |
| Darner's in-process A/B microbenchmarks | We use our own child-process bench pattern (`indirect.rs`) instead. |
| Asynchronous residency (`DARNER_RESIDENT_LATER`, Darner `host.rs:700-712`) | Darner has not measured it (Darner `README.md:731`), and it needs about 14 wait sites (3 of `host::settle()`, 11 of `before_send()`). ROADMAP allows asynchronous residency "only if the data shows MakeResident or VRAM pressure on the critical path or in the freezes" (`ROADMAP.md:169`). |
| `take_completed` (Darner `host/uav_pool.rs:193`) | In Darner. It suits a small retirement queue, and we have none for it to serve. On our `bury()` queue (some 20,000 slot references a frame, comment at `host.rs:603-606`) it would replace a prefix drain that stops at the first entry not yet due (`host.rs:591-600`) with a scan of the whole queue. Darner also drains its UAV queue before applying the bury lag (Darner `host.rs:1197-1198`); our lag (`host.rs:574-586`) must not be bypassed. |
| Sweeping behind flights without a settle (`DARNER_SWEEP_AHEAD`, Darner `host.rs:5725-5739`) | In Darner, off by default, and "not measured" by Darner (Darner `README.md:746`). Whether our settle for the sweep costs anything is to be measured first (candidate 3). |
| Full-mode object census (`DARNER_CARD_LEDGER=1`, Darner `cardledger.rs:588-619`) | In Darner. A diagnostic, not a fix: it takes a global lock (`OBJECTS`, `cardledger.rs:478`) on every tracked creation and touch, and its report runs on the present path (Darner `host.rs:18852-18854`). If wanted later, an idle-texture list on our own diagnostics walk is the smaller change. |
| `try_lock` pool census (Darner `pool.rs:1766-1784`) | In Darner. Its stated use, letting the watchdog read the pool without waiting, does not apply: our watchdog reads atomics only, by design (`host/stall.rs:601-603`). Our pool log already prints empty and "thin" blocks, free and resting bytes (`pool.rs:471-483`). |
| `victory warm` memory admission | **Not in Darner.** Darner's `warm` starts its compile children as ours does, with no memory check (Darner `apps/darner/src/warm.rs:189-190, 224-230`). |
| Darner's `console_insn.rs` / `console_insn_decode.rs` | XCL-derived, from an XCL revision licensed GPL-2.0-only: **never import**. Darner's README says to replace or remove it (Darner `README.md:2260-2264`). Our own tree has the same code: see finding 1. |

## Findings about our own tree

### 1. Licence: our console-instruction emulation contains code copied from an XCL revision licensed GPL-2.0-only

**Status.**
- **Unresolved.** Distribution is on hold: releases that contain these files are not to be distributed publicly until this is resolved (`CLAUDE.md:84-85`).
- **Remediation branch.** Remediation is assigned to branch `licensing/xcl-remediation` (`CLAUDE.md:84`). The branch exists locally; it was created from `c3d0319` and has no commits of its own yet.
- **ROADMAP.md had no entry for this** on any local branch as of 2026-12-03 (checked). A ROADMAP section, "Distribution blocker: XCL-derived code", was prepared with this document. If it lands in the same change, this line becomes "ROADMAP.md: 'Distribution blocker: XCL-derived code' (added in the same change)".
- **Sources.** Points marked "verified here" were checked for this document. Others are from the XCL provenance report, the full record (prepared for `docs/licensing/xcl-provenance.md` on `licensing/xcl-remediation`; not yet committed), and its independent cross-check (the cross-check's corrections take precedence). Their downloads, manifests and blame outputs are kept outside the repository.

**What in our tree is XCL-derived.**
- **`crates/victory-loader/src/console_insn_decode.rs` (233 lines) is copied whole.**
  - All 233 lines are identical, in the same order, to XCL `crates/xcl/src/insn.rs` at `6b9f2ba` (blob `5b8488e0`).
  - That file has 237 lines. The other four are a `hex` helper (XCL lines 162-165) that our copy lacks (diff verified here).
  - The copied part includes both tests (`console_insn_decode.rs:164-233`).
- **`crates/victory-loader/src/console_insn.rs` (653 lines) says it is "Ported from XCL (github.com/ivall/xcl, GPL-2.0-only)"** (`console_insn.rs:5-6`).
  - **What is XCL's.** Its `emulate` (`console_insn.rs:353-535`) comes from XCL `eh.rs` `emulate_console_only` at `6b9f2ba` (eh.rs lines 266-376).
    - The Rdpru, Rdpid, Extrq/Insertq, Clzero and Ud2 arms, the instruction-pointer step and the log-once block are copied with small edits.
    - The Clwb arm, the Monitorx/Mwaitx arm and the scaffolding of the ClzeroLoop arm are adapted.
    - `writable`/`writable_to` (`console_insn.rs:312-351`) and `readable` (`console_insn.rs:302-310`) are adapted from XCL's `is_writable` (eh.rs@6b9f2ba:248-256) and from `gpu/shader.rs` `readable`.
    - Exact line counts depend on the matching method: in `emulate`, 34 to 38 identical lines and 22 to 25 near-identical ones.
  - **What has no counterpart at `6b9f2ba`:**
    - the per-thread memory cache;
    - wait patching with a 16-byte `cmpxchg16b`;
    - the clzero stubs (`jump`, `near`, `STUBS_LEN`, `patch_clzero`);
    - region-by-region zeroing;
    - the `sites` diagnostics;
    - the counters;
    - the three tests (`console_insn.rs:538-653`).

    Who in the foxhound lineage wrote these is not recorded. Whether later XCL commits `d634138`, `f9362ed` or `a99f64c`, which have similar ideas but different code, inspired them is not established.

    One small match, for outside reviewers: our MWAITX replacement bytes `F3 90 90` (`console_insn.rs:64`) are the same as XCL `d634138`'s (in its diff, `0xF3` followed by `0x90`s). The MONITORX bytes differ: ours are `0F 1F 00` (`console_insn.rs:63`), XCL's `90 90 90`. The bytes are trivial (a pause, or nops). Verified here in the cross-check's clone.

**Source window and commits.**
- **Repository.** XCL is at https://github.com/ivall/xcl, which now redirects to https://github.com/xcl-dev/xcl.
- **First commit with the decoder blob.** `6b9f2ba4fab91e86760f1c0be2f31698c85ec348`, by Kalmarv on pull request #227's branch, authored 2026-11-23T21:22:21Z.
- **On main** from merge `5c2eaf548d0b9e21f31389cfa8eec7b344f70c08` (21:30:33Z).
- **End of the window.** Merge `dfc19edd9b767d64c404b80966112955143d98fc` ("Merge PR #290", 2026-11-23T23:01:03Z) brought in `9e9551b`, which changed `insn.rs`.
- **Every candidate commit was GPL-2.0-only.** Of the commits reachable from XCL's 23 branches, 34 carry the blob, all authored on 2026-11-23 (UTC), and all of them declare GPL-2.0-only in `Cargo.toml` (verified here in the cross-check's clone).
- **So the code was copied from an XCL revision licensed GPL-2.0-only** (every candidate commit declares it).
- **Not established:** which of these commits was copied, and when and by whom. The copy is bounded by 2026-11-23T21:22:21Z and 2026-11-27T19:49:25Z, the author time of the upstream foxhound root commits `4000506` and `95031b8` (both 2026-11-28T01:19:25+05:30, verified here). That window includes about eight hours after the relicense commit `06f90c19` (2026-11-27T11:55:49Z; see below). The conclusion does not change: the copied lines are treated as GPL-2.0-only until this is settled.

**Authors and line counts.**
- **No copyright or SPDX lines** exist in XCL's `insn.rs` or `eh.rs` at any version fetched. The git authors are therefore the presumptive rights holders. Their legal status, including the effect of AI assistance and of any employment, is not established.
- **Decoder lines** (git blame of `insn.rs`@6b9f2ba, without the `hex` helper; verified here):

  | Author | Lines | Commits |
  |---|---|---|
  | Guyliano Buyssens (`gbuyssens`) | 104 | `0b28a39` |
  | ivall | 96 | 71 in `0cd0a53`, 25 in `af20b4b` |
  | Jefter (`Jefter5549`) | 28 | `b25582a`, merged in `31def9e` |
  | Kalmarv | 5 | `6b9f2ba` (a commit with an AI co-author trailer) |

- **The adapted `emulate_console_only` lines** come from the same four people. Jefter wrote eh.rs 248-257, 294-306, 312 and 318-333; Kalmarv wrote eh.rs 308-311.

**Licence at the source: GPL-2.0-only.** Verified here from the downloaded files:
- `Cargo.toml`@6b9f2ba:8 says `license = "GPL-2.0-only"`. `README.md`@6b9f2ba:164-166 and `THIRD_PARTY.md`@6b9f2ba:3 say the same.
- `LICENSE`@6b9f2ba is the GPLv2 text. Neither its section 9 (line 244) nor the how-to-apply appendix (lines 298-299) grants "any later version".
- The tree at `6b9f2ba` had no `CONTRIBUTING.md`, so it had no contributor terms.
- Main's `CONTRIBUTING.md` was added in `5a537b3e`, which is not an ancestor of `6b9f2ba`. As of `623d02e` it has no contributor licence agreement and no relicensing clause.

**The 2026-11-27 relicense, without recorded consent.**
- **The commits.** `06f90c1986f43698d0405eff3c2ab0af230e1ed9`, with a twin, `d1be8103644791b7a65f068954324e93d4b1b565`. Title "Docs: relicense XCL to GPL-3.0-or-later (#3002)", by ivall, 2026-11-27T11:55:49Z.
- **What they changed.** `LICENSE` became GPLv3 and `Cargo.toml`:8 became GPL-3.0-or-later. Licence statements were also edited in the documentation and in four other source files. Neither commit touched `insn.rs` or `eh.rs`. Commit details verified here.
- **The issue.** Issue https://github.com/xcl-dev/xcl/issues/3002 was opened by throny 12 minutes 36 seconds before the commit. Its four comments, including ivall's comment 7217650445, record no contributor consent.
- **Not established:** whether the relicense covers the lines by gbuyssens, Jefter5549 and Kalmarv. That is a legal judgement. Until it is settled, the copied lines are treated as GPL-2.0-only.

**Arrival in our lineage.**
- The upstream `readmet3xt-lab/foxhound` root commit `4000506a1dcf46e60a7b4999bc8c039d52cca4b2` (author time 2026-11-27T19:49:25Z; tags v0.2.0-pre.3 to v0.8.2) already contains our `console_insn.rs` (blob `1be130bb`).
- Upstream tag v0.8.2 holds our blobs `1be130bb` and `08142f8b` (verified here).
- Our own history starts at `e736ab1` (2026-12-02), so it does not record when or why the port was made.

**Dependents and scope.**
- **Every Windows build contains it.** `lib.rs:24-25` compiles `console_insn` for Windows with no feature switch. Only its `sites` module (`console_insn.rs:224-300`) is gated by `diagnostics`. That feature is declared at `crates/victory-loader/Cargo.toml:36` and switched on by `apps/victory/Cargo.toml:30` and `crates/victory-hle/Cargo.toml:58`. So the diagnostic build does not isolate the code.
- **How the decoder and emulator are reached.** `console_insn.rs:8-9` includes the decoder. `crash.rs:480` calls `console_insn::emulate` inside the vectored handler that `report_crashes` registers, and `report_crashes` is called at `apps/victory/src/run.rs:344`.
- **The reverse dependency.** `console_insn.rs:480` uses `crash::cmp_flags` and `CMP_FLAGS` (`crash.rs:419-428`).
- **`write_sites.rs` uses three of our own helpers that live in the affected file.** `console_insn::jump`, `near` and `STUBS_LEN` are used at `write_sites.rs:89, 91, 208, 246, 258, 261`, and `write_sites::apply_asked` is called at `run.rs:315`.
- **`crash.rs` has a second, overlapping emulator**, `emulate_amd_only` (`crash.rs:143-207`, with `clwb_len` at 211, `clwb_loop` at 269, `clzero` at 307-386 and `sse4a` at 432).
  - It runs after `console_insn::emulate` (`crash.rs:485-488`) and is already in upstream root `4000506`.
  - Its provenance is not established: only generic ModRM-length lines resemble XCL `0b28a39`.
- **Instructions emulated by `console_insn`:** CLZERO (and its loop, with stub patching), CLWB, RDPRU, RDPID, MONITORX/MWAITX and EXTRQ/INSERTQ. UD2 is decoded but not emulated.

**Data and facts credited to XCL, to be reviewed separately.**
- **`crates/victory-formats/src/texture.rs:185-188`** credits XCL `gpu/texture.rs` for the Series S/X pipe and packer configuration. This paraphrases a finding at XCL `gpu/texture.rs`@3c546ef:18-20, by ivall.
- **`texture.rs:1009-1044`** is a test whose golden FNV-1a digests are attributed to "XCL 85e3826's independent GFX10 tiler" (`texture.rs:1011-1012`).
  - `85e3826` is a merge of XCL pull request #1524 and touches no texture file.
  - The digests reproduce both from our own constants and from an independent transcription of XCL's tiler.
  - The comment originates in DoubleGhosty/cool_fox `d9f3ea6`.
- **No XCL code is in `texture.rs`.** Its render-XOR code comes from cool_fox `d9f3ea6f86f30fa4dadc551f61760d64bf2f5442` (GPL-3.0-or-later), with constants from AMD addrlib (MIT).
- **Not established:** whether facts and digests need any permission. That is a legal judgement.

**Our own documentation contradicts the port.**
- `README.md:591-592` says: "**[XCL](https://github.com/ivall/xcl)** (GPL-2.0-only) was read for how the same title behaves under another layer; no code of it is here."
- `docs/README-fxceless.md:24-26` says XCL "was used as a reference for how the same title behaves under another layer. Fixes inspired by it were written anew in VIctory's code."
- **Both statements are incorrect**: `console_insn.rs:5-6` and the comparison above show copied code.
- The v0.9.0 snapshot's `README.md:585` already said "no code of it is here". `CLAUDE.md:84` does acknowledge the port.
- **The fix is accurate attribution, not removal of the credit** (removing attribution is not allowed: `CONTRIBUTING.md:63`). This document recommends stating the port, the source commits, the authors and the licence.
- `REFERENCES.md` must not cite README.md "Credits" as authoritative until this is corrected.

**Affected releases and artefacts.** Only those named below were checked.
- **Source (verified here).** The same two files appear in:
  - the v0.9.0, v0.9.3 and v0.10.6.1 snapshots (byte-identical to HEAD, by SHA-256: `e4e68c9f…` for `console_insn.rs`, `5169dd27…` for `console_insn_decode.rs`);
  - our tags v0.10.6.1, v0.10.6.2 and v0.10.6.2.1;
  - HEAD `c3d0319`.

  The blobs are `1be130bb` for `console_insn.rs` and `08142f8b` for `console_insn_decode.rs`.
- **Binaries (verified here).** The built executables `dist/victory-combined.exe` and `dist10621/victory-combined.exe` contain the module's log text "a console CPU instruction this CPU lacks". This was checked by reading the files, not by running them.
- **Not checked.** Releases 0.9.1, 0.9.2 and 0.9.4 to 0.10.6 have no local snapshot; they are probably affected, but that is not established for each.
- **Not established:** whether archives published at https://github.com/readmet3xt-lab/foxhound/releases (`README.md:11, 18`) contain the code, because they were not downloaded.
- **Upstream (verified here in the cross-check's clone).** Upstream tags v0.2.0-pre.3, v0.2.0-pre.4, v0.8, v0.8.1 and v0.8.2 carry the same blobs, `1be130bb` and `08142f8b`. Upstream tags v0.8.3 to v0.8.3.3 carry a different, rewritten decoder blob (`cf6cec02`, the one `a33fac46` introduced).
- The distribution hold applies to every affected release.

**Remediation options.** No decision is recorded. The provenance work contacted no one.
- **Permission.** Written confirmation from gbuyssens, Jefter5549 and Kalmarv that their lines may be used under GPL-3.0-or-later, and from ivall that the relicense covers the older revision.
- **Replacement.** An independently written decoder and emulator, from AMD's manuals.
  - A candidate is upstream foxhound `a33fac46e0a6d788bdb8f5d86743c09267c481f2` (marked "Not compiled yet"), then `4a0f9ea` (compile and lint fixes) and `b83bf21` (a race fix, again marked "Not compiled"). Whether it is really clean-room is not established.
  - Anyone who has read the XCL code, including the authors of this analysis and of the provenance work, must not write the replacement.
- **Removal.** Without `console_insn`, faults would fall back to `crash.rs`'s emulator, whose provenance is not established.
  - That emulator has no RDPID arm (`crash.rs:161-203`).
  - It handles clzero loops inside one exception rather than patching them (`crash.rs:307-386`).
  - Whether that is enough for the title is not established.
- **Before any replacement or removal:** regression tests for each emulated instruction: CLZERO and its loop, CLWB, RDPRU, RDPID, MONITORX/MWAITX and EXTRQ/INSERTQ.
- **What can stay.** Our additions with no XCL counterpart at `6b9f2ba` (moved out of the affected file) and `write_sites.rs`. Their MWAITX replacement bytes match XCL `d634138`'s (see "What has no counterpart" above); whether that commit inspired them is not established.

### 2. Our BCPack decoder and Darner's read BC7 dictionary records differently; which one matches the GDK is not established

**The two readings.**
- **Ours** skips the 16-bit word after the two width bytes of each BC7 dictionary record and reads 31 indices (`crates/victory-formats/src/bcpack.rs:225-230`).
- **Darner's** reads 32 and takes that word as pixel 0's index. Darner's comment attributes this reading to Microsoft's decoder (Darner `crates/darner-formats/src/bcpack.rs:522-528`). That is Darner's statement; it is not verified here.

**Darner's history of this read.**
- Darner says its base `829188e` already read 32 indices, "fixed in `f9de61c5`" (Darner `docs/bcpack.md:10-13`).
- `f9de61c5` precedes Darner's base `829188e` (Darner `docs/bcpack.md:10-12`). It is presumably in the VIctory-NVIDIA lineage (inferred from Darner `docs/copy-bridges.md:257, 267-270`, which never names `f9de61c5`). Its repository and content are not inspectable here, and it is not in our history.

**The effect, if the GDK reading is right.** BC7 blocks that take their index reference from the dictionary (`pick()`, `bcpack.rs:493-497`, used at `bcpack.rs:834`) decode with a reference misaligned by one pixel. Ours is one pixel early relative to the GDK reading. Because the reference is combined with residuals (`add_index`, `bcpack.rs:848`), the result is wrong index values in those blocks.

**Counter-evidence and context.**
- **(a) Our test encodes our reading.** `bc7_dictionary_indices_line_up` (`bcpack.rs:1702-1712`) checks that every entry's pixel 0 is an anchor index and that set 1, which has 0 index bits, holds no indices.
  - The table file `bcpack-tables.bin` is byte-identical in both trees (SHA-256 `1f1d4760419202bb…`).
  - Against it, a model of the test passes for all 255 entries under our reading, and fails for 233 of 255 under the 32-index reading (reproduced).
- **(b) Our reading is consistent with the table data.** The skipped word equals the widths in 254 of 255 records, all but the first. The open question is only what the GDK decoder does.
- **(c) We already have a way to compare with outside reference outputs:** the ignored test `reference_chunks` (`bcpack.rs:1675-1699`, `VICTORY_BCPACK_CASES`).
- **(d) Darner's own base was not consistent.** Its scalar test oracle still skipped the first index (Darner `docs/bcpack.md:11-13`). Three `bcpack::oracle_parity_*` tests failed at the base and on Darner's copy-bridges branch (Darner `docs/copy-bridges.md:262-268`). That record is for the copy-bridges work, not the BCPack change; that these failures come from the oracle's skipped index is not established.

**Evidence for the 32-index reading.**
- Darner reports its base `829188e`, which reads 32 indices (Darner `docs/bcpack.md:10-12`), exact on all 334 BC7 cases (Darner `docs/bcpack.md:69-77`).
- Darner says the 1,076 cases as a whole cover "separate endpoint/index dictionary references" (Darner `docs/bcpack.md:59-60`). It does not say how many of the BC7 cases use a BC7 index dictionary reference.
- Not verified here.

**What this leaves.**
- **First step to settle this finding:** run our decoder, outside the repository, against Darner's 334 BC7 length/hash cases (no import, no SDK), and see whether the two readings diverge on them. Any case ours fails is then checked for whether it uses a BC7 index dictionary reference.
- Byte-for-byte comparison needs the expected outputs. Darner says they are in Mandy's fixture at `cb947eac` (Darner `docs/bcpack.md:63-65, 95-103`; not inspected here).
- Our decoder differs from Darner's base `829188e` in this read. Whether ours is older is not established.
- Whether the title uses BC7 blocks whose index reference is a dictionary entry is not established. Finding that out is candidate 5's first validation step.

### 3. Retired objects were dropped by their caller once the release thread was over its cap

This is a correlation in time with the private target; the cause is not established.

**The mechanism.**
- `bury()` hands retired objects to the `victory-bury` thread, unless 1,000,000 or more are already waiting for it (`BURY_MOST`, `host.rs:676`; check at `host.rs:642`).
- Otherwise the caller drops the batch itself (`host.rs:652-665`).
- The log line is written at the first such fallback and at every 1,000th after it (`host.rs:654-655`). The logged build, v0.10.6.1, has the same code.

**What the 0.10.6.1 log shows.**
- 70 such lines (`log.txt:27752` to `log.txt:167924`), the last with `times=69000`. That is at least 69,000 occasions on which a batch arrived while 1,000,000 or more objects were already waiting (the cap).
- At the logged moments, 1,000,039 to 1,087,922 objects were waiting. The peak was 1,177,924 (`most_waiting`).
- There were none before the private target turned on. The first fallback came 1.68 s after it did (`log.txt:27655` at 23:19:41.435, `log.txt:27752` at 23:19:43.113).

**Which thread dropped them.** On each occasion, whichever thread called `bury()` dropped the batch inline. That is one of:
- the thread that lands flights, in `relay_land` (`host.rs:6365`);
- with the relay off, the thread that settles, in `settle()` (`host.rs:6941`). That is the late helper when the card is done (`host.rs:4405`), or a thread settling under the submission lock;
- the submitting thread on the synchronous submit path, in `submit` (`host.rs:7501`).

In v0.10.6.1 these are at `host.rs:6377, 6953, 7513`.

The log line names no thread. The run had the relay on: the switch is `VICTORY_RELAY=2` (`log.txt:1`), and the relay's per-frame line reports flights landed by its own thread (`log.txt:27624`). With the relay on, `settle()` leaves landing to the relay thread (`host.rs:6816-6823`). So the remaining candidates are `relay_land` and `submit`. Which of them dropped each batch is not established.

Proposed for 0.10.6.3 scope 2 (not yet in ROADMAP.md).

### 4. Texture prefetch follows the private target too

- **The mechanism.** `cache_pressure()` caps texture prefetch at 64 MiB a frame (`residency.rs:221-229`, applied at `draw.rs:3477-3488`). It also turns texture catch-up off (`draw.rs:3462-3466`).
- **In the 0.10.6.1 run only the cap mattered.** Catch-up was already off by switch (`VICTORY_TEXTURE_CATCHUP=0`, `log.txt:1`). So only the 64 MiB cap was in effect, down from a per-frame staging budget of 192 MiB for a 12 GiB card budget (`draw.rs:3336-3345, 6629-6639`; `VICTORY_VRAM_BUDGET_MB=12288`, `log.txt:1`).
- **How long the target was on.** From its one policy line (`log.txt:27655`, 23:19:41.435) to the end of the log, which is 90.9 % of the session (reproduced). No line records it turning off.
- **What changed at that point.** Texture slots due rose from a median of 42 (55 lines before) to 95 (550 lines after) (reproduced). That is a correlation: the scene also changed.
- Proposed for 0.10.6.3 scope 1 (not yet in ROADMAP.md).
