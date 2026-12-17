#requires -Version 5.1
# SPDX-License-Identifier: GPL-3.0-or-later
# Guided, isolated training; never modifies the normal portable installation.
[CmdletBinding()]
param(
    [Parameter(Mandatory=$true)][ValidateSet('Prepare','Train','Optimize')][string]$Phase,
    [switch]$UseVerifiedStockShaders,
    [ValidatePattern('^[A-Za-z0-9][A-Za-z0-9_-]{0,63}$')][string]$Session = 'city'
)
$ErrorActionPreference = 'Stop'
if ($Session -match '^(CON|PRN|AUX|NUL|COM[1-9]|LPT[1-9])$') { throw 'Invalid session name.' }
$repo = (Get-Item -LiteralPath (Join-Path $PSScriptRoot '..')).FullName
$kit = Split-Path -Parent $repo
$training = Join-Path $kit "PGO-Training-$Session"
$raw = Join-Path $repo "target\pgo\$Session\raw"
$receipt = Join-Path $repo "target\pgo\$Session\training.json"
$marker = Join-Path $training 'vodka-portable.txt'
$launcher = Join-Path $training 'vodka-launcher.exe'
$builder = Join-Path $PSScriptRoot 'build-release.ps1'
Push-Location -LiteralPath $repo
try {
    if ($Phase -eq 'Prepare') {
        if (Test-Path -LiteralPath $training) { throw "Training directory already exists: $training. Choose a new session." }
        & $builder -SkipInstaller -PgoMode Generate -PgoSession $Session -UseVerifiedStockShaders:$UseVerifiedStockShaders
        $zip = Join-Path $repo "dist\pgo-generate-$Session\vodka-win64.zip"
        if (!(Test-Path -LiteralPath $zip -PathType Leaf)) { throw 'Training archive missing.' }
        New-Item -ItemType Directory -Path $training | Out-Null
        Expand-Archive -LiteralPath $zip -DestinationPath $training
        if (!(Test-Path -LiteralPath $launcher -PathType Leaf)) { throw 'Training launcher missing.' }
        New-Item -ItemType File -Path $marker | Out-Null
        foreach ($name in @('data','cache')) { New-Item -ItemType Directory -Path (Join-Path $training $name) | Out-Null }
        # Bind the training copy to its exact executable and receipt.
        [ordered]@{schema=1;session=$Session;receipt=(Get-FileHash -LiteralPath $receipt -Algorithm SHA256).Hash;launcher=(Get-FileHash -LiteralPath $launcher -Algorithm SHA256).Hash;runtime=(Get-FileHash -LiteralPath (Join-Path $training 'vodka.exe') -Algorithm SHA256).Hash} |
            ConvertTo-Json | Set-Content -LiteralPath (Join-Path $training 'wine-training.json') -Encoding UTF8
        Write-Host "Training copy prepared: $training"
        Write-Host 'Run Train, configure a copied test save and separate data/cache paths; do not use your original installation.'
    } else {
        foreach ($dir in @($training,$raw)) {
            $item=Get-Item -LiteralPath $dir -Force
            if (!$item.PSIsContainer -or ($item.Attributes -band [IO.FileAttributes]::ReparsePoint)) { throw "Not an ordinary training directory: $dir" }
        }
        if (!(Test-Path -LiteralPath $marker -PathType Leaf)) { throw 'Portable marker missing.' }
        $identity=Get-Content -LiteralPath (Join-Path $training 'wine-training.json') -Raw | ConvertFrom-Json
        if ($identity.schema -ne 1 -or $identity.session -cne $Session -or
            $identity.receipt -cne (Get-FileHash -LiteralPath $receipt -Algorithm SHA256).Hash -or
            $identity.launcher -cne (Get-FileHash -LiteralPath $launcher -Algorithm SHA256).Hash -or
            $identity.runtime -cne (Get-FileHash -LiteralPath (Join-Path $training 'vodka.exe') -Algorithm SHA256).Hash) { throw 'Training identity mismatch.' }
        if (Get-Process -Name 'vodka','vodka-launcher' -ErrorAction SilentlyContinue) { throw 'Close all Wine/VODKA game and launcher processes first.' }
        if ($Phase -eq 'Train') {
            Write-Host 'Play representative city, highway, nighttime and interior scenes; then close the game and launcher normally. No benchmark claims from the instrumented build.'
            $runId = [guid]::NewGuid().ToString('N')
            $old=$env:LLVM_PROFILE_FILE
            try {
                $env:LLVM_PROFILE_FILE=Join-Path $raw ($runId+'-%m-%p.profraw')
                $process = Start-Process -FilePath $launcher -WorkingDirectory $training -Wait -PassThru
                if ($process.ExitCode -ne 0) { throw 'Training launcher failed. Inspect the runtime log before retrying.' }
            } finally { if ($null -eq $old) { Remove-Item Env:LLVM_PROFILE_FILE -ErrorAction SilentlyContinue } else { $env:LLVM_PROFILE_FILE=$old } }
            $new=@(Get-ChildItem -LiteralPath $raw -File -Filter "$runId-*.profraw" | Where-Object { $_.Length -gt 0 -and !($_.Attributes -band [IO.FileAttributes]::ReparsePoint) })
            if ($new.Count -eq 0) { throw 'No new nonempty profile. Inspect the runtime log; do not optimize this session yet.' }
            Write-Host "$($new.Count) new profile files. Verify a clean game exit and the final profile-write log before Optimize."
        } else {
            Write-Host 'Only use completed profiles from normal exits. Raw files alone do not prove valid training.'
            if ((Read-Host 'Have you verified clean exits and successful final profile writes? Type YES') -cne 'YES') { throw 'Optimization cancelled; no files changed.' }
            & $builder -SkipInstaller -PgoMode Use -PgoSession $Session -UseVerifiedStockShaders:$UseVerifiedStockShaders
            Write-Host "Candidate archive: $repo\dist\pgo-use-$Session\vodka-win64.zip"
            Write-Host 'Extract separately and benchmark against the normal build at matched settings. Do not overwrite the normal executable.'
        }
    }
} finally { Pop-Location }
