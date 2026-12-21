# Martini development and release policy

Martini ships substantial, consolidated updates rather than a numbered release for every individual change. A development milestone may contain multiple reviewable commits and test-only CI runs. There is one integrated portable release candidate after the milestone is complete; fixes to that candidate retain its version until publication. Urgent security, data-loss or launch-blocking fixes may warrant a narrowly scoped patch.

## Release and review status

- [v0.6.0 Alpha](https://github.com/heaterzero/Martini/releases/tag/0.6.0) is the current published Windows alpha. The default source branch and separate CI candidates are not replacement release ZIPs.
- The [benchmark evidence](docs/benchmarks/README.md) records completed isolated tests and open gameplay questions. The opt-in row-band experiment is a review candidate, not a released default.
- Earlier investigations remain in the [consolidated audit](docs/development/CONSOLIDATED-AUDIT.md) and [v0.4.1 plan](docs/development/V041-PERFORMANCE-PLAN.md); those are historical checkpoints, not current release promises.

## Next validation priorities

| Workstream | Completion gate |
| --- | --- |
| Native performance | Matched gameplay runs against the published alpha. Check native timing, hitches and visual parity before enabling an optimization by default. |
| Streaming and memory | Measure where the upload path actually runs; test dense traversal, heavier memory load, and smaller VRAM budgets without reducing quality. |
| Rendering correctness | Verify geometry, shaders, reflections and texture residency. Test FG and RR separately from native FPS. |
| Launcher and packaging | Verify clean installs, exact binary and shader identity, safe path handling, and save/mod/config preservation. |

## Release gates

- Protect saves, settings, controls, mods and compatible caches; retain upstream attribution and license notices.
- Run targeted tests during development, followed by full Windows regression, shader verification, packaging and artifact identity checks once the integrated candidate is ready.
- Test minimum-size and high-DPI launcher layouts and full/reduced/off motion; verify clean installs and upgrades.
- Compare identical warmed and cold routes with FG off for native FPS, then test generated presentation separately. Record memory, frame-time tails, crashes and visual defects on representative GPU/VRAM classes.
- Publish only a verified archive and checksum tied to its exact source commit. No automatic public release from the audit branch.
- Never promise a performance uplift without measured evidence or silently reduce quality.

Future priorities are grouped into substantial milestones only after the current one passes its gates. No preassigned sequence of minor builds.
