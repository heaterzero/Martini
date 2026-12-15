#requires -Version 5.1
# Verify the two staged executables belong to the same build of this source.
# Never launches executables or modifies the destination.
[CmdletBinding()]
param(
    [Parameter(Mandatory=$true)][string]$Root,
    [Parameter(Mandatory=$true)][ValidatePattern('^[0-9a-f]{40}$')][string]$ExpectedCommit,
    [switch]$RequireMartiniNames
)
$ErrorActionPreference = 'Stop'
try {
    $folder = (Get-Item -LiteralPath $Root -ErrorAction Stop)
    if (-not $folder.PSIsContainer -or ($folder.Attributes -band [IO.FileAttributes]::ReparsePoint)) { throw 'Invalid portable root.' }
    $marker = Get-Item -LiteralPath (Join-Path $folder.FullName 'vodka-portable.txt')
    if ($marker.PSIsContainer -or ($marker.Attributes -band [IO.FileAttributes]::ReparsePoint)) { throw 'Invalid portable marker.' }
    $expected = $ExpectedCommit.Substring(0,12)
    $builds = @()
    $names = if ($RequireMartiniNames) { @('martini.exe','martini-launcher.exe') } else { @('vodka.exe','vodka-launcher.exe') }
    if ($RequireMartiniNames) {
        foreach ($old in @('vodka.exe','vodka-launcher.exe','larp.exe','larp-launcher.exe')) {
            if (Test-Path -LiteralPath (Join-Path $folder.FullName $old)) { throw "Legacy executable remains in Martini package: $old" }
        }
    }
    foreach ($name in $names) {
        $file = Get-Item -LiteralPath (Join-Path $folder.FullName $name)
        if ($file.PSIsContainer -or ($file.Attributes -band [IO.FileAttributes]::ReparsePoint) -or $file.Length -le 0 -or $file.Length -gt 512MB) { throw "Invalid $name." }
        $text = [Text.Encoding]::GetEncoding(28591).GetString([IO.File]::ReadAllBytes($file.FullName))
        $ids = @([regex]::Matches($text,'VODKA-BUILD-ID:([0-9a-f]{12}-\d{14});') | ForEach-Object { $_.Groups[1].Value } | Select-Object -Unique)
        if ($ids.Count -ne 1 -or -not $ids[0].StartsWith($expected + '-',[StringComparison]::Ordinal)) { throw "$name is stale or from another source commit." }
        $builds += $ids[0]
    }
    if ($builds[0] -cne $builds[1]) { throw 'Mixed core and launcher build IDs.' }
    Write-Host "Verified portable executable build ID: $($builds[0])"
    exit 0
} catch {
    Write-Error -ErrorAction Continue $_
    exit 1
}
