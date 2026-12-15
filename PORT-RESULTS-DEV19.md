# Dev19 port results — partial handoff checkpoint

Exact upstream v0.7.3 `8ae22b02f19c15bf0da60a8f0d4fb076004e88f7` is first parent of the reconstructed integration commit; Wine Dev18 `016b6f74d388bf687ed62b40dc22520be656eb92` is second. Common ancestor `0585b4086b34ce767e0e2e16274ddab240ceba9a`. All inputs verified. The earlier Dev19 `1050f179d0c7cba8d6974aabb770f0d2f30bc0e8` used a local snapshot and retained the older launcher. Its resolved tree is reused as a starting point, not represented as a new fully reconciled modular port.

The preceding Dev19 removed 111 upstream paths relative to the true tag, including split process/platform modules, first-run/diagnostics/repair code and upstream frontend tests. This violates the new handoff’s full launcher migration requirement. Restoring the full modular launcher is a remaining implementation task; do not describe this as a complete port. No upstream files have been silently restored in a way that would leave two launch pipelines. The executable mode of linux/build-native.sh is restored to match upstream; Linux packaging itself remains unsupported in this candidate.

## Inventory of all 113 Wine-modified paths

This table is a Git content comparison, not a semantic test of every path. Tests apply only to the suites documented separately; absence of conflicts does not prove equivalence. “Earlier port” is the previous resolved tree; “checkpoint edit” denotes new source work.

| Path | Upstream also changed | Earlier port content | Checkpoint |
|---|---|---|---|
| `Cargo.toml` | yes | merged/modified; semantic review pending | retained |
| `FORK.md` | no | merged/modified; semantic review pending | edited; see test report |
| `README.md` | yes | merged/modified; semantic review pending | retained |
| `STABILITY-DEV10.md` | no | same as Dev18 | retained |
| `STABILITY-DEV11.md` | no | same as Dev18 | retained |
| `STABILITY-DEV12.md` | no | same as Dev18 | retained |
| `STABILITY-DEV13.md` | no | same as Dev18 | retained |
| `STABILITY-DEV14.md` | no | same as Dev18 | retained |
| `STABILITY-DEV15.md` | no | same as Dev18 | retained |
| `STABILITY-DEV16.md` | no | same as Dev18 | retained |
| `STABILITY-DEV17.md` | no | same as Dev18 | retained |
| `STABILITY-DEV18.md` | no | same as Dev18 | retained |
| `STABILITY-DEV2.md` | no | same as Dev18 | retained |
| `STABILITY-DEV3.md` | no | same as Dev18 | retained |
| `STABILITY-DEV4.md` | no | same as Dev18 | retained |
| `STABILITY-DEV5.md` | no | same as Dev18 | retained |
| `STABILITY-DEV6.md` | no | same as Dev18 | retained |
| `VODKA-Stability-Guide.md` | no | same as Dev18 | retained |
| `crates/larp-game/src/settings.rs` | yes | merged/modified; semantic review pending | retained |
| `crates/larp-gpu/src/adaptive_fps.rs` | no | same as Dev18 | retained |
| `crates/larp-gpu/src/barriers.rs` | yes | merged/modified; semantic review pending | retained |
| `crates/larp-gpu/src/cardmem.rs` | yes | merged/modified; semantic review pending | retained |
| `crates/larp-gpu/src/dlss.rs` | yes | merged/modified; semantic review pending | retained |
| `crates/larp-gpu/src/dlssfg.rs` | yes | merged/modified; semantic review pending | retained |
| `crates/larp-gpu/src/draw.rs` | yes | merged/modified; semantic review pending | retained |
| `crates/larp-gpu/src/frame.rs` | yes | merged/modified; semantic review pending | retained |
| `crates/larp-gpu/src/host.rs` | yes | merged/modified; semantic review pending | retained |
| `crates/larp-gpu/src/host/copy_stream.rs` | no | same as Dev18 | retained |
| `crates/larp-gpu/src/host/frame_report.rs` | no | same as Dev18 | retained |
| `crates/larp-gpu/src/host/sendprep.rs` | no | merged/modified; semantic review pending | edited; see test report |
| `crates/larp-gpu/src/lib.rs` | no | same as Dev18 | retained |
| `crates/larp-gpu/src/list.rs` | yes | merged/modified; semantic review pending | retained |
| `crates/larp-gpu/src/list/thin.rs` | yes | merged/modified; semantic review pending | retained |
| `crates/larp-gpu/src/list/thin/adapt.rs` | no | same as Dev18 | retained |
| `crates/larp-gpu/src/mip_bias.rs` | no | same as Dev18 | retained |
| `crates/larp-gpu/src/mips.rs` | yes | merged/modified; semantic review pending | retained |
| `crates/larp-gpu/src/mips/allocation_tests.rs` | no | same as Dev18 | retained |
| `crates/larp-gpu/src/mips/maintenance/tests.rs` | yes | merged/modified; semantic review pending | retained |
| `crates/larp-gpu/src/overlay.rs` | no | same as Dev18 | retained |
| `crates/larp-gpu/src/pipeline/blobs.rs` | yes | merged/modified; semantic review pending | retained |
| `crates/larp-gpu/src/quality_governor.rs` | no | same as Dev18 | retained |
| `crates/larp-gpu/src/residency.rs` | no | same as Dev18 | retained |
| `crates/larp-gpu/src/rr.rs` | no | same as Dev18 | retained |
| `crates/larp-gpu/src/rt.rs` | yes | merged/modified; semantic review pending | retained |
| `crates/larp-gpu/src/shadow.rs` | no | same as Dev18 | retained |
| `crates/larp-gpu/src/stability.rs` | no | same as Dev18 | retained |
| `crates/larp-gpu/src/texevents.rs` | no | same as Dev18 | retained |
| `crates/larp-hle/src/modules/lifecycle.rs` | no | same as Dev18 | retained |
| `crates/larp-hle/src/settings.rs` | yes | merged/modified; semantic review pending | retained |
| `crates/larp-shader/src/emit/bitcode/opt.rs` | yes | merged/modified; semantic review pending | retained |
| `crates/larp-shader/src/emit/mod.rs` | yes | merged/modified; semantic review pending | retained |
| `launcher/index.html` | no | same as Dev18 | retained |
| `launcher/src-tauri/Cargo.toml` | yes | merged/modified; semantic review pending | retained |
| `launcher/src-tauri/icons/icon.ico` | no | same as Dev18 | retained |
| `launcher/src-tauri/src/auto_profile.rs` | no | merged/modified; semantic review pending | edited; see test report |
| `launcher/src-tauri/src/config.rs` | yes | same as Dev18 | retained |
| `launcher/src-tauri/src/hardware.rs` | yes | same as Dev18 | retained |
| `launcher/src-tauri/src/main.rs` | yes | same as Dev18 | retained |
| `launcher/src-tauri/src/process.rs` | yes | merged/modified; semantic review pending | edited; see test report |
| `launcher/src-tauri/tauri.conf.json` | yes | merged/modified; semantic review pending | retained |
| `launcher/src/controls.ts` | yes | merged/modified; semantic review pending | retained |
| `launcher/src/frameMetrics.ts` | no | same as Dev18 | retained |
| `launcher/src/locales/ar.ts` | yes | merged/modified; semantic review pending | retained |
| `launcher/src/locales/de.ts` | yes | merged/modified; semantic review pending | retained |
| `launcher/src/locales/es.ts` | yes | merged/modified; semantic review pending | retained |
| `launcher/src/locales/fr.ts` | yes | merged/modified; semantic review pending | retained |
| `launcher/src/locales/it.ts` | yes | merged/modified; semantic review pending | retained |
| `launcher/src/locales/ko.ts` | yes | merged/modified; semantic review pending | retained |
| `launcher/src/locales/pl.ts` | yes | merged/modified; semantic review pending | retained |
| `launcher/src/locales/pt-BR.ts` | yes | merged/modified; semantic review pending | retained |
| `launcher/src/locales/ru.ts` | yes | merged/modified; semantic review pending | retained |
| `launcher/src/locales/tr.ts` | yes | merged/modified; semantic review pending | retained |
| `launcher/src/locales/zh-CN.ts` | yes | merged/modified; semantic review pending | retained |
| `launcher/src/locales/zh-TW.ts` | yes | merged/modified; semantic review pending | retained |
| `launcher/src/main.ts` | yes | merged/modified; semantic review pending | retained |
| `launcher/src/palette.ts` | yes | same as Dev18 | retained |
| `launcher/src/performanceAdvisor.ts` | no | same as Dev18 | retained |
| `launcher/src/recoveryPreset.ts` | no | same as Dev18 | retained |
| `launcher/src/shell.css` | yes | same as Dev18 | retained |
| `launcher/src/stabilityPreset.ts` | no | same as Dev18 | retained |
| `launcher/src/stabilityProfiles.ts` | no | same as Dev18 | retained |
| `launcher/src/style.css` | yes | same as Dev18 | retained |
| `launcher/src/theme.css` | yes | same as Dev18 | retained |
| `launcher/src/types.ts` | yes | same as Dev18 | retained |
| `launcher/tests/automatic-mode.test.mjs` | no | same as Dev18 | retained |
| `launcher/tests/branding.test.mjs` | no | same as Dev18 | retained |
| `launcher/tests/frameMetrics.test.mjs` | no | same as Dev18 | retained |
| `launcher/tests/localization.test.mjs` | yes | same as Dev18 | retained |
| `launcher/tests/performance-advisor.test.mjs` | no | same as Dev18 | retained |
| `launcher/tests/recovery-preset.test.mjs` | no | same as Dev18 | retained |
| `launcher/tests/setting-save.test.mjs` | yes | same as Dev18 | retained |
| `launcher/tests/stability-preset.test.mjs` | no | same as Dev18 | retained |
| `launcher/tests/stability-profiles.test.mjs` | no | same as Dev18 | retained |
| `scripts/build-release.ps1` | yes | merged/modified; semantic review pending | retained |
| `scripts/pgo.ps1` | no | same as Dev18 | retained |
| `scripts/tests/backup-profile.test.mjs` | no | same as Dev18 | retained |
| `scripts/tests/benchmark.test.mjs` | no | same as Dev18 | retained |
| `scripts/tests/copy-plan.test.mjs` | no | same as Dev18 | retained |
| `scripts/tests/frame-report.test.mjs` | no | same as Dev18 | edited; see test report |
| `scripts/tests/graphics-calibration.test.mjs` | no | merged/modified; semantic review pending | edited; see test report |
| `scripts/tests/shader-hotspots.test.mjs` | no | same as Dev18 | retained |
| `scripts/tests/worker-sweep.test.mjs` | no | same as Dev18 | retained |
| `scripts/train-pgo.ps1` | no | same as Dev18 | retained |
| `tools/Backup-Profile.mjs` | no | same as Dev18 | retained |
| `tools/Benchmark.mjs` | no | same as Dev18 | retained |
| `tools/Copy-Plan.mjs` | no | same as Dev18 | retained |
| `tools/Frame-Report.html` | no | merged/modified; semantic review pending | edited; see test report |
| `tools/Graphics-Calibration.example.json` | no | same as Dev18 | edited; see test report |
| `tools/Graphics-Calibration.mjs` | no | merged/modified; semantic review pending | edited; see test report |
| `tools/Shader-Hotspots.mjs` | no | same as Dev18 | retained |
| `tools/Worker-Sweep.mjs` | no | same as Dev18 | retained |
| `tools/benchmark.example.json` | no | same as Dev18 | retained |
| `tools/worker-sweep.example.json` | no | same as Dev18 | retained |

## Missing upstream paths from previous port

These are not verified preserved features. Many are modules or tests replaced by the legacy launcher; the full migration is pending.

- `launcher/src-tauri/LINUX.md`
- `launcher/src-tauri/QUICK-PLAY.md`
- `launcher/src-tauri/SAVES.md`
- `launcher/src-tauri/icons/icon.png`
- `launcher/src-tauri/src/diagnostics.rs`
- `launcher/src-tauri/src/diagnostics/redact.rs`
- `launcher/src-tauri/src/diagnostics/tests.rs`
- `launcher/src-tauri/src/first_run.rs`
- `launcher/src-tauri/src/instance.rs`
- `launcher/src-tauri/src/instance/forward.rs`
- `launcher/src-tauri/src/instance/lease.rs`
- `launcher/src-tauri/src/instance/lease/tests.rs`
- `launcher/src-tauri/src/pcsetup/shaders.rs`
- `launcher/src-tauri/src/pcsetup/sources.rs`
- `launcher/src-tauri/src/pcsetup/tests_contract.rs`
- `launcher/src-tauri/src/platform/linux/checks.rs`
- `launcher/src-tauri/src/platform/linux/desktop.rs`
- `launcher/src-tauri/src/platform/linux/hardware.rs`
- `launcher/src-tauri/src/platform/linux/instance.rs`
- `launcher/src-tauri/src/platform/linux/launch.rs`
- `launcher/src-tauri/src/platform/linux/lease.rs`
- `launcher/src-tauri/src/platform/linux/legacy_config.rs`
- `launcher/src-tauri/src/platform/linux/mod.rs`
- `launcher/src-tauri/src/platform/linux/paths.rs`
- `launcher/src-tauri/src/platform/linux/runner.rs`
- `launcher/src-tauri/src/platform/linux/shortcut.rs`
- `launcher/src-tauri/src/platform/mod.rs`
- `launcher/src-tauri/src/platform/windows/checks.rs`
- `launcher/src-tauri/src/platform/windows/desktop.rs`
- `launcher/src-tauri/src/platform/windows/hardware.rs`
- `launcher/src-tauri/src/platform/windows/instance.rs`
- `launcher/src-tauri/src/platform/windows/launch.rs`
- `launcher/src-tauri/src/platform/windows/lease.rs`
- `launcher/src-tauri/src/platform/windows/mod.rs`
- `launcher/src-tauri/src/platform/windows/pagefile.rs`
- `launcher/src-tauri/src/platform/windows/paths.rs`
- `launcher/src-tauri/src/platform/windows/profile.rs`
- `launcher/src-tauri/src/platform/windows/shortcut.rs`
- `launcher/src-tauri/src/process/crash.rs`
- `launcher/src-tauri/src/process/diagnose.rs`
- `launcher/src-tauri/src/process/environment.rs`
- `launcher/src-tauri/src/process/evidence.rs`
- `launcher/src-tauri/src/process/output.rs`
- `launcher/src-tauri/src/process/plan.rs`
- `launcher/src-tauri/src/process/preparation.rs`
- `launcher/src-tauri/src/process/runner.rs`
- `launcher/src-tauri/src/process/runtimes.rs`
- `launcher/src-tauri/src/process/tests_contract.rs`
- `launcher/src-tauri/src/process/tests_evidence.rs`
- `launcher/src-tauri/src/process/tests_launch.rs`
- `launcher/src-tauri/src/process/tests_linux.rs`
- `launcher/src-tauri/src/process/tests_preparation.rs`
- `launcher/src-tauri/src/quick_play.rs`
- `launcher/src-tauri/src/runtimes/tests_contract.rs`
- `launcher/src-tauri/src/save_import/backup.rs`
- `launcher/src-tauri/src/save_import/commands.rs`
- `launcher/src-tauri/src/save_import/tests/page.rs`
- `launcher/src-tauri/src/shortcut.rs`
- `launcher/src-tauri/src/tests_contract.rs`
- `launcher/src-tauri/src/window_state.rs`
- `launcher/src/actionbar.ts`
- `launcher/src/api/diagnostics.ts`
- `launcher/src/api/launcherShell.ts`
- `launcher/src/api/platform.ts`
- `launcher/src/api/saves.ts`
- `launcher/src/confirm.ts`
- `launcher/src/feedback.ts`
- `launcher/src/graphics-presets.ts`
- `launcher/src/pages/crash-card.ts`
- `launcher/src/pages/first-run.css`
- `launcher/src/pages/first-run.ts`
- `launcher/src/pages/keybinds.ts`
- `launcher/src/pages/log-buffer.ts`
- `launcher/src/pages/logs.ts`
- `launcher/src/pages/mods.ts`
- `launcher/src/pages/play.ts`
- `launcher/src/pages/saves.css`
- `launcher/src/pages/saves.ts`
- `launcher/src/pages/saves/confirm.ts`
- `launcher/src/pages/settings-launcher-rows.ts`
- `launcher/src/pages/settings.ts`
- `launcher/src/pages/settings/bindings.ts`
- `launcher/src/pages/settings/defaults.ts`
- `launcher/src/pages/settings/presets.ts`
- `launcher/src/pages/settings/rows.ts`
- `launcher/src/pages/settings/search.ts`
- `launcher/src/pages/settings/sections.ts`
- `launcher/src/pages/settings/settings.css`
- `launcher/src/pages/system.css`
- `launcher/src/pages/system.ts`
- `launcher/src/paths.ts`
- `launcher/src/persistence.ts`
- `launcher/src/preparation.ts`
- `launcher/src/render.ts`
- `launcher/src/runner-actions.ts`
- `launcher/src/runner-settings.ts`
- `launcher/src/scale.ts`
- `launcher/src/shell.ts`
- `launcher/src/state.ts`
- `launcher/src/updates.ts`
- `launcher/src/views.ts`
- `launcher/tests/first-run.test.mjs`
- `launcher/tests/launcher-source.mjs`
- `launcher/tests/logs.test.mjs`
- `launcher/tests/navigation.test.mjs`
- `launcher/tests/platform-ui.test.mjs`
- `launcher/tests/play.test.mjs`
- `launcher/tests/quick-play.test.mjs`
- `launcher/tests/settings-sections.test.mjs`
- `launcher/tests/system-saves.test.mjs`
- `launcher/tests/theme-contrast.test.mjs`

## Work remaining from the brief

- Full modular launcher, platform authorization and repair workflows, all upstream launcher tests and distinct visual preset IDs.
- Runtime effective-state records, actual game-frame IDs, monotonic route markers, durable in-flight/approval protocol, quality lock and full GUI.
- CPU command-template cache, critical-path profiling and worker/PGO benchmarking, dependency-aware async scheduling, shader register/occupancy/SER work, true DRS, title-specific corrections and complete device recreation.
- Windows locked build, GPU and visual validation, tested portable binary. No native FPS comparison was performed.
