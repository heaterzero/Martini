# Martini

**Performance. Stability. Fidelity.**

[![Download Martini v0.3.0 Alpha for Windows x64](https://img.shields.io/badge/DOWNLOAD-Martini%20v0.3.0%20Alpha%20%7C%20Windows%20x64-879650?style=for-the-badge)](https://github.com/heaterzero/Martini/releases/download/v0.3.0-alpha/Martini-0.3.0-Alpha-Windows-x64.zip)

[All releases](https://github.com/heaterzero/Martini/releases) · [SHA-256 checksum](https://github.com/heaterzero/Martini/releases/download/v0.3.0-alpha/SHA256SUMS.txt) · [Release notes](https://github.com/heaterzero/Martini/releases/tag/v0.3.0-alpha) · [Installation instructions](#getting-started)

**Public testing alpha.** Signature retains legacy executable names, subtle launcher animations, and a reported shader-pack warning under investigation. It does not include the later consolidated redesign. [Previous v0.2.0 release](https://github.com/heaterzero/Martini/releases/tag/v0.2.0-alpha) remains available.

Martini is an independently maintained Windows x64 graphics compatibility layer focused on improving native frame rates, frame pacing and rendering accuracy while retaining graphical quality. **Martini is a fork of VODKA** by skuza, with its own development roadmap and release numbering.

**Project owner and maintainer:** [heaterzero](https://github.com/heaterzero)  
**Original VODKA developer:** [skuza-oss](https://github.com/skuza-oss)

Martini was previously developed under the name Wine. The new identity uses olive green, champagne gold and charcoal, and is independent of WineHQ.

[![Martini v0.2.0 Alpha — CI passed](https://img.shields.io/badge/Martini-v0.2.0%20Alpha%20CI%20Passed-879650?style=for-the-badge)](https://github.com/heaterzero/Martini/actions)
[![Signature v0.3.0 — candidate CI passed](https://img.shields.io/badge/Signature-v0.3.0%20Candidate%20CI%20Passed-879650?style=for-the-badge)](https://github.com/heaterzero/Martini/actions/runs/49545667743)
[![License: GPL v3 or later](https://img.shields.io/badge/License-GPL--3.0--or--later-blue?style=for-the-badge)](LICENSE)

[Releases](https://github.com/heaterzero/Martini/releases) · [Report an issue](https://github.com/heaterzero/Martini/issues) · [Roadmap](ROADMAP.md) · [Changelog](CHANGELOG.md)

## Previous release: Martini v0.2.0 Alpha

**Windows x64 — CI-validated development build.** The Windows build, enabled regression tests, stock shader verification and portable packaging checks passed for [source commit 85936be](https://github.com/heaterzero/Martini/tree/85936beb0ffb310f942419fb0ea8fd527805e98e).

- **[Download Martini v0.2.0 Alpha — Windows x64](https://github.com/heaterzero/Martini/releases/download/v0.2.0-alpha/Martini-0.2.0-Alpha-Windows-x64.zip)**
- [SHA256SUMS.txt](https://github.com/heaterzero/Martini/releases/download/v0.2.0-alpha/SHA256SUMS.txt) — archive verification
- [Release notes](https://github.com/heaterzero/Martini/releases/tag/v0.2.0-alpha) · [Verified CI run](https://github.com/heaterzero/Martini/actions/runs/49533093517)

This alpha includes VRAM and RAM pressure-management changes, experimental Ray Reconstruction and Neural Rendering recovery improvements, Frame Warp support and Martini branding. CI does not establish GPU performance gains or real-world rendering stability. Please report reproducible issues with hardware, driver, settings and logs.

Historical Wine-named archives are not the current Martini build. The earlier v0.1.0 tag has a legacy filename mismatch; use one of the Martini releases instead.

## Martini v0.3.0 — Signature (published testing alpha)

**Windows CI passed on December 15, 2026; published as a testing alpha.** Signature refines the launcher with a compact desktop layout, Martini glass mark, title bar and sidebar, persistent Full/Reduced/Off animations, system reduced-motion support, an Appearance shortcut, dedicated Prepare shaders control and translations for all 12 supported non-English locales. The v0.2.0 rendering engine and stock replacements are unchanged; no new native FPS gain is claimed.

- [CI build and artifact](https://github.com/heaterzero/Martini/actions/runs/49545667743) · [Exact candidate source](https://github.com/heaterzero/Martini/tree/3d7e28e2a90dc32a83bdb367861f51d756a03348)
- **[Download the permanent Windows x64 ZIP](https://github.com/heaterzero/Martini/releases/download/v0.3.0-alpha/Martini-0.3.0-Alpha-Windows-x64.zip)** · [Matching SHA256SUMS.txt](https://github.com/heaterzero/Martini/releases/download/v0.3.0-alpha/SHA256SUMS.txt) · [Release notes](https://github.com/heaterzero/Martini/releases/tag/v0.3.0-alpha) — no GitHub Actions sign-in or outer artifact extraction needed.
- [Validation and candidate notes](https://github.com/heaterzero/Martini/blob/martini-v0.3.0/docs/development/SIGNATURE.md)

CI verified all 182 stock shader replacements, 185 frontend tests, 301 enabled Rust launcher tests (8 ignored), runtime regression tests, portable package identity and archive checksums. Hands-on launcher, save/mod upgrade and GPU validation remain outstanding. The earlier public v0.2.0 release remains available for comparison or rollback by separate extraction.

## Getting started

1. Obtain a validated portable ZIP and its matching checksum. Verify the downloaded archive with PowerShell `Get-FileHash -Algorithm SHA256 -LiteralPath <archive-path>` and compare the result to its matching `SHA256SUMS.txt`.
2. Extract the archive to its own writable directory, separate from your game installation. Keep the bundled replacement shaders beside the runtime.
3. For the original published v0.3.0 ZIP linked above, open `vodka-launcher.exe`. For the updated development archive, open `martini-launcher.exe` and ensure Settings → Folders selects the adjacent `martini.exe`. Extract updates separately instead of mixing the old and new executables.
4. Select your legally obtained game files and install the required runtime components from the launcher's runtime manager. Start with conservative graphics settings and test before enabling experimental features.

Keep backups of existing saves, mods and settings before changing versions. Martini does not provide game downloads or game assets.

## Compatibility and features

- Windows 10/11 x64, an AVX2-capable x86-64-v3 processor, and compatible Direct3D 12 graphics hardware and drivers.
- NVIDIA RTX is the primary development configuration; AMD and other hardware require more validation. A native Linux Martini launcher is not supported in this release.
- Martini branding, graphics controls, experimental performance profiles, keyboard/mouse and controller support, mod loading, diagnostics and inherited upscaling features. Hardware-dependent options such as Frame Generation, Ray Reconstruction and Neural Rendering remain experimental or require the appropriate GPU and runtimes.

## Preliminary performance observations

Developer testing on an RTX 5060 Ti at 1920 × 1080 output (1472 × 832 internal):

| Metric | Observation |
| --- | ---: |
| Indoor native FPS | 60 FPS |
| Outdoor gameplay | ~42–49 FPS |
| 1% low / 0.1% low | 29 / 18 FPS |
| Longest displayed frame | 87.7 ms |
| VRAM usage | ~8.5 GB |

These are individual Dev19-era observations, not a controlled performance comparison. See [benchmark details and limitations](docs/benchmarks/README.md).

## Development

**Current source: consolidated launcher and stability update, merged into the release branch.** The [audit checkpoint `0a79617`](https://github.com/heaterzero/Martini/tree/0a79617e43c10b7547c9e878e27e413d40cb9b8b) passed [Windows test-only CI](https://github.com/heaterzero/Martini/actions/runs/49559325220): 190 frontend, 304 Rust launcher and 48 offline tooling tests passed, seven Rust tests ignored, all 182 stock replacements verified, and packaging/installer fixtures passed. The merged source includes the revised six-page launcher, motion improvements, shader mismatch diagnostics, backup/path safeguards and preparation fixes. Full portable validation of the merge and hands-on UI/GPU checks remain outstanding. The new Windows export now stages only `martini.exe` and `martini-launcher.exe`; final build verification is pending. Older user-selected core paths are preserved.

**The permanent v0.3.0 download above is unchanged** and is still the earlier Signature build, not this development update. Follow the [audit ledger](docs/development/CONSOLIDATED-AUDIT.md) and [release policy](ROADMAP.md).

- [Development status](docs/development/DEV20.md) — implementation, tests and outstanding work
- [Roadmap](ROADMAP.md) — performance and stability goals
- [Historical development reports](docs/history/README.md) — previous checkpoints
- [Upstream documentation and full contributor credits](docs/upstream/README.md) — reference only

We welcome reproducible bug reports, performance comparisons at identical graphics settings, and contributions. Include your hardware, driver, release version, settings and steps to reproduce. Remove personal paths and information from logs before posting.

### Building from source

For the branch you intend to build, install the pinned Rust toolchain, Visual Studio C++ x64 build tools and Windows SDK, Node.js 24, pnpm 11 and WebView2. Use the documented stock shader verification and build scripts:

```powershell
.\scripts\verify-stock-shaders.ps1
$env:VODKA_SHADER_REPLACE_DIR = (Join-Path $PWD 'ci\verified-stock-shaders')
try { .\scripts\check.ps1 -Scope Full }
finally { Remove-Item Env:VODKA_SHADER_REPLACE_DIR -ErrorAction SilentlyContinue }
.\scripts\build-release.ps1 -SkipInstaller -UseVerifiedStockShaders
.\scripts\export-martini-alpha.ps1
```

These commands build the checked-out source; the Signature release above is tied to its exact candidate commit. See [stock shader verification](ci/README.md) and the [development status](docs/development/DEV20.md) for limitations. The runtime retains upstream compatibility version metadata and paths; public Martini versions are independent of that metadata. The Windows workflow builds only in the canonical owner repository, validates the portable package and exports a CI artifact without automatically publishing releases.

## License and acknowledgments

Martini is distributed under **GPL-3.0-or-later**, with third-party components retaining their respective notices. See [LICENSE](LICENSE), [third-party notices](third-party/) and the [complete upstream credits](docs/upstream/README.md#license-and-credits). Each distributed binary must have corresponding source made available under the applicable license terms. Credit to VODKA's original developer **skuza**, larp, VIctory and all upstream contributors.

Martini is independent of WineHQ, the game publisher, the game's developers and hardware vendors.
