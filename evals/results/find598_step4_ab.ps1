# FIND-598 step 4 — interleaved A/B of the plaintext mirror, one binary.
# Only the environment changes between the two sides (VANTADB_ENCRYPTED_MIRROR).
param(
    [string]$OutDir = "evals/results"
)
$ErrorActionPreference = "Stop"
Set-Location "C:\Users\Eros\VantaDB Proyect\VantaDB"

$env:ENCRYPTED_P99_SCALE = "25000"
$env:ENCRYPTED_P99_RUNS = "1"
$env:ENCRYPTED_P99_WARMUP = "1"
$env:ENCRYPTED_P99_PROBE = "1"

# Build once: both sides run the SAME executable.
$build = & cargo bench -p vantadb --bench encrypted_p99 --features encryption --no-run -j 2 2>&1
$exe = ($build | Select-String -Pattern "Executable benches\\encrypted_p99\.rs \((.*)\)").Matches[0].Groups[1].Value
if (-not (Test-Path $exe)) { throw "bench executable not found: $exe" }
Write-Host "EXE=$exe"

function Measure-Rss($proc) {
    $max = 0L
    while (-not $proc.HasExited) {
        try {
            $proc.Refresh()
            if ($proc.WorkingSet64 -gt $max) { $max = $proc.WorkingSet64 }
        } catch { }
        Start-Sleep -Milliseconds 300
    }
    return [math]::Round($max / 1MB, 1)
}

# ABBA-ish: pair 1 (off,on), pair 2 (on,off), pair 3 (off,on).
$plan = @(
    @{ pair = 1; side = "before_mirror_off"; flag = "0" },
    @{ pair = 1; side = "after_mirror_on";   flag = "1" },
    @{ pair = 2; side = "after_mirror_on";   flag = "1" },
    @{ pair = 2; side = "before_mirror_off"; flag = "0" },
    @{ pair = 3; side = "before_mirror_off"; flag = "0" },
    @{ pair = 3; side = "after_mirror_on";   flag = "1" }
)

$i = 0
foreach ($step in $plan) {
    $i++
    $env:VANTADB_ENCRYPTED_MIRROR = $step.flag
    $out = Join-Path $OutDir ("find598_step4_pair{0}_{1}_{2}.txt" -f $step.pair, $step.side, $i)
    $env:ENCRYPTED_P99_OUT = $out
    $load = (Get-CimInstance Win32_Processor | Measure-Object -Property LoadPercentage -Average).Average
    Write-Host ("RUN {0}/6 pair={1} side={2} load_before={3}%" -f $i, $step.pair, $step.side, $load)
    $sw = [Diagnostics.Stopwatch]::StartNew()
    $p = Start-Process -FilePath $exe -ArgumentList "--bench" -NoNewWindow -PassThru `
        -RedirectStandardOutput ($out + ".stdout") -RedirectStandardError ($out + ".stderr")
    $rss = Measure-Rss $p
    $p.WaitForExit()
    $sw.Stop()
    $load2 = (Get-CimInstance Win32_Processor | Measure-Object -Property LoadPercentage -Average).Average
    Add-Content $out ("encrypted_p99 RUNMETA pair={0} side={1} mirror={2} wall_s={3} load_before_pct={4} load_after_pct={5} peak_rss_mb={6}" -f `
            $step.pair, $step.side, $step.flag, [math]::Round($sw.Elapsed.TotalSeconds, 1), $load, $load2, $rss)
    Write-Host ("  -> {0}s  peak_rss={1} MB  load_after={2}%" -f [math]::Round($sw.Elapsed.TotalSeconds, 1), $rss, $load2)
}
Write-Host "DONE"
