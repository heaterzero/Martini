# Wine

**Performance. Stability. Fidelity.**

Wine is an independently maintained Windows x64 graphics compatibility layer focused on improving native frame rates, frame pacing and rendering accuracy while retaining graphical quality. **Wine is a fork of VODKA** by skuza, with its own development roadmap and release numbering.

[![Download Wine v0.1.0 Alpha](https://img.shields.io/badge/Download-Wine%20v0.1.0%20Alpha-8b2029?style=for-the-badge)](https://github.com/heaterzero/Wine/releases/tag/v0.1.0-alpha)
[![License: GPL v3 or later](https://img.shields.io/badge/License-GPL--3.0--or--later-blue?style=for-the-badge)](LICENSE)

[Releases](https://github.com/heaterzero/Wine/releases) · [Report an issue](https://github.com/heaterzero/Wine/issues) · [Roadmap](ROADMAP.md) · [Changelog](CHANGELOG.md)

## Download

**Current release: Wine v0.1.0 Alpha (Dev19).** An early development release for Windows, not a stable production build.

| File | |
| --- | --- |
| [Wine-0.1.0-Alpha-Windows-x64.zip](https://github.com/heaterzero/Wine/releases/download/v0.1.0-alpha/Wine-0.1.0-Alpha-Windows-x64.zip) | Portable Windows build |
| [SHA256SUMS.txt](https://github.com/heaterzero/Wine/releases/download/v0.1.0-alpha/SHA256SUMS.txt) | Download integrity |
| [Corresponding source code](https://github.com/heaterzero/Wine/tree/v0.1.0-alpha) | Exact release checkpoint |

The default branch contains ongoing Dev20 work, not the source snapshot of the published binary. The release tag identifies the Dev19 source.

## Getting started

1. Download the ZIP and checksum from the release above. Verify the archive with PowerShell: `Get-FileHash .\Wine-0.1.0-Alpha-Windows-x64.zip -Algorithm SHA256`.
2. Extract the archive to its own writable directory, separate from your game installation. Keep the bundled replacement shaders beside the runtime.
3. Open `vodka-launcher.exe` (the Wine launcher). The legacy executable names are intentional for compatibility.
4. Select your legally obtained game files and install the required runtime components from the launcher's runtime manager. Start with conservative graphics settings and test before enabling experimental features.

Keep backups of existing saves, mods and settings before changing versions. Wine does not provide game downloads or game assets.

## Compatibility and features

- Windows 10/11 x64, an AVX2-capable x86-64-v3 processor, and compatible Direct3D 12 graphics hardware and drivers.
- NVIDIA RTX is the primary development configuration; AMD and other hardware require more validation. A native Linux Wine launcher is not supported in this release.
- Wine branding, graphics controls, experimental performance profiles, keyboard/mouse and controller support, mod loading, diagnostics and inherited upscaling features. Hardware-dependent options such as Frame Generation, Ray Reconstruction and Neural Rendering remain experimental or require the appropriate GPU and runtimes.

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

**Next milestone: proposed Wine v0.2.0 Alpha (Dev20).** Priorities include reducing CPU submission overhead, shader and pipeline stalls, texture flicker and memory pressure, and improving frame pacing and graphics feature stability. Dev20 still has outstanding regression failures; no binary for that checkpoint is being presented as released.

- [Development status](docs/development/DEV20.md) — implementation, tests and outstanding work
- [Roadmap](ROADMAP.md) — performance and stability goals
- [Historical development reports](docs/history/README.md) — previous checkpoints
- [Upstream documentation and full contributor credits](docs/upstream/README.md) — reference only

We welcome reproducible bug reports, performance comparisons at identical graphics settings, and contributions. Include your hardware, driver, release version, settings and steps to reproduce. Remove personal paths and information from logs before posting.

### Building from source

For the published binary's corresponding source, use the [v0.1.0-alpha tag](https://github.com/heaterzero/Wine/tree/v0.1.0-alpha). For the development branch, install the pinned Rust toolchain, Visual Studio C++ x64 build tools and Windows SDK, Node.js 24, pnpm 11 and WebView2. Use the documented stock shader verification and build scripts:

```powershell
.\scripts\verify-stock-shaders.ps1
$env:VODKA_SHADER_REPLACE_DIR = (Join-Path $PWD 'ci\verified-stock-shaders')
try { .\scripts\check.ps1 -Scope Full }
finally { Remove-Item Env:VODKA_SHADER_REPLACE_DIR -ErrorAction SilentlyContinue }
.\scripts\build-release.ps1 -SkipInstaller -UseVerifiedStockShaders
```

These commands apply to the current development branch. See [stock shader verification](ci/README.md) and the [development status](docs/development/DEV20.md) for limitations. The runtime retains upstream compatibility version metadata and paths; public Wine versions are independent of that metadata. The automated Windows workflow currently retains a private-repository execution guard.

## License and acknowledgments

Wine is distributed under **GPL-3.0-or-later**, with third-party components retaining their respective notices. See [LICENSE](LICENSE), [third-party notices](third-party/) and the [complete upstream credits](docs/upstream/README.md#license-and-credits). Each distributed binary must have corresponding source made available under the applicable license terms. Credit to VODKA's original developer **skuza**, larp, VIctory and all upstream contributors.

Wine is independent of WineHQ, the game publisher, the game's developers and hardware vendors.
