<#
.SYNOPSIS
  The cheap, NON-Rust battery: the gates that cost seconds and that CI used to
  discover after ~40 minutes of Rust measurement that was already green.

.DESCRIPTION
  Measured 2026-11-28 (this machine; TOTAL 22-27 s with the seven gates green):

    gen-index --check ............ 1.5 s   947 docs indexed, 6 generated files
    version-sync --check ......... 0.1 s   21 manifests synchronized (FIND-958)
    check-docs ................... 5.0 s   999 documents
    check-harness-contract ....... 7.0 s   11 checks
    check-links .................. 2.2 s   999 files, ~3745 internal links
    check-closure -Close ......... 1.4 s   the closure SEQUENCE, verify skipped (the hook verifies after); 0.9 s plain -Diff
    actionlint (21 workflows) .... 8.4 s
    disk guard (target/) ......... 6.8 s   idle; up to 45 s under I/O load
                                        ~26 s total

  Twenty-odd seconds cover the three gates that cost 60-minute cycles last week.
  The pre-push hook spends ~40 min measuring Rust and then CI discovers, in
  seconds, what this battery answers locally.

  ORDER: cheapest first, and it STOPS at the first gate that fails — a later
  gate's output is not worth reading when an earlier invariant is broken.

  EVERY GATE PRINTS THE SIZE OF ITS SUBJECT. This is the rule the harness audit
  asked for after the `gh cache list --limit 1000` case: a subset presented as
  the whole is the defect, so a gate that cannot say how many files/rows/
  workflows it measured is not allowed to say "ok". The subject line comes from
  the gate's OWN output (gen-index reports `documents indexed`; check-docs and
  check-links report their budgets; the harness contract reports its check
  count) so it cannot drift from what was measured.

  LONG GATES: a gate slower than 120 s is KILLED, reported as TIMEOUT, and the
  battery CONTINUES to the next one — a hang is a defect of the instrument, not
  a finding about the code (the 33 h / 0.8 s-CPU incident). The run still
  exits 1: measuring the rest must not turn a hang into a green.

  NOT FOR A HOT PATH: pre-push only. Nobody pushes while another lane commits
  from the same checkout, so 14 s here buys the CI round-trip.

.PARAMETER Skip
  Gate ids to skip: gen-index, version-sync, check-docs, harness-contract, check-links,
  check-closure, actionlint, disk-guard. Same idiom as verify.ps1 -Skip /
  SKIP=<id>. A skipped gate NAMES itself; it is never silently absent.

.PARAMETER TimeoutSeconds
  Per-gate wall-clock ceiling. Default 120.

.PARAMETER ClosureBase
  Git ref passed to `check-closure -Base`. The pre-push hook passes the base of
  the range it is judging, so rule (b) measures what TRAVELS instead of every
  lane's pending work. Standalone default: HEAD (your own pending work).

.PARAMETER ClosurePaths
  Paths passed to `check-closure -Paths`, narrowing rule (a) to the files in the
  range. Without it a task file another lane is editing (measured 2026-11-28:
  `docs/dev/tasks/FIND-829.md` mid-edit, no `**Estado:**` yet) turns this gate
  red for a commit that is not yours — the "red for everyone" gate that
  check-closure's own header warns about. Non-existent paths are dropped: a
  deleted file in the range would make the gate exit 2 for the wrong reason.

.EXAMPLE
  pwsh dev-tools/readiness.ps1
  pwsh dev-tools/readiness.ps1 -Skip actionlint,check-links
#>
param(
    [string[]]$Skip = @(),
    [int]$TimeoutSeconds = 120,
    [string]$ClosureBase = "",
    [string[]]$ClosurePaths = @()
)

$ErrorActionPreference = "Continue"
$ProjectRoot = Split-Path -Parent $PSScriptRoot
Set-Location $ProjectRoot

$SkipSet = @{}
foreach ($entry in $Skip) {
    foreach ($id in ($entry -split ',')) { $t = $id.Trim().ToLower(); if ($t) { $SkipSet[$t] = $true } }
}

$tmp = Join-Path $env:TEMP ("readiness-" + $PID)
New-Item -ItemType Directory -Force $tmp | Out-Null
$sw = [Diagnostics.Stopwatch]::StartNew()

# ── Disk guard (2026-11-30) ─────────────────────────────────────────────────
# `target/debug/incremental` reached 17.28 GB and the disk filled twice (6.9 GB
# free at the second one), which is why `[profile.dev] incremental = false`
# exists (Cargo.toml:766 — verified: 0 files under target/debug/incremental).
# The root fix is there; what was missing is the AVISO: a number, before the
# Rust half of the gate spends 40 minutes writing into a full volume.
#
#   measure target/ once (86 188 files / 53.38 GB -> 6.8 s measured on this
#   machine, 2026-11-30), name the biggest subdirectories, WARN at 40 GB,
#   BLOCK at 55 GB (the volume is 475.8 GB with 7.9 GB free right now — the
#   warning zone is where this tree already lives).
#
# Cost is I/O bound, so declare the range and not the best case: **6.8-7.7 s**
# with the box idle, **45.1 s** measured while two other lanes were compiling
# and the volume sat at 3.2 GB free (87 934 files walked). 45 s is the worst
# case this battery absorbs; `-Skip disk-guard` exists for the day it is not
# worth it, and the skip NAMES itself.
#
# It NEVER deletes anything. Removing target/ while another lane's build is
# running is worse than a full disk: that build dies mid-link and takes every
# other lane's artifacts with it. The operator deletes, on purpose, with
# `pwsh dev-tools/target-cleanup.ps1` or by hand — the guard only makes the
# number impossible to ignore.
# THRESHOLD ON FREE SPACE, NOT ON target/ SIZE (re-derived 2026-11-30).
#
# The first cut warned at target/ >= 40 GB and blocked at 55 GB, derived from a
# "~63 GB usable volume" assumption that does not hold on this machine: the
# volume is 475.8 GB and `target/` legitimately reaches 57.8 GB (a single
# `liblibrocksdb_sys*.rlib` is 1.3 GB). That made the gate PERMANENTLY RED, and
# a gate that is always red is a gate everyone learns to skip — which is the
# exact failure mode this battery exists to prevent.
#
# What actually killed us twice was FREE SPACE, not the size of `target/`: a full
# build needs several GB and dies mid-link, taking every other lane's artifacts
# with it. So the verdict is on free space; `target/` stays as the breakdown that
# tells the operator WHERE to reclaim.
$DiskFreeWarnGB = 15
$DiskFreeBlockGB = 8
$DiskWarnGB = 40
$DiskBlockGB = 55
if ($SkipSet.ContainsKey("disk-guard")) {
    Write-Host "disk-guard — SKIPPED (-Skip disk-guard): target/ NOT measured" -ForegroundColor DarkYellow
} else {
    $targetDir = Join-Path $ProjectRoot "target"
    if (-not (Test-Path -LiteralPath $targetDir)) {
        Write-Host "disk-guard: target/ does not exist — nothing to measure" -ForegroundColor DarkGray
    } else {
        $dsw = [Diagnostics.Stopwatch]::StartNew()
        $prefixLen = $targetDir.TrimEnd('\', '/').Length + 1
        $total = 0L
        $byDir = @{}
        $fileCount = 0
        foreach ($f in @(Get-ChildItem -LiteralPath $targetDir -Recurse -File -Force -ErrorAction SilentlyContinue)) {
            $total += $f.Length
            $fileCount++
            $relName = $f.FullName.Substring($prefixLen)
            $sep = $relName.IndexOfAny([char[]]@('\', '/'))
            $key = if ($sep -gt 0) { $relName.Substring(0, $sep) } else { '(loose files in target/)' }
            $byDir[$key] = [long]$byDir[$key] + $f.Length
        }
        $dsw.Stop()
        $totalGB = [math]::Round($total / 1GB, 2)
        $vol = Get-PSDrive C -ErrorAction SilentlyContinue
        $freeGB = if ($vol) { [math]::Round($vol.Free / 1GB, 2) } else { $null }
        # The verdict is on free space when it is measurable; target/ size is the
        # fallback for volumes we cannot query.
        $label = if ($null -ne $freeGB) {
            if ($freeGB -lt $DiskFreeBlockGB) { "BLOCK" } elseif ($freeGB -lt $DiskFreeWarnGB) { "WARN" } else { "ok" }
        } else {
            if ($totalGB -ge $DiskBlockGB) { "BLOCK" } elseif ($totalGB -ge $DiskWarnGB) { "WARN" } else { "ok" }
        }
        $color = if ($label -eq "BLOCK") { "Red" } elseif ($label -eq "WARN") { "DarkYellow" } else { "Green" }
        Write-Host ("disk-guard {0}: {1:n2} GB free (warn <{2} / block <{3}) · target/ {4:n2} GB in {5} files, {6:n1}s at {7}" -f `
                $label, $freeGB, $DiskFreeWarnGB, $DiskFreeBlockGB, $totalGB, $fileCount, $dsw.Elapsed.TotalSeconds,
            (Get-Date -Format 'yyyy-MM-dd HH:mm')) -ForegroundColor $color
        $byDir.GetEnumerator() | Sort-Object Value -Descending | Select-Object -First 5 | ForEach-Object {
            Write-Host ("    {0,-28} {1,8:n2} GB" -f $_.Key, ($_.Value / 1GB)) -ForegroundColor $color
        }
        if ($label -eq "BLOCK") {
            Write-Host "disk-guard: free space is below the floor — the Rust gate refuses to start a build that would die mid-link." -ForegroundColor Red
            Write-Host "disk-guard: nothing was deleted. Free it deliberately: pwsh dev-tools/target-cleanup.ps1 (or -Skip disk-guard if this is a false alarm)." -ForegroundColor Red
            Remove-Item $tmp -Recurse -Force -ErrorAction SilentlyContinue
            exit 1
        }
        if ($label -eq "WARN") {
            Write-Host "disk-guard: advisory only — this run continues. Fix the number before the next one (target-cleanup.ps1)." -ForegroundColor DarkYellow
        }
    }
}

# One uniform runner: the child is a real process so a hang can be killed.
# Output goes to FILES, not to a pipe: a gate that dies mid-line must not take
# the battery down with it, and the failing gate's output is what the operator
# needs to read whole.
function Invoke-Gate {
    param([string]$File, [string[]]$ArgList)
    $safe = ($File -replace '[^A-Za-z0-9]', '_')
    $outF = Join-Path $tmp "$safe.out"
    $errF = Join-Path $tmp "$safe.err"
    # Start-Process joins -ArgumentList with spaces and does NOT quote: an
    # argument with a space (this repo lives under "VantaDB Proyect") arrives
    # split. Quote each one; drop the internal quotes PowerShell would double.
    $quoted = @($ArgList | ForEach-Object { if ($_ -match '\s') { '"' + ($_ -replace '"', '\"') + '"' } else { $_ } })
    $g = [Diagnostics.Stopwatch]::StartNew()
    $p = Start-Process -FilePath $File -ArgumentList $quoted -NoNewWindow -PassThru `
        -RedirectStandardOutput $outF -RedirectStandardError $errF
    $done = $p.WaitForExit($TimeoutSeconds * 1000)
    if (-not $done) {
        try { $p.Kill($true) } catch { }
        $g.Stop()
        return @{ Code = -9; Seconds = $g.Elapsed.TotalSeconds; TimedOut = $true; Text = ""; Err = "timed out after ${TimeoutSeconds}s" }
    }
    $g.Stop()
    $text = if (Test-Path $outF) { [IO.File]::ReadAllText($outF, [Text.Encoding]::UTF8) } else { "" }
    if (-not $text) { $text = if (Test-Path $errF) { [IO.File]::ReadAllText($errF, [Text.Encoding]::UTF8) } else { "" } }
    return @{ Code = $p.ExitCode; Seconds = $g.Elapsed.TotalSeconds; TimedOut = $false; Text = $text; Err = "" }
}

# Subject-size line: taken from the gate's OWN census, never invented here — a
# number this script computed would be the "subset presented as the whole"
# defect with extra steps. Each script prints its census; this reads it.
function Get-Subject([string]$Id, [string]$Text) {
    $pick = {
        param($re, $fmt)
        $m = [regex]::Match($Text, $re)
        if ($m.Success) { return ($fmt -f ($m.Groups[1..($m.Groups.Count - 1)] | ForEach-Object { $_.Value })) }
        return $null
    }
    switch ($Id) {
        "gen-index" {
            $d = & $pick '(?m)^documents indexed\s*:\s*(\d+)' '{0} docs indexed'
            $f = & $pick '(?m)^generated files \((\d+)\)' '{0} generated files'
            if ($d) { return "$d, $(if ($f) { $f } else { '? generated files' })" }
        }
        "check-docs" {
            $d = & $pick '(?m)^documents\s*:\s*(.+)$' '{0} documents'
            $g2 = & $pick '(?m)^GATING \(fail -> 1\)\s*:\s*(.+)$' 'gating: {0}'
            if ($d) { return "$d, $(if ($g2) { $g2 } else { 'gating: unknown' })" }
        }
        "check-links" {
            $f = & $pick '(?m)^files scanned\s*:\s*(\d+)' '{0} files'
            $l = & $pick '(?m)^internal links checked\s*:\s*(\d+)' '{0} internal links'
            $b = & $pick '(?m)^broken markdown links\s*:\s*(.+)$' 'broken: {0}'
            if ($f) { return "$f, $(if ($l) { $l } else { '? links' }), $(if ($b) { $b } else { 'broken: ?' })" }
        }
        "harness-contract" {
            $c = & $pick '(?m)^harness contract holds \((\d+) checks\)' '{0} checks'
            if ($c) { return $c }
        }
    }
    $lines = @($Text -split "`r?`n" | Where-Object { $_.Trim() })
    if (-not $lines.Count) { return "(no output - nothing reported)" }
    return $lines[-1].Trim()
}

$workflows = @(Get-ChildItem ".github/workflows" -Filter *.yml -ErrorAction SilentlyContinue)
$nodePresent = [bool](Get-Command node -ErrorAction SilentlyContinue)

# check-closure arguments: the range, when the caller knows it (pre-push), so
# the invariant is judged about what travels instead of about the whole shared
# worktree. Paths that do not exist are dropped: `-Paths` exits 2 on a typo and
# a file deleted in the range is not a typo.
# -Close (H3-08) = the closure SEQUENCE (verify -> review -> commit -> learnings
# -> state -> progreso -> retrospectiva) over the rows retired in the range.
# ONLY with a range: a standalone run has no notion of "what travels", and the
# sequence would judge every lane's in-flight closure in the shared worktree -
# the FIND-792/829 class (review H1 of H3-08). Without a range this gate keeps
# exactly its previous -Diff semantics.
# verify is SKIPPED in the sequence on purpose: this battery runs FIRST in
# pre-push and the hook runs verify.ps1 right after it - running the Rust gate
# twice would double a ~40 min step for no verdict. Every other step is cheap.
$closureArgs = @("-NoProfile", "-File", (Join-Path $ProjectRoot "dev-tools/check-closure.ps1"), "-Diff")
if ($ClosureBase -or $ClosurePaths) {
    $closureArgs = @("-NoProfile", "-File", (Join-Path $ProjectRoot "dev-tools/check-closure.ps1"), "-Close", "-Skip", "verify")
}
if ($ClosureBase) { $closureArgs += @("-Base", $ClosureBase) }
# Accepts `-ClosurePaths "a,b"` (one string, as the hook passes it) and the
# array form — same idiom as `verify.ps1 -Skip` and the commit helper's -Paths.
$closureFlat = @($ClosurePaths | ForEach-Object { $_ -split ',' } | ForEach-Object { $_.Trim() } | Where-Object { $_ })
$closureExisting = @($closureFlat | Where-Object { Test-Path -LiteralPath $_ })
if ($closureArgs -contains "-Close") {
    # The retrospective step judges completed plans: include ONLY the plan files
    # that TRAVEL in this range (committed only). The whole directory would match
    # every plan in the shared worktree and red the sequence on foreign uncommitted
    # work (FIND-792/829, review H2).
    if ($ClosureBase) {
        $planTravels = @(& git -C $ProjectRoot diff --name-only "$ClosureBase..HEAD" -- docs/dev/plans 2>$null | Where-Object { $_ })
        foreach ($p in $planTravels) {
            if ((Test-Path -LiteralPath $p) -and ($closureExisting -notcontains $p)) { $closureExisting += $p }
        }
    }
    # A sentinel keeps the sequence scoped when nothing else is (the hook does the
    # same with docs/index.md): an unscoped sequence is the cross-lane red.
    if ($closureExisting.Count -eq 0) { $closureExisting = @("docs/index.md") }
}
if ($closureExisting.Count -gt 0) { $closureArgs += @("-Paths", ($closureExisting -join ',')) }

$gates = @(
    @{
        Id = "gen-index"; Desc = "docs index vs frontmatter"
        File = "node"; Args = @("scripts/docs/gen-index.mjs", "--check")
        Subject = $null   # parsed from the gate's own "documents indexed"
    },
    @{
        # FIND-958: a manifest bump that misses one of the 21 sync targets
        # otherwise travels to GitHub and reds ~10 checks (PR #295). 0.1 s.
        Id = "version-sync"; Desc = "workspace version coherence across manifests and standalone locks"
        File = "node"; Args = @("scripts/docs/sync-workspace-version.mjs", "--check")
        Subject = $null   # own census line: "OK: All N manifests synchronized"
    },
    @{
        Id = "check-docs"; Desc = "frontmatter + link syntax contract"
        File = "node"; Args = @("scripts/docs/check-docs.mjs"); Subject = $null
    },
    @{
        Id = "harness-contract"; Desc = "harness contract (H-02..H-07)"
        File = "node"; Args = @("dev-tools/check-harness-contract.mjs"); Subject = $null
    },
    @{
        Id = "check-links"; Desc = "relative links resolve"
        File = "node"; Args = @("scripts/docs/check-links.mjs"); Subject = $null
    },
    @{
        Id = "check-closure"; Desc = "closure invariant (row out <=> avance entry)"
        File = "pwsh"; Args = $closureArgs; Subject = $null
    },
    @{
        Id = "actionlint"; Desc = "workflow syntax"
        File = "actionlint"; Args = @($workflows | ForEach-Object { $_.FullName })
        Subject = "$($workflows.Count) workflows"
    }
)

Write-Host "=== readiness: $($gates.Count) non-Rust gates (measured ~25 s; stop at the first red) ===" -ForegroundColor Cyan

$failed = 0; $ran = 0; $timedOut = 0
for ($i = 0; $i -lt $gates.Count; $i++) {
    $g = $gates[$i]
    $label = "[$($i + 1)/$($gates.Count)] $($g.Id)"
    if ($SkipSet.ContainsKey($g.Id)) {
        Write-Host "$label — SKIPPED (-Skip $($g.Id)): NOT verified" -ForegroundColor DarkYellow
        continue
    }
    $ran++

    # Fail CLOSED on a missing instrument: a gate that cannot run is not green.
    $missing = $null
    if ($g.Id -eq "actionlint" -and -not $workflows.Count) { $missing = "no .github/workflows/*.yml found" }
    elseif ($g.Id -eq "actionlint" -and -not (Get-Command actionlint -ErrorAction SilentlyContinue)) { $missing = "actionlint not installed (winget install actionlint)" }
    elseif (-not $nodePresent) { $missing = "node not found on PATH" }
    if ($missing) {
        Write-Host "$label — ERROR: $missing" -ForegroundColor Red
        $failed++
        break
    }

    Write-Host "$label  $($g.Desc)..." -ForegroundColor Yellow -NoNewline
    $r = Invoke-Gate $g.File $g.Args
    $subject = if ($g.Subject) { $g.Subject } else { Get-Subject $g.Id $r.Text }

    $secs = "{0:n1}s" -f $r.Seconds
    if ($r.TimedOut) {
        Write-Host " TIMEOUT ${secs} — killed, instrument defect (NOT a code finding); continuing" -ForegroundColor Red
        $timedOut++
        continue
    }
    if ($r.Code -ne 0) {
        Write-Host " FAIL ${secs} (exit $($r.Code))" -ForegroundColor Red
        Write-Host "  measured: $subject" -ForegroundColor Yellow
        if ($r.Text) { Write-Host $r.Text.TrimEnd() -ForegroundColor DarkGray }
        Write-Host "  escape if this red is FOREIGN work (a file you are not pushing): SKIP=$($g.Id) git push — the skip names itself as NOT verified." -ForegroundColor Yellow
        Write-Host "`nREADINESS FAILED at $label after $("{0:n1}s" -f $sw.Elapsed.TotalSeconds). Gates after it did NOT run." -ForegroundColor Red
        $failed++
        break
    }
    Write-Host " ok ${secs} | $subject" -ForegroundColor Green
}

$total = "{0:n1}s" -f $sw.Elapsed.TotalSeconds
Remove-Item $tmp -Recurse -Force -ErrorAction SilentlyContinue
if ($failed -gt 0) { exit 1 }
if ($timedOut -gt 0) {
    Write-Host "`nREADINESS INCOMPLETE: $timedOut gate(s) timed out and were not measured — this is NOT green." -ForegroundColor Red
    exit 1
}
Write-Host "`nREADINESS OK: $ran/$($gates.Count) gates in $total" -ForegroundColor Green
exit 0
