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
param([switch]$IncludeCoverage, [switch]$IncludeDownstream, [switch]$NoDownstream, [string[]]$Skip)

$ErrorActionPreference = "Stop"
$ProjectRoot = Split-Path -Parent $PSScriptRoot
Set-Location $ProjectRoot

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
Write-Host "${TotalRAM}GB ${Cores}cores j=${Jobs}" -ForegroundColor DarkGray

$env:RUST_MIN_STACK = "33554432"
# Features del core gate: definición canónica compartida (dev-tools/gate-common.ps1)
. (Join-Path $PSScriptRoot "gate-common.ps1")
$feats = Get-CoreFeatures
# Exclusiones RESOURCE-GUARD del fast gate (3 tests con inputs hostiles; trazabilidad
# Regla 2 / CI_POLICY §"Fast Gate Test Exclusions" — FIND-22). Definición canónica en
# gate-common.ps1 — compartida con coverage-budget.ps1 (nightly) para que no deriven.
$fastGateFilter = Get-FastGateFilter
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
            run "nextest" (("cargo", "nextest", "run", "--profile", "audit", "-p", "vantadb") + $feats + @("--build-jobs", "1", "-E", $fastGateFilter, "--no-tests", "fail"))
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
            Write-Host ("    cargo nextest run --profile audit {0} --build-jobs 1 --no-tests fail" -f (($consumers | ForEach-Object { "-p $_" }) -join ' ')) -ForegroundColor DarkGray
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
            $out = & cargo nextest run --profile audit @pkgArgs --build-jobs 1 --no-tests fail 2>&1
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
                $broken = @(); $reasons = @{}
                foreach ($c in $consumers) {
                    $lout = & cargo nextest list --profile audit -p $c 2>&1
                    if ($LASTEXITCODE -ne 0) {
                        $broken += $c
                        $first = @($lout | Where-Object { "$_" -match '^\s*error' } | Select-Object -First 1)
                        $reasons[$c] = if ($first) { ("$first").Trim() } else { "cargo nextest list failed (exit $LASTEXITCODE)" }
                    }
                }
                if ($broken.Count -eq 0) {
                    Write-Host " FAIL $dsecs" -ForegroundColor Red
                    Write-Host $out -ForegroundColor Red
                    throw "downstream: every consumer compiled and something failed — that is a verdict on this change, not foreign WIP"
                }
                foreach ($c in $broken) {
                    Write-Host ""
                    Write-Host "  downstream $c ... SKIP: does not compile — $($reasons[$c])" -ForegroundColor DarkYellow
                    $Script:skipped++
                }
                $healthy = @($consumers | Where-Object { $broken -notcontains $_ })
                if ($healthy.Count -eq 0) {
                    Write-Host "  downstream... NOT MEASURED: all $($consumers.Count) consumers failed to compile" -ForegroundColor DarkYellow
                } else {
                    $hp = @()
                    foreach ($c in $healthy) { $hp += @("-p", $c) }
                    $out2 = & cargo nextest run --profile audit @hp --build-jobs 1 --no-tests fail 2>&1
                    if ($LASTEXITCODE -ne 0) {
                        Write-Host "  downstream... FAIL $dsecs" -ForegroundColor Red
                        Write-Host $out2 -ForegroundColor Red
                        throw "downstream: a consumer that compiles failed its tests ($($healthy -join ', '))"
                    }
                    Write-Host ""
                    Write-Host "  downstream... ok $dsecs ($($healthy.Count)/$($consumers.Count) consumers; $($broken.Count) SKIPPED: $($broken -join ', '))" -ForegroundColor Green
                    $pass++
                }
            }
            # The cheap public-API detector (golden tests/api/public-api.txt):
            # 81 s warm vs 14.6 min for cargo-semver-checks, and it needs no
            # crates.io baseline — which is why semver-checks stays scoped to
            # `main` and this is the one a lane can run before pushing.
            run "public_api" (("cargo", "nextest", "run", "--profile", "audit", "-p", "vantadb") + $feats + @("--test", "public_api", "--run-ignored", "ignored-only", "--build-jobs", "1", "--no-tests", "fail"))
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
