# Run on Windows with Rustup, MSVC C++ Build Tools and the Windows SDK.
param([switch]$OpenOutput, [switch]$Diagnostics, [switch]$ShaderTests, [switch]$ArchitectureTests, [ValidateSet('x86-64','x86-64-v3')][string]$CpuTarget = 'x86-64-v3')
$ErrorActionPreference = 'Stop'
$repo = $PSScriptRoot
$dist = Join-Path $repo 'target\unified-0.10.6.2.1-diagnostic'
$csc = Join-Path $env:WINDIR 'Microsoft.NET\Framework64\v4.0.30319\csc.exe'
if (!(Get-Command cargo -ErrorAction SilentlyContinue)) { throw 'Rustup/cargo is required.' }
if (!(Test-Path $csc)) { throw 'The .NET Framework x64 C# compiler is required.' }
$oldFlags = $env:RUSTFLAGS
$oldDebug = $env:CARGO_PROFILE_DIST_DEBUG
Push-Location $repo
try {
    $env:RUSTFLAGS = "-C target-cpu=$CpuTarget -C target-feature=+crt-static"
    $env:CARGO_PROFILE_DIST_DEBUG = '0'
    # Fail before packaging if the standalone production range helper or launcher parser fails.
    $testExe = Join-Path ([IO.Path]::GetTempPath()) ('FoxhoundRangeTests-' + [Guid]::NewGuid().ToString('N') + '.exe')
    try {
        & rustc --edition=2024 --test (Join-Path $repo 'crates\victory-gpu\src\range_safety.rs') -o $testExe
        if ($LASTEXITCODE -ne 0) { throw 'Range test compilation failed.' }
        & $testExe
        if ($LASTEXITCODE -ne 0) { throw 'Range tests failed.' }
    } finally { Remove-Item -LiteralPath $testExe -Force -ErrorAction SilentlyContinue }
    $loopExe = Join-Path ([IO.Path]::GetTempPath()) ('FoxhoundLoopTests-' + [Guid]::NewGuid().ToString('N') + '.exe')
    try {
        & rustc --edition=2024 --test (Join-Path $repo 'crates\victory-shader\src\emit\active_loop.rs') -o $loopExe
        if ($LASTEXITCODE -ne 0) { throw 'Active-loop guard test compilation failed.' }
        & $loopExe
        if ($LASTEXITCODE -ne 0) { throw 'Active-loop guard tests failed.' }
    } finally { Remove-Item -LiteralPath $loopExe -Force -ErrorAction SilentlyContinue }
    & powershell.exe -NoProfile -ExecutionPolicy Bypass -File (Join-Path $repo 'scripts\Test-FurtherSwitches.ps1')
    if ($LASTEXITCODE -ne 0) { throw 'Launcher parser tests failed.' }
    if ($ArchitectureTests) {
        & cargo test --locked -p victory-gpu --lib written_spans_tests -- --test-threads=1
        if ($LASTEXITCODE -ne 0) { throw 'Refresh planner tests failed.' }
        & cargo test --locked -p victory-gpu --lib setting_presence_is_part_of_the_cache_key -- --test-threads=1
        if ($LASTEXITCODE -ne 0) { throw 'Shader cache key test failed.' }
    }
    if ($ShaderTests) {
        & cargo test --locked -p victory-shader --lib -- --test-threads=1
        if ($LASTEXITCODE -ne 0) { throw 'Shader translator tests failed.' }
        & cargo test --locked -p victory-gpu --lib ambient::tests::the_passes_build -- --exact --nocapture
        if ($LASTEXITCODE -ne 0) { throw 'Lighting shader creation test failed.' }
    }
    & cargo build --locked --profile dist -p victory
    if ($LASTEXITCODE -ne 0) { throw 'Renderer compilation failed.' }
    New-Item -ItemType Directory -Path $dist -Force | Out-Null
    $launcher = Join-Path $dist 'Foxhound-Combined.exe'
    & $csc /nologo /target:winexe /platform:x64 /optimize+ "/out:$launcher" /r:System.dll /r:System.Drawing.dll /r:System.Windows.Forms.dll (Join-Path $repo 'launcher\Launcher.cs')
    if ($LASTEXITCODE -ne 0) { throw 'Launcher compilation failed.' }
    Copy-Item (Join-Path $repo 'target\dist\victory.exe') (Join-Path $dist 'victory-combined.exe') -Force
    Copy-Item (Join-Path $repo 'LICENSE') $dist -Force
    if ($Diagnostics) {
        & cargo build --locked --profile dist -p victory --features diagnostics
        if ($LASTEXITCODE -ne 0) { throw 'Optional diagnostics renderer compilation failed.' }
        $diag = Join-Path $dist 'victory-combined-diag.exe'
        Copy-Item (Join-Path $repo 'target\dist\victory.exe') $diag -Force
        if ((Get-Item -LiteralPath $diag -ErrorAction Stop).Length -le 0) { throw 'Empty diagnostic renderer output.' }
        Get-FileHash -LiteralPath $diag -Algorithm SHA256 | Format-List Algorithm, Hash, Path
    }
    $renderer = Join-Path $dist 'victory-combined.exe'
    foreach ($path in @($launcher, $renderer)) {
        $item = Get-Item -LiteralPath $path -ErrorAction Stop
        if ($item.Length -le 0) { throw "Empty build output: $path" }
        Get-FileHash -LiteralPath $path -Algorithm SHA256 | Format-List Algorithm, Hash, Path
    }
    # 0.10.6.2.1 is the product version (AssemblyInformationalVersion; the log's "# launcher" line). A Windows file
    # version holds four numbers, so the file version is 0.10.6.21 (see Launcher.cs).
    $info = (Get-Item -LiteralPath $launcher -ErrorAction Stop).VersionInfo
    $version = $info.ProductVersion
    if ($version -ne '0.10.6.2.1') { throw "Unexpected launcher product version: $version" }
    if ($info.FileVersion -ne '0.10.6.21') { throw "Unexpected launcher file version: $($info.FileVersion)" }
    if (!(Test-Path -LiteralPath $renderer -PathType Leaf)) { throw 'Renderer output disappeared; inspect security history.' }
    Write-Host "Built diagnostic refinement candidate $version (file version $($info.FileVersion)) in $dist. Keep the original installation and earlier builds for A/B runs."
    if ($OpenOutput) { & explorer.exe $dist }
} finally {
    $env:RUSTFLAGS = $oldFlags
    $env:CARGO_PROFILE_DIST_DEBUG = $oldDebug
    Pop-Location
}
