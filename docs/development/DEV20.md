# Wine Dev20.2 — integration checkpoint

This is a source candidate, not a measured performance release. The supplied Wine Dev19 candidate and its locally reconstructed build fixes are the base. The local reconstructed commit IDs differ from the owner's Windows checkout; do not claim exact commit identity with the previously installed executable.

## Source changes

- Dev20.1: retain first unhandled exception and attach the terminal fault; move startup DLSS-G capability query to the presentation path; reject invalid input extents; preserve Wine branding and upstream attribution.
- Dev20.2: use inline SmallVec storage for small deferred submission batches, with heap spill for large batches; index active pipeline shader-stage keys in sorted order for binary search; read each live FG input resource description once instead of twice. No scheduler dependency rules, quality defaults or shader source changes are intended.
- Add regression cases for large submission bookkeeping and shader-stage index insert/lookup/removal.
- Add a Windows CI workflow and explicit stock shader packaging mode pinned to the unchanged shader source tree, retired policy and 182-file manifest. Standard compiler-output packaging remains available. No skipped compatibility test.

## Limitations and next work

Full graphics-feature transition lifecycle, device initialization fixes, critical-path tracing and scheduling overhaul, persistent PSO cache improvements, memory residency overhaul, descriptor and indirect execution repairs, advanced shader optimization, adaptive recovery and hardware benchmarks remain incomplete or unverified. See [the roadmap](../../ROADMAP.md). No FPS increase or crash elimination is claimed. The new Rust changes, packaging PowerShell and Windows CI must pass Windows validation. The legacy Refoxhound branch remains distinct and its unresolved XCL licensing issue is not cleared by this import.

## Privacy and provenance

The repository is now public. The imported Git history retains upstream notices and historical material; this is not a full historical licensing or secrets audit. Complete the provenance, redistribution-rights and history review before further distribution. The older Refoxhound lineage is distinct and must not be assumed to have cleared its licensing issues. Existing upstream community automation is archived rather than enabled on the Wine development branch. No personal game files, diagnostic logs, credentials, saves or caches are intentionally included.

## Local validation of this integration

- 169 launcher frontend tests passed in Node 22 with TypeScript available; the `logs.test.mjs` suite was not run because the Tauri JavaScript dependency is unavailable here.
- Three offline issue-log handling tests passed against the archived upstream action body, after updating the test's file path for the archive move.
- All 182 stock replacement files independently matched the existing upstream SHA-256 manifest; the aggregate fingerprint and metadata-to-source equality were checked.
- Windows PowerShell, Rust/MSVC compilation, new Rust regression cases, GPU execution, full frontend build, and the hosted GitHub Actions workflow were not executed in this environment. Do not treat this checkpoint as release-ready.

## Windows CI update — 2026-12-15

The Dev20 workflow verified all 182 stock replacements and passed packaging and issue-handling regression checks. The Neural Rendering fixture-path correction allowed the runtime tests to advance to launcher validation. The latest run stopped with six launcher failures (five shortcut checks and one crash-diagnostic expectation). Dev20 has not produced a verified release archive. See [the failed run](https://github.com/heaterzero/Wine/actions/runs/49498599151). The published v0.1.0-alpha release is the earlier Dev19 checkpoint, not Dev20. The Windows workflow currently has a private-repository execution guard, so a public-repository run will not build until that policy is explicitly reviewed and changed.
