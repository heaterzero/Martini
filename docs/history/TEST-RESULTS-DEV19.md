# Wine 0.7.3 Dev 19 — handoff checkpoint results

**Source development candidate only. Not a validated Windows build.**

## Executed checks

Environment: Linux x86-64, Node 22.16.0 (with `--experimental-strip-types`), installed TypeScript 5.8.3, Python 3.13.5. The requested Node 24, pinned TypeScript 5.9.3, pnpm, Rust/MSVC, Windows SDK, PowerShell and physical D3D12 hardware were not available. No dependencies were installed globally and no game binary was run.

| Command | Outcome |
|---|---|
| `node --experimental-strip-types --test scripts/tests/*.test.mjs` | 45 passed, 0 failed |
| From launcher: `node --experimental-strip-types --test tests/*.test.mjs` | 103 passed, 0 failed |
| `python -B -m unittest discover -s scripts/tests -p 'test_*.py'` | 23 passed, 0 failed |
| Same launcher test command on untouched upstream tag | 149 passed; 1 test file blocked by missing @tauri-apps/api (not a product failure) |
| `sha256sum -c SHA256SUMS.txt` in supplied handoff | All 7 entries passed |
| Compare upstream source ZIP to Git tree | 1,205 entries match content and modes |
| Stock Windows shader pack fingerprint | 182 files; 0fa6e8f72eff21e413135767c7817a0e5c7a4218c5299b8c17e45dd4eca0fbd5 |
| Approved icon SHA-256 | 90ff918da17d3fbc7c59c08e59c74ad41c1f225909a7372e17e40ed5371e6bcb |

Unique fork test count: **171**. Initial unflagged Node 22 runs could not import `.ts` files; rerun with type stripping succeeded. These are JS/Python logic and fixture tests only. They do not type-check Rust or compile Tauri. Upstream baseline count is separate; the old launcher port omits upstream tests, so totals cannot be treated as coverage equivalence.

## New regression evidence

- Synthetic 5.025-second windows reproduce the old 85.425-second whole-window coverage for a 90-second route. New interval selector counts 3,600 25-ms intervals over 90 seconds. The 110-second route with a 30.01-second start includes crossing intervals and reports 10,000/15,000 microseconds of boundary extension. Drops and missing memory in overlapping partial windows reject; paused FG rejects.
- Real offline parser fixtures with 12 independent synthetic sessions reach advisory confirmation. Duplicated timing streams under regenerated IDs and different filenames are rejected. Digests normalize ordered interval durations across window boundaries; they are not cryptographic authentication of the user or scene. Equal counts, visual tradeoff opt-in and positive hitch threshold are required.
- All results are labelled title-present-interval proxy; schema 3 is explicitly non-installable. Legacy summary-only profiles cannot be applied by automatic reuse. No raw game-rendered frame IDs or comprehensive applied-setting evidence are available in v1 logs. No durable trial approval protocol implemented.
- Dependency index mutations clear the old entries before changing joined ranges. Both `verify` and old `1` now return the reference answer; verify logs actual comparison counts at powers of two and disables itself on first mismatch. New 100,000-comparison mutation/rebuild Rust test uses the actual original range helper as oracle; it is included but **not executed** here. Existing static test is retained. No claim of faster scheduling.
- Series X preliminary gate uses the requested exact 15/14/30 GiB limits; boundary tests added but Rust unexecuted. Runtime pressure and compatibility validation still required. No forced Series X or actual hardware performance claim.

## Windows release and gameplay blockers

No cargo/rustc or Windows compiler/SDK/DXC/PowerShell is available here. Native runtime and launcher tests, pinned frontend build, Windows package validation, stock/fork cache compatibility checks, actual feature activation, GPU debug-layer tests, PGO, GPU timing, visual replay and equal-quality FPS comparisons remain pending. The shader fingerprint above is for the supplied **stock** archive, not a newly compiled fork pack. No Windows executable is included. Run `Create-Source.cmd` and `Build-Portable.cmd` in a fresh directory on Windows; stop at the first failing test. Keep the prior build available. Do not publish this candidate as tested or claim an FPS gain.

## Portable wrapper hardening (source inspection only)

A new PowerShell 5.1 verifier reads the exact embedded build marker from both staged executables, requires the pinned source commit prefix and identical run IDs, refuses reparse-point executables/markers, and does not start a binary. The outer build wrapper stages in `Test-Build.staging`, verifies, then renames the directory; a failed or interrupted stage is never automatically launched. The start wrapper verifies an existing portable build before launch. PowerShell/Windows execution of these wrappers remains pending.
