#requires -Version 5.1
# SPDX-License-Identifier: GPL-3.0-or-later
$ErrorActionPreference = 'Stop'
$scripts = Split-Path -Parent $PSScriptRoot
. (Join-Path $scripts 'pgo.ps1')

function Confirm-IdentityResult($Saved, [string]$Mode, [bool]$Expected) {
    $accepted = $true
    try { Assert-PgoIdentity $Saved 'source' 'rustc' 'target' $Mode }
    catch {
        if ($_.Exception.Message -notlike 'Training identity mismatch.*') { throw }
        $accepted = $false
    }
    if ($accepted -ne $Expected) { throw "Unexpected profile acceptance for $Mode" }
}
$valid = @{schema=2;shaderMode='verified-stock';commit='source';compiler='rustc';target='target';runtimeFlags='x86-64-v3/fat/1'}
Confirm-IdentityResult $valid 'verified-stock' $true
Confirm-IdentityResult $valid 'compiled' $false
foreach ($name in @('schema','shaderMode','commit','compiler','target','runtimeFlags')) {
    $bad = $valid.Clone()
    $bad[$name] = 'changed'
    Confirm-IdentityResult $bad 'verified-stock' $false
}
$legacy = $valid.Clone()
$legacy.schema = 1
$legacy.Remove('shaderMode')
Confirm-IdentityResult $legacy 'compiled' $true
Confirm-IdentityResult $legacy 'verified-stock' $false

# These contradictions must stop before calling compilers or changing output.
foreach ($mode in @('Generate','Use')) {
    foreach ($badSwitch in @('AllowDirty','SkipBuild','WithLinux','TargetDir')) {
        $options = @{UseVerifiedStockShaders=$true;PgoMode=$mode}
        $options[$badSwitch] = if ($badSwitch -eq 'TargetDir') { 'shared-output' } else { $true }
        try {
            & (Join-Path $scripts 'build-release.ps1') @options
            throw "PGO guard accepted $badSwitch"
        } catch {
            if ($_.Exception.Message -notlike 'PGO requires a clean checkout*') { throw }
        }
    }
}
Write-Host 'PGO training identity and packaging guards passed.'
