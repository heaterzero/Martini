# Contributing to Foxhound Unified

Foxhound Unified is developed as a disciplined, production-quality compatibility layer, not a collection of experimental patches that happen to work. These standards govern every change, by people and by AI assistants alike. `CLAUDE.md` applies them to AI-assisted sessions, and `ROADMAP.md` holds the release plan, the benchmark protocol and the claims policy.

Take the time necessary to implement things correctly. A smaller, thoroughly engineered update is preferred to a large update containing unstable or poorly understood changes. Do not rush development, conceal failures, invent results or prioritize version numbers over engineering quality.

**The ultimate objective** is a stable, efficient, accurate and scalable compatibility layer with substantially improved performance and graphical fidelity.

## Engineering standards

### 1. Architectural discipline

- Maintain clean, modular, maintainable code.
- Address root causes rather than masking symptoms.
- Avoid unnecessary complexity, duplicate implementations and temporary workarounds.
- Inspect the existing architecture before introducing new systems.
- Preserve functional improvements from previous releases.
- Remove obsolete code only after verifying that it is genuinely unnecessary.

### 2. Performance and efficiency

- Prioritize measured bottlenecks and critical execution paths.
- Reduce CPU, GPU, RAM and VRAM overhead wherever safely possible.
- Improve native FPS, frame pacing and long-duration stability.
- Optimize for different hardware configurations, not one PC.
- Never sacrifice rendering correctness or necessary synchronization for artificial performance gains.
- Do not make performance claims without benchmark evidence (`ROADMAP.md`, "Claims policy" and "Benchmark protocol").

### 3. Graphical fidelity

- Preserve intended rendering behavior.
- Investigate missing effects, incorrect lighting, texture corruption and unsupported shader operations.
- Validate graphical changes against reliable reference outputs.
- Never count missing rendering operations as performance improvements.

### 4. Mandatory independent review

Every significant implementation undergoes four separate reviews:

| Reviewer | Responsibility |
|---|---|
| **Architect** | Architecture, integration, compatibility, maintainability and performance. |
| **Red Team** | Challenges assumptions; investigates race conditions, deadlocks, memory corruption, resource-lifetime errors and regression risks. |
| **Performance Engineer** | Whether the implementation reduces actual work or merely moves overhead elsewhere. |
| **Quality Assurance** | Functionality, regression coverage, edge cases and release readiness. |

Reviewers must challenge one another's conclusions rather than approve them automatically. A finding stands only after the others have tried to refute it. Review results, with what was fixed and what was declined and why, are recorded with the change.

### 5. Testing requirements

- Run the complete applicable Rust test suite.
- Run Clippy with warnings treated as errors (release and all-features configurations).
- Perform release compilation.
- Add meaningful behavioral regression tests for every significant change.
- Test concurrent behavior, resource lifetimes, failure recovery and malformed inputs.
- Distinguish source-level tests, compilation tests and actual runtime validation, and say which kind each result is.
- Never claim a test passed unless it was actually executed.

### 6. External code integration

- Compare Darner and other reference projects at the implementation level.
- Import only independently verified improvements, one mechanism at a time, behind a switch, with regression tests and a controlled A/B.
- Preserve licensing compliance and attribution. The project is GPL-3.0-or-later. Never import code under an incompatible licence (for example GPL-2.0-only). Never change licence headers or remove attribution to resolve a licensing problem.
- Reject changes that introduce regressions or unnecessary complexity.

### 7. Release management

- Keep each release focused on its documented objectives.
- Make experimental optimizations individually reversible where practical (a `VICTORY_*` switch, the previous behaviour kept).
- Maintain clean commits, version tags and rollback points.
- Do not silently alter unrelated settings.
- Document architectural decisions and their justification.
- Resolve newly introduced critical issues before packaging.

### 8. Release deliverables

Every release includes:

- the complete source archive;
- a detailed changelog;
- test results;
- known issues and limitations;
- performance evidence, when available;
- build and launch instructions;
- remaining technical debt;
- a clear distinction between verified improvements and untested hypotheses.

## How to contribute

### Branches and commits

- Release tags (`v0.10.6.1`, `v0.10.6.2`, `v0.10.6.2.1`, ...) are rollback points and A/B baselines; never move them.
- Work happens on topic branches from the latest release tag:
  - `perf/...` for performance;
  - `licensing/...` for licence remediation;
  - `research/...` for reference-project studies;
  - `fix/...` for corrections.
- One branch per objective; nothing unrelated in it.
- Commits are small and self-describing: what changed, why, and how it was verified.

### Build and test gate

Run on Windows with the toolchain pinned in `rust-toolchain.toml`. If the checkout path is long, set `CARGO_TARGET_DIR` to a short directory first: long paths make the MSVC linker fail with LNK1104.

```powershell
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo clippy --workspace --all-targets --all-features --locked -- -D warnings
cargo test --workspace --locked
cargo test -p xtask --locked
cd scripts; python -B -m unittest discover -s . -p "test_*.py"; cd ..
powershell -NoProfile -ExecutionPolicy Bypass -File scripts\Test-FurtherSwitches.ps1
powershell -NoProfile -ExecutionPolicy Bypass -File .\Build-Unified.ps1
```

Record the exact results. A failure is reported as a failure. A known pre-existing failure is named, and shown to fail at the previous tag too, not silently skipped.

### Repository rules (enforced by `cargo xtask policy` and CI)

- No game files, game-derived data or logs in the repository (`docs/asset-policy.md`).
- No file over 640 KiB. `crates/victory-gpu/src/host.rs` is close to the limit, so put new code in new modules.
- No `.log` files and no long encoded runs; test fixtures are short inline strings.
- No `Cargo.lock` change unless a dependency change is intended and reviewed.
- A new `VICTORY_*` switch:
  - is read once, documented where it is read, and clamped;
  - if it is runtime-only, is added to the launcher's `NotOfShaders` list, with validation in `FurtherSwitches` and a case in `tests/FurtherSwitchTests.cs`.

### Benchmarks

Performance changes are judged with the benchmark protocol in `ROADMAP.md`:
- the same save, route and settings;
- native, DLSS and frame-generation modes kept apart;
- runs of 45-60 minutes;
- A/B/A order with a noise band;
- screenshots or reference frames for correctness.

A result outside the noise band, reproduced, is the only kind reported as an improvement.
