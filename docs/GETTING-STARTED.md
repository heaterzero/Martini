# Getting started with Martini

Check the [release page](https://github.com/heaterzero/Martini/releases) for the archive and checksum corresponding to your chosen version. These instructions distinguish the published Signature alpha from later development archives.

## Getting started

1. Obtain a validated portable ZIP and its matching checksum. Verify the downloaded archive with PowerShell `Get-FileHash -Algorithm SHA256 -LiteralPath <archive-path>` and compare the result to its matching `SHA256SUMS.txt`.
2. Extract the archive to its own writable directory, separate from your game installation. Keep the bundled replacement shaders beside the runtime.
3. For the original published v0.3.0 ZIP on the release page, open `vodka-launcher.exe`. For the updated development archive, open `martini-launcher.exe` and ensure Settings → Folders selects the adjacent `martini.exe`. Extract updates separately instead of mixing the old and new executables.
4. Select your legally obtained game files and install the required runtime components from the launcher's runtime manager. Start with conservative graphics settings and test before enabling experimental features.

Keep backups of existing saves, mods and settings before changing versions. Martini does not provide game downloads or game assets.

### Building from source

For the branch you intend to build, install the pinned Rust toolchain, Visual Studio C++ x64 build tools and Windows SDK, Node.js 24, pnpm 11 and WebView2. Use the documented stock shader verification and build scripts:

```powershell
.\scripts\verify-stock-shaders.ps1
$env:VODKA_SHADER_REPLACE_DIR = (Join-Path $PWD 'ci\verified-stock-shaders')
try { .\scripts\check.ps1 -Scope Full }
finally { Remove-Item Env:VODKA_SHADER_REPLACE_DIR -ErrorAction SilentlyContinue }
.\scripts\build-release.ps1 -SkipInstaller -UseVerifiedStockShaders
.\scripts\export-martini-alpha.ps1
```

These commands build the checked-out source; the published Signature release is tied to its exact candidate commit. See [stock shader verification](../ci/README.md) and the [development status](development/DEV20.md) for limitations. The runtime retains upstream compatibility version metadata and paths; public Martini versions are independent of that metadata. The Windows workflow builds only in the canonical owner repository, validates the portable package and exports a CI artifact without automatically publishing releases.


## Upgrading to v0.4.1 (development)

Extract a candidate into a separate folder. The launcher now keeps managed portable Windows configuration, data and cache in `martini-state/` (installed state uses the Martini application ID). If an older launcher configuration is found, review the import prompt. Import copies selected preferences, not the old shader directory or executable. Existing saves remain in the original location; use **Saves** to import them, and explicitly reselect any custom mod locations. Keep the previous install/backups until saves and controls are confirmed. Explicit environment variables or user-selected shared paths can still point at another installation. Standalone runtime fallback paths have not been migrated; launch through the Martini launcher for the isolated defaults.
