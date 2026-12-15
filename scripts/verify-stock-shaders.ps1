#requires -Version 5.1
# Validate the exact stock replacement pack. Never writes to source or caches.
[CmdletBinding()]
param([string]$Root = (Join-Path $PSScriptRoot '..'))
$ErrorActionPreference = 'Stop'
$Root = (Get-Item -LiteralPath $Root).FullName
$Pack = Join-Path $Root 'ci\verified-stock-shaders'
$ExpectedFingerprint = '0fa6e8f72eff21e413135767c7817a0e5c7a4218c5299b8c17e45dd4eca0fbd5'
$ExpectedShaderTree = '1f490dd148d450e44c67afd7406a0cc57228558f'
$ExpectedRetired = 'd4c94d34c3f5e67f16473f8b7e742d5a30879fdf'
function Assert-Normal($Item) {
    if ($Item.Attributes -band [IO.FileAttributes]::ReparsePoint) { throw "Linked path is not allowed: $($Item.FullName)" }
}
function Get-Names([string]$Directory) {
    $rootItem = Get-Item -LiteralPath $Directory
    Assert-Normal $rootItem
    if (-not $rootItem.PSIsContainer) { throw "Not a directory: $Directory" }
    foreach ($item in Get-ChildItem -LiteralPath $Directory -Force) {
        Assert-Normal $item
        if ($item.PSIsContainer) {
            if ($item.Name -cne 'nvidia-od') { throw "Unexpected shader-pack directory: $($item.Name)" }
            foreach ($child in Get-ChildItem -LiteralPath $item.FullName -Force) {
                Assert-Normal $child
                if ($child.PSIsContainer) { throw 'Unexpected nested shader-pack directory.' }
                'nvidia-od/' + $child.Name
            }
        } else { $item.Name }
    }
}
$tree = & git -C $Root rev-parse 'HEAD:shaders'
if ($LASTEXITCODE -ne 0 -or $tree -cne $ExpectedShaderTree) { throw 'Stock pack does not match this shader source tree.' }
$retired = & git -C $Root rev-parse 'HEAD:crates/larp-gpu/src/retired_shaders.rs'
if ($LASTEXITCODE -ne 0 -or $retired -cne $ExpectedRetired) { throw 'Stock pack does not match the retired shader policy.' }
& git -C $Root diff --quiet HEAD -- shaders crates/larp-gpu/src/retired_shaders.rs
if ($LASTEXITCODE -ne 0) { throw 'Shader source or retired shader policy has local changes.' }
$untracked = @(& git -C $Root ls-files --others --exclude-standard -- shaders)
if ($LASTEXITCODE -ne 0 -or $untracked.Count -ne 0) { throw 'Unexpected untracked shader sources.' }
[string[]]$names = @(Get-Names $Pack)
[Array]::Sort($names, [StringComparer]::Ordinal)
if ($names.Count -ne 182) { throw "Expected 182 stock replacements, got $($names.Count)." }
$stream = New-Object IO.MemoryStream
$sha = [Security.Cryptography.SHA256]::Create()
try {
    foreach ($name in $names) {
        if ($name -cnotmatch '^(?:nvidia-od/)?[0-9a-f]{16}\.(?:compute|pixel|vertex|mesh)\.(?:dxil|views|interface|cbvs|srvs|tsrvs|tuavs)$') {
            throw "Unexpected shader-pack filename: $name"
        }
        $file = Get-Item -LiteralPath (Join-Path $Pack $name)
        if ($file.Length -lt 1 -or $file.Length -gt 16777216) { throw "Invalid shader-pack file size: $name" }
        $bytes = [IO.File]::ReadAllBytes($file.FullName)
        $hash = $sha.ComputeHash($bytes)
        if (-not $name.EndsWith('.dxil', [StringComparison]::Ordinal)) {
            $source = Get-Item -LiteralPath (Join-Path $Root ("shaders/replace/" + $name))
            Assert-Normal $source
            $sourceHash = (Get-FileHash -LiteralPath $source.FullName -Algorithm SHA256).Hash
            $actual = [BitConverter]::ToString($hash).Replace('-', '')
            if ($sourceHash -cne $actual) { throw "Stock metadata differs from source: $name" }
        }
        $label = [Text.Encoding]::UTF8.GetBytes($name)
        $stream.Write($label, 0, $label.Length)
        $stream.WriteByte(0)
        $stream.Write($hash, 0, $hash.Length)
    }
    $fingerprint = [BitConverter]::ToString($sha.ComputeHash($stream.ToArray())).Replace('-', '').ToLowerInvariant()
    if ($fingerprint -cne $ExpectedFingerprint) { throw "Stock shader fingerprint mismatch: $fingerprint" }
} finally { $stream.Dispose(); $sha.Dispose() }
Write-Host "Verified 182 stock replacements: $fingerprint"
