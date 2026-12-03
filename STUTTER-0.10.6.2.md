# Foxhound Unified 0.10.6.2 — anti-stutter diagnostics candidate

Source-only derivative of 0.10.6.1. This release puts diagnostics first: the next freeze should explain itself in the log, logging can no longer hold up the game, and an opt-in worker plan based on the PC's physical cores is offered for an A/B test. It does not try to fix the freezes yet. Rendering, submission and streaming keep their defaults, with three exceptions:

- the log is written by a thread of its own from a bounded queue;
- ANSI colour codes are left out when the log goes to a file or pipe;
- the stall watchdog runs.

The launcher writes a separate `launcher-0.10.6.2.ini`. On its first start it copies the game folder, Streamline folder, cache folder, profile and shortcut flag from `launcher-0.10.6.1.ini` (or an older ini). It does **not** copy the preset, the other settings or the Further switches, so a fresh ini starts in the Recovery preset. To compare with a 0.10.6.1 run, set the same preset and settings again and paste the same Further switches. The first line of the old log lists every switch the run had, after `switches:`. Back up caches and saves before comparative tests, and close the old launcher before opening this build. The first start of a new build runs the launcher's shader preparation again, as after every build. None of the new switches makes it run again.

### Before you run: the Further switches decide the shortcuts

> **0.10.6.2.1:** from 0.10.6.2.1 on, `Base` writes `VICTORY_WC_NO_BACK=0` and `VICTORY_TEXTURE_NO_WAIT=0`, so both shortcuts are off by default in every preset (a Further switch of 1 still wins outside Recovery). The text below describes 0.10.6.2 and is kept as history; see `DIAGNOSTIC-0.10.6.2.1.md`.

The launcher's built-in switch list (`Base` in `launcher/Launcher.cs`), applied to every preset, still turns on three 0.9.x-era shortcuts: `VICTORY_WC_NO_BACK=1` (with `VICTORY_WC_NO_BACK_MIN_KB=1024`), `VICTORY_TEXTURE_NO_WAIT=1` and `VICTORY_HELPER_PRIORITY=1`. Only the Recovery preset forces them back to 0 (after the Further switches). Every 0.10.x run in the surviving logs had them at 0 only because the Further switches said so. A fresh `launcher-0.10.6.2.ini` set to the Foxhound preset **with empty Further switches therefore runs with the shortcuts on**, which is not the configuration the 0.10.6.1 log measured. Nor is it a safe one: with `VICTORY_WC_NO_BACK=1` the CPU can read stale results of shader writes into large copies (with no size floor, cutscenes went near black: `shadow.rs`, `wc_no_back_min`), and the only surviving log with it on (0.10.7, 36 s) ends with the title's own crash handler writing a minidump. That crash's cause was not established.

For every run you compare with 0.10.6.1:

- choose the **Foxhound** preset and the **same DLSS mode** on both sides of an A/B;
- paste this block, the 0.10.6.1 run's Further switches, into Further switches;
- change a test switch by **editing its line**, never by adding a second line for it: the launcher refuses a conflicting duplicate ("Conflicting duplicate ...");
- change one thing per run, on the same save and route, for at least 30-40 minutes.

```
VICTORY_THIN=1
VICTORY_ASYNC_SUBMIT=1
VICTORY_THIN_THREADS=8
VICTORY_THIN_QUANTUM=0
VICTORY_THIN_SMART_YIELD=1
VICTORY_HELPER_PRIORITY=0
VICTORY_VRAM_BUDGET_MB=12288
VICTORY_REUSE_BATCH_VECS=0
VICTORY_REUSE_DESCRIPTOR_SCRATCH=0
VICTORY_JOIN_RANGES_IN_PLACE=1
VICTORY_RELAY_INDEX_RANGES=1
VICTORY_DESCRIPTOR_CLIP_SYNC=1
VICTORY_DESCRIPTOR_STACK_BITS=1
VICTORY_DESCRIPTOR_ADAPT_JOBS=1
VICTORY_REFRESH_INLINE_ONE=1
VICTORY_SNAPSHOT_SORTED=1
VICTORY_REFRESH_AHEAD_CHUNKS=1
VICTORY_REFRESH_AHEAD_CHUNK_SIZE=32
VICTORY_REFRESH_FRONT_CHUNK_SIZE=16
VICTORY_AHEAD_KEEP=1024
VICTORY_PRIVATE_TARGET_MB=24576
VICTORY_WAIT_RESIDENT=1
VICTORY_TEXTURE_NO_WAIT=0
VICTORY_EXACT_NO_WAIT=0
VICTORY_WC_NO_BACK=0
VICTORY_TEXTURE_PARTIAL_RETRY_FRAMES=8
VICTORY_BATCH_BUFFER_TRANSFERS=0
VICTORY_BINDING_DIAGNOSTICS=1
```

The first line of every log lists the switches the run really had, after `switches:`; check it after the first start.

## What the 0.10.6.1 log showed

One session on a Ryzen 7 8700F (8 cores, 16 threads), 31.7 GiB of RAM, an RTX 5060 Ti 16 GB and Windows 10.0.26300. It ran 53 minutes and produced 2,946 one-second frame-time windows, with the Foxhound preset, Series S, DLSS Performance and `VICTORY_PRIVATE_TARGET_MB=24576`.

- **Freezes.**
  - Windows with a frame of 500 ms or more: 230. Of 1 s or more: 122. Of 2 s or more: 37.
  - The longest, 6.7 s, came during loading (t=121 s).
  - Apart from that, the freezes cluster in time: almost none before t=1620 s, then heavy from 1620 to 2520 s and from 2880 to 3240 s (t counts from the first window).
- **Freezes A and B** (23:53:50, longest frame 3,134 ms; 00:06:18, 2,000 ms). The card had nothing of ours queued for 1,549 and 971 ms per frame. Only 12.1 and 13.7 ms of that fell while the submitting thread was working, and it stood waiting for the card 1.7 and 0.0 ms. Our thread that prepares submissions worked 27-32 ms a frame. Title threads waited 0 ms for room in our line and 7.5-9 ms at presents. No pipelines were being made.
- **What the card's clock does and does not say.** The line's remainder, "the rest while the title had not submitted", is attribution **by elimination**: card-idle time minus the time the submitting thread worked. With the asynchronous line on (`VICTORY_THIN=1`, as in this run), that remainder also includes time our line stood at a fence wait the title had queued, time it held lists still being translated, and time its thread spent on work of its own outside the submitting thread's work: presenting (DXGI's `Present` and the frame meter's lines), signals, and waiting for the submission lock. The log therefore shows only that the stall was not in our submission path. It does not show what the title's threads were doing: running, waiting for a processor, paging, waiting for their own GPU work, polling DirectStorage, or blocked on one of our locks. Nothing in 0.10.6.1 measured that.
- **Memory.**
  - Private bytes stayed at 26-29 GiB on a 31.7 GiB PC.
  - The soft private target turned on 288 s into the run and stayed on: `private_pressure=true` in 2,373 of 2,631 memory inventory lines. Private bytes never came back under the target. Most of that memory is likely the title's own.
  - The working set fell from about 19 GiB to about 13 GiB around t=1500-1860 s, as the freezes began. Windows reported 4.5-9 GiB available.
  - Paging is therefore a plausible cause, but neither hard faults nor the OS video-memory budget were logged per second.
- **Residency.** MakeResident took 1,278.5 s of call time summed over threads in about 3,201 s: about 434 ms and 1,709 calls per one-second window. The longest single wait was 514 ms. These are thread time, not wall time, and were not clearly higher in stutter windows.
- **Threads.** Our pools alone were: 16 DirectStorage workers, 8 list-translation threads, 8 pipeline workers and 4 land threads. That is 32 or more busy-capable threads of ours on 8 cores, beside the title's own.
- **Logging.**
  - About 53 lines a second, with about 60 lines at once at each one-second window. Those ~60 window lines were written synchronously to stderr by our submitting thread (`victory-submit`, which with the asynchronous line also presents), while it held the presenter lock. The title's own threads did not write them.
  - The launcher writes each line to the file with its own flush. If the pipe fills, the thread that is logging blocks while it holds the stderr lock, and every other thread that logs waits behind it.
  - This was not measured. Every line also carried ANSI colour codes, which made the `key=value` fields hard to parse.

## Compared with 0.9.0 and 0.9.3

The 0.9.0 and 0.9.3 sources were compared with 0.10.6.1, together with the saved `launcher-0.9.3.ini` and the eight logs that survive (0.9.9.3 to 0.10.6.1; the launcher keeps eight, so no 0.9.x log is left). Nothing shows that 0.9.3 was faster or smoother, and nothing in its code is worth bringing back.

- **The same frame rate for about half the work.** The only measured 0.9.3 run (Dec 1, 17:38, analysed in `ARCHITECTURE-0.10.6.1.md`) had a median of 18.9 fps at about 30,600 translated calls per frame. 0.10.6.1 ran 19.2 fps in its first 25 minutes of play at about 43,700 calls per frame. Per unit of work 0.10.x costs the same or less. In every version the frame time follows the submitting thread's preparing.
- **The code that builds a frame barely changed.** victory-hle (DirectStorage, xmem, kernel), victory-loader and victory-core are the same bytes in 0.9.3 and 0.10.6.1. The asynchronous line, MakeResident with `VICTORY_WAIT_RESIDENT` and the thread-priority code are unchanged as well.
- **The 0.9.3 sessions were too short for the freezes.** They lasted about 6 and 10 minutes. In the first 25 minutes of play every version shows about one window with a frame of 500 ms or more every two minutes. In 0.10.6.1, 216 of its 230 such windows came after minute 25.
- **The launcher's process priority makes no difference.** The renderer sets its own class to above normal (`victory-hle/src/runtime.rs`) whatever the launcher chose, so 0.9.3's "normal" and 0.10.6.1's "high" both ran above normal.
- **What really differed in settings** (the 0.9.3 Foxhound setup against 0.10.6.1): `VICTORY_TEXTURE_NO_WAIT` 1 → 0, `VICTORY_WC_NO_BACK` 1 → 0, `VICTORY_HELPER_PRIORITY` 1 → 0, `VICTORY_EXACT_NO_WAIT` on (the renderer's default) → 0 (forced by the 0.10.x launcher), `VICTORY_PRIVATE_TARGET_MB` absent → 24576, `VICTORY_TEXTURE_PARTIAL_RETRY_FRAMES` 30 (fixed) → 8, and DLSS off → Performance.
- **What to leave alone.** `VICTORY_WC_NO_BACK=1` (stale shader results read by the CPU, see above), and 0.9.0's BAR windows and oldest-first DirectStorage scheduling, which the launcher has locked off since 0.9.1. Raising `VICTORY_HELPER_PRIORITY` to 1, `VICTORY_EXACT_NO_WAIT=1`, a retry count of 30 and the 0.9.3 reuse switches were looked at too: nothing in the logs shows that any of them helped.

## Recommended A/B order

Each step is one run against a 0.10.6.2 baseline made with the block above, on the same save and route, for at least 30-40 minutes (the freezes in the 0.10.6.1 log began after 27 minutes). Edit only the line named.

1. **Baseline.** The block above, unchanged. This also gives the first stall reports.
2. **Without the soft private target.** Delete the line `VICTORY_PRIVATE_TARGET_MB=24576` (the launcher adds no value of its own, so the target is then off), or set it to `32768`: private bytes peaked at about 29 GiB, so that value never turns on.
   - *Why.* Since 0.10.4 (`RECOVERY-0.10.4.md`) the target also applies to idle pools. Once it turns on, about five minutes into play, it never turns off again. From then on scratch chunks are freed and made again during list recording instead of being kept, list-upload and exact-copy pools are capped or emptied, the 64 KiB ahead store stops refilling and texture prefetch is capped (`cache_pressure()` in `crates/victory-gpu/src/residency.rs` and its callers in `host.rs`, `shadow.rs`, `ahead.rs` and `draw.rs`). The one-time trim itself runs in the sweep on the submitting thread: it gave a 314 ms frame in the 0.10.6.1 log (lines 27655-27661).
   - *What the logs show.* In the window right after it turned on, MakeResident calls rose from about 1,350 to about 2,200 a second in the 0.10.6.1 log, and from about 1,150 to about 1,900 in the 0.10.6.0 run of 14:44. Over 60 windows either side at the same work (about 45,000 calls per frame), the 0.10.6.1 frame median went from 44.9 to 49.8 ms and the windows with a frame of 100 ms or more from 14 to 31. Logs from before 0.10.4 show no such step, as expected, because the pools were not under the target then. This is a correlation in two logs; the scene may have changed at the same moment, which is why it needs this A/B.
   - *Expected.* A lower median frame after minute five and fewer 100-500 ms hitches. It is **not** expected to end the late freezes: the 0.10.1 Recovery run had the target on for 41 minutes of play without them.
   - *Cost.* About 0.65 GiB more kept in idle pools (what the trim released). Scratch stays capped at 128 MiB on PCs with 32 GiB or less, and the real system-pressure gate still applies. Watch available memory and the hard faults in the `this second:` lines.
   - *Compare*, minutes 5-25 and over the whole run: the frame median against the preparing time at equal calls per frame, "list calls translated ... (all threads)", `resident_calls` per second from the `residency_window` lines, ahead misses, `spare_scratch_bytes`, private bytes and working set, and the windows with frames of 100 ms, 500 ms and 1 s or more.
3. **Ordinary texture refreshes without the remap wait** (only after step 2 is measured). Change `VICTORY_TEXTURE_NO_WAIT=0` to `VICTORY_TEXTURE_NO_WAIT=1`. Ordinary refreshes then read through the kernel instead of waiting for title memory to hold still, or leave the texture for the next refresh. In the 0.10.6.1 log the wait it skips ("waiting for title memory to hold still" in the texture-refresh lines, summed over the refreshing threads) had a median of 3.0 ms per frame, a mean of 11.7 and a 90th percentile of 29.4: small most of the time, large in streaming spells. It sits mostly in the 100-500 ms hitches, not in the freezes. Risk, visual only: a texture can show a frame late, a staging buffer that was never filled is padded with zeros, and a texture changed through another view may be hashed only every 8th frame while remapping is heavy. Check the same camera path for black, late or missing textures, and compare "waiting for title memory to hold still" in the texture-refresh lines.
4. **`VICTORY_CORE_PLAN=1`**, if the stall reports show title threads ready but not running: see the A/B below.

## What 0.10.6.2 adds

- **A stall watchdog** (`victory-stall` thread, above-normal priority, `crates/victory-hle/src/stall.rs`, started from `apps/victory/src/run.rs` before the title's main thread). Its lines are INFO lines of `victory_hle::stall`.
  - At start it says how it is set: "the stall watchdog runs: no title present for 100 ms is a stall (VICTORY_STALL_MS), sampled every 20 ms (VICTORY_STALL_SAMPLE_MS), reported from 250 ms (VICTORY_STALL_REPORT_MS), at most 20 reports a minute under 1 s (VICTORY_STALL_REPORTS), instruction pointers read (VICTORY_STALL_IP=0: not read); a line a second (VICTORY_STALL_WATCH=0: no watchdog)".
  - It checks every 10 ms whether the title has presented; the title's first present arms it. Once a second it takes a snapshot of the process with `NtQuerySystemInformation` into a preallocated buffer and writes one line beginning `this second:`:
    - hard faults and page faults this second;
    - CPU ms of the title's threads, ours, and "driver and system" (the driver, d3d, thread pool and other classes together);
    - threads ready but not running at the last snapshot, and how many of them are the title's;
    - the card's own and shared memory as the system sees them: GiB used of the budget;
    - DirectStorage: requests done, MiB, queue wait and latency p50/p99/max, requests waiting and running, waits for room;
    - the log writer: lines, KiB, lines dropped, its longest write, the queue's peak;
    - the frame meter's time;
    - the stalls that ended this second by length (under 250 ms, under 1 s, 1 s or more) and those not reported;
    - the watchdog's own time.
  - The `this second:` line is also written during a stall, from the latest sample, so hard faults show second by second while the title stands. During a stall it says "card memory not read in a stall". Once the title has gone half of `VICTORY_STALL_MS` without a present, the watchdog makes no call that could wait on another thread (the card's memory, the list of modules, naming new threads). The line then says "card memory not read (no title present for half of VICTORY_STALL_MS)", and that work waits for a later quiet second.
  - The watchdog times each of its passes. If it was itself held up for `VICTORY_STALL_MS` or more between two looks at the title, the line ends with "; the watchdog held up N ms". A stall may have begun and ended unseen in that time.
  - When the title has not presented for `VICTORY_STALL_MS`, it samples every `VICTORY_STALL_SAMPLE_MS` until the title presents again; once a stall has lasted 5 s, no more often than every 200 ms. It then writes a report of at most 8 lines starting `stall:` (see below).
- **Labels and stamps in the renderer** (`victory_gpu`), all lock-free:
  - what each title-facing thread is doing: executing lists, presenting, waiting in a present, waiting for a frame, for a pipeline, for a bake, for room in a DirectStorage queue, or mapping memory (the table below; the `StoragePoll` label exists but is never set);
  - which threads present, submit lists and wait for frames;
  - the title's presents against the presents really shown;
  - the submitting thread's phase, what our line stands at, when the card went idle;
  - pipelines being made and the oldest residency call in progress.
- **The card's clock split.** With the asynchronous line on, the remainder of the card-idle time is now measured, apart from the short gap described below. The line gains clauses before "the rest":
  - how long our line stood at a wait the title queued;
  - how long it held lists still being translated;
  - how long it ran a present or other work of ours: a present, a signal, a submission while the submitting thread was not working, or the wait for the submission lock;
  - the rest in ms: the time our line held nothing to run. This includes the moment between the title's call and our line's thread taking it up, usually microseconds. It is longer only if that thread is waiting for a processor, and a stall report then shows our threads ready but not running.

  With the asynchronous line off, the title's own thread presents, and that time stays in the rest. The old numbers are unchanged, so old parsers keep working. `stall_report.py` marks with `*` a rest that does not have the third clause (0.10.6.1, or an earlier build of this release) as found by elimination.
- **New per-window and start-up lines.**
  - Per window (`victory_gpu::host::stall`): "presents per window: the title N, shown M; the frame meter took T ms (longest L)".
  - One line when each lazily started pool starts, in one of two forms:
    - "victory-land threads started: N beside the caller (VICTORY_LAND_THREADS=M)", and the same for `victory-under` (`VICTORY_UNDER_THREADS`), `victory-records` and `victory-views` (both `VICTORY_VIEW_THREADS`). N counts the helper threads started; M is the pool's size, the calling thread included.
    - "victory-wide threads started: N (VICTORY_WIDE_THREADS)" and "uploads ahead threads started: 2 (VICTORY_UPLOAD_AHEAD)".
- **DirectStorage numbers**, written by the watchdog in its `this second:` line and its reports.
  - Queue wait and request latency (submit to status written) as p50/p99/max from a log2 histogram, plus waits for room in a full queue.
  - Waiting and running requests, and the age of the oldest running one.
  - An explicit `VICTORY_DSTORAGE_WORKERS` is now capped at 64. A value of 0 or less still counts as not set.
  - The workers line keeps its start and its `workers` and `priority` fields. It gains a `chosen_by` field and says how the count was chosen: "dstorage: workers (VICTORY_DSTORAGE_WORKERS, VICTORY_DSTORAGE_PRIORITY); how many: " followed by "as asked (VICTORY_DSTORAGE_WORKERS, at most 64)", "the core plan's (VICTORY_CORE_PLAN=1)", or "one per logical processor, as before (VICTORY_CORE_PLAN=1: the core plan's)".
- **An opt-in core-aware worker plan** (`VICTORY_CORE_PLAN=1`). It counts physical cores from the CPU sets.
  - DirectStorage workers = physical cores clamped to 4..16.
  - Pipeline workers = half the physical cores clamped to 2..8.
  - On the 8700F that is 8 and 4 instead of 16 and 8.
  - An explicit `VICTORY_DSTORAGE_WORKERS` or `VICTORY_PIPELINE_WORKERS` still wins. Priorities are not changed.
  - The plan is logged once, when a pool first asks for it (`victory_gpu::cores`, with the fields `physical`, `logical`, `storage_workers` and `pipeline_workers`): "threads of ours by the processor's cores (VICTORY_CORE_PLAN=1; 0: by its logical processors, as before; VICTORY_DSTORAGE_WORKERS and VICTORY_PIPELINE_WORKERS still win)".
  - An explicit `VICTORY_PIPELINE_WORKERS`, or else the plan, now also sets how many workers may make known-slow pipelines at once: a quarter of that count, at least 1. With neither, the limit is a quarter of the default count, as before.
- **Bounded, non-blocking logging** (`crates/victory-core/src/logging.rs`).
  - Lines go into a queue of `VICTORY_LOG_QUEUE` lines, written to stderr by the `victory-log` thread.
  - When the queue is full, an INFO line is dropped and counted. A WARN or ERROR line waits up to 250 ms for room before it is dropped. (0.10.6.2.1: a WARN line waits `VICTORY_LOG_WARN_WAIT_MS`, 10 ms by default, and an ERROR line 250 ms; drops are counted by severity; see `DIAGNOSTIC-0.10.6.2.1.md`.)
  - After drops the writer says so: "log: N lines dropped because the writer could not keep up (VICTORY_LOG_QUEUE=..)".
  - The queue is flushed before every exit path: the title's `exit`, `ExitProcess`, `_exit`, `_Exit`, `quick_exit` and `TerminateProcess` (also through a handle to its own process opened for terminating only), a GPU failure, the end of the game, and the crash report (best effort). Colours only go to a terminal.
- **Launcher.**
  - It identifies as 0.10.6.2 and writes `launcher-0.10.6.2.ini`, migrating from 0.10.6.1 first.
  - It validates the new switches (see the table). All eight are on the list of switches that do not change the shader translation.
  - There is no new UI: the switches go into Further switches.
- **`scripts/stall_report.py`** reads a log and prints:
  - the windows with long frames, each with the card's clock split;
  - the freezes by time bucket beside the memory figures;
  - the launcher's memory lines, and the 0.10.6.2 per-window and `this second:` lines near the long frames;
  - every `stall:` report.

  It strips ANSI codes, so it reads 0.10.6.1 logs too. `scripts/test_stall_report.py` and `scripts/test_stutter_01062.py` cover it, the launcher and this note.
- **`Build-Unified.ps1`** writes to `target\unified-0.10.6.2-stutter` and checks for launcher file version 0.10.6.2.

## Windows build

Extract into a short directory, e.g. `C:\fh1062`, then in PowerShell:

```powershell
cd C:\fh1062
powershell.exe -NoProfile -ExecutionPolicy Bypass -File .\Build-Unified.ps1 -OpenOutput
```

The watchdog is in the release build; `-Diagnostics` is not needed. Launch `target\unified-0.10.6.2-stutter\Foxhound-Combined.exe` only after the build succeeds. Do not overwrite the original installation. Keep the launcher's Log setting on "Full": "Warnings only" filters out the INFO lines that carry the per-window lines, the `this second:` lines and the stall reports.

## Reading a stall report

A gap of `VICTORY_STALL_MS` (100 ms) without a title present counts as a stall. During it the watchdog samples every thread of the process every `VICTORY_STALL_SAMPLE_MS` (20 ms) without stopping any of them. Once the stall has lasted 5 s it samples no more often than every 200 ms. For the title's presenting, submitting and frame-waiting threads it also reads the instruction pointer and 64 words of the stack: it suspends each thread for a moment and resumes it before doing anything else (`VICTORY_STALL_IP=0`: never). Threads are not named and no module is looked up during a stall; that waits until the title presents again.

When the title presents again, a stall of `VICTORY_STALL_REPORT_MS` (250 ms) or more gets a report of at most 8 lines, each beginning `stall:`. A rate limit applies: stalls under 1 s get at most `VICTORY_STALL_REPORTS` reports a minute (default 20); stalls of 1 s or more always get one, at most 60 a minute. Stalls left unreported are counted.

A report holds, line by line:

1. "stall: N ms without a title present, S samples every M ms", with " (every 200 ms after 5 s)" for a long stall; the hard faults and page faults of the process meanwhile; the stalls not reported since the last report. Optional clauses: samples lost (the snapshot buffer was too small), "no code places (VICTORY_STALL_IP=0)", and role threads not shown.
2. "stall: share of thread samples running/ready/paging/waiting on objects/sleeping/locks/other, CPU ms:", then for each class with anything in it: its name, the most threads it had at a sample, the share of its thread samples in each state, and the CPU ms it used from when the stall was seen until the title presented. For "ours", up to 3 groups with the most CPU ms follow in parentheses. Threads that appeared during the stall are in no class; the line ends with "N threads new in the stall, not in a class yet".
3. Up to five lines, one per title thread with a role (presents, submits lists, waits for frames): "stall: thread TID NAME (roles): ..." with
   - its states, and its top 3 wait reasons and activity labels, as shares of the samples that found it;
   - its top 3 code places ("code"), as module plus offset of the function, as shares of the instruction pointers read. Title images are named as their `victory-image-*.dll`. An address outside every known module is shown as it is.
   - "called from" (top 2), for samples whose instruction pointer was outside the title images and our exe (ntdll, kernelbase, ucrtbase, d3d12, the driver ...). The watchdog looks through the 64 stack words for words that point into a title image or our exe, in a function with unwind data. It keeps the first two distinct functions, nearest first, and prints them as "A < B": A, called from B. Two, because the nearest is often a wrapper that every such wait goes through, such as std's lock or condition variable in our exe.
   - A thread never sampled says "not in the samples"; one whose instruction pointer could not be read says "code not read".
4. "stall: at the start the submitting thread ...": our submission state when the stall was seen (the submitting thread's phase, what our line held and stood at: a fence wait, a memory value, lists being translated, or "work of its own" while its thread ran an entry such as a present; whether the title stood at a present or in DXGI's `Present`, how long the card had been idle, a MakeResident in progress), the longest of each seen during the stall, the most DirectStorage requests waiting and running and the age of the oldest, the most pipelines being made, and the submissions begun and finished. It ends with our activity labels on threads that have no role, if any had one: "threads without a role in our calls: StorageLaneFull (at most 1 at once, the longest 2900 ms)". A streaming thread waiting for room in a DirectStorage queue, or a thread mapping memory, shows there.

**Thread classes**, as the report names them. The `this second:` line gives CPU ms for "the title", "ours", and "driver and system" (the last four together).

| Class | Which threads |
|---|---|
| the title | start address in a `victory-image-*.dll` or in ucrtbase, the thread `title-main`, the threads `title-xasync` that run the title's XTaskQueue and XAsync callbacks, or a thread in a title role (unless its name says it is ours). Roles are read at every snapshot, so a thread counts in the same class in the `this second:` line and in a report. |
| ours | named `victory-*`, `dstorage *`, `mapping *`, `hid-pad`, or a Rust thread starting in our exe; grouped by name without trailing digits. The "unnamed" group is our helper threads without a name; a few of them also run a title callback now and then (the input poller, the suspend notice) |
| driver | start in a module under DriverStore or named nv*, amd*, igd* |
| d3d | start in d3d12*, dxgi*, D3D12Core |
| thread pool | start in ntdll (Windows' own worker threads) |
| other | everything else (audio, Streamline, ...) |

**States.** Each sample puts a thread in one bucket:

| Bucket | Windows thread state or wait reason |
|---|---|
| running | Running |
| ready | Ready, Standby, DeferredReady: it could run but has no processor |
| paging | FreePage, PageIn, WrFreePage, WrPageIn, WrVirtualMemory, WrPageOut, or the Transition state: waiting for memory or for a page from disk |
| waiting on objects | Executive, UserRequest, WrUserRequest, WrQueue, WrLpc*: events, fences, semaphores, I/O. Also our own sleeps: Rust's `std::thread::sleep` waits on a high-resolution timer, which is `UserRequest` (the frame wait, and the polls in our threads) |
| sleeping | DelayExecution, WrDelayExecution: kernel32's `Sleep`, as the title calls it (its DirectStorage `Sleep(1)` loop, say); our own sleeps are in "waiting on objects" |
| locks | WrAlertByThreadId, WrKeyedEvent, WrPushLock, WrResource, WrMutex, WrFastMutex, WrGuardedMutex: SRW locks, critical sections, condition variables and Rust's own locks |
| other | any other wait |

Activity labels are what our code says a title-facing thread was doing when sampled. The report prints them by these names:

| Label | Meaning |
|---|---|
| `ExecuteLists` | in the title's ExecuteCommandLists |
| `Present` | in the title's present |
| `PresentWait` | waiting at its present for the present before it to be sent (`VICTORY_SUBMIT_FRAMES`) |
| `FrameWait` | in the title's frame wait (the frame clock's sleep, a wait on a timer: "waiting on objects" with `UserRequest`, "called from" our exe, not "sleeping") |
| `PipelineWait` | waiting for a pipeline being made, within `VICTORY_PIPELINE_WAIT_MS` or `VICTORY_SCREEN_WAIT_MS` |
| `BakeWait` | waiting, at a bake's pipeline, for its lists to be translated |
| `StorageLaneFull` | waiting for room in a full DirectStorage queue |
| `StoragePoll` | never set in 0.10.6.2: the title polls its DirectStorage requests from its own `Sleep(1)` loop, and each poll returns at once, so no code of ours runs while it waits |
| `MapMemory` | mapping memory: the title's `XMemMapPhysicalPages` and `XMemMapPhysicalPagesScatter`, and the page mappings of its `CopyPageMappingsBatchX`, which run at once on the title's own thread |
| `Other` | anything else labelled (nothing sets it in 0.10.6.2) |

A thread with no label ("no label") was in the title's own code or in a part of ours with no label.

**What the patterns point to.** One report is a hint; the same pattern over several stalls is a finding.

- **Title threads paging**, with hard faults in the `this second:` lines written during the stall: the title's memory was paged out and read back from disk. This points at memory: budgets, trimming and residency, the work planned for 0.10.6.3. Compare with the working set and available memory in `stall_report.py`'s table.
- **Title threads ready but not running**, while our classes ran: the processors were taken, often by threads of ours. This is what the worker plan is for: run the `VICTORY_CORE_PLAN` A/B below.
- **Title threads in locks, "called from" our exe** (`victory-combined.exe`): they waited on one of our locks or condition variables. That is our contention. The first function of the chain is often std's own lock or condition-variable code; the second ("A < B") names the place in ours that locked. Note that our idle pool threads also wait in locks while there is nothing to do, so a lock share in the "ours" class alone means nothing.
- **Title threads sleeping** (`DelayExecution`) **with DirectStorage requests waiting and an old oldest request**, or `StorageLaneFull` on a role thread or among the threads without a role at the end of the host line: the title waited for DirectStorage. It polls its requests from its own `Sleep(1)` loop, so such a thread shows as sleeping with no label. Look at the DirectStorage numbers (queue wait, latency p99, depth) and at the worker plan.
- **`MapMemory`**, on a role thread (in locks or waiting on objects) or among the threads without a role: that thread was mapping the title's memory, and each mapping call may wait for the process's address-space lock behind other mappings.
- **Title threads waiting on objects, "called from" the title image**, or our line standing at a fence wait: the title waited on its own work, such as a GPU fence or its own threads, **only if the host line shows nothing of ours pending**: our line held 0, or held only what stands at a fence wait; no submitting-thread phase; no MakeResident; and no "work of its own" or lists being translated. The title's GPU fences are events that we set when our translated lists have run, so with our line holding work, lists still being translated, a submission under way or a MakeResident in progress, the same pattern means that the title waited for our GPU path. A thread in `FrameWait` is in our frame clock, not in title work. When the pattern does point at the title, the card's clock split shows how much of the idle card it explains.
- **`PresentWait`**, or the title standing in a present while our line has work: the title waited for us. The submitting thread's phase in the report says where.
- **Standing in DXGI's `Present`**: the driver or Windows' compositor held the present.
- **`PipelineWait` or `BakeWait`**: a pipeline being made or a list being translated held the title (pipelines being made is in the report).

`python .\scripts\stall_report.py <log>` puts the reports next to the frame windows, the card's clock split and the memory figures. Useful options:

- `--threshold-ms` (default 500): which windows count as long;
- `--bucket-s` (default 180): seconds per row of the time table;
- `--limit` (default 40, `0`: all): how many long windows are listed;
- `--all-window-lines`: every per-window line, not just those near long frames.

## Switches

All are read once at start, clamped to the range given, and run time only: changing them causes no shader translation. The launcher validates the ranges in Further switches.

| Switch | Default | Range | What |
|---|---|---|---|
| `VICTORY_STALL_WATCH` | `1` | `0`/`1` | `0`: no watchdog thread (no `this second:` lines, no reports) |
| `VICTORY_STALL_MS` | `100` | 20-10000 | a gap this long without a title present counts as a stall |
| `VICTORY_STALL_REPORT_MS` | `250` | 50-60000 | stalls at least this long get a report |
| `VICTORY_STALL_SAMPLE_MS` | `20` | 5-200 | sampling period during a stall (after 5 s of one, at least 200 ms) |
| `VICTORY_STALL_IP` | `1` | `0`/`1` | `0`: never suspend a thread to read its instruction pointer (no code places, no "called from") |
| `VICTORY_STALL_REPORTS` | `20` | 1-120 | reports per minute for stalls under 1 s (stalls of 1 s or more are always reported, at most 60 per minute) |
| `VICTORY_CORE_PLAN` | `0` | `0`/`1` | `1`: core-aware counts for the DirectStorage and pipeline workers |
| `VICTORY_LOG_QUEUE` | `16384` | 0-1048576 | log lines that may wait for the writer thread; `0`: written at once, as before |

## A/B for `VICTORY_CORE_PLAN`

1. Build as above and start the new launcher. Choose the same preset and settings as the run you compare with. Paste the same Further switches, but remove any `VICTORY_DSTORAGE_WORKERS` and `VICTORY_PIPELINE_WORKERS`: an explicit count wins over the plan. Leave Log on "Full".
2. Baseline: run without `VICTORY_CORE_PLAN` for at least 40 minutes (2,400 s, the end compared in step 4) along the same route. In the 0.10.6.1 log the freezes began after 27 minutes. Do not use a 0.10.6.1 log as the baseline: it has no `this second:` lines and no stall reports.
3. Retest: add only `VICTORY_CORE_PLAN=1` and repeat the same route for the same time. The log names the counts the plan chose.
4. Compare both runs over the same elapsed spans. The commands below compare 180-2400 s. If either run is shorter than 40 minutes, set both `--baseline-end` and `--candidate-end` to the shorter run's length in seconds: `compare_runs.py` stops at the end of a log, so unequal ends compare unequal spans.

   ```powershell
   python .\scripts\stall_report.py base.log
   python .\scripts\stall_report.py plan.log
   python .\scripts\compare_runs.py base.log plan.log --baseline-start 180 --baseline-end 2400 --candidate-start 180 --candidate-end 2400
   ```

   Look at:
   - the windows with a frame of 500 ms or more, and of 1 s or more, per time bucket;
   - in the stall reports, the share of title-thread samples that were ready but not running, and the CPU time of our classes;
   - the DirectStorage latency p99 and queue depth in the `this second:` lines;
   - median FPS.
5. Repeat each run at least once. Freezes cluster in time and memory grows over a session, so short runs and different routes are not comparable. Fewer ready samples with no more freezes is not a gain. If paging dominates the reports, the plan is not the lever: note it for 0.10.6.3.

## What is not changed

- Rendering, submission and streaming behaviour and their defaults.
- Memory budgets, including `VICTORY_VRAM_BUDGET_MB` and `VICTORY_PRIVATE_TARGET_MB`, and residency: MakeResident is called as before. Asynchronous residency, refresh tracking, readback coalescing and pipeline changes are left to 0.10.6.3 and later.
- Thread priorities, and every pool size unless `VICTORY_CORE_PLAN=1` is set. Explicit worker switches keep their meaning, with two exceptions. An explicit `VICTORY_DSTORAGE_WORKERS` is capped at 64. An explicit `VICTORY_PIPELINE_WORKERS` (or the plan) now also sets how many workers may make known-slow pipelines at once: a quarter of them, at least 1. In 0.10.6.1 that was a quarter of the default count whatever the switch said.
- Shader translation and the translator's fingerprint (`Cargo.lock` is unchanged).
- The launcher's switch set, presets and Further-switch handling, apart from validating the new keys.
- The wording of existing log lines, with two exceptions. The card's clock line gains clauses, but its numbers stay the same. The DirectStorage workers line keeps its start and fields and adds how the count was chosen.

## Validation and limitations

- **Launcher.** The parser tests (`scripts\Test-FurtherSwitches.ps1`) cover every new switch at its bounds and out of range, and check that each is left out of the shader stamp. The launcher compiles with the .NET Framework C# compiler.
- **Python.** The tests check the version strings, the launcher wiring and this note. They also run the log parser on synthetic lines.
- **The 0.10.6.1 log.** `stall_report.py` was run on the real log and reproduced the counts above (230, 122 and 37 windows; longest frame 6,734.6 ms).
- **What was not checked.** The game was not run with this build while this note was written. There is no GPU validation, no measured effect of the watchdog on frame times, and no FPS or stutter gain claimed. 0.10.6.2 measures; it does not fix the freezes. The report's exact wording is the code's (`crates/victory-hle/src/stall.rs`); this note describes what it holds.
- **The watchdog's own cost.** It costs a snapshot per second. During a stall it samples, and it briefly suspends up to a few title threads each sample unless `VICTORY_STALL_IP=0`. Its own time is at the end of each `this second:` line. If a run looks worse with the watchdog, compare with `VICTORY_STALL_IP=0` and then `VICTORY_STALL_WATCH=0`.
- **What the watchdog can miss.** It looks every 10 ms. If it was held up itself (its line then says "the watchdog held up N ms"), a stall in that time may have been missed entirely. A stall it sees is measured from the stamp of the title's last present, so its length is right, but its samples begin only when it is seen.
