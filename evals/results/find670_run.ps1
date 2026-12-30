# FIND-670 driver: one benchmark invocation with ambient-load sampling.
# One invocation = one run, so the 3+3 interleave is a sequence of calls with
# alternating -Encrypted. The load before/after each run goes to find670_load.txt:
# §22.5 was inconclusive because the machine load was not recorded.
param(
    [Parameter(Mandatory = $true)]
    [ValidatePattern('^[PE][0-9]+$')]
    [string]$Tag,   # P1, E1, P2, E2, P3, E3
    [switch]$Encrypted
)
$ErrorActionPreference = "Stop"

function Sample-Load {
    $cpu = [math]::Round((Get-CimInstance Win32_PerfFormattedData_PerfOS_Processor |
            Where-Object Name -eq '_Total').PercentProcessorTime, 0)
    $foreign = @(Get-Process | Where-Object { $_.ProcessName -match 'cargo|rustc|nextest|clippy' }).Count
    $free = [math]::Round((Get-CimInstance Win32_OperatingSystem).FreePhysicalMemory / 1MB, 2)
    "cpu_pct=$cpu foreign_build_procs=$foreign free_gb=$free"
}

$outDir = "evals/results"
$env:ENCRYPTED_P99_SCALE = "25000"
$env:ENCRYPTED_P99_RUNS  = "1"
$env:ENCRYPTED_P99_PROBE = "1"
$env:ENCRYPTED_P99_OUT   = Join-Path $outDir "find670_$Tag.results.txt"
$log = Join-Path $outDir "find670_$Tag.log.txt"

$before = Sample-Load
$cargoArgs = @("bench", "-p", "vantadb", "--bench", "encrypted_p99", "-j", "2")
if ($Encrypted) { $cargoArgs += @("--features", "encryption") }

$sw = [System.Diagnostics.Stopwatch]::StartNew()
& cargo @cargoArgs 2>&1 | Tee-Object -FilePath $log
$exit = $LASTEXITCODE
$sw.Stop()
$after = Sample-Load

$line = "==== $Tag encrypted=$($Encrypted.IsPresent) exit=$exit wall_s=$([math]::Round($sw.Elapsed.TotalSeconds,1)) BEFORE $before AFTER $after"
$line | Add-Content (Join-Path $outDir "find670_load.txt")
Write-Output $line
exit $exit
