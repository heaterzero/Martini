# Martini changelog

## 0.3.0 - Signature development candidate

- Refined launcher shell, compact graphics controls, Martini glass mark, title bar and sidebar.
- Added an Appearance shortcut, persistent Full/Reduced/Off motion preferences and system reduced-motion support.
- Added a dedicated Prepare shaders control, readiness indicator and improved focus restoration.
- Completed animation setting translations for all 12 supported non-English locales.
- Retained the v0.2.0 rendering engine, stock shader replacements and compatibility identifiers.

Development candidate; no new native FPS uplift is claimed. [Windows CI and portable package validation passed](https://github.com/heaterzero/Martini/actions/runs/49545667743) on December 15, 2026. Hands-on UI/GPU and upgrade testing remain outstanding. See [candidate notes](docs/development/SIGNATURE.md). Published as a [testing alpha](https://github.com/heaterzero/Martini/releases/tag/v0.3.0-alpha) with the verified archive and checksum. Tester-reported launcher appearance, motion and shader-check issues remain open.

## Wine v0.1.0 Alpha — 2026-12-15

First published Windows alpha, based on the Dev19 checkpoint. Includes Wine launcher branding, experimental hardware and graphics profiles, performance diagnostics, and the inherited graphics compatibility layer. Existing compatibility identifiers remain unchanged.

- [Release and downloads](https://github.com/heaterzero/Wine/releases/tag/v0.1.0-alpha)
- [Exact released source](https://github.com/heaterzero/Wine/tree/v0.1.0-alpha)
- [Historical Dev19 reports](docs/history/README.md)

No controlled performance uplift is claimed for this release. Hardware and game-specific issues may remain.

## 0.2.0 - Wine Alpha development candidate

Dev20 improves first-fault diagnostics, validates Frame Generation inputs, reduces temporary submission allocations and indexes active shader-stage lookups. Full runtime and launcher validation is not complete. See [development status](docs/development/DEV20.md) and [roadmap](ROADMAP.md).

## 0.7.3 - Upstream compatibility baseline

This is historical upstream compatibility information, not Wine's public release number. The complete inherited changelog is preserved in [upstream history](docs/upstream/CHANGELOG.md).
