# Martini changelog

[Published releases](https://github.com/heaterzero/Martini/releases) · [Benchmark evidence](docs/benchmarks/README.md)

Release assets are tied to their published tag; the default branch and CI review builds can be at different commits.

## 0.6.0 - Windows x64 alpha

[Release and Windows ZIP](https://github.com/heaterzero/Martini/releases/tag/0.6.0) · [Compare published 0.5.0 to 0.6.0 tags](https://github.com/heaterzero/Martini/compare/0.5.0...0.6.0)

- Reduce temporary allocations during multi-plane presentation and DXR builds. Reuse barrier descriptions within a recording while keeping the GPU synchronization points.
- Report selected GPU capabilities separately from ray tracing setup. Record indirect command failures by reason and separate direct presents from delegated frames during upscaler resets.
- Include the offline Frame Report with 65 ms and 100 ms hitch rates. Enable `LARP_LOG_FRAME_SAMPLES=1` before launching to collect detailed intervals.
- Extract the ZIP to a new folder and open `martini-launcher.exe`. Check that the selected core and shader folder belong to this build. Native FPS and visual parity still need matched gameplay tests.

## 0.5.0 - Development testing candidate

- Selective upstream VODKA 0.7.7 integration, pipeline stall diagnostics, DirectStorage buffer reuse and contiguous cache writes, and conservative shader translator cleanup.
- Pressure-aware idle VRAM slab release, inline host submission and ray-tracing post-build request storage.
- Independent launcher preview with isolated profile storage, hardware detection, verified stock shader recovery and previous-profile restoration. Use the existing Martini launcher to play until the independent launch implementation is complete.
- Development testing only: full upstream reconciliation, trained PGO, independent launcher feature parity and matched native gameplay benchmarks remain outstanding. No measured FPS gain is claimed.

## 0.4.1 - Native performance diagnostic development candidate

- Add the [v0.4.1 implementation plan](docs/development/V041-PERFORMANCE-PLAN.md) and the native 4K Series X telemetry baseline.
- Verify stock shader-pair identity before automatic sidecar repair; retain existing no-clobber and custom-pack protections.
- Bound background filesystem queries, defer secondary startup save discovery, reuse launch-local GPU detection, and replace log history shifting with a circular buffer.
- Isolate launcher-managed Martini identity, default data/cache/prefix paths and keybindings from VODKA; offer explicit legacy import and save discovery without relocating old files.
- Replace external registry, process inventory and disk-space commands during ordinary Windows checks with native API queries; distinguish unavailable evidence from a clean check.
- Eliminate extra temporary command-list submission vectors and validated disk-PSO payload copies, without changing wait ordering, shader identity checks or driver fallback.
- Consolidate DirectStorage blocked-lane selection into one traversal, preserving weighted ordering, staging limits and bypass rules.
- Automatically select equivalent same/half-resolution RR hit-distance mapping using identity/shift; retain the full integer calculation for other sizes and the original shader on initialization failure. Profile the guide conversion separately.
- Automatically reclaim never-used, genuinely idle SR standby features at the existing card-memory target after confirming pressure with a fresh driver sample. Preserve previously requested SR until critical pressure; retain features held by recorded GPU work and the 2 GiB prewarm reserve above the target. No new environment switches.
- Coalesce periodic launcher settings reads and avoid repainting equivalent settings snapshots.
- Report validity and coverage of asynchronous per-pipeline GPU timestamp samples separately for graphics and compute queues.
- Document native 1440p Series S and native 1080p Series X observational baselines and diagnostic capture instructions.
- Preserve the existing rendering paths and quality settings. No measured native FPS improvement, completed optimization audit, or hardware validation is claimed.

## 0.4.0 - Intelligence development candidate

- Fail closed on incomplete benchmark and clock evidence; reject unsafe automatic recommendations and profile exports.
- Keep selected visual settings and budgets under user control in normal Automatic mode; suspend automatic resolution changes and learned policy reuse pending validation.
- Improve diagnostic target descriptions across all launcher locales.
- Selectively integrate bounded query pooling, bulk upload staging, audio scheduling, storage retry and memory-budget guards from VODKA 0.7.6 with recorded provenance.
- Preserve Martini-specific RAM hysteresis and guarded mip coverage; identify the full source commit in runtime logs and the development artifact manifest.

This is a development checkpoint, not a completed audit or public release. Full Windows CI, packaging, transition tracing, further selective integration and matched hardware benchmarks are required. No native FPS gain is claimed. See [upstream integration ledger](docs/development/INTELLIGENCE-UPSTREAM.md).

## 0.3.0 - Signature development candidate

- Refined launcher shell, compact graphics controls, Martini glass mark, title bar and sidebar.
- Added an Appearance shortcut, persistent Full/Reduced/Off motion preferences and system reduced-motion support.
- Added a dedicated Prepare shaders control, readiness indicator and improved focus restoration.
- Completed animation setting translations for all 12 supported non-English locales.
- Retained the v0.2.0 rendering engine, stock shader replacements and compatibility identifiers.

Development candidate; no new native FPS uplift is claimed. [Windows CI and portable package validation passed](https://github.com/heaterzero/Martini/actions/runs/49545667743) on December 15, 2026. Hands-on UI/GPU and upgrade testing remain outstanding. See [candidate notes](docs/development/SIGNATURE.md). Published as a [testing alpha](https://github.com/heaterzero/Martini/releases/tag/v0.3.0-alpha) with the verified archive and checksum. Tester-reported launcher appearance, motion and shader-check issues remain open.

### Consolidated development changes (not in published v0.3.0 ZIP)

- Revised title bar and all six launcher views, more visible animations and motion previews, with gameplay/accessibility motion suppression.
- Added per-file shader mismatch diagnostics tied to the pinned stock fingerprint and enabled stock-pack tests.
- Hardened preparation completion, process controls, metrics parsing, benchmark deduplication, Windows backup path handling and runtime test exit-status reporting.
- Updated the Windows archive export to ship only Martini-named executables; added payload-byte preservation and final build-ID verification. Existing user-selected paths and compatibility identifiers remain intact; native visual/icon validation remains open.

[Audit CI passed](https://github.com/heaterzero/Martini/actions/runs/49559325220) for the exact pre-merge source. Full portable build and real-world testing remain outstanding. The published v0.3.0 tag, archive and checksum are not changed.

## Wine v0.1.0 Alpha — 2026-12-15

First published Windows alpha, based on the Dev19 checkpoint. Includes Wine launcher branding, experimental hardware and graphics profiles, performance diagnostics, and the inherited graphics compatibility layer. Existing compatibility identifiers remain unchanged.

- [Release and downloads](https://github.com/heaterzero/Martini/releases/tag/v0.1.0-alpha)
- [Exact released source](https://github.com/heaterzero/Martini/tree/v0.1.0-alpha)
- [Historical Dev19 reports](docs/history/README.md)

No controlled performance uplift is claimed for this release. Hardware and game-specific issues may remain.

## 0.2.0 - Wine Alpha development candidate

Dev20 improves first-fault diagnostics, validates Frame Generation inputs, reduces temporary submission allocations and indexes active shader-stage lookups. Full runtime and launcher validation is not complete. See [development status](docs/development/DEV20.md) and [roadmap](ROADMAP.md).

## 0.7.3 - Upstream compatibility baseline

This is historical upstream compatibility information, not Wine's public release number. The complete inherited changelog is preserved in [upstream history](docs/upstream/CHANGELOG.md).
