# Martini Launcher Next

An original Martini launcher, developed separately from the inherited launcher. This is a development checkpoint, not a playable launcher or an installer.

- The frontend has no runtime framework or VODKA imports. Static HTML, CSS and ES modules.
- A separate Tauri app uses a dedicated identifier (`app.heaterzero.martini.next`) and local profile storage. No shell or generic file-write commands are exposed. Commands store only the launcher-owned profile file, not any path supplied within it. The new stock check is read-only.
- Import the existing `launcher-config.json` explicitly to copy supported path fields and console/resolution choices. The previous file remains untouched; no automatic cache, save, mod or settings migration occurs. Other previous settings remain in the original file and need an explicit compatibility adapter.
- The profile form supports reviewing paths, saving, exporting and importing drafts. There is intentionally no Play button until native process ownership, runtime identity, verified shader preparation/repair, settings compatibility and save safety are implemented and tested.
- The System page automatically enumerates non-software DXGI adapters on a bounded background call, cached per process, and reports physical RAM and available logical processors. Recommendations use each adapter's reported dedicated memory and are advisory; no selected graphics preference is changed.
- Explicit stock shader verification checks 182 checkpoint members by SHA-256 with bounded streaming. It reports missing, mismatched/custom and unreadable members, and never writes installation files or certifies unlisted files. The embed is tied to the current CI-verified shader pack; regenerate and validate it when the upstream shader pack changes.
- The independent native app is not used by the existing build or release packaging. Keep the existing launcher available until full feature parity is verified.

## Checks

From this directory, `node --test tests/profile.test.mjs` runs dependency-free profile tests. The browser smoke test uses the pinned Playwright development dependency and Chromium. Native Windows checks use the separate Tauri manifest; the committed lock preserves the versions resolved in passing CI run 50006286492 plus direct edges to its existing SHA-256 and Windows packages. CI tests and builds with --locked, not a fresh registry resolution. The changed dependency graph still needs its own native CI verification.

The native storage APIs follow the [Tauri v2 config](https://v2.tauri.app/reference/config/) and [core IPC](https://v2.tauri.app/reference/javascript/api/namespacecore/). The existing Martini icon is reused.

## Remaining implementation gates

1. Independent native executable verification, installation lease and process supervision; no shell argument interpolation.
2. Hardware queries are implemented for adapter/VRAM, physical RAM and available logical processors. Verify on actual Windows systems; add full CPU topology and confirm the adapter selected by the runtime.
3. Runtime settings adapter that round-trips all existing options without destructive migration.
4. Read-only stock shader audit is implemented for this checkpoint. Still implement checked repair under an installation lease, rollback and isolated cache/profile paths.
5. Bounded background log reading, visible-row virtualization, diagnostics and native timing evidence; never auto-upload logs.
6. Localized controls, custom key bindings, saves/mods, update authenticity/rollback, accessibility and WebView2/Windows performance tests.
7. Switch packaging only after parity, security, regression and matched GPU gameplay gates pass.
