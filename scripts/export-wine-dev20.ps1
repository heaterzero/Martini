#requires -Version 5.1
# Copy the verified portable package without altering its bytes or internal filenames.
[CmdletBinding()]
param([string]$Dist = (Join-Path (Split-Path -Parent $PSScriptRoot) 'dist'))

$ErrorActionPreference = 'Stop'
$source = Join-Path $Dist 'vodka-win64.zip'
$sums = Join-Path $Dist 'SHA256SUMS.txt'
$entries = @(Get-Content -LiteralPath $sums | Where-Object { $_ -match '^[a-fA-F0-9]{64}\s+\*?vodka-win64\.zip$' })
if ($entries.Count -ne 1) { throw 'Expected one verified Windows package checksum.' }
$expected = $entries[0].Substring(0,64).ToLowerInvariant()
$actual = (Get-FileHash -LiteralPath $source -Algorithm SHA256).Hash.ToLowerInvariant()
if ($actual -cne $expected) { throw 'Source ZIP checksum mismatch.' }
$name = 'Wine-0.7.3-Dev20.2-Windows-x64.zip'
$destination = Join-Path $Dist $name
Copy-Item -LiteralPath $source -Destination $destination -Force
$copied = (Get-FileHash -LiteralPath $destination -Algorithm SHA256).Hash.ToLowerInvariant()
if ($copied -cne $expected) { throw 'Wine ZIP checksum mismatch.' }
Set-Content -LiteralPath (Join-Path $Dist 'Wine-Dev20.2-SHA256SUMS.txt') -Value "$copied  $name" -Encoding ascii
Write-Host "Verified $destination"
