# Martini

**Performance. Stability. Fidelity.**

[![Download Martini](https://img.shields.io/badge/Download-Martini-879650?style=for-the-badge)](https://github.com/heaterzero/Martini/releases)
[![License: GPL-3.0-or-later](https://img.shields.io/badge/License-GPL--3.0--or--later-blue?style=for-the-badge)](LICENSE)

Martini is an independently maintained Windows x64 Xbox Series graphics compatibility layer and desktop launcher, built on the VODKA project. Its focus is improving native rendering performance, frame pacing, stability and graphical fidelity.

## Project goals

- **Native performance:** reduce CPU command preparation, GPU execution and resource-management overhead.
- **Consistent frame delivery:** reduce traversal hitches, shader-compilation stalls and presentation interruptions.
- **Rendering fidelity:** preserve graphical settings and improve texture streaming, resource correctness and temporal stability.
- **Hardware-aware optimization:** develop evidence-based tuning for CPU scheduling, GPU capabilities, memory and storage without silently lowering image quality.
- **Usability:** a dedicated desktop launcher, graphics configuration, runtime management, diagnostics, keyboard/mouse and controller support, and inherited mod-loading support.

Martini is in active alpha development. Hardware-dependent features such as upscaling, Frame Generation and Ray Reconstruction require compatible devices and runtimes. Feature availability and stability vary by build.

## Benchmarks

### Preliminary developer measurements

**GPU:** NVIDIA GeForce RTX 5060 Ti · **Output:** 1920 × 1080 · **Internal render:** 1472 × 832

| Metric | Observed result |
| --- | ---: |
| Indoor native FPS (developer-confirmed) | 60 FPS |
| Outdoor gameplay FPS (approximate; FG status unverified) | 42–49 FPS |
| Indoor displayed frame time | 16.7 ms |
| Displayed 1% low | 29 FPS |
| Displayed 0.1% low | 18 FPS |
| Longest displayed frame | 87.7 ms |
| Reported VRAM usage | 8.5 GB |
| Reported RAM usage | 11.8 GB |

These observations come from the December 2026 Dev19-era development line. They are individual captures, not controlled averages or measurements of the current release. Exact binary identity, complete settings, route, cache state and sampling window were not established.

### Comparative performance

A controlled Martini-versus-VODKA performance advantage has not yet been established. Comparative results will be reported with matched hardware, drivers, render resolutions, graphical settings, routes and cache conditions, with native and generated frames measured separately. Performance comparisons must also account for visual regressions, frame-time tails and memory pressure.

[Benchmark methodology and source observations](docs/benchmarks/README.md)

## Compatibility

Windows 10/11 x64, an AVX2-capable x86-64-v3 CPU and compatible Direct3D 12 graphics hardware and drivers are required. NVIDIA RTX is the primary development platform; other hardware requires further validation. Native Linux launcher support is not established.

## Downloads and documentation

[Public releases](https://github.com/heaterzero/Martini/releases) · [Getting started](docs/GETTING-STARTED.md) · [Report an issue](https://github.com/heaterzero/Martini/issues) · [Changelog](CHANGELOG.md) · [Roadmap](ROADMAP.md)

Martini does not distribute game files or game assets.

## License and credits

Martini is maintained by [heaterzero](https://github.com/heaterzero) and distributed under [GPL-3.0-or-later](LICENSE). It is a fork of [VODKA](https://github.com/skuza-oss/vodka), originally developed by skuza, with credit to larp, VIctory and all upstream contributors. See [complete upstream credits](docs/upstream/README.md#license-and-credits) and [third-party notices](third-party/).

Martini is independent of WineHQ, the game publisher, the game's developers and hardware vendors.
