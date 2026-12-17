# Martini Launcher Next

An original Martini launcher, developed separately from the inherited launcher. This is a development checkpoint, not a playable launcher or an installer.

- The frontend has no runtime framework or VODKA imports. Static HTML, CSS and ES modules.
- A separate Tauri app uses a dedicated identifier (`app.heaterzero.martini.next`) and local profile storage. No shell or generic file-write commands are exposed. Commands store only the launcher-owned profile file, not any path supplied within it.
- Import the existing `launcher-config.json` explicitly to copy supported path fields and console/resolution choices. The previous file remains untouched; no automatic cache, save, mod or settings migration occurs. Other previous settings remain in the original file and need an explicit compatibility adapter.
- The profile form supports reviewing paths, saving, exporting and importing drafts. There is intentionally no Play button until native process ownership, runtime identity, verified shader preparation/repair, settings compatibility and save safety are implemented and tested.
- The independent native app is not used by the existing build or release packaging. Keep the existing launcher available until full feature parity is verified.

## Checks

From this directory, `node --test tests/profile.test.mjs` runs dependency-free profile tests. The browser smoke test uses the pinned Playwright development dependency and Chromium. Native Windows checks use the separate Tauri manifest; direct dependencies use the established compatible major-version ranges (rather than pinning withdrawn registry versions). CI generates a non-yanked resolution, tests and builds with that lock, then exports it for review. Commit the tested independent Cargo lock before packaging a release.

The native storage APIs follow the [Tauri v2 config](https://v2.tauri.app/reference/config/) and [core IPC](https://v2.tauri.app/reference/javascript/api/namespacecore/). The existing Martini icon is reused.

## Remaining implementation gates

1. Independent native executable verification, installation lease and process supervision; no shell argument interpolation.
2. Native Windows DXGI/system topology query, cached per launch; recommendations preserve requested quality.
3. Runtime settings adapter that round-trips all existing options without destructive migration.
4. Shader manifest and repair verification with rollback, isolated cache/profile paths.
5. Bounded background log reading, visible-row virtualization, diagnostics and native timing evidence; never auto-upload logs.
6. Localized controls, custom key bindings, saves/mods, update authenticity/rollback, accessibility and WebView2/Windows performance tests.
7. Switch packaging only after parity, security, regression and matched GPU gameplay gates pass.
