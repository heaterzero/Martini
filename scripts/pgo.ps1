# SPDX-License-Identifier: GPL-3.0-or-later
# Internal helper for build-release.ps1. Windows PowerShell 5.1 compatible.
function Invoke-PgoNative([string]$Program, [string[]]$Arguments) {
    $ErrorActionPreference = 'Continue'
    $global:LASTEXITCODE = $null
    $output = & $Program @Arguments
    if ($LASTEXITCODE -ne 0 -or $null -eq $LASTEXITCODE) { throw "PGO command failed: $Program $($Arguments -join ' ')" }
    return $output
}

function Assert-PgoPlainDirectory([string]$Path) {
    $item = Get-Item -LiteralPath $Path -Force
    if (-not $item.PSIsContainer -or ($item.Attributes -band [IO.FileAttributes]::ReparsePoint)) {
        throw "PGO requires an ordinary directory: $Path"
    }
}

# Schema 1 predates verified pack support. It can identify compiled shaders only.
function Assert-PgoIdentity($Saved, [string]$Commit, [string]$Compiler, [string]$Triple, [string]$ShaderMode) {
    $source = if ($Saved.schema -eq 1) { 'compiled' } elseif ($Saved.schema -eq 2) { $Saved.shaderMode } else { $null }
    if ($ShaderMode -cnotin @('compiled','verified-stock') -or $source -cne $ShaderMode -or
        $Saved.commit -cne $Commit -or $Saved.compiler -cne $Compiler -or
        $Saved.target -cne $Triple -or $Saved.runtimeFlags -cne 'x86-64-v3/fat/1') {
        throw 'Training identity mismatch. Use the same clean commit, compiler, target, flags and shader source.'
    }
}

function Initialize-Pgo([string]$Repo, [string]$Commit, [string]$Triple, [string]$Mode, [string]$Session, [string]$ShaderMode = 'compiled') {
    if ($Session -notmatch '^[A-Za-z0-9][A-Za-z0-9_-]{0,63}$' -or $Session -match '^(CON|PRN|AUX|NUL|COM[1-9]|LPT[1-9])$') { throw 'Invalid PGO session name.' }
    Push-Location -LiteralPath $Repo
    try {
        $rustc = (Get-Command rustc -CommandType Application | Select-Object -First 1).Source
        $compiler = (Invoke-PgoNative $rustc @('-vV')) -join "`n"
        $sysroot = (Invoke-PgoNative $rustc @('--print', 'sysroot') | Select-Object -First 1).Trim()
        $hostTriple = [regex]::Match($compiler, '(?m)^host: ([^\r\n]+)').Groups[1].Value.Trim()
        if (-not $hostTriple) { throw 'Could not identify rustc host.' }
        $profdata = Join-Path $sysroot "lib\rustlib\$hostTriple\bin\llvm-profdata.exe"
        if (-not (Test-Path -LiteralPath $profdata -PathType Leaf)) {
            throw 'Install the matching LLVM tools: rustup component add llvm-tools-preview (from the Source folder).'
        }
        $null = Invoke-PgoNative $profdata @('--version')
    } finally { Pop-Location }
    $target = Join-Path $Repo 'target'
    $base = Join-Path $target 'pgo'
    $root = Join-Path $base $Session
    $raw = Join-Path $root 'raw'
    $manifest = Join-Path $root 'training.json'
    foreach ($dir in @($target, $base)) {
        if (-not (Test-Path -LiteralPath $dir)) { New-Item -ItemType Directory -Path $dir | Out-Null }
        Assert-PgoPlainDirectory $dir
    }
    $profile = $null
    if ($Mode -eq 'Generate') {
        if (Test-Path -LiteralPath $root) { throw "Training session already exists: $root. Choose a new -PgoSession; no files were deleted." }
        New-Item -ItemType Directory -Path $raw -Force | Out-Null
        $flags = @("-Cprofile-generate=$raw", '--cfg=wine_pgo_training')
    } elseif ($Mode -eq 'Use') {
        Assert-PgoPlainDirectory $root
        Assert-PgoPlainDirectory $raw
        $item = Get-Item -LiteralPath $manifest -Force
        if ($item.PSIsContainer -or ($item.Attributes -band [IO.FileAttributes]::ReparsePoint)) { throw 'Invalid training manifest.' }
        $saved = Get-Content -LiteralPath $manifest -Raw | ConvertFrom-Json
        Assert-PgoIdentity $saved $Commit $compiler $Triple $ShaderMode
        $files = @(Get-ChildItem -LiteralPath $raw -Force)
        if ($files.Count -eq 0 -or @($files | Where-Object { $_.PSIsContainer -or ($_.Attributes -band [IO.FileAttributes]::ReparsePoint) -or $_.Extension -ne '.profraw' -or $_.Length -eq 0 }).Count) {
            throw 'The raw folder must contain only nonempty .profraw files from completed training sessions. Close the game first.'
        }
        # Use a uniquely named merged file so a failed merge or a changed
        # training set cannot silently reuse old optimization data.
        $profile = Join-Path $root ('merged-' + [guid]::NewGuid().ToString('N') + '.profdata')
        $null = Invoke-PgoNative $profdata @('merge', '-o', $profile, $raw)
        if (-not (Test-Path -LiteralPath $profile -PathType Leaf) -or (Get-Item -LiteralPath $profile).Length -eq 0) { throw 'LLVM did not create a usable profile.' }
        $flags = @("-Cprofile-use=$profile")
    } else { throw 'Expected Generate or Use.' }
    return @{ Mode = $Mode; ShaderMode = $ShaderMode; Root = $root; Raw = $raw; Manifest = $manifest; Compiler = $compiler; Flags = $flags; Profile = $profile }
}

function Complete-Pgo($Pgo, [string]$Commit, [string]$Triple, [string]$BuildId, [string]$Release) {
    if ($Pgo.Mode -eq 'Generate') {
        # Write the receipt last, after normal release identity/ZIP checks.
        [ordered]@{schema=2;shaderMode=$Pgo.ShaderMode;commit=$Commit;compiler=$Pgo.Compiler;target=$Triple;runtimeFlags='x86-64-v3/fat/1';buildId=$BuildId} |
            ConvertTo-Json | Set-Content -LiteralPath $Pgo.Manifest -Encoding UTF8
        Write-Host "Training build: $Release"
        Write-Host "Profile destination: $($Pgo.Raw)"
        Write-Host 'Use a copied save and a separate portable installation. Close through the game window; do not kill the process.'
    } else {
        $receipt = Join-Path $Pgo.Root ('optimized-' + $BuildId + '.json')
        [ordered]@{schema=2;shaderMode=$Pgo.ShaderMode;commit=$Commit;compiler=$Pgo.Compiler;target=$Triple;buildId=$BuildId;profileSha256=(Get-FileHash -LiteralPath $Pgo.Profile -Algorithm SHA256).Hash;profile=$Pgo.Profile} |
            ConvertTo-Json | Set-Content -LiteralPath $receipt -Encoding UTF8
        Write-Host "PGO candidate: $Release (benchmark against Normal; no gain is guaranteed)."
    }
}
