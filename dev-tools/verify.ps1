# HARD-02 (decisión owner (c) 2026-09-27): el reporte+budget de coverage YA NO corre en
# el fast gate local por defecto — vive en el nightly (nightly.yml job `coverage-budget`,
# script dev-tools/coverage-budget.ps1). On-demand local: `pwsh dev-tools/verify.ps1 -IncludeCoverage`.
# CI canónico ADR-018 (root crate ≥80%, ci-rust.yml) intacto.
# FIND-760: -Skip <id>[,<id>...] — granular, same idiom as the pre-push `SKIP=<gate>`
# env var (and as pre-commit's native SKIP). A skipped step NAMES itself and the run
# summary repeats it: a silent skip is a disguised red. It is additive: callers that
# pass nothing get the exact same ten steps as before.
# 2026-11-30 (owner decision): the `downstream` step runs whenever the range carries
# `src/**` — the pre-push hook passes -IncludeDownstream/-NoDownstream from what it
# measured, and a standalone run falls back to the pending work vs HEAD. See the
# block above `$consumers` for the cost measured on this machine and why the
# consumer selection is not merged into the core nextest selector.
# FIND-938 (2026-12-01): -ScopeTip <sha> = the commit this push CARRIES. The Rust
# steps compile the WORKING TREE (a crate compiles as one unit, so check/clippy/
# nextest cannot be scoped to a file the way fmt-range.ps1 scopes fmt). With
# -ScopeTip the test failures are CLASSIFIED against that tip: a failure living in
# a file whose working-tree content differs from the tip was compiled from code
# that does not travel, so it is not a verdict on the push. Without it (a
# standalone run) nothing is classified and every red blocks, exactly as before.
#
# Me quedó medido así (2026-12-01): un push de 7 commits ajenos al carril de
# FIND-935 fue bloqueado por `3094 tests run: 3092 passed, 2 failed`, y los dos
# fallos estaban en `src/storage/engine/tests/find935_co_access.rs`, un fichero
# SIN COMMITEAR que el rango no contenía. La única salida que el hook ofrecía era
# `SKIP=nextest`, que apaga el gate de tests completo: un gate sin salida fina
# termina siendo "gate que se apaga a mano".
#
# Alternativa descartada (y su porqué): construir el rango en un worktree aislado
# (`git worktree add <sha>`) y medir AHÍ. Es la semántica exacta, pero cargo
# recompila por ruta de paquete, así que un tree nuevo es un build completo; el
# pre-push ya gasta ~40 min cuando el rango toca Rust. El clasificador compra la
# misma decisión sobre rojos con git + el junit que la corrida ya escribe.
param([switch]$IncludeCoverage, [switch]$IncludeDownstream, [switch]$NoDownstream, [string[]]$Skip, [string]$ScopeTip = "", [switch]$ScopeSelfTest)

$ErrorActionPreference = "Stop"
$ProjectRoot = Split-Path -Parent $PSScriptRoot
Set-Location $ProjectRoot

# The audit profile writes a junit report ([profile.audit.junit] in .config/nextest.toml);
# its `name` is the test's module path, i.e. the file it lives in. Both the core nextest
# step (FIND-938) and the downstream consumers (FIND-941) judge reds against it, and each
# use checks freshness (a stale report must never decide a verdict).
$cargoTargetDir = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { "target" }
if (-not [IO.Path]::IsPathRooted($cargoTargetDir)) { $cargoTargetDir = Join-Path $ProjectRoot $cargoTargetDir }
$junitPath = Join-Path $cargoTargetDir "nextest/audit/junit.xml"

# ── FIND-938: ¿un rojo del gate Rust es veredicto sobre lo que VIAJA? ────────
# The classifier answers one question per failure: was the file this test lives
# in compiled from content the push carries? It is FAIL-CLOSED by construction —
# every "I cannot tell" ends in BLOCK:
#   no -ScopeTip (standalone), no fresh junit report, Cargo.toml/Cargo.lock in
#   drift (a different build config invalidates every attribution), a test name
#   that maps to no file, or a file that travels  ->  blocks, as before.
# When it does downgrade a red it NAMES it (test, file, why) and counts the step
# as SKIPPED, so the run reports PARTIAL — a downgraded red is never silent.
#
# Ceiling, declared rather than hidden: attribution is per test FILE. Foreign WIP
# in a PARENT module (`src/storage/engine/tests/mod.rs` adding `mod other;`, or
# `src/x/mod.rs`) can break a test whose own file is clean; that red still blocks,
# because the only cheap proof that a clean file is innocent is the isolated
# worktree above. Upgrade path: run nextest there when a clean-file red appears.
function Resolve-TestSourceFile {
    param([string]$TestName, [string]$Root = $ProjectRoot)
    # nextest's test name IS the Rust module path — junit says it verbatim:
    # classname="vantadb" name="storage::engine::tests::find935_co_access::find935_get_many_200_ids".
    # Strip trailing segments until a file exists; DEEPEST first, so a specific
    # module wins over its parent (`engine/tests/basic.rs` over `engine.rs`).
    $segs = @($TestName -split '::' | Where-Object { $_ })
    for ($k = $segs.Count; $k -ge 1; $k--) {
        $rel = ($segs[0..($k - 1)] -join '/')
        foreach ($cand in @("src/$rel.rs", "src/$rel/mod.rs", "tests/$rel.rs", "tests/$rel/mod.rs", "benches/$rel.rs", "examples/$rel.rs")) {
            if (Test-Path -LiteralPath (Join-Path $Root $cand)) { return $cand }
        }
    }
    return $null
}

function Get-TreeDrift {
    param([string]$Tip, [string]$Root = $ProjectRoot)
    # What differs between the WORKING TREE and the tip: the compiled content of
    # these files is not what travels. `git diff <tip>` compares the working tree
    # to the commit, which is exactly the question being asked.
    Push-Location $Root
    try {
        $tracked = @(& git diff --name-only $Tip 2>$null)
        $untracked = @(& git ls-files --others --exclude-standard 2>$null)
    } finally { Pop-Location }
    $rs = @{}; $manifest = @()
    foreach ($f in ($untracked + $tracked)) {
        if (-not $f) { continue }
        $p = "$f".Trim() -replace '\\', '/'
        if ($p -match '(^|/)Cargo\.(toml|lock)$') { if ($manifest -notcontains $p) { $manifest += $p }; continue }
        if ($p -like '*.rs' -and -not $rs.ContainsKey($p)) {
            $rs[$p] = if (@($untracked | Where-Object { "$_".Trim() -replace '\\', '/' }) -contains $p) { 'untracked' } else { 'modified' }
        }
    }
    return [pscustomobject]@{ Rust = $rs; Manifest = $manifest }
}

function Get-ErrorLocations {
    param([string[]]$Output)
    # cargo prints `  --> path:line:col` under a diagnostic: the path is what says
    # whether the thing that did not compile is something this push carries.
    $locs = @()
    foreach ($line in $Output) {
        if ("$line" -match '^\s*-->\s+([^:]+):\d+') { $locs += ($Matches[1].Trim() -replace '\\', '/') }
    }
    return $locs
}

function Classify-DiagnosticLocations {
    param([string[]]$Output, $Drift)
    # FIND-941: the `  --> path:line:col` lines under a diagnostic are the per-FILE
    # answer to "is this red about content this push carries?". ONE copy of the rule,
    # shared by the core nextest verdict (:154) and the downstream consumers, so the
    # two cannot judge the same evidence differently:
    #   $Drift map, file differs from the tip -> foreign (named SKIP, not a verdict)
    #   file travels, or maps to nothing      -> blocking (fail closed)
    #   no drift (standalone / manifest)      -> every location blocks, exactly as
    #                                           the test-name classifier behaves.
    $foreign = @(); $blocking = @()
    foreach ($loc in @(Get-ErrorLocations -Output $Output | Select-Object -Unique)) {
        if ($Drift -and $Drift.Rust.ContainsKey($loc)) {
            $foreign += [pscustomobject]@{ Test = "(tree does not compile) $loc"; File = $loc; Why = $Drift.Rust[$loc] }
        } else {
            $blocking += [pscustomobject]@{ Test = "(tree does not compile) $loc"; File = $loc; Why = $(if ($Drift) { 'travels' } else { 'unattributed (no tip)' }) }
        }
    }
    return [pscustomobject]@{ Foreign = $foreign; Blocking = $blocking }
}

function Classify-NextestFailure {
    param([string[]]$TestNames, $Drift, [string]$Root = $ProjectRoot)
    $foreign = @(); $blocking = @()
    foreach ($t in $TestNames) {
        $file = Resolve-TestSourceFile -TestName $t -Root $Root
        if ($file -and $Drift.Rust.ContainsKey($file)) {
            $foreign += [pscustomobject]@{ Test = $t; File = $file; Why = $Drift.Rust[$file] }
        } else {
            $blocking += [pscustomobject]@{ Test = $t; File = $file; Why = $(if ($file) { 'travels' } else { 'unmapped' }) }
        }
    }
    return [pscustomobject]@{ Foreign = $foreign; Blocking = $blocking }
}

function Get-NextestVerdict {
    param([string[]]$Output, [string]$JunitPath, [datetime]$RunStart, [string]$Tip, [string]$Root = $ProjectRoot)
    $v = [pscustomobject]@{ Foreign = @(); Blocking = @(); Reason = $null; TreeNote = "" }
    if (-not $Tip) {
        $v.Reason = "standalone run: no pushed tip to classify against, so every failure is a verdict"
        return $v
    }
    $drift = Get-TreeDrift -Tip $Tip -Root $Root
    if ($drift.Manifest.Count -gt 0) {
        $v.Reason = "the build config does not travel ($($drift.Manifest -join ', ')): the compiled config is not the range's"
        return $v
    }
    if ($drift.Rust.Count -eq 0) {
        $v.Reason = "the tree carries the tip's Rust content unchanged, so these failures ARE a verdict on this push"
        return $v
    }
    $v.TreeNote = "$($drift.Rust.Count) .rs file(s) differ from $Tip"
    # 1) Failing tests from the junit report the run just wrote (authoritative
    #    names). Stale or missing report -> fall through to (2), then to BLOCK.
    $failed = @()
    if (Test-Path -LiteralPath $JunitPath) {
        $fresh = (Get-Item -LiteralPath $JunitPath).LastWriteTimeUtc -ge $RunStart.AddSeconds(-2)
        if ($fresh) {
            try {
                $xml = [xml](Get-Content -LiteralPath $JunitPath -Raw)
                $failed = @($xml.testsuites.testsuite | ForEach-Object { $_.testcase } |
                        Where-Object { $_.failure -or $_.error } | ForEach-Object { $_.name })
            } catch { $failed = @() }
        }
    }
    if ($failed.Count -gt 0) {
        $c = Classify-NextestFailure -TestNames $failed -Drift $drift -Root $Root
        $v.Foreign = $c.Foreign; $v.Blocking = $c.Blocking
        return $v
    }
    # 2) Nothing ran: the tree did not compile. Attribute the diagnostics.
    $c = Classify-DiagnosticLocations -Output $Output -Drift $drift
    if ($c.Foreign.Count -gt 0 -or $c.Blocking.Count -gt 0) {
        $v.Foreign = $c.Foreign; $v.Blocking = $c.Blocking
        return $v
    }
    $v.Reason = "no fresh test report and no source location in the output: the failure cannot be attributed, so it blocks"
    return $v
}

function Write-NextestVerdict {
    param($Verdict, $Output)
    # ONE renderer for every classified red (core nextest step and downstream
    # consumers): a downgraded red is never silent, and the rule that decides
    # "verdict vs foreign" must not diverge between the two call sites.
    # Returns $true when the red IS a verdict (caller fails), $false when every
    # failure came from content this push does not carry (caller counts a SKIP).
    if ($Verdict.Foreign.Count -gt 0) {
        Write-Host ""
        Write-Host "  nextest: $($Verdict.Foreign.Count) failure(s) are NOT a verdict on this push (FIND-938):" -ForegroundColor DarkYellow
        foreach ($f in $Verdict.Foreign) {
            Write-Host "    $($f.Test)" -ForegroundColor DarkYellow
            Write-Host "      -> $($f.File) [$($f.Why) vs the pushed tip: this content does not travel]" -ForegroundColor DarkGray
        }
        Write-Host "  the tree that was compiled: $($Verdict.TreeNote). CI measures the committed tree on every push." -ForegroundColor DarkGray
    }
    if ($Verdict.Blocking.Count -gt 0 -or $Verdict.Reason) {
        Write-Host " FAIL" -ForegroundColor Red
        if ($Verdict.Reason) { Write-Host "  nextest: $($Verdict.Reason)" -ForegroundColor Red }
        if ($Verdict.Blocking.Count -gt 0) {
            Write-Host "  nextest: $($Verdict.Blocking.Count) failure(s) ARE a verdict on this push:" -ForegroundColor Red
            foreach ($b in $Verdict.Blocking) {
                Write-Host "    $($b.Test) -> $(if ($b.File) { $b.File } else { '(no source file mapped)' }) [$($b.Why)]" -ForegroundColor Red
            }
        }
        Write-Host $Output -ForegroundColor Red
        return $true
    }
    Write-Host " NOT MEASURED on what travels: all $($Verdict.Foreign.Count) failure(s) came from files this push does not carry." -ForegroundColor DarkYellow
    return $false
}

# ── -ScopeSelfTest: los dos sentidos del contrato, sin empujar ni tocar src/ ──
# A gate that cannot fail is not a gate, and this one decides whether OTHER lanes
# can push: the fixtures below prove it stops blocking a foreign red (A) and still
# blocks a red that travels (B), against a real `git init` repo and a real junit
# file — the same inputs the call site feeds it.
function Invoke-ScopeSelfTest {
    $results = New-Object System.Collections.ArrayList
    $check = {
        param($what, $ok, $detail)
        [void]$results.Add([pscustomobject]@{ What = $what; Ok = [bool]$ok; Detail = $detail })
    }
    $root = Join-Path ([IO.Path]::GetTempPath()) ("vantadb-scope-" + [guid]::NewGuid().ToString('N'))
    $repo = Join-Path $root "repo"
    try {
        foreach ($d in @("src/storage/engine/tests")) { New-Item -ItemType Directory -Force -Path (Join-Path $repo $d) | Out-Null }
        Set-Content -LiteralPath (Join-Path $repo "Cargo.toml") -Value "[package]`nname=`"probe`"" -Encoding utf8
        Set-Content -LiteralPath (Join-Path $repo "src/lib.rs") -Value "pub mod storage;" -Encoding utf8
        Set-Content -LiteralPath (Join-Path $repo "src/keep.rs") -Value "// committed" -Encoding utf8
        Set-Content -LiteralPath (Join-Path $repo "src/storage/engine.rs") -Value "pub mod tests;" -Encoding utf8
        Set-Content -LiteralPath (Join-Path $repo "src/storage/engine/tests/basic.rs") -Value "// travels" -Encoding utf8
        Push-Location $repo
        try {
            & git init -q . 2>$null | Out-Null
            & git add -A 2>$null | Out-Null
            & git -c user.email=selftest@local -c user.name=selftest commit -qm base 2>$null | Out-Null
            $tip = (& git rev-parse HEAD).Trim()
        } finally { Pop-Location }
        # foreign WIP: a modified committed file and an untracked one
        Add-Content -LiteralPath (Join-Path $repo "src/keep.rs") -Value "// lane WIP"
        Set-Content -LiteralPath (Join-Path $repo "src/storage/engine/tests/foreign.rs") -Value "// not committed" -Encoding utf8

        $mapped = Resolve-TestSourceFile -TestName "storage::engine::tests::basic::t_red" -Root $repo
        & $check "test name -> deepest module file (engine/tests/basic.rs, not engine.rs)" ($mapped -eq "src/storage/engine/tests/basic.rs") "got '$mapped'"
        $none = Resolve-TestSourceFile -TestName "no::such::module::here" -Root $repo
        & $check "unmappable test name -> null (so it can only BLOCK)" ($null -eq $none) "got '$none'"

        $drift = Get-TreeDrift -Tip $tip -Root $repo
        & $check "drift: untracked .rs labelled untracked" ($drift.Rust["src/storage/engine/tests/foreign.rs"] -eq "untracked") "got '$($drift.Rust['src/storage/engine/tests/foreign.rs'])'"
        & $check "drift: modified .rs labelled modified" ($drift.Rust["src/keep.rs"] -eq "modified") "got '$($drift.Rust['src/keep.rs'])'"
        & $check "drift: clean committed .rs is not drift" (-not $drift.Rust.ContainsKey("src/lib.rs")) "lib.rs leaked into drift"
        & $check "drift: no manifest drift on a clean Cargo.toml" ($drift.Manifest.Count -eq 0) "got $($drift.Manifest -join ',')"

        $junit = Join-Path $root "junit.xml"
        $freshStart = (Get-Date).ToUniversalTime().AddSeconds(-5)
        $writeJunit = {
            param($names)
            $cases = ($names | ForEach-Object { "    <testcase name=`"$_`" classname=`"vantadb`"><failure message=`"boom`"/></testcase>" }) -join "`n"
            Set-Content -LiteralPath $junit -Encoding utf8 -Value ("<?xml version=`"1.0`" encoding=`"UTF-8`"?>`n<testsuites name=`"selftest`" tests=`"$($names.Count)`">`n  <testsuite name=`"vantadb`" tests=`"$($names.Count)`">`n$cases`n  </testsuite>`n</testsuites>")
        }

        & $writeJunit @("storage::engine::tests::foreign::find935_get_many_200_ids")
        $a = Get-NextestVerdict -Output @() -JunitPath $junit -RunStart $freshStart -Tip $tip -Root $repo
        & $check "A: a red in a file that does NOT travel does not block" ($a.Foreign.Count -eq 1 -and $a.Blocking.Count -eq 0 -and -not $a.Reason) "foreign=$($a.Foreign.Count) blocking=$($a.Blocking.Count) reason=$($a.Reason)"

        & $writeJunit @("storage::engine::tests::basic::t_red")
        $b = Get-NextestVerdict -Output @() -JunitPath $junit -RunStart $freshStart -Tip $tip -Root $repo
        & $check "B: a red in a file that DOES travel still blocks" ($b.Foreign.Count -eq 0 -and $b.Blocking.Count -eq 1) "foreign=$($b.Foreign.Count) blocking=$($b.Blocking.Count)"

        & $writeJunit @("storage::engine::tests::foreign::t", "storage::engine::tests::basic::t_red")
        $m = Get-NextestVerdict -Output @() -JunitPath $junit -RunStart $freshStart -Tip $tip -Root $repo
        & $check "mixed red: the travelling one keeps the gate red" ($m.Foreign.Count -eq 1 -and $m.Blocking.Count -eq 1) "foreign=$($m.Foreign.Count) blocking=$($m.Blocking.Count)"

        & $writeJunit @("totally::unmapped::test")
        $u = Get-NextestVerdict -Output @() -JunitPath $junit -RunStart $freshStart -Tip $tip -Root $repo
        & $check "unmapped failure blocks (fail closed)" ($u.Blocking.Count -eq 1 -and $u.Foreign.Count -eq 0) "foreign=$($u.Foreign.Count) blocking=$($u.Blocking.Count)"

        Add-Content -LiteralPath (Join-Path $repo "Cargo.toml") -Value "# lane WIP"
        & $writeJunit @("storage::engine::tests::foreign::t")
        $mf = Get-NextestVerdict -Output @() -JunitPath $junit -RunStart $freshStart -Tip $tip -Root $repo
        & $check "manifest drift disables classification (blocks)" ($mf.Reason -match 'build config' -and $mf.Foreign.Count -eq 0) "reason=$($mf.Reason)"
        Push-Location $repo; try { & git checkout -q -- Cargo.toml 2>$null | Out-Null } finally { Pop-Location }

        $stale = Get-NextestVerdict -Output @("  --> src/keep.rs:3:5") -JunitPath (Join-Path $root "absent.xml") -RunStart $freshStart -Tip $tip -Root $repo
        & $check "no test report: an error in a drift file is not a verdict" ($stale.Foreign.Count -eq 1 -and $stale.Blocking.Count -eq 0) "foreign=$($stale.Foreign.Count) blocking=$($stale.Blocking.Count)"
        $stale2 = Get-NextestVerdict -Output @("  --> src/keep.rs:3:5", "  --> src/lib.rs:9:1") -JunitPath (Join-Path $root "absent.xml") -RunStart $freshStart -Tip $tip -Root $repo
        & $check "one error in a travelling file keeps the compile red blocking" ($stale2.Blocking.Count -eq 1 -and $stale2.Foreign.Count -eq 1) "foreign=$($stale2.Foreign.Count) blocking=$($stale2.Blocking.Count)"

        # FIND-941: the per-FILE attribution the downstream step uses (a consumer
        # does not compile: does ANY location of the diagnostic travel?).
        $locs = @("  --> src/keep.rs:3:5", "  --> src/keep.rs:7:1", "  --> src/lib.rs:9:1")
        $ca = Classify-DiagnosticLocations -Output $locs -Drift $drift
        & $check "compile red: per-file attribution (drift=foreign, travels=blocking, deduped)" ($ca.Foreign.Count -eq 1 -and $ca.Blocking.Count -eq 1) "foreign=$($ca.Foreign.Count) blocking=$($ca.Blocking.Count)"
        $caNoTip = Classify-DiagnosticLocations -Output $locs -Drift $null
        & $check "compile red without a tip: every location is a verdict" ($caNoTip.Foreign.Count -eq 0 -and $caNoTip.Blocking.Count -eq 2) "foreign=$($caNoTip.Foreign.Count) blocking=$($caNoTip.Blocking.Count)"
        $caNone = Classify-DiagnosticLocations -Output @("error: no location here") -Drift $drift
        & $check "compile red with no location: none is called foreign (fail closed)" ($caNone.Foreign.Count -eq 0) "foreign=$($caNone.Foreign.Count)"

        $noTip = Get-NextestVerdict -Output @() -JunitPath $junit -RunStart $freshStart -Tip "" -Root $repo
        & $check "no tip (standalone verify.ps1) classifies nothing" ($noTip.Reason -match 'standalone') "reason=$($noTip.Reason)"
    } finally {
        Remove-Item -LiteralPath $root -Recurse -Force -ErrorAction SilentlyContinue
    }
    $bad = @($results | Where-Object { -not $_.Ok })
    foreach ($r in $results) {
        $tag = if ($r.Ok) { "PASS" } else { "FAIL" }
        $col = if ($r.Ok) { "Green" } else { "Red" }
        Write-Host "  $tag $($r.What)" -ForegroundColor $col
        if (-not $r.Ok) { Write-Host "       $($r.Detail)" -ForegroundColor Red }
    }
    if ($bad.Count -gt 0) {
        Write-Host "scope-selftest: $($bad.Count)/$($results.Count) FAILED" -ForegroundColor Red
        return 1
    }
    Write-Host "scope-selftest: $($results.Count)/$($results.Count) PASS" -ForegroundColor Green
    return 0
}

if ($ScopeSelfTest) {
    exit (Invoke-ScopeSelfTest)
}

# ── MSVC bootstrap (cached, keyed por versión de MSVC para invalidar el cache
#    al actualizar BuildTools — antes un marker genérico en TEMP congelaba
#    INCLUDE/LIB a la versión vieja) ──
$vsBuild = "${env:ProgramFiles(x86)}\Microsoft Visual Studio\2022\BuildTools"
$msvcVer = Get-ChildItem "$vsBuild\VC\Tools\MSVC\*" -Directory -ErrorAction SilentlyContinue |
    Select-Object -Last 1 -ExpandProperty Name
$msvcMarker = "$env:TEMP\.vantadb_msvc_done$(if ($msvcVer) { "_$msvcVer" })"
if (-not (Test-Path $msvcMarker)) {
    if ($msvcVer) {
        $paths = @(
            "$vsBuild\VC\Tools\MSVC\$msvcVer\bin\HostX64\x64"
            "$vsBuild\VC\Tools\Llvm\x64\bin"
            "$vsBuild\Common7\IDE\CommonExtensions\Microsoft\CMake\CMake\bin"
            "${env:ProgramFiles(x86)}\Windows Kits\10\bin\*\x64"
        )
        foreach ($p in $paths) {
            $r = if ($p -match '\*') { Get-ChildItem $p -ErrorAction SilentlyContinue | Select-Object -Last 1 -ExpandProperty FullName } else { $p }
            if ($r -and (Test-Path $r) -and ($env:PATH -notlike "*$r*")) { $env:PATH = "$r;$env:PATH" }
        }
        $kitVer = Get-ChildItem "${env:ProgramFiles(x86)}\Windows Kits\10\Include\*" -Directory -ErrorAction SilentlyContinue |
            Where-Object Name -match '^\d+\.\d+\.\d+\.\d+$' | Select-Object -Last 1 -ExpandProperty Name
        if ($kitVer) {
            $env:INCLUDE = "$vsBuild\VC\Tools\MSVC\$msvcVer\include;${env:ProgramFiles(x86)}\Windows Kits\10\Include\$kitVer\ucrt;${env:ProgramFiles(x86)}\Windows Kits\10\Include\$kitVer\um;${env:ProgramFiles(x86)}\Windows Kits\10\Include\$kitVer\shared"
            $env:LIB = "$vsBuild\VC\Tools\MSVC\$msvcVer\lib\x64;${env:ProgramFiles(x86)}\Windows Kits\10\Lib\$kitVer\ucrt\x64;${env:ProgramFiles(x86)}\Windows Kits\10\Lib\$kitVer\um\x64"
        }
        $env:PATH = "C:\Program Files\LLVM\bin;$env:PATH"
        $env:LIBCLANG_PATH = "C:\Program Files\LLVM\bin"
        $cl = "$vsBuild\VC\Tools\MSVC\$msvcVer\bin\HostX64\x64\cl.exe"
        $env:CC = $cl; $env:CXX = $cl
    }
    New-Item -Force $msvcMarker | Out-Null
}

$cargoDir = Join-Path ([Environment]::GetFolderPath("UserProfile")) ".cargo\bin"
if ((Test-Path $cargoDir) -and ($env:PATH -notlike "*$cargoDir*")) {
    $env:PATH = "$cargoDir;$env:PATH"
}
$winApps = Join-Path $env:LOCALAPPDATA "Microsoft\WindowsApps"
if ((Test-Path $winApps) -and ($env:PATH -notlike "*$winApps*")) {
    $env:PATH = "$winApps;$env:PATH"
}

$SysInfo = Get-CimInstance Win32_ComputerSystem -ErrorAction SilentlyContinue
$TotalRAM = if ($SysInfo.TotalPhysicalMemory) { [math]::Round($SysInfo.TotalPhysicalMemory / 1GB) } else { 2 }
$Cores = if ($SysInfo.NumberOfLogicalProcessors) { $SysInfo.NumberOfLogicalProcessors } else { 1 }
$Jobs = if ($TotalRAM -ge 16) { [math]::Min($Cores, 4) } elseif ($TotalRAM -ge 4) { [math]::Min($Cores, 2) } else { 1 }

# FIND-956 (2026-12-02): `$TotalRAM` es la RAM INSTALADA, no la DISPONIBLE.
# Con 32 GB totales y 1.3 GB de commit libre, j=4 hacia que rustc abortara con
# STATUS_STACK_BUFFER_OVERRUN (0xc0000409) al compilar la lib como `--test` /
# `--benches`: `cli-probes` y `consumo guard` murieron por OOM, no por codigo,
# y la tentacion fue ir saltando gates con SKIP (el antipatron). El techo va por
# memoria LIBRE, que es la que el compilador puede pedir de verdad.
$OSInfo = Get-CimInstance Win32_OperatingSystem -ErrorAction SilentlyContinue
$FreeRAM = if ($OSInfo.FreePhysicalMemory) { [math]::Round($OSInfo.FreePhysicalMemory / 1MB) } else { $TotalRAM }
if ($FreeRAM -lt 6) { $Jobs = 1 } elseif ($FreeRAM -lt 10) { $Jobs = [math]::Min($Jobs, 2) }
Write-Host "${TotalRAM}GB ${Cores}cores j=${Jobs} (free ${FreeRAM}GB)" -ForegroundColor DarkGray

$env:RUST_MIN_STACK = "33554432"
# Features del core gate: definición canónica compartida (dev-tools/gate-common.ps1)
. (Join-Path $PSScriptRoot "gate-common.ps1")
$feats = Get-CoreFeatures
# Exclusiones RESOURCE-GUARD del fast gate (3 tests con inputs hostiles; trazabilidad
# Regla 2 / CI_POLICY §"Fast Gate Test Exclusions" — FIND-22). Definición canónica en
# gate-common.ps1 — compartida con coverage-budget.ps1 (nightly) para que no deriven.
$fastGateFilter = Get-FastGateFilter
# 2026-12-30 (owner decision): self_index_end_to_end (vantadb-code) takes >1000s
# on a cold Windows local target and consumed the pre-push 30m global-timeout.
# Excluded ONLY on Windows local; CI Linux (Tests Linux / downstream) still runs it.
$winDownstreamFilter = if ($env:OS -eq 'Windows_NT') { @("-E", "not test(self_index_end_to_end)") } else { @() }
$pass = 0; $fail = 0

# ── Downstream consumers (2026-11-28) ────────────────────────────────────────
# The resolution used to be MEASURED AND DISCARDED: verify_changed.ps1:19-23
# runs `codegraph affected --stdin` and prints only `affected.Count`, so the
# list itself — the thing a gate could act on — was thrown away. A break in
# `src/**` shows up in the crates that DEPEND on it, not in `-p vantadb` alone;
# FIND-903 was exactly that shape and was found 44 min later, in CI.
#
# Here the resolver is `cargo tree -i vantadb --workspace --depth 1` (measured
# 2026-11-28: 0.9 s warm, 6 consumers) and its size is printed on EVERY run, so
# a subset can never pass for the whole.
#
# ponytail: WHEN it runs (2026-11-30, owner decision — the switch flipped).
# ON by default whenever the range carries `src/**`. FIND-903 changed the
# engine, broke `vanta-memory` (it was deleting records with `vector: None`)
# and the local filter only looked at `-p vantadb`; CI caught it 44 minutes
# later, on all three OSes. A gate whose subject is "the crates that depend on
# what you just changed" cannot be opt-in.
#
# Measured 2026-11-30 on this machine, 6 consumers:
#   resolution (`cargo tree -i vantadb`) .... 2.6 s cold / 0.9 s warm
#   no `src/**` in the range ................ +0 s (the step names itself as
#                                             not-run and prints the command)
#   `src/**` in the range ................... >= 294 s LOWER BOUND, measured
#     compiling the 6-consumer feature set before the tree's foreign WIP killed
#     the run (the build below was already warm for 2 of the 6). The green wall
#     time is still DECLARED DEBT: two other lanes held `src/**` red all session
#     (a `text_index` signature change whose callers were not updated, and a
#     `serial_test` dev-dep in `vantadb-mcp/Cargo.toml` awaiting its
#     `[workspace.dependencies]` entry). What IS measured of the inside:
#     `-p vantadb-mcp` builds 25 test targets in 312.9 s and `--test mcp_tests`
#     then executes 126 tests in 184.6 s (CI_POLICY §"Structural exclusions"),
#     so 5 more consumer suites ride on top of the 294 s. Budget +3-8 min and
#     replace this line with the measured value on the first green hot run.
#
# The trigger is the RANGE, never the working tree (RULES §10): the pre-push
# hook passes -IncludeDownstream iff the pusher's range touches `src/`, and
# -NoDownstream otherwise, so another lane's uncommitted `src/` cannot make a
# docs-only push pay for a consumer build. Standalone (`verify.ps1` by hand)
# the range is the pending work vs HEAD, which is the only definition that
# exists there.
#
# ponytail: the consumer run is a SECOND nextest invocation, not `-p` merged
# into the core one. `$feats` is `--no-default-features --features cli,fjall,
# memmap2,fs2,roaring`; merged into one selection it strips the default
# features of all six consumers, i.e. the gate would measure a build config no
# consumer ships. The cheaper-looking option is the wrong one here.
$consumers = @()
# `--prefix depth --format {p}` and NOT the default tree: the box-drawing glyphs
# arrive mojibake'd through the Windows console codepage (measured: U+251C read
# as U+0393), so a glyph regex matched nothing and the resolver silently
# returned an empty list — an instrument that measures zero because it cannot
# read its own subject. Depth-prefixed ASCII cannot be re-encoded into failure.
$treeOut = @(& cargo tree -i vantadb --workspace --depth 1 --prefix depth --format '{p}' 2>$null)
if ($LASTEXITCODE -eq 0) {
    $consumers = @($treeOut | ForEach-Object {
            if ($_ -match '^1([A-Za-z0-9_-]+) v') { $Matches[1] }
        } | Where-Object { $_ -and $_ -ne 'vantadb' } | Sort-Object -Unique)
}
Write-Host ("downstream consumers of vantadb: {0} [{1}]" -f $consumers.Count, ($consumers -join ', ')) -ForegroundColor DarkGray

# Standalone trigger (the hook passes the switches instead): the pending work
# vs HEAD, tracked (staged+unstaged) and untracked. `git diff HEAD` is what a
# lane that has not committed yet actually carries; the pre-push case is the
# hook's to answer, because there HEAD is already committed and this probe
# would see nothing.
$srcTouched = $false
try {
    $pending = @(& git diff --name-only --diff-filter=ACMR HEAD -- src 2>$null)
    $pending += @(& git ls-files --others --exclude-standard -- src 2>$null)
    $srcTouched = @($pending | Where-Object { $_ -and $_.Trim() }).Count -gt 0
} catch { $srcTouched = $false }

# ── -Skip (FIND-760) ─────────────────────────────────────────────────────────
# Accepts both `-Skip fmt,check` (array) and `-Skip "fmt,check"` (one string):
# the pre-push hook passes a single comma-joined argument.
$SkipSet = @{}
foreach ($entry in $Skip) {
    foreach ($id in ($entry -split ',')) {
        $t = $id.Trim().ToLower()
        if ($t) { $SkipSet[$t] = $true }
    }
}
$skipped = 0
function Skip-Step([string]$id) {
    if ($SkipSet.ContainsKey($id)) {
        Write-Host "  ${id}... SKIPPED (-Skip $id)" -ForegroundColor DarkYellow
        $Script:skipped++
        return $true
    }
    return $false
}

function run($name, [string[]]$cmd) {
    Write-Host "  ${name}..." -ForegroundColor Yellow -NoNewline
    $prevEAP = $ErrorActionPreference
    $ErrorActionPreference = "Continue"
    $output = & $cmd[0] $cmd[1..($cmd.Length - 1)] 2>&1
    $ErrorActionPreference = $prevEAP
    if ($LASTEXITCODE -eq 0) { Write-Host " ok" -ForegroundColor Green; $Script:pass++ }
    else { Write-Host " FAIL" -ForegroundColor Red; $Script:fail++; Write-Host $output -ForegroundColor Red; throw "step failed" }
}

try {
    if (-not (Skip-Step "fmt")) { run "fmt" ("cargo", "fmt", "--all", "--", "--check") }
    if (-not (Skip-Step "check")) { run "check" (("cargo", "check", "-p", "vantadb", "-j", "$Jobs") + $feats) }
    if (-not (Skip-Step "clippy")) { run "clippy" (("cargo", "clippy", "-p", "vantadb", "-j", "$Jobs") + $feats + @("--", "-D", "warnings")) }
    if (-not (Skip-Step "audit")) { run "audit" ("cargo", "audit") }   # ignores managed in .cargo/audit.toml
    if (-not (Skip-Step "deny")) { run "deny" ("cargo", "deny", "check") }
    # FIND-732: una suite que mató un test a mitad deja su DB temporal en %TEMP%
    # (Drop no corre). Se reclama lo huérfano antes de la suite; advisory, nunca falla el gate.
    try { & pwsh -NoProfile -File (Join-Path $PSScriptRoot "temp-collector.ps1") -Quiet } catch { }
    if (-not (Skip-Step "nextest")) {
        if (Get-Command "cargo-nextest" -ErrorAction SilentlyContinue) {
            # exclusiones RESOURCE-GUARD: ver $fastGateFilter arriba + CI_POLICY §"Fast Gate Test Exclusions"
            # FIND-794: `--no-tests fail` es la aserción de población. `auto` ya
            # devuelve 4 en una ejecución filtrada, pero depende de cómo nextest
            # clasifique el run; el flag lo fija y el check estático lo exige.
            # FIND-951: aqui habia un `1` fijo, sin razon escrita. `$Jobs` ya existia
            # para check/clippy y es RAM-aware (32 GB y 12 cores -> 4). Con 107
            # binarios de test (79 [[test]] + 24 [[bench]] + 3 [[bin]] + 1 lib) el
            # enlace serial dominaba el pre-push; el valor no cambia la cobertura,
            # solo cuantos targets se enlazan a la vez.
            $nextestCmd = ("cargo", "nextest", "run", "--profile", "audit", "-p", "vantadb") + $feats + @("--build-jobs", "$Jobs", "-E", $fastGateFilter, "--no-tests", "fail")
            # FIND-938: $junitPath (resolved at the top) is the report of this run.
            $nextestStart = (Get-Date).ToUniversalTime()
            $prevEAP = $ErrorActionPreference
            $ErrorActionPreference = "Continue"
            Write-Host "  nextest..." -ForegroundColor Yellow -NoNewline
            $nOut = & $nextestCmd[0] @($nextestCmd[1..($nextestCmd.Length - 1)]) 2>&1
            $nCode = $LASTEXITCODE
            $ErrorActionPreference = $prevEAP
            if ($nCode -eq 0) {
                Write-Host " ok" -ForegroundColor Green; $pass++
            } else {
                $v = Get-NextestVerdict -Output @($nOut) -JunitPath $junitPath -RunStart $nextestStart -Tip $ScopeTip
                if (Write-NextestVerdict -Verdict $v -Output $nOut) {
                    $Script:fail++
                    throw "step failed"
                }
                # Every failure came from code this push does not carry. The run
                # is PARTIAL, not green: $skipped makes the summary say so.
                $Script:skipped++
            }
        } else {
            run "test" (("cargo", "test", "-p", "vantadb") + $feats + @("-j", "1", "--", "--skip", "benchmark", "--skip", "competitive", "--skip", "recall", "--skip", "sift", "--skip", "chaos", "--skip", "hnsw_hard_validation", "--skip", "stress_protocol", "--skip", "vector_scale", "--skip", "certification", "--skip", "security_audit", "--skip", "deserialize_absurd_node_count", "--skip", "test_search_with_bizarre_text_query", "--skip", "test_malformed_payload_extremely_large"))
        }
    }
    if (-not (Skip-Step "downstream")) {
        # Trigger (see the block above): the force switch wins over the
        # suppress switch; without either, the pending work decides.
        $downstreamWhy = $null
        if ($NoDownstream) { $downstreamWhy = $null }
        elseif ($IncludeDownstream) { $downstreamWhy = "-IncludeDownstream" }
        elseif ($srcTouched) { $downstreamWhy = "the pending work touches src/**" }

        if (-not $downstreamWhy) {
            # NOT a silent skip: the step names itself, prints the exact
            # command, and says how many crates were NOT exercised.
            $whyNot = if ($NoDownstream) { "the range carries no src/** (measured by the pre-push hook)" } else { "the pending work does not touch src/**" }
            Write-Host "  downstream... not run: $whyNot — $($consumers.Count) consumer(s) NOT exercised (nothing they depend on changed)" -ForegroundColor DarkYellow
            Write-Host ("    cargo nextest run --profile audit {0} --build-jobs $($Jobs) --no-tests fail" -f (($consumers | ForEach-Object { "-p $_" }) -join ' ')) -ForegroundColor DarkGray
        }
        elseif ($consumers.Count -eq 0) {
            # Fail CLOSED on an empty resolution: an unmeasured downstream is
            # not a clean downstream (cargo tree failed, wrong -p, offline).
            Write-Host "  downstream... FAIL" -ForegroundColor Red
            throw "downstream: cargo tree resolved 0 consumers of vantadb — nothing could be measured"
        }
        else {
            $pkgArgs = @()
            foreach ($c in $consumers) { $pkgArgs += @("-p", $c) }
            $dsw = [Diagnostics.Stopwatch]::StartNew()
            $prevEAP = $ErrorActionPreference
            $ErrorActionPreference = "Continue"
            Write-Host "  downstream ($($consumers.Count) consumers, $downstreamWhy)..." -ForegroundColor Yellow -NoNewline
            $out = & cargo nextest run --profile audit @pkgArgs --build-jobs $Jobs --no-tests fail @winDownstreamFilter 2>&1
            $code = $LASTEXITCODE
            $ErrorActionPreference = $prevEAP
            $dsecs = "{0:n0}s" -f $dsw.Elapsed.TotalSeconds

            if ($code -eq 0) {
                Write-Host " ok $dsecs" -ForegroundColor Green; $pass++
            } else {
                # Two different things look identical at this distance: a
                # consumer that does not COMPILE (foreign WIP in another lane's
                # file — not this push's verdict) and a consumer that compiles
                # and FAILS (FIND-903's shape, the reason this step exists).
                # `nextest list` compiles and does not run: it separates them.
                $broken = @(); $reasons = @{}; $realFailures = @(); $foreignWip = @{}; $blockingFiles = @{}
                # FIND-941: attributing a red needs a pushed tip. Standalone runs have
                # none (nothing is classified and every red is a verdict - the same
                # semantics Get-NextestVerdict applies to the core step), and manifest
                # drift invalidates EVERY attribution because the compiled build config
                # is not the range's.
                $drift = if ($ScopeTip) { Get-TreeDrift -Tip $ScopeTip } else { $null }
                if ($drift -and $drift.Manifest.Count -gt 0) { $drift = $null }
                foreach ($c in $consumers) {
                    $lout = & cargo nextest list --profile audit -p $c 2>&1
                    if ($LASTEXITCODE -ne 0) {
                        $broken += $c
                        $first = @($lout | Where-Object { "$_" -match '^\s*error' } | Select-Object -First 1)
                        $why = if ($first) { ("$first").Trim() } else { "cargo nextest list failed (exit $LASTEXITCODE)" }
                        $reasons[$c] = $why
                        # ── FIND-941 (2026-12-03) ────────────────────────────────
                        # Antes, CUALQUIER fallo de compilacion de un consumidor se
                        # etiquetaba SKIP y el paso salia 0. Eso mezcla dos cosas
                        # opuestas: un artefacto inconsistente (un `cargo clean`
                        # concurrente deja `E0463/E0460/E0462`) y un consumidor que
                        # deja de compilar porque TU cambiaste una firma. Medido el
                        # 2026-12-03: `ok 318s (2/6 consumers; 4 SKIPPED)` y
                        # `ok 269s (2/6)` - el gate decia "ok" con 4 sin ejercitar.
                        # Solo el primer grupo es infraestructura; el resto es un
                        # VEREDICTO. Se clasifica por el codigo del diagnostico, no
                        # por el exit code, que es el mismo en los dos casos.
                        # FIND-970 (2026-12-04): clasificar contra la salida COMPLETA,
                        # no contra `$why` (que es solo la primera linea `error`). En
                        # Windows, `cargo nextest list` imprime
                        # `error: linking with link.exe failed: exit code: ...` ANTES que
                        # el `LNK1104`, asi que matchear unicamente `$why` dejaba un fallo
                        # de artefacto clasificado como veredicto: fail-closed (no miente),
                        # pero un falso positivo que bloquea un push que no rompio nada.
                        # El mensaje al usuario sigue usando `$why`, que es el util.
                        $allOut = ($lout | Out-String)
                        $isInfra = $false
                        foreach ($pat in @('E0463', 'E0460', 'E0462', 'LNK1104', 'LNK2019', 'LNK1120', 'link.exe failed', '0xc0000409', 'STATUS_STACK_BUFFER_OVERRUN')) {
                            if ($allOut -match [regex]::Escape($pat)) { $isInfra = $true; break }
                        }
                        if (-not $isInfra) {
                            # FIND-941: attribute the diagnostics per FILE against the
                            # pushed tip instead of blaming the consumer wholesale. Every
                            # location in a file this push does not carry -> foreign WIP
                            # (a NAMED SKIP, like the infra group); any location that
                            # travels or maps to nothing -> a verdict (fail closed).
                            $att = Classify-DiagnosticLocations -Output $lout -Drift $drift
                            if ($att.Foreign.Count -gt 0 -and $att.Blocking.Count -eq 0) {
                                $foreignWip[$c] = @($att.Foreign | ForEach-Object { "$($_.File) [$($_.Why)]" })
                            } else {
                                $realFailures += $c
                                $blockingFiles[$c] = if ($att.Blocking.Count -gt 0) {
                                    @($att.Blocking | ForEach-Object { "$($_.File) [$($_.Why)]" })
                                } else {
                                    @("no source location in the output: cannot attribute, so it blocks")
                                }
                            }
                        }
                    }
                }
                if ($realFailures.Count -gt 0) {
                    Write-Host " FAIL $dsecs" -ForegroundColor Red
                    foreach ($c in $realFailures) {
                        Write-Host "  downstream $c ... BROKEN (not infra): $($reasons[$c])" -ForegroundColor Red
                        foreach ($f in $blockingFiles[$c]) { Write-Host "    -> $f" -ForegroundColor Red }
                    }
                    throw "downstream (FIND-941): $($realFailures.Count) consumer(s) stopped compiling for a reason that is NOT infrastructure: [$($realFailures -join ', ')]. A consumer that breaks because of this change is a verdict, not foreign WIP - same rule FIND-938 applies to the core nextest step."
                }
                if ($broken.Count -eq 0) {
                    Write-Host " FAIL $dsecs" -ForegroundColor Red
                    Write-Host $out -ForegroundColor Red
                    throw "downstream: every consumer compiled and something failed — that is a verdict on this change, not foreign WIP"
                }
                foreach ($c in $broken) {
                    Write-Host ""
                    $foreignNote = if ($foreignWip.ContainsKey($c)) { " [foreign WIP: $($foreignWip[$c] -join ', ')]" } else { "" }
                    Write-Host "  downstream $c ... SKIP: does not compile — $($reasons[$c])$foreignNote" -ForegroundColor DarkYellow
                    $Script:skipped++
                }
                $healthy = @($consumers | Where-Object { $broken -notcontains $_ })
                if ($healthy.Count -eq 0) {
                    Write-Host "  downstream... NOT MEASURED: all $($consumers.Count) consumers failed to compile" -ForegroundColor DarkYellow
                } else {
                    $hp = @()
                    foreach ($c in $healthy) { $hp += @("-p", $c) }
                    Write-Host "  downstream rerun ($($healthy.Count) consumer(s) that compile)..." -ForegroundColor Yellow -NoNewline
                    $dStart = (Get-Date).ToUniversalTime()
                    $prevEAP = $ErrorActionPreference
                    $ErrorActionPreference = "Continue"
                    $out2 = & cargo nextest run --profile audit @hp --build-jobs $Jobs --no-tests fail @winDownstreamFilter 2>&1
                    $dCode = $LASTEXITCODE
                    $ErrorActionPreference = $prevEAP
                    if ($dCode -ne 0) {
                        # FIND-941: the execution red is attributed with the SAME
                        # classifier as the core nextest step - junit names when this
                        # run wrote a fresh report, error locations otherwise. A red
                        # from content this push does not carry is downgraded and NAMED.
                        $v2 = Get-NextestVerdict -Output @($out2) -JunitPath $junitPath -RunStart $dStart -Tip $ScopeTip
                        if (Write-NextestVerdict -Verdict $v2 -Output $out2) {
                            throw "downstream: a consumer that compiles failed its tests ($($healthy -join ', '))"
                        }
                        Write-Host ""
                        Write-Host "  downstream... NOT MEASURED on what travels: $($healthy.Count) consumer(s) ran, every failure is foreign WIP" -ForegroundColor DarkYellow
                        $Script:skipped++
                    } else {
                        Write-Host ""
                        Write-Host "  downstream... ok $dsecs ($($healthy.Count)/$($consumers.Count) consumers; $($broken.Count) SKIPPED: $($broken -join ', '))" -ForegroundColor Green
                        $pass++
                    }
                }
            }
            # The cheap public-API detector (golden tests/api/public-api.txt):
            # 81 s warm vs 14.6 min for cargo-semver-checks, and it needs no
            # crates.io baseline — which is why semver-checks stays scoped to
            # `main` and this is the one a lane can run before pushing.
            run "public_api" (("cargo", "nextest", "run", "--profile", "audit", "-p", "vantadb") + $feats + @("--test", "public_api", "--run-ignored", "ignored-only", "--build-jobs", "$Jobs", "--no-tests", "fail"))
        }
    }
    if (-not (Skip-Step "coverage-budget")) {
        if ($IncludeCoverage) {
            # On-demand: mismo script que corre el nightly (reporte JSON + presupuesto por directorio).
            run "coverage-budget" ("pwsh", "-NoProfile", "$PSScriptRoot\coverage-budget.ps1")
        } else {
            # HARD-02 (decisión owner (c) 2026-09-27): coverage vive en el nightly (nightly.yml job
            # `coverage-budget`); el fast gate local no lo corre por defecto (restaura el budget <5min).
            # On-demand: -IncludeCoverage. CI canónico ADR-018 intacto (ci-rust.yml).
            Write-Host "  coverage report+budget moved to nightly - run with -IncludeCoverage" -ForegroundColor DarkYellow
        }
    }
    if (-not (Skip-Step "docs-coverage")) {
        if (Test-Path "$ProjectRoot\scripts\validate-docs-coverage.ps1") {
            run "docs-coverage" ("pwsh", "-NoProfile", "$ProjectRoot\scripts\validate-docs-coverage.ps1")
        } else {
            Write-Host "  docs-coverage script not installed - skipping docs gate" -ForegroundColor DarkYellow
        }
    }
    # GOV-A3 probe CLI reales (doctor/backup/restore) — ponytail 1-2 líneas: reuse cargo run --bin vanta-cli
    if (-not (Skip-Step "cli-probes")) { run "cli-probes" ("cargo", "run", "-p", "vantadb", "--bin", "vanta-cli", "--", "--help") }
    # GOV-B3 consumo guard — anti-regresión compile gate (ponytail: solo --no-run, sin timed bench en fast gate)
    if (-not (Skip-Step "consumo-guard")) {
        # R4 (2026-11-27, auditoria de recursos): antes `cargo bench --bench canonical_p99
        # --no-run`, que hereda [profile.bench] = release + lto=thin + codegen-units=1 +
        # opt-level=3: el artefacto mas caro del repo, y el paso mas lento del fast gate.
        # `check --benches` verifica que los benches COMPILAN (tipos, imports, APIs) sin
        # codegen ni enlace. Lo que se pierde: que el bench ENLACE en release; eso pasa al
        # nightly, igual que coverage (HARD-02).
        run "consumo guard (check --benches)" ("cargo", "check", "-p", "vantadb", "--benches", "-j", "1")
    }
    # GOV-C3 Daily Backup Verification — ponytail: validates runbook §3.1 exists (docs-only), no heavy restore in fast gate
    # Full restore+doctor verification lives in DISASTER_RECOVERY_RUNBOOK.md §3.1; fast gate only checks doc anchor exists
    if (-not (Skip-Step "backup-verification")) { run "daily backup verification" ("pwsh", "-NoProfile", "-Command", "if ((Select-String -Path 'docs/user/operations/DISASTER_RECOVERY_RUNBOOK.md' -Pattern 'Daily Backup Verification' | Measure-Object).Count -ge 1) { exit 0 } else { Write-Host 'Daily Backup Verification missing in runbook' -ForegroundColor Red; exit 1 }") }
    if ($skipped -gt 0) {
        # Never let a partial run look green: the summary says what was not measured.
        Write-Host "WARNING: $skipped step(s) SKIPPED on request - this run is NOT a full gate." -ForegroundColor DarkYellow
        Write-Host "PARTIAL ${pass} PASS / $skipped SKIPPED" -ForegroundColor DarkYellow
        if ($pass -eq 0) { Write-Host "NOTHING WAS VERIFIED: every step was skipped." -ForegroundColor DarkYellow }
        exit 0
    }
    Write-Host "ALL ${pass} PASS" -ForegroundColor Green; exit 0
} catch {
    if ($fail -eq 0) { $Script:fail = 1 }
    Write-Host "${fail} FAIL" -ForegroundColor Red; exit 1
}
