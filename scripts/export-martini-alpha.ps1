#requires -Version 5.1
# Export the verified Windows portable archive under its public Martini name.
[CmdletBinding()]
param([string]$Dist = (Join-Path (Split-Path -Parent $PSScriptRoot) 'dist'))
$ErrorActionPreference = 'Stop'
$manifest = Join-Path (Split-Path -Parent $PSScriptRoot) 'launcher\package.json'
$version = (Get-Content -LiteralPath $manifest -Raw | ConvertFrom-Json).version
if ($version -cnotmatch '^\d+\.\d+\.\d+$') { throw 'Invalid Martini version.' }
$source = Join-Path $Dist 'vodka-win64.zip'
$entries = @(Get-Content -LiteralPath (Join-Path $Dist 'SHA256SUMS.txt') | Where-Object { $_ -match '^[a-fA-F0-9]{64}\s+\*?vodka-win64\.zip$' })
if ($entries.Count -ne 1) { throw 'Expected exactly one portable checksum.' }
$expected = $entries[0].Substring(0,64).ToLowerInvariant()
$actual = (Get-FileHash -LiteralPath $source -Algorithm SHA256).Hash.ToLowerInvariant()
if ($actual -cne $expected) { throw 'Portable package checksum mismatch.' }
$output = Join-Path $Dist 'martini-release'
New-Item -Path $output -ItemType Directory -Force | Out-Null
$name = "Martini-$version-Alpha-Windows-x64.zip"
$destination = Join-Path $output $name
# Keep legacy build-tree names for internal compatibility; publish only the
# Martini executable pair. Verify every uncompressed member against the input.
& python -B (Join-Path $PSScriptRoot 'rename-portable.py') $source $destination
if ($LASTEXITCODE -ne 0) { throw 'Martini executable export failed.' }
$copied = (Get-FileHash -LiteralPath $destination -Algorithm SHA256).Hash.ToLowerInvariant()
Set-Content -LiteralPath (Join-Path $output 'SHA256SUMS.txt') -Value "$copied  $name" -Encoding ascii
Write-Host "Verified $destination"
