# Foxhound Unified 0.9.2 — performance source preview

Based on the complete 0.9.1 recovery archive. This is a first targeted performance pass, not a complete renderer rewrite. No game assets or new binaries are included. Keep 0.9.1 and the previous working installation and back up save data. The 0.9.1 document is historical.

## Build and test

From a newly extracted folder, run `powershell.exe -NoProfile -ExecutionPolicy Bypass -File .\Build-Unified.ps1`. The output is `target\unified-0.9.2-performance`. Copy both executables into a separate copy of the existing installation; retain its supporting DLLs. Select Release, Recovery preset, all texture detail, no DLSS/FG, full logs. Leave Further switches empty for the initial run. The new launcher settings file is `launcher-0.9.2.ini`; it imports only path/profile/shortcut settings from 0.9.1 (or legacy launcher.ini if absent). Shared game data and shader caches remain shared. Do not run multiple launchers concurrently.

## Source changes

- `host.rs`: reuse bounded empty vectors for fills, texture refreshes, front-pass spans and textures, and grouped buffer refreshes after workers finish. Uses Arc ownership and only recovers unique vectors; never caches live resource references. Retention is limited to 2 MiB per recovered vector. Also replace a two-element temporary vector in timing accounting with an array. No new unsafe code.
- `descriptor.rs`: retain only temporary record bytes, changed indices and change bits in a per-worker scratch slot. Scratch is cleared and bounded; descriptor records themselves are still read, compared, mirrored and invalidated as before. Read tag/kind once per changed record. No descriptor heap limit alteration or new unsafe code.
- `watch.rs`: fuse the nonzero version and newer-write checks for ranges of at most four pages. The publication, range validity and journal locks remain unchanged. Large ranges use the prior algorithm. No refreshes are omitted merely because previous frames were unchanged.
- `launcher/Launcher.cs`: version and isolated settings, logs both reuse toggles; excludes these runtime-only toggles from shader preparation fingerprint. The earlier recovery constraints remain unchanged.

## A/B tests

First benchmark 0.9.1 Recovery, then 0.9.2 Recovery, then optionally repeat 0.9.2 with both reuse flags set to zero. Use the same route, output settings, title FPS, logging level, cache state, and no FG. The toggles disable scratch retention, not the equivalent small-range journal change or other source changes. They do not recreate a bit-identical 0.9.1 baseline. To fully revert, use the 0.9.1 executables. Toggle individually to isolate a regression:

```
VICTORY_REUSE_BATCH_VECS=0
VICTORY_REUSE_DESCRIPTOR_SCRATCH=0
```

Compare the median and slow frames, `preparing per frame`, `descriptor records ... slots looked at`, `texture refreshes`, `copying back`, memory samples, and missing asset warnings. The input 0.9.0 full log's last gameplay sample showed 41.8 ms submission preparation, 11.5 ms buffer refreshes, and 7.52 ms descriptor synchronization. 7,779 of 8,898 refreshes were already known to copy nothing. Those counts represent an existing correctness-preserving fast path, not 7,779 proven unnecessary checks.

## Tests and limits

Added a Rust regression test for unique and nonunique vector ownership, resource release, disabled reuse and retention limits. Rust and Windows compiler/toolchain are unavailable in the authoring environment, so the test has not been compiled or executed. A Python model independently compared the old/new small-range predicates in 162,723 cases (zero to four pages, missing or present write versions, unknown snapshots and nonzero range versions); all matched. This is a predicate model check, not an execution of the Rust renderer. Archive integrity and changed-file review performed. No measured FPS improvement is claimed.

Readback elision, broader command translation optimization, descriptor remapping, shader translation, full texture coherency, lighting, and safe GPU upload memory remain open. No changes to those algorithms were made in this pass. Do not enable unsafe BAR or global FIFO streaming. There is no verified v0.9.1 gameplay baseline yet; the last supplied log was 0.9.0.
