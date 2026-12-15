# Martini v0.3.0 — Signature candidate

Status: **CI passed; published testing alpha.** December 15, 2026.

- [Permanent Windows x64 download](https://github.com/heaterzero/Martini/releases/download/v0.3.0-alpha/Martini-0.3.0-Alpha-Windows-x64.zip) · [SHA256SUMS.txt](https://github.com/heaterzero/Martini/releases/download/v0.3.0-alpha/SHA256SUMS.txt) · [Release notes](https://github.com/heaterzero/Martini/releases/tag/v0.3.0-alpha)
- Portable ZIP SHA-256: `ad90a0542fa7abead8a26a8aba171e0b04d8d33a74eabaceb12d95b4374f986d`.
- [Publication verification](https://github.com/heaterzero/Martini/actions/runs/49556041060)

- Candidate commit: [`3d7e28e2a90dc32a83bdb367861f51d756a03348`](https://github.com/heaterzero/Martini/tree/3d7e28e2a90dc32a83bdb367861f51d756a03348)
- [Successful Windows validation and portable packaging](https://github.com/heaterzero/Martini/actions/runs/49545667743)
- Build identity: `3d7e28e2a90d-20261215131525`
- [CI artifact 16885106693](https://github.com/heaterzero/Martini/actions/runs/49545667743/artifacts/16885106693), expires December 29, 2026 at 13:30 UTC. GitHub login may be required.
- Outer GitHub artifact SHA-256: `087747d9a24798c0a1870e471c6be722305e07e2cc7471910f6701eb1e5a9f63`. This is **not** the inner portable ZIP checksum; use the packaged SHA256SUMS.txt for that.

## Changes since published v0.2.0

Refined launcher shell, compact controls, Martini wordmark and icon, title bar/version, navigation styling, Appearance shortcut, optional persisted motion, reduced-motion handling, dedicated Prepare shaders control, readiness indicator, focus restoration and FPS target branding. Animation settings are translated into all 12 supported non-English locales. Version metadata and packaging preflight checks are aligned. Rendering source and stock replacement shaders are unchanged relative to the published baseline.

## Validation

185/185 frontend tests; 301 Rust launcher tests passed (8 ignored); 1,033 GPU library tests passed (39 ignored); other enabled runtime, packaging, issue handling and offline Linux packaging helper checks passed. All 182 stock replacements verified, staged shader compatibility and executable build identity checked, and archive export/checksum checks passed. These results do not establish game stability, visual parity or performance gains on real GPUs.

## Install and test

Download the permanent release ZIP and matching checksum, and compare `Get-FileHash -Algorithm SHA256 -LiteralPath .\Martini-0.3.0-Alpha-Windows-x64.zip` with the included `SHA256SUMS.txt`. Extract the ZIP into a separate writable directory. Retain the bundled shaders and back up saves, mods, bindings and settings before testing. Open `vodka-launcher.exe`; the compatibility filenames are intentional. Select legally obtained game files and use the launcher to install the required runtime dependencies.

Check launcher layouts and motion settings, setup and shader preparation, saves/mods/settings migration, then matched Series S/X scenes with FG off and supported rendering features separately. Report reproducible issues with build ID, driver, hardware, settings and sanitized logs. Executable rename, dedicated Performance Center and the later consolidated audit changes are not included in this candidate.

The [v0.2.0 public release](https://github.com/heaterzero/Martini/releases/tag/v0.2.0-alpha) remains available. v0.3.0 is now a public testing alpha, not a finished redesign. Known issues include subtle motion and a reported shader-pack mismatch warning; the consolidated audit is separate.

## Later development source

The tested consolidated launcher changes have been merged into the release branch; see [audit ledger](CONSOLIDATED-AUDIT.md). This page describes the original published Signature package and its immutable source checkpoint, not the merged development build.
