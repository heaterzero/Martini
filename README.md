# Martini

**Performance. Stability. Fidelity.**

Martini is a Windows x64 Xbox Series graphics compatibility layer and desktop launcher based on VODKA. It aims to improve native rendering speed, frame pacing, and stability without silently lowering image quality. Martini is in alpha and does not include game files or assets.

[Download v0.6.0 Alpha](https://github.com/heaterzero/Martini/releases/tag/0.6.0) · [Get started](docs/GETTING-STARTED.md) · [Benchmarks](docs/benchmarks/README.md) · [Report an issue](https://github.com/heaterzero/Martini/issues/new/choose)

## Start here

1. Download the Windows x64 ZIP from the release page and extract it to a new folder.
2. Open `martini-launcher.exe`. Check that the core is the bundled `martini.exe` and the replacement shaders are from that same package.
3. Select your own legally obtained game files, then follow the [setup guide](docs/GETTING-STARTED.md) for runtimes and upgrades.

**Requirements:** Windows 10/11 x64, an AVX2-capable x86-64-v3 CPU, and compatible Direct3D 12 hardware and drivers. NVIDIA RTX is the primary development platform; results on other hardware are not established by these tests. Upscaling, Frame Generation, and Ray Reconstruction depend on the hardware, driver, and build. See the [graphics capability checks](docs/development/V060-GRAPHICS.md). Native Linux launcher support is not established.

## What has been measured

The public alpha, CI packages, and review branches are different builds. [Benchmark evidence](docs/benchmarks/README.md) separates gameplay observations, offline CPU timing, and D3D12 hardware tests. A faster texture-upload batch is not a faster game frame. **There is no verified matched whole-game performance advantage over VODKA.**

## Project resources

- [Documentation index](docs/README.md): setup, builds, profiling, and archived work.
- [Changelog](CHANGELOG.md) and [release policy](ROADMAP.md): version history and what a candidate needs before release.
- [Other published releases](https://github.com/heaterzero/Martini/releases) and [GitHub Actions](https://github.com/heaterzero/Martini/actions): release assets and separate CI artifacts.

## License and credits

Martini is maintained by [heaterzero](https://github.com/heaterzero) and distributed under [GPL-3.0-or-later](LICENSE). It is a fork of [VODKA](https://github.com/skuza-oss/vodka), originally developed by skuza, with credit to larp, VIctory, and all upstream contributors. See [upstream credits](docs/upstream/README.md#license-and-credits) and [third-party notices](third-party/).

Martini is independent of WineHQ, the game publisher, the game's developers, and hardware vendors.
