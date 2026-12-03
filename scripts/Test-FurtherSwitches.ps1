$ErrorActionPreference = 'Stop'
$repo = Split-Path -Parent $PSScriptRoot
$csc = Join-Path $env:WINDIR 'Microsoft.NET\Framework64\v4.0.30319\csc.exe'
$out = Join-Path ([IO.Path]::GetTempPath()) ('FoxhoundSwitchTests-' + [Guid]::NewGuid().ToString('N') + '.exe')
try {
    & $csc /nologo /target:exe /platform:x64 /main:Foxhound.FurtherSwitchTests "/out:$out" /r:System.dll /r:System.Drawing.dll /r:System.Windows.Forms.dll (Join-Path $repo 'launcher\Launcher.cs') (Join-Path $repo 'tests\FurtherSwitchTests.cs')
    if ($LASTEXITCODE -ne 0) { throw 'Switch tests did not compile.' }
    & $out
    if ($LASTEXITCODE -ne 0) { throw 'Switch tests failed.' }
} finally { Remove-Item $out -Force -ErrorAction SilentlyContinue }
