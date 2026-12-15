# Martini roadmap

## Release status

- [v0.2.0 Alpha](https://github.com/heaterzero/Martini/releases/tag/v0.2.0-alpha): current public Windows release.
- [v0.3.0 Signature candidate](https://github.com/heaterzero/Martini/actions/runs/49545667743): Windows CI and packaging passed; hands-on UI/GPU and upgrade validation remain outstanding. Not publicly released.
- [Consolidated stability and quality audit](https://github.com/heaterzero/Martini/tree/martini-consolidated-audit): separate development branch; review in progress, not part of the Signature candidate.

## Development policy

Martini groups substantial changes into integrated milestones rather than publishing a new version for every minor fix. Use individual reviewable commits and targeted test-only checks, followed by full regression, packaging and hardware validation for the integrated candidate. Security, data-loss and launch-blocking issues may require a focused patch.

The current audit's [full release policy](https://github.com/heaterzero/Martini/blob/martini-consolidated-audit/ROADMAP.md) and [working ledger](https://github.com/heaterzero/Martini/blob/martini-consolidated-audit/docs/development/CONSOLIDATED-AUDIT.md) record the evidence and outstanding work. Priorities include GPU synchronization, resource lifetime, memory and texture residency, shader/pipeline stalls, FG/RR/NR/Frame Warp interactions, native FPS and pacing, launcher and save/mod integrity, diagnostics, packaging and executable-name compatibility.

Preserve existing saves, settings, mods, controls, compatible caches, verified stock replacements and upstream attribution. Compare matched scenes with FG off for native FPS, and generated presentation separately. Do not silently reduce quality or claim unmeasured performance gains. Only publish verified packages and checksums associated with their exact source.
