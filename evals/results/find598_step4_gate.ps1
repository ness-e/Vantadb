# FIND-598 step 4 — the gate: plaintext vs encrypted(with mirror), ABBA, same source.
# Two binaries because the feature is a compile-time switch (step 3's protocol),
# one invocation = one run, pair order reversed in the second pair.
param(
    [string]$OutDir = "evals/results"
)
$ErrorActionPreference = "Stop"
Set-Location "C:\Users\Eros\VantaDB Proyect\VantaDB"

$env:ENCRYPTED_P99_SCALE = "25000"
$env:ENCRYPTED_P99_RUNS = "1"
$env:ENCRYPTED_P99_WARMUP = "1"
$env:ENCRYPTED_P99_PROBE = "1"
$env:VANTADB_ENCRYPTED_MIRROR = "1"

function Get-Exe([bool]$encrypted) {
    if ($encrypted) {
        $b = & cargo bench -p vantadb --bench encrypted_p99 --features encryption --no-run -j 2 2>&1
    } else {
        $b = & cargo bench -p vantadb --bench encrypted_p99 --no-run -j 2 2>&1
    }
    $m = ($b | Select-String -Pattern "Executable benches\\encrypted_p99\.rs \((.*)\)")
    if (-not $m) { throw "build failed: $($b | Select-Object -Last 5)" }
    return $m.Matches[0].Groups[1].Value
}

$exePlain = Get-Exe $false
$exeEnc = Get-Exe $true
Write-Host "PLAINTEXT=$exePlain"
Write-Host "ENCRYPTED=$exeEnc"

function Measure-Rss($proc) {
    $max = 0L
    while (-not $proc.HasExited) {
        try { $proc.Refresh(); if ($proc.WorkingSet64 -gt $max) { $max = $proc.WorkingSet64 } } catch { }
        Start-Sleep -Milliseconds 300
    }
    return [math]::Round($max / 1MB, 1)
}

$plan = @(
    @{ pair = 1; side = "plaintext"; exe = $exePlain },
    @{ pair = 1; side = "encrypted_mirror"; exe = $exeEnc },
    @{ pair = 2; side = "encrypted_mirror"; exe = $exeEnc },
    @{ pair = 2; side = "plaintext"; exe = $exePlain }
)

$i = 0
foreach ($step in $plan) {
    $i++
    $out = Join-Path $OutDir ("find598_step4_gate_pair{0}_{1}_{2}.txt" -f $step.pair, $step.side, $i)
    $env:ENCRYPTED_P99_OUT = $out
    $load = (Get-CimInstance Win32_Processor | Measure-Object -Property LoadPercentage -Average).Average
    Write-Host ("GATE RUN {0}/4 pair={1} side={2} load_before={3}%" -f $i, $step.pair, $step.side, $load)
    $sw = [Diagnostics.Stopwatch]::StartNew()
    $p = Start-Process -FilePath $step.exe -ArgumentList "--bench" -NoNewWindow -PassThru `
        -RedirectStandardOutput ($out + ".stdout") -RedirectStandardError ($out + ".stderr")
    $rss = Measure-Rss $p
    $p.WaitForExit()
    $sw.Stop()
    $load2 = (Get-CimInstance Win32_Processor | Measure-Object -Property LoadPercentage -Average).Average
    Add-Content $out ("encrypted_p99 RUNMETA pair={0} side={1} wall_s={2} load_before_pct={3} load_after_pct={4} peak_rss_mb={5}" -f `
            $step.pair, $step.side, [math]::Round($sw.Elapsed.TotalSeconds, 1), $load, $load2, $rss)
    Write-Host ("  -> {0}s  peak_rss={1} MB  load_after={2}%" -f [math]::Round($sw.Elapsed.TotalSeconds, 1), $rss, $load2)
}
Write-Host "DONE"
