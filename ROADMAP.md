# Martini development and release policy

Martini ships substantial, consolidated updates rather than a numbered release for every individual change. A development milestone may contain multiple reviewable commits and test-only CI runs. There is one integrated portable release candidate after the milestone is complete; fixes to that candidate retain its version until publication. Urgent security, data-loss or launch-blocking fixes may warrant a narrowly scoped patch.

## Release status

- [v0.3.0 Signature testing alpha](https://github.com/heaterzero/Martini/releases/tag/v0.3.0-alpha): published original package, unchanged; known launcher and shader-check issues remain documented. The merged source does not replace its downloadable assets.
- [v0.2.0 Alpha](https://github.com/heaterzero/Martini/releases/tag/v0.2.0-alpha): previous public release.
- [Consolidated audit checkpoint](https://github.com/heaterzero/Martini/actions/runs/49559325220): 542 enabled tests passed, seven ignored, all stock shaders and fixture checks passed; merged for full portable validation. Hands-on acceptance and the remaining milestone gates are open.

## Current milestone — consolidated stability and quality audit

Use the Signature checkpoint as the baseline. Keep its rendering changes, stock shader pack, launcher design and low-level compatibility identifiers intact; isolate launcher-managed application identity and state. Review the entire first-party source tree by subsystem, inventory findings with evidence, and repair confirmed defects with regression tests. Do not modify vendored code or stock shaders speculatively.

| Workstream | Completion gate |
| --- | --- |
| Runtime correctness | Audit resource lifetimes, barriers, descriptors, residency, synchronization and recovery; test supported paths. |
| Graphics and performance | Investigate Series X GPU cost, texture instability, shader/pipeline stalls, frame pacing, FG/RR/NR/Frame Warp interactions; measure before claiming improvement. |
| Launcher and data integrity | Validate settings transactions, shader preparation, save imports/backups, mods, runtime installation, keyboard/controller inputs, accessibility and all pages. |
| Packaging and branding | Verify version consistency, archive and shader hashes, exact build identity, update links, executable-name migration and backward compatibility. |
| Diagnostics and tooling | Reject stale/malformed measurements, duplicate evidence and unsafe tuning; export actionable first-fault reports. |

The working audit ledger is [CONSOLIDATED-AUDIT.md](docs/development/CONSOLIDATED-AUDIT.md). Open risks and hardware-only checks remain visible until resolved; passing CI alone does not certify rendering quality.

The current [v0.4.1 implementation plan](docs/development/V041-PERFORMANCE-PLAN.md) sequences the launcher audit and native GPU work with explicit acceptance gates.

## Release gates

- Protect saves, settings, controls, mods and compatible caches; retain upstream attribution and license notices.
- Run targeted tests during development, followed by full Windows regression, shader verification, packaging and artifact identity checks once the integrated candidate is ready.
- Test minimum-size and high-DPI launcher layouts and full/reduced/off motion; verify clean installs and upgrades.
- Compare identical warmed and cold routes with FG off for native FPS, then test generated presentation separately. Record memory, frame-time tails, crashes and visual defects on representative GPU/VRAM classes.
- Publish only a verified archive and checksum tied to its exact source commit. No automatic public release from the audit branch.
- Never promise a performance uplift without measured evidence or silently reduce quality.

Future priorities are grouped into substantial milestones only after the current one passes its gates. No preassigned sequence of minor builds.
