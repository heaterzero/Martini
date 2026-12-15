# Martini

**Performance. Stability. Fidelity.**

Martini is an independently maintained Windows x64 graphics compatibility layer focused on improving native frame rates, frame pacing and rendering accuracy while retaining graphical quality. **Martini is a fork of VODKA** by skuza, with its own development roadmap and release numbering.

**Project owner and maintainer:** [heaterzero](https://github.com/heaterzero)  
**Original VODKA developer:** [skuza-oss](https://github.com/skuza-oss)

Martini was previously developed under the name Wine. The new identity uses olive green, champagne gold and charcoal, and is independent of WineHQ.

[![Martini v0.2.0 Alpha — development](https://img.shields.io/badge/Martini-v0.2.0%20Alpha%20Development-879650?style=for-the-badge)](https://github.com/heaterzero/Martini/actions)
[![License: GPL v3 or later](https://img.shields.io/badge/License-GPL--3.0--or--later-blue?style=for-the-badge)](LICENSE)

[Releases](https://github.com/heaterzero/Martini/releases) · [Report an issue](https://github.com/heaterzero/Martini/issues) · [Roadmap](ROADMAP.md) · [Changelog](CHANGELOG.md)

## Downloads and development status

**Martini v0.2.0 Alpha is in development, not a published release.** The branch includes the experimental Frame Warp port and rebranding; Windows validation is pending. [View build status](https://github.com/heaterzero/Martini/actions/workflows/martini-v020.yml).

The earlier Wine releases are historical builds. The existing release listing uses a legacy v0.1.0 tag with a renamed ZIP; do not treat its filename as evidence that it contains the validated v0.1.1 build. The successful [v0.1.1 CI build](https://github.com/heaterzero/Martini/actions/runs/49509742284) corresponds to [source commit 6802c6a](https://github.com/heaterzero/Martini/tree/6802c6a16c1510285632dacefca7a92175570dfe). No new Martini binary is being advertised as released.

## Getting started

1. Obtain a validated portable ZIP and its matching checksum. Verify the downloaded archive with PowerShell `Get-FileHash -Algorithm SHA256 -LiteralPath <archive-path>` and compare the result to its matching `SHA256SUMS.txt`.
2. Extract the archive to its own writable directory, separate from your game installation. Keep the bundled replacement shaders beside the runtime.
3. Open `vodka-launcher.exe` (the Martini launcher). The legacy executable names are intentional for compatibility.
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

**Next milestone: Martini v0.2.0 Alpha (Dev20).** Priorities include reducing CPU submission overhead, shader and pipeline stalls, texture flicker and memory pressure, and improving frame pacing and graphics feature stability. The new branch retains the earlier Dev20 work and experimental Frame Warp source. Compilation, regression tests and hardware validation are required before publication.

- [Development status](docs/development/DEV20.md) — implementation, tests and outstanding work
- [Roadmap](ROADMAP.md) — performance and stability goals
- [Historical development reports](docs/history/README.md) — previous checkpoints
- [Upstream documentation and full contributor credits](docs/upstream/README.md) — reference only

We welcome reproducible bug reports, performance comparisons at identical graphics settings, and contributions. Include your hardware, driver, release version, settings and steps to reproduce. Remove personal paths and information from logs before posting.

### Building from source

For the current development branch, install the pinned Rust toolchain, Visual Studio C++ x64 build tools and Windows SDK, Node.js 24, pnpm 11 and WebView2. Use the documented stock shader verification and build scripts:

```powershell
.\scripts\verify-stock-shaders.ps1
$env:VODKA_SHADER_REPLACE_DIR = (Join-Path $PWD 'ci\verified-stock-shaders')
try { .\scripts\check.ps1 -Scope Full }
finally { Remove-Item Env:VODKA_SHADER_REPLACE_DIR -ErrorAction SilentlyContinue }
.\scripts\build-release.ps1 -SkipInstaller -UseVerifiedStockShaders
.\scripts\export-martini-alpha.ps1
```

These commands apply to the current development branch. See [stock shader verification](ci/README.md) and the [development status](docs/development/DEV20.md) for limitations. The runtime retains upstream compatibility version metadata and paths; public Martini versions are independent of that metadata. The Windows workflow builds only in the canonical owner repository, validates the portable package and exports a CI artifact without automatically publishing releases.

## License and acknowledgments

Martini is distributed under **GPL-3.0-or-later**, with third-party components retaining their respective notices. See [LICENSE](LICENSE), [third-party notices](third-party/) and the [complete upstream credits](docs/upstream/README.md#license-and-credits). Each distributed binary must have corresponding source made available under the applicable license terms. Credit to VODKA's original developer **skuza**, larp, VIctory and all upstream contributors.

Martini is independent of WineHQ, the game publisher, the game's developers and hardware vendors.
