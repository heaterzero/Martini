# Foxhound Unified 0.10.6.2.1 — diagnostic refinement candidate

Source-only derivative of 0.10.6.2 (tag `v0.10.6.2`). Like 0.10.6.2 it measures; it does not try to fix the freezes. It refines what 0.10.6.2 added so that the baseline runs of the roadmap (`ROADMAP.md`, "0.10.6.2.1 — Diagnostic refinement") start from a safe, documented configuration:

- the launcher no longer turns on the two 0.9.x shortcuts: every preset now writes `VICTORY_WC_NO_BACK=0` and `VICTORY_TEXTURE_NO_WAIT=0`, and a Further switch still wins;
- a warning waits for room in a full log queue only 10 ms (`VICTORY_LOG_WARN_WAIT_MS`), errors keep 250 ms, and dropped lines are counted by severity;
- the stall watchdog times and counts every thread suspension (count per second, total, longest and average duration, failures by step), and every successful suspension has exactly one resume on every path;
- version 0.10.6.2.1.

Rendering, submission, streaming and shader translation are unchanged (`Cargo.lock` too). Two defaults change for a run: the launcher's (and the start scripts') shortcuts are off, and a warning waits at most 10 ms for room in a full log queue (`VICTORY_LOG_WARN_WAIT_MS`; 0.10.6.2: 250 ms). Every change can be switched back for an A/B (below).

### Before you run

- **Both shortcuts are off by default.** 0.10.6.2's launcher (`Base` in `launcher/Launcher.cs`) turned on `VICTORY_WC_NO_BACK=1` and `VICTORY_TEXTURE_NO_WAIT=1` for every preset unless the Further switches said 0 (`STUTTER-0.10.6.2.md`, "Before you run"). 0.10.6.2.1 writes both as 0 in `Base`; `VICTORY_WC_NO_BACK_MIN_KB=1024` and `VICTORY_HELPER_PRIORITY=1` are kept. The Further switches are applied after `Base`, so `VICTORY_WC_NO_BACK=1` or `VICTORY_TEXTURE_NO_WAIT=1` there still turns a shortcut on under the Foxhound and Combined presets. Recovery still forces both to 0 after the Further switches, and the log then says so (`# switch override: VICTORY_WC_NO_BACK: requested 1; effective 0`). The first line of every log lists the switches the run really had, after `switches:`.
- **The start scripts follow the launcher.** `scripts/play-foxhound.ps1` now sets `VICTORY_WC_NO_BACK='0'` (with `VICTORY_WC_NO_BACK_MIN_KB='1024'`, as in 0.10.6.2) and `VICTORY_TEXTURE_NO_WAIT='0'`; `-More @{VICTORY_WC_NO_BACK='1'; VICTORY_TEXTURE_NO_WAIT='1'}` still wins and runs it as 0.10.6.2 did. `Play-VIctory.cmd` sets both to 0 only when they are not already set in the window. 0.10.6.2's `Play-VIctory.cmd` set only `VICTORY_TEXTURE_NO_WAIT=1` and left `VICTORY_WC_NO_BACK` unset (off), so to run as it did, set `VICTORY_TEXTURE_NO_WAIT=1` before starting the script. Like 0.10.6.2's, it sets no `VICTORY_WC_NO_BACK_MIN_KB`: a manual `VICTORY_WC_NO_BACK=1` through it has no floor (every such copy stays on the card) unless `VICTORY_WC_NO_BACK_MIN_KB` is set too; the launcher and `scripts/play-foxhound.ps1` set 1024. The script's shader stamp holds every switch, so its first run after this change translates the shaders again.
- **Settings stay apart.** The launcher writes `launcher-0.10.6.2.1.ini`. On its first start it copies the game folder, Streamline folder, cache folder, profile and shortcut flag from `launcher-0.10.6.2.ini` (then 0.10.6.1, 0.10.6, 0.10.1, 0.10.0, 0.9.9, 0.9.8, 0.9.7, `launcher.ini`). It does not copy the preset, the other settings or the Further switches, so set them again by hand on both sides of an A/B.
- **One launcher at a time.** All launchers share one startup mutex: close one build's launcher before opening the other's, so A/B runs are made one after another. Both builds share the shader-cache stamp, so switching builds runs the shader preparation again.

## CHANGELOG (since 0.10.6.2)

**Launcher and version** (`launcher/Launcher.cs`, `tests/FurtherSwitchTests.cs`, `Build-Unified.ps1`, `apps/victory/src/run.rs`)
- `Base` writes `VICTORY_WC_NO_BACK=0` and `VICTORY_TEXTURE_NO_WAIT=0` (0.10.6.2: `1` and `1`); it is now `public static readonly` so the launcher tests can read it.
- `Settings.Assemble`: the run's switches without writing any file (the default `controls.txt` is made by `Settings.Environment_` before it, as before), so the tests can assemble each preset.
- `VICTORY_LOG_WARN_WAIT_MS` is a checked integer switch (0-250) and on the list of switches that do not change shader translation (`NotOfShaders`); the launcher never sets it.
- Product version `0.10.6.2.1` (`AssemblyInformationalVersion`), Windows file version `0.10.6.21` (`AssemblyFileVersion`); `AssemblyVersion` stays `0.8.2.0`.
- `launcher-0.10.6.2.1.ini`, migrating from `launcher-0.10.6.2.ini` first.
- Renderer banner "foxhound renderer 0.10.6.2.1"; start-up log "Combined recovery preview launcher 0.10.6.2.1 entered Main".
- `Build-Unified.ps1` builds into `target\unified-0.10.6.2.1-diagnostic` and checks the launcher's product version (`0.10.6.2.1`) and file version (`0.10.6.21`).
- Launcher tests: the new switch at its bounds and out of range; `Base` lists both shortcuts as 0; the Foxhound, Combined and Recovery presets assembled with and without Further switches; the version attributes.

**Logging** (`crates/victory-core/src/logging.rs`, `crates/victory-loader/src/log_writer_tests.rs`, `crates/victory-loader/src/lib.rs`)
- When the queue is full: info and below are dropped at once (as before); a warning waits up to `VICTORY_LOG_WARN_WAIT_MS` (default 10 ms; 0.10.6.2: 250 ms); an error still waits up to 250 ms.
- Each queued line carries its severity, so a failed write drops each line as what it was.
- `LogStats` gains `dropped_info`, `dropped_warn` and `dropped_error`; `dropped` stays, their sum.
- The writer's line about drops keeps 0.10.6.2's words up to the closing parenthesis and adds the split by severity.
- `init`'s wiring is now testable: `log_for` makes the log from the switch's value, `lines` builds the chain of writers that gives each level its severity. A doc-hidden `routing_probe` puts that very chain behind a subscriber for one thread; victory-loader's tests log real events at every level through it (victory-core cannot make events: it does not depend on `tracing`).

**The stall watchdog** (`crates/victory-hle/src/stall.rs`, `crates/victory-hle/src/stall/tests.rs`)
- Every suspension is timed with `Instant` from immediately before `SuspendThread` until `ResumeThread` has returned, and counted with the steps that failed (`SuspendThread`, `GetThreadContext`, `ReadProcessMemory` with nothing read, `ResumeThread`), per second and per stall.
- The line a second gains the suspension clause before "; the watchdog X ms"; a report's first line gains it after "(VICTORY_STALL_REPORTS=N a minute under 1 s)".
- The line a second splits the log lines dropped by severity when any were dropped that second.
- The guard `Suspended` resumes exactly once, through `end` or, on any other way out (an early return, `?`, a panic unwinding), when dropped; a failed `SuspendThread` gives no guard and no resume.
- While a thread is suspended only its `Region` can be reached through the guard: `Suspended` lives in a module of its own (`guard`), whose fields and resume nothing else in `stall.rs` or its tests can reach; it offers `begin`, `end`, `context` and `read`, and `while_suspended` is given only a `Region`. `suspend_and_read`'s own handle stays borrowed by the guard until it ends. So a call of the traits' `resume`, `suspend` or `clock` while the thread is suspended does not compile, in the region or in `suspend_and_read`. The types do not stop code written directly in the region (an `Instant::now()`, an allocation, a lock, a log): see LIMITATIONS. `GetCurrentProcess` moved out of the region; the `CONTEXT` and the process handle are made before the suspension.
- `suspend_roles` reads a sample's role threads one at a time (only those that may be suspended), gives each result to `tally` (the second's tally, the stall's and the balance of suspends and resumes) and notes in the role's tally the code read or a failed read; then, with no thread suspended, the balance warns when suspends and resumes differ (once for each new difference, at most once a minute). `observe` passes it `read_thread` and logs the warning.
- Tests: the double records every call in order into a fixed array (its calls allocate nothing); exact call order and timings for a failure at every step; the guard on every way out; the balance warning; the tally; `suspend_roles` with a stand-in `read` giving a success, a failed `SuspendThread`, a failed `ResumeThread` and a thread not tried; both lines' wording; a live suspension of a spinning thread of the test process, 20 times, each timed at 1 µs or more and no longer than the call around it.

**Log reader** (`scripts/stall_report.py`, `scripts/test_stall_report.py`)
- Reads the drop split (the writer's line and the line a second), the suspension clause, "no thread suspended (VICTORY_STALL_IP=0)" and the warning after a failed `ResumeThread`, and prints a summary of each in its "0.10.6.2 lines" section; older logs print "not said in this log".
- Suspension totals weight each line's average by its count, and the time in all is the larger of the lines' sum and the sum of average times count: a line's "ms in all" is rounded to 0.1 ms, so lines of short suspensions say "0.0 ms in all".
- "switches that bear on stalls" (from the log header) also shows `VICTORY_LOG_WARN_WAIT_MS`, `VICTORY_WC_NO_BACK` (and `_MIN_KB`) and `VICTORY_TEXTURE_NO_WAIT`, the switches the A/B recipes below set, so two runs' summaries show whether they were matched.

**Scripts and notes** (`scripts/play-foxhound.ps1`, `Play-VIctory.cmd`, `scripts/test_stutter_01062.py`, `scripts/test_stability_0100.py`, `scripts/test_recovery_0104.py`, `scripts/test_compatibility_0105.py`, `README.md`, `STUTTER-0.10.6.2.md`, `ROADMAP.md`, this note)
- Both start scripts set the shortcuts to 0, as the launcher does; `Play-VIctory.cmd` sets no `VICTORY_WC_NO_BACK_MIN_KB`, as in 0.10.6.2, and its comment says how to run it as 0.10.6.2's did.
- The Python tests check 0.10.6.2.1's version strings, `Base` and the order the switches are applied, the new switch in the launcher, where it is read in the code, and this note's switch row and quotes of the code's wording.
- `README.md`: the `VICTORY_WC_NO_BACK` row (launcher `0`), a `VICTORY_LOG_WARN_WAIT_MS` row, and links to this note and to `ROADMAP.md`, the official roadmap (adopted in this cycle: `ROADMAP.md` is new since 0.10.6.2). `STUTTER-0.10.6.2.md` keeps its 0.10.6.2 text as history, with a note that 0.10.6.2.1 turns both shortcuts off.

## New log wording

All exact; the letters stand for numbers.

- The log writer (WARN, `victory_core::logging`), after drops. 0.10.6.2's words up to the closing parenthesis, then the split:
  "log: N lines dropped because the writer could not keep up (VICTORY_LOG_QUEUE=C): X info or lower, Y warnings, Z errors"
- The line a second (`this second:`), its log clause. With no line dropped that second it reads as in 0.10.6.2 ("0 dropped"); otherwise:
  "N dropped (X info or lower, Y warnings, Z errors)"
  For example: "; log 53 lines, 18.0 KiB, 9 dropped (6 info or lower, 2 warnings, 1 errors), longest write 250.0 ms, queue peak 16384; the frame meter ...". These are the drops of that second (`log_writer::stats()` since the last line); the writer's own line counts the drops since its last such line, so the two need not agree within a second.
- The line a second, just before "; the watchdog X ms", with instruction pointers read (the default):
  "threads suspended N times, T ms in all (longest L us, average A us)"
  followed, only when a step failed, by
  ", failed at SuspendThread a, GetThreadContext b, ReadProcessMemory c, ResumeThread d"
  N is the suspensions of that second (suspensions per second), T their total time in ms (one decimal), L the longest and A the average in µs (whole, rounded down). The same clause follows "(VICTORY_STALL_REPORTS=N a minute under 1 s)" in a report's first line, for the whole stall. With `VICTORY_STALL_IP=0` the line a second says instead:
  "no thread suspended (VICTORY_STALL_IP=0)"
  and the report's first line says "no code places (VICTORY_STALL_IP=0)", as in 0.10.6.2.
- A WARN of `victory_hle::stall`, only if a `ResumeThread` failed (once for each new difference, at most once a minute):
  "the stall watchdog suspended threads S times and resumed them R times: a ResumeThread failed, and a thread may still be suspended (VICTORY_STALL_IP=0: none suspended)"
- Version lines: "foxhound renderer 0.10.6.2.1", the log header "# launcher 0.10.6.2.1; card: ...", and the start-up log "Combined recovery preview launcher 0.10.6.2.1 entered Main". `Build-Unified.ps1` stops with "Unexpected launcher product version: ..." or "Unexpected launcher file version: ..." when the launcher's versions are not 0.10.6.2.1 and 0.10.6.21.

Nothing else in any log line changed. `scripts/stall_report.py` from 0.10.6.2 still reads a 0.10.6.2.1 log; it does not show the new clauses.

## Switches

The table in `STUTTER-0.10.6.2.md` holds, with one switch added:

| Switch | Default | Range | What |
|---|---|---|---|
| `VICTORY_LOG_WARN_WAIT_MS` | `10` | 0-250 | how long a warning waits for room in a full log queue before it is dropped and counted as a dropped warning; `250`: as 0.10.6.2, `0`: dropped at once, as an info line. Errors keep 250 ms, info lines never wait; without a queue (`VICTORY_LOG_QUEUE=0`) nothing waits. Not a number: the default; above 250: 250 |

Read once at start, run time only (no shader translation), validated by the launcher in Further switches. The launcher's default switch set changes in two values: `VICTORY_WC_NO_BACK` 1 → 0 and `VICTORY_TEXTURE_NO_WAIT` 1 → 0 (renderer defaults: both off, as before).

## A/B against 0.10.6.2

1. Build 0.10.6.2.1 (`powershell.exe -NoProfile -ExecutionPolicy Bypass -File .\Build-Unified.ps1`) into `target\unified-0.10.6.2.1-diagnostic`. Keep the 0.10.6.2 build (`target\unified-0.10.6.2-stutter`) and the original installation.
2. Open one launcher at a time. In the 0.10.6.2.1 launcher (`launcher-0.10.6.2.1.ini`) choose the same preset, resolution, DLSS mode and other settings as the 0.10.6.2 run, and paste the same Further switches.
3. Make the shortcuts what the 0.10.6.2 run really had (its log's first line, after `switches:`). If that run had `VICTORY_WC_NO_BACK=1` and `VICTORY_TEXTURE_NO_WAIT=1` (`Base` with no Further switch saying otherwise), add both as Further switches under the Foxhound or Combined preset. If it had them at 0 (the baseline block of `STUTTER-0.10.6.2.md`), there is nothing to add. Edit an existing line rather than adding a second one: the launcher refuses a conflicting duplicate.
4. Add `VICTORY_LOG_WARN_WAIT_MS=250` for 0.10.6.2's wait for warnings.

So, against a 0.10.6.2 run with empty Further switches:

```
VICTORY_WC_NO_BACK=1
VICTORY_TEXTURE_NO_WAIT=1
VICTORY_LOG_WARN_WAIT_MS=250
```

With these, a 0.10.6.2.1 run does what 0.10.6.2 did. What still differs cannot change a frame: the new wording above, two clock reads per suspension (immediately outside the suspended window, which is not longer than in 0.10.6.2: `GetCurrentProcess` moved out of it), and the counting after each suspension. Check the log header of both runs; then compare as in `STUTTER-0.10.6.2.md` ("Recommended A/B order", "A/B for `VICTORY_CORE_PLAN`"), on the same save and route, for at least 30-40 minutes, one change per run.

## A/B against 0.10.6.1

As above, with the 0.10.6.1 build (launcher `launcher-0.10.6.1.ini`) on the other side, and the same shortcut switches: 0.10.6.1's `Base` turned both shortcuts on too, so match what the 0.10.6.1 run's header shows. Add:

```
VICTORY_LOG_QUEUE=0
VICTORY_STALL_WATCH=0
```

`VICTORY_LOG_QUEUE=0` writes each line on the thread that logs it, as 0.10.6.1 did (`VICTORY_LOG_WARN_WAIT_MS` then has nothing to wait for); `VICTORY_STALL_WATCH=0` starts no watchdog thread. `VICTORY_CORE_PLAN` is off by default. What 0.10.6.2 added that stays on (see `STUTTER-0.10.6.2.md`, "What is not changed"): no colour codes when the log goes to a file or pipe; the card clock's extra clauses and the per-window, pool and DirectStorage-workers lines; the lock-free activity labels and stamps; an explicit `VICTORY_DSTORAGE_WORKERS` capped at 64; an explicit `VICTORY_PIPELINE_WORKERS` also setting how many workers may make known-slow pipelines at once; the log written out before every end of the process.

## Version facts

- **Product version 0.10.6.2.1**: the launcher's `AssemblyInformationalVersion`, what `Application.ProductVersion` returns, the log header "# launcher 0.10.6.2.1; card: ...", the start-up log, the file's Details tab, and the renderer's banner "foxhound renderer 0.10.6.2.1".
- **Windows file version 0.10.6.21.** A Windows file version holds four whole numbers (0-65535), so nothing fits between 0.10.6.2 and 0.10.6.3: "2.1" is packed into the last number. It differs from 0.10.6.2's and sorts above it.
- **The numeric product fields read 0.10.6.2.** The C# compiler derives `ProductMajorPart`, `ProductMinorPart`, `ProductBuildPart` and `ProductPrivatePart` from the first four parts of the informational version, so they equal the 0.10.6.2 launcher's. Only the product-version string carries 0.10.6.2.1. `AssemblyVersion` stays 0.8.2.0.
- **Identify a build** by the `ProductVersion` string (`(Get-Item Foxhound-Combined.exe).VersionInfo.ProductVersion`), by the log header, or by the file version 0.10.6.21; never by the numeric product fields. The dist folder is `target\unified-0.10.6.2.1-diagnostic`.
- **Future releases** should use file version 0.10.6.30 or 0.10.7.x: a 0.10.6.3 file version of 0.10.6.3 would sort below 0.10.6.21. Nothing compares launcher file versions today (`Build-Unified.ps1` checks for an exact match).

## What is not changed

- Rendering, submission, streaming, residency and memory budgets, and every renderer default other than `VICTORY_LOG_WARN_WAIT_MS`; shader translation and the translator's fingerprint (`Cargo.lock` unchanged).
- The watchdog's sampling, classes, buckets, rate limits and every other clause of its lines and reports; what it does while a thread is suspended (`GetThreadContext`, then `ReadProcessMemory` of the stack, a second time to the page's end if the first could not read it all).
- The log queue's size, the dropping of info lines, the 250 ms of errors, the flush before every exit, `VICTORY_LOG_QUEUE=0`.
- The launcher's presets, Recovery's locks, its UI, and every switch other than the two shortcuts and `VICTORY_LOG_WARN_WAIT_MS`.

## LIMITATIONS

- **No allocation-counting test.** A test with a counting allocator around the suspended region is not possible without changing victory-gpu, the rendering crate: victory-gpu always installs the process's `#[global_allocator]` (its heap in a release build, copystat's counting allocator with `diagnostics`), a second one in victory-hle's test binary would not link, and copystat's counters are `pub(crate)` and count the whole process. The substitute is the test double: it records every call of a suspension, in order, into a fixed array, and the tests assert that between `SuspendThread` and `ResumeThread` there are only `GetThreadContext` and `ReadProcessMemory` into the buffer made before, with the clock read only just before and just after. That is weaker. It sees only calls made through the `Region` and `Suspendable` traits: an allocation, lock, log or clock read written directly in `while_suspended` (a `format!`, a `Vec`, a `tracing` call, an `Instant::now()`) would not show up. The type split stops code from calling the traits' `resume`, `suspend` or `clock` while the thread is suspended (the guard is in a module of its own, so not even `suspend_and_read` can reach the thread it holds), but nothing in the types stops a direct `Instant::now()`, an allocation, a lock or a log in the region: only the code's review does. And the double is not a thread: the real `Win32Thread` calls run only in the live test.
- **Panics while a thread is suspended.** The guard resumes the thread as a panic unwinds, but the unwinding itself (the panic hook, the payload, a backtrace) allocates and may take locks before the guard's drop runs, while the thread is still suspended; if that thread holds the heap's lock, the watchdog can deadlock. The region is written without a panicking path (no indexing, no unwrap, lengths clamped), so the guard is a safety net, not a guarantee.
- **No `ResumeThread` retry.** Each successful `SuspendThread` gets exactly one `ResumeThread`. A failure (practically impossible on a handle that was just suspended) is counted, shown as "ResumeThread N" in the failures and warned of, but not retried: a retry could undo a suspension that someone else owns (the title's own `SuspendThread`). The thread may then stay suspended.
- **Other places that suspend threads** are not behind this guard or its tests: victory-loader's `stacks.rs` (`VICTORY_STACKS` and the profiler, diagnostics builds only) and victory-gpu's `timeline/record.rs`. By reading, both resume on every path that does not panic.
- **Timing tests have wide bounds.** The live test suspends a spinning thread of the test process 20 times and checks that every suspension succeeded and was counted (20, no failed `SuspendThread`, `GetThreadContext` or `ResumeThread`), that each was timed at 1 µs or more and no longer than the whole call around it timed from outside (so the real clock counts nanoseconds: one in µs, or running 1000 times fast, fails), that the totals add up (average at most the longest, the longest at most the total and under 1 s), that suspends and resumes balance, and that the thread runs on. It does not bound the real duration tightly (about 10 µs on the machine that made this release). The double-based tests check the exact arithmetic. The logging tests check a warning's wait at 10 ms or more and under 200 ms, an error's at 250 ms or more and under 5 s.
- **The routing test is in victory-loader.** victory-core cannot make `tracing` events (adding the dependency would change `Cargo.lock`), so `routing_probe` is a public, doc-hidden test seam of victory-core, and the test with real events at every level runs in victory-loader's tests.
- **Averages.** The line's average is rounded down to whole µs and its time in all to 0.1 ms; `stall_report.py`'s weighted average can be up to 1 µs low, and its time in all is the larger of two lower bounds.
- **The game was not run** with this build, and no game executable was started while making it. There is no GPU validation, no measured effect on frame times and no FPS or stutter gain claimed. The exit runs of the roadmap (A, A again, A without the soft private target, one native run, the 90-minute stability run) are still to be made.
- **Tests not run.** victory-gpu was not changed; its three known failures (`host::refresh_tests::only_what_differs_goes_up`, `watch::many_askers_tests::no_mapping_is_lost_between_askers`, `watch::tests::other_memory_at_a_guarded_address_keeps_its_protection`) were not run again. No flaky test was seen in the watchdog's or the logger's suites while this release was made, but the live tests (a spinning thread, real snapshots of the test process) depend on the machine's scheduling.
