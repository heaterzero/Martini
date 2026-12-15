# Martini v0.3.0 — Signature candidate

Status: **CI passed; not publicly released.** December 15, 2026.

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

Download the temporary CI artifact only for testing, extract its outer archive, and compare `Get-FileHash -Algorithm SHA256 -LiteralPath .\Martini-0.3.0-Alpha-Windows-x64.zip` with the included `SHA256SUMS.txt`. Extract the inner ZIP into a separate writable directory. Retain the bundled shaders and back up saves, mods, bindings and settings before testing. Open `vodka-launcher.exe`; the compatibility filenames are intentional. Select legally obtained game files and use the launcher to install the required runtime dependencies.

Check launcher layouts and motion settings, setup and shader preparation, saves/mods/settings migration, then matched Series S/X scenes with FG off and supported rendering features separately. Report reproducible issues with build ID, driver, hardware, settings and sanitized logs. Executable rename, dedicated Performance Center and the later consolidated audit changes are not included in this candidate.

The current [public download remains v0.2.0](https://github.com/heaterzero/Martini/releases/tag/v0.2.0-alpha). Do not switch permanent downloads until a real published v0.3.0 archive and checksum are verified.
