# SPDX-License-Identifier: GPL-3.0-or-later
# External diagnostic prototype; does not modify the game, driver, or settings.
# Windows PowerShell 5.1. Review before running. No elevation or network required by design.
[CmdletBinding()]
param(
    [ValidateRange(5,3600)][int]$DurationSeconds = 300,
    [ValidateRange(1,10)][int]$IntervalSeconds = 2,
    [ValidateRange(0,2147483647)][int]$GameProcessId = 0,
    [string]$OutputDirectory = (Join-Path (Get-Location).Path 'Martini-Captures')
)
$ErrorActionPreference = 'Stop'
if ($env:OS -ne 'Windows_NT') { throw 'Windows is required.' }
if ($GameProcessId -eq 0) {
    $candidates = @(Get-Process -Name martini,vodka -ErrorAction SilentlyContinue)
    if ($candidates.Count -ne 1) { throw 'Start the game first, or specify -GameProcessId using Task Manager Details.' }
    $GameProcessId = $candidates[0].Id
}
$target = Get-Process -Id $GameProcessId
$start = $target.StartTime
$targetName = $target.ProcessName
$target.Dispose()
if ($targetName -notin @('martini','vodka')) { throw 'Select the runtime process (martini.exe or vodka.exe), not the launcher.' }
[void][IO.Directory]::CreateDirectory($OutputDirectory)
$session = [Guid]::NewGuid().ToString('N')
$file = Join-Path $OutputDirectory "martini-$session.jsonl"
$stream = [IO.File]::Open($file,[IO.FileMode]::CreateNew,[IO.FileAccess]::Write,[IO.FileShare]::Read)
$writer = New-Object IO.StreamWriter($stream, (New-Object Text.UTF8Encoding($false)))
$writer.AutoFlush = $true
$clock = [Diagnostics.Stopwatch]::StartNew()
$disabled = @{}
function Read-Counters {
    param([string]$Class,[string[]]$Fields,[string]$Filter)
    if ($disabled.ContainsKey($Class)) { return @{ available=$false; reason=$disabled[$Class]; rows=@() } }
    $begin = $clock.Elapsed.TotalMilliseconds
    try {
        $argsMap = @{ ClassName=$Class; Property=$Fields; ErrorAction='Stop'; OperationTimeoutSec=5 }
        if ($Filter) { $argsMap.Filter=$Filter }
        $rows = @(Get-CimInstance @argsMap | ForEach-Object {
            $row = [ordered]@{}
            foreach ($field in $Fields) { $row[$field] = $_.$field }
            $row
        })
        return @{ available=$true; rows=$rows; begin_ms=$begin; end_ms=$clock.Elapsed.TotalMilliseconds }
    } catch {
        # Don't export raw exception text (which can contain local names or paths).
        $disabled[$Class] = $_.Exception.GetType().Name
        return @{ available=$false; reason=$disabled[$Class]; rows=@(); begin_ms=$begin; end_ms=$clock.Elapsed.TotalMilliseconds }
    }
}
function Write-Record($record) { $writer.WriteLine((ConvertTo-Json -InputObject $record -Depth 8 -Compress)) }
$seq = 0
$reason = 'interrupted'
try {
    Write-Record ([ordered]@{type='manifest'; schema=1; session=$session; utc=[DateTime]::UtcNow.ToString('o'); pid=$GameProcessId; runtime=$targetName; interval_s=$IntervalSeconds; duration_s=$DurationSeconds; scope='external Windows performance counters'; stopwatch_frequency=[Diagnostics.Stopwatch]::Frequency; logical_cpus=[Environment]::ProcessorCount})
    Write-Host "Capturing to $file. Play normally. Ctrl+C stops capture; partial JSONL is usable."
    while ($clock.Elapsed.TotalSeconds -lt $DurationSeconds) {
        $sampleStart = $clock.Elapsed.TotalMilliseconds
        $p = Get-Process -Id $GameProcessId -ErrorAction SilentlyContinue
        if (!$p) { $reason='process_exited'; break }
        try {
            if ($p.StartTime -ne $start) { $reason='pid_reused'; break }
            $threads = @($p.Threads | ForEach-Object {
                try { @{ id=$_.Id; cpu_ms=$_.TotalProcessorTime.TotalMilliseconds; start_utc=$_.StartTime.ToUniversalTime().ToString('o') } }
                catch { @{ id=$_.Id; cpu_ms=$null; start_utc=$null } }
            })
            $proc = @{ cpu_ms=$p.TotalProcessorTime.TotalMilliseconds; working_set_bytes=$p.WorkingSet64; private_bytes=$p.PrivateMemorySize64; threads=$threads }
        } catch { $proc=@{ unavailable=$true; reason='process_sample_failed' } }
        finally { $p.Dispose() }
        $cpu = Read-Counters 'Win32_PerfFormattedData_PerfOS_Processor' @('Name','PercentProcessorTime','PercentPrivilegedTime')
        $ram = Read-Counters 'Win32_PerfFormattedData_PerfOS_Memory' @('AvailableMBytes','CommittedBytes','CommitLimit','PagesInputPersec','PageReadsPersec')
        $io = Read-Counters 'Win32_PerfFormattedData_PerfProc_Process' @('IDProcess','IOReadBytesPersec','IOWriteBytesPersec','IOReadOperationsPersec','IOWriteOperationsPersec') "IDProcess = $GameProcessId"
        $gpu = Read-Counters 'Win32_PerfFormattedData_GPUPerformanceCounters_GPUEngine' @('Name','UtilizationPercentage') "Name LIKE 'pid[_]$($GameProcessId)[_]%'"
        $vram = Read-Counters 'Win32_PerfFormattedData_GPUPerformanceCounters_GPUProcessMemory' @('Name','DedicatedUsage','SharedUsage') "Name LIKE 'pid[_]$($GameProcessId)[_]%'"
        $disk = Read-Counters 'Win32_PerfFormattedData_PerfDisk_PhysicalDisk' @('Name','DiskReadBytesPersec','DiskWriteBytesPersec','DiskReadsPersec','DiskWritesPersec','CurrentDiskQueueLength')
        $end = $clock.Elapsed.TotalMilliseconds
        Write-Record ([ordered]@{type='sample'; sequence=$seq; utc=[DateTime]::UtcNow.ToString('o'); begin_ms=$sampleStart; end_ms=$end; process=$proc; cpu=$cpu; ram=$ram; process_io=$io; gpu_engines=$gpu; gpu_process_memory=$vram; physical_disks=$disk})
        $seq++
        $sleepMs = [Math]::Max(0,[Math]::Min($IntervalSeconds*1000-($clock.Elapsed.TotalMilliseconds-$sampleStart),($DurationSeconds-$clock.Elapsed.TotalSeconds)*1000))
        if ($sleepMs -gt 0) { Start-Sleep -Milliseconds ([int]$sleepMs) }
    }
    if ($reason -eq 'interrupted') { $reason='duration_elapsed' }
} finally {
    try { Write-Record @{type='end'; reason=$reason; samples=$seq; elapsed_ms=$clock.Elapsed.TotalMilliseconds} }
    finally { $writer.Dispose() }
    Write-Host "Capture file: $file"
}
