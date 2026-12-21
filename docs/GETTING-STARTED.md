# Getting started with Martini

[Project README](../README.md) · [Documentation index](README.md) · [Published v0.6.0 Alpha](https://github.com/heaterzero/Martini/releases/tag/0.6.0)

## Install the Windows alpha

1. Download `Martini-0.6.0-Alpha-Windows-x64.zip` from the published release. To check it, run `Get-FileHash -Algorithm SHA256 -LiteralPath 'Martini-0.6.0-Alpha-Windows-x64.zip'` from the download folder. Compare with the digest for that exact asset if shown, or with a matching `SHA256SUMS.txt` if supplied. Do not compare a CI ZIP to the public release hash.
2. Extract into its own writable folder, not into the game directory or on top of another build.
3. Open `martini-launcher.exe`. Verify the selected core is the bundled `martini.exe` and the replacement shader directory belongs to this package. The runtime EXE by itself is not a complete portable install.
4. Select your legally obtained game files. Install required components using the launcher's runtime manager. Start with your normal graphics settings and leave review-only switches off.

For an older release, use its own release notes. The original [v0.3.0 Signature alpha](https://github.com/heaterzero/Martini/releases/tag/v0.3.0-alpha) shipped as `vodka-launcher.exe`; that is not the launcher name for v0.6.0.

## Upgrade or test a candidate safely

Back up saves, mods, and settings; keep the prior install until the new build works. A managed portable launcher can keep state under `martini-state/`, but explicit overrides and user-selected paths can still point to shared locations. Check both builds' paths before launching. Review any import prompt and reselect custom mod paths deliberately. Launch through the Martini launcher for its managed defaults; the standalone runtime can use upstream fallback paths.

An Actions artifact is an expiring CI output tied to the run's source revision, not a public Release. If it includes an outer Actions ZIP, extract that first, then extract its inner portable ZIP to a **new** folder. Keep the shader pack and launcher next to the runtime. The row-band review bundle is opt-in via `Start-Row-Bands.cmd` if that file is included; use the normal launcher for the default path. See [what the review build actually measured](benchmarks/README.md#d3d12-hardware-lab).

## Build from source on Windows

Use a clean checkout of the exact branch or tag you want to build. Have the pinned [Rust toolchain](../rust-toolchain.toml), Visual Studio C++ x64 build tools and Windows SDK, Node.js 24, pnpm 11.21.0, Python 3, and WebView2 available. From the repository root:

```powershell
.\scripts\verify-stock-shaders.ps1
$env:VODKA_SHADER_REPLACE_DIR = (Join-Path $PWD 'ci\verified-stock-shaders')
try { .\scripts\check.ps1 -Scope Full }
finally { Remove-Item Env:VODKA_SHADER_REPLACE_DIR -ErrorAction SilentlyContinue }
.\scripts\build-release.ps1 -SkipInstaller -UseVerifiedStockShaders
.\scripts\export-martini-alpha.ps1
```

The branded portable output and its checksum go in `dist\martini-release\`. The scripts can also produce unbranded intermediate outputs; do not substitute them for the exported Martini archive. See [stock shader verification](../ci/README.md) and the [v0.6.0 validation workflow](../.github/workflows/martini-v060-validation.yml) for exact CI requirements. The commands build the checked-out source, which may differ from the published tag. Packaging checks do not establish hardware compatibility or gameplay performance.
