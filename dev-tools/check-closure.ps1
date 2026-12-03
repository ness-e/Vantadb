<#
.SYNOPSIS
  Closure is ONE unit: the Backlog row, the task file's **Estado:**, the avance
  entry and the commit must agree. This script checks that they do.

.DESCRIPTION
  H-04 of docs/dev/reviews/2026-11-26-harness-hardening.md (§A.7): the closure
  had five artifacts, three owners and no verifier, so the drifts were measured,
  not hypothesised:
    - task files still non-terminal after the row left the Backlog (measured
      2026-11-26: FIND-587 IN PROGRESS, plus 2026-09 audit leftovers);
    - `**Estado:**` values outside the canonical set (`Completado (2026-11-25)`,
      `RESUELTO — …`, `IN PROGRESS` without emoji) — parsers.mjs:16-21 classifies
      those as PENDING, i.e. a closed task reports as pending;
    - rows removed from the Backlog with no entry in docs/dev/avance/.

  Modes:
    -Diff    (default, the COMMIT gate): your own pending work — worktree +
             staged + untracked — against HEAD. Green means "the closure I am
             about to commit is consistent", not "the whole tree is".
    -Audit   the wide audit, explicit on purpose: pending work against the base
             branch (origin/develop, fallback HEAD~1) + the whole-tree census of
             -All. This is the one that stays red while other lanes close.
    -All     full tree: orphans (active task file whose ID is in no Backlog row
             and in no active plan) plus an ADVISORY count of legacy
             non-canonical states.
    -SelfTest  prove each rule can fail: regex fixtures + end-to-end rules in a
             throw-away git repo.

  Rules (all three, always — -Paths narrows rule (a) only):
    (a) task file in the diff with no `**Estado:**`, a non-canonical one, or
        non-terminal while its ID is in no Backlog row and no active plan;
    (b) a Backlog row ABSENT from the file being committed needs an entry in
        docs/dev/avance/ — an edited/rewritten row is not a removal (FIND-822);
    (c) whole-tree census of inherited state (advisory).

  A gate that cannot fail is not a gate. A gate that is red for everyone is a
  gate everyone ignores — that is why the default base is HEAD and the wide
  audit has to be asked for. Exit: 0 pass, 1 violation, 2 error/usage.

.PARAMETER Base
  Git ref the diff is measured against. Default: HEAD (your pending work).
  `origin/develop` (or -Audit) measures what the branch carries — that is the
  audit, not the commit gate.

.PARAMETER Paths
  Optional, comma-separated. Narrows rule (a) to files under these paths
  (segment match: `docs` matches `docs/...`, never `src/x/docsy`). It does NOT
  filter rule (b): a Backlog row removed is a closure whatever else you scope.
  Naming paths that match nothing is an error (exit 2), never a silent green.

.PARAMETER Audit
  Wide audit: base = origin/develop (fallback HEAD~1) and rule (c) enabled.

.EXAMPLE
  pwsh dev-tools/check-closure.ps1 -Diff -Paths docs/dev/tasks/H-02-H-07.md
  pwsh dev-tools/check-closure.ps1 -Audit
#>
param(
    [switch]$Diff,
    [switch]$All,
    [switch]$Audit,
    [switch]$SelfTest,
    [string]$Base = "",
    [string]$Root = "",
    [string[]]$Paths = @()
)
$Paths = @($Paths | ForEach-Object { $_ -split ',' } | Where-Object { $_ } | ForEach-Object { $_.Replace('\', '/').Trim('/') })

$ErrorActionPreference = "Continue"
$root = if ($Root) { (Resolve-Path $Root).Path } else { Split-Path -Parent $PSScriptRoot }

# B4 (review round 3): the default gate must be the lane's own pending work.
# `origin/develop` is the owner's push lag — measuring against it made the gate
# red for every lane on the tree. The wide audit is explicit (-Audit).
function Resolve-Base {
    if ($Base) { return $Base }
    if (-not $Audit) { return "HEAD" }
    & git -C $root rev-parse --verify --quiet origin/develop *> $null
    if ($LASTEXITCODE -eq 0) { return "origin/develop" }
    & git -C $root rev-parse --verify --quiet HEAD~1 *> $null
    if ($LASTEXITCODE -eq 0) { return "HEAD~1" }
    return "HEAD"
}

# Canonical tokens, compared by code point so this file stays ASCII-safe.
$CANON = '^(\u2B1C|\u23F3|\u2705|\u274C)\s+(PENDING|IN PROGRESS|COMPLETED|FAILED)\b'
$TERMINAL = '^(\u2705|\u274C)'

$violations = New-Object System.Collections.Generic.List[string]
$advisories = New-Object System.Collections.Generic.List[string]

function Read-Utf8([string]$path) {
    return [System.IO.File]::ReadAllText($path, [System.Text.Encoding]::UTF8)
}

function Get-Estado([string]$text) {
    $m = [regex]::Match($text, '(?m)^\s*-\s*\*\*Estado:\*\*\s*(.+)$')
    if (-not $m.Success) { return $null }
    return $m.Groups[1].Value.Trim()
}

function Test-Terminal([string]$estado) {
    if (-not $estado) { return $false }
    return [regex]::IsMatch($estado, $TERMINAL)
}

function Test-Canonical([string]$estado) {
    if (-not $estado) { return $false }
    return [regex]::IsMatch($estado, $CANON)
}

function Get-IdInText([string]$text) {
    $ids = New-Object System.Collections.Generic.List[string]
    foreach ($m in [regex]::Matches($text, '\b[A-Z][A-Z0-9]*-[A-Za-z0-9]+\b|\b(?:FIND|MCP|MEMG|AUD|AUDREP|DEAD|DIST|EGO|GTM|NOT|WIRE|CI|D1b)-[A-Za-z0-9]+\b')) {
        if (-not $ids.Contains($m.Value)) { $ids.Add($m.Value) }
    }
    return $ids
}

function Get-TaskFiles {
    param([string[]]$Filter)
    $dir = Join-Path $root "docs/dev/tasks"
    if (-not (Test-Path $dir)) { return @() }
    # complete/ and closed/ are archives: their state is historical, not live.
    $all = Get-ChildItem $dir -Filter *.md
    if ($Filter) {
        $all = $all | Where-Object { $rel = $_.FullName.Substring($root.Length + 1).Replace('\', '/'); $Filter -contains $rel }
    }
    return $all
}

function Get-DiffFiles([string[]]$FilePaths) {
    $out = & git -C $root diff --name-only --diff-filter=ACMR $Base -- @FilePaths 2>$null
    if ($LASTEXITCODE -ne 0) { return @() }
    $files = @($out | Where-Object { $_ })
    # M3: a brand-new task file is untracked, so `git diff` cannot see it — and
    # that is exactly the closure that nobody registers. Union the untracked set.
    $untracked = & git -C $root ls-files --others --exclude-standard -- @FilePaths 2>$null
    if ($LASTEXITCODE -eq 0) { $files += @($untracked | Where-Object { $_ }) }
    $files = @($files | Sort-Object -Unique)
    if ($Paths.Count -gt 0) {
        # Segment boundary, not `Contains`: `-Paths doc` must not match `docs/...`.
        $files = @($files | Where-Object { $f = $_; [bool]($Paths | Where-Object { $f -eq $_ -or $f.StartsWith($_ + '/') }) })
    }
    return $files
}

# FIND-822: `git diff` renders an EDITED line as `-old` + `+new`, so a row
# rewritten in place (a cell touched, the file re-emitted from another copy) put
# a `-` line in the diff while the row never left. The invariant is "the row is
# absent from the WORKTREE file => it needs an avance entry", NOT "the line is
# not in the diff". $Present is the set of IDs that still OWN a row in the
# worktree file (Get-BacklogOwnIds, the same rule (a) uses); anything in it
# survives, so it is not a retirement — and anything missing from it is (FIND-792
# stays red: a row removed without an avance entry).
# The parameter is TYPED on purpose: a bare string would make `.Contains()` a
# SUBSTRING test (`"FIND-8220".Contains("FIND-82")` is true) and swallow a real
# removal; typed, a wrong caller fails loudly instead.
function Get-RemovedBacklogIds([System.Collections.Generic.HashSet[string]]$Present) {
    $diff = & git -C $root diff -U0 $Base -- docs/dev/Backlog.md 2>$null
    if ($LASTEXITCODE -ne 0) { return @() }
    $ids = New-Object System.Collections.Generic.List[string]
    foreach ($line in $diff) {
        if ($line -match '^-' -and $line -notmatch '^---') {
            $m = [regex]::Match($line, '^\-\s*\|\s*`([^`]+)`')
            if (-not $m.Success) { continue }
            $id = $m.Groups[1].Value
            if ($Present -and $Present.Contains($id)) { continue }
            if (-not $ids.Contains($id)) { $ids.Add($id) }
        }
    }
    return $ids
}

function Test-IdMentioned([string]$haystack, [string]$id) {
    return [regex]::IsMatch($haystack, '(?<![A-Za-z0-9-])' + [regex]::Escape($id) + '(?![A-Za-z0-9-])')
}

function Test-AvanceHasId([string]$id) {
    $dir = Join-Path $root "docs/dev/avance"
    if (-not (Test-Path $dir)) { return $false }
    return [bool](Get-ChildItem $dir -Recurse -Filter *.md |
        Where-Object { Test-IdMentioned (Read-Utf8 $_.FullName) $id } |
        Select-Object -First 1)
}

# ── Self-test: each rule must be able to fail ───────────────────────────────
function Invoke-SelfTest {
    $sample = "## Metadata`n- **Estado:** " + [char]0x23F3 + " IN PROGRESS`n"
    $removed = @("-| ``FIND-999`` | x | y |", "-| ``FIND-998`` | x | y |", "+| ``FIND-997`` | new |")
    $removedIds = @()
    foreach ($line in $removed) {
        if ($line -match '^-' -and $line -notmatch '^---') {
            $m = [regex]::Match($line, '^\-\s*\|\s*`([^`]+)`')
            if ($m.Success) { $removedIds += $m.Groups[1].Value }
        }
    }

    $cases = @(
        @("terminal: COMPLETED is terminal", (Test-Terminal ([string][char]0x2705 + " COMPLETED"))),
        @("terminal: FAILED is terminal", (Test-Terminal ([string][char]0x274C + " FAILED"))),
        @("terminal: IN PROGRESS is not", (-not (Test-Terminal ([string][char]0x23F3 + " IN PROGRESS")))),
        @("canonical: PENDING accepted", (Test-Canonical ([string][char]0x2B1C + " PENDING"))),
        @("canonical: 'Completado (date)' rejected", (-not (Test-Canonical ([string][char]0x2705 + " Completado (2026-11-25)")))),
        @("canonical: bare 'IN PROGRESS' rejected", (-not (Test-Canonical "IN PROGRESS"))),
        @("estado: parsed from metadata", ($null -ne (Get-Estado $sample))),
        @("estado: absent -> null", ($null -eq (Get-Estado "no field here"))),
        @("closure: removed rows parsed", ($removedIds.Count -eq 2 -and $removedIds[0] -eq "FIND-999"))
    )

    $failed = 0
    foreach ($c in $cases) {
        $name = $c[0]
        $pass = [bool]$c[1]
        Write-Host ("{0}  {1}" -f $(if ($pass) { "ok  " } else { "FAIL" }), $name)
        if (-not $pass) { $failed++ }
    }
    Write-Host ("`n{0}/{1} self-test fixtures passed" -f ($cases.Count - $failed), $cases.Count)
    if ($failed -gt 0) { exit 1 }
}

# L1: the fixtures above test the regexes. These test the three RULES end-to-end,
# in a throw-away git repo, by re-invoking this script with -Root.
function Invoke-EndToEnd {
    $scriptPath = Join-Path $PSScriptRoot "check-closure.ps1"
    $tmp = Join-Path $env:TEMP ("closure-e2e-" + [guid]::NewGuid().ToString("N").Substring(0, 8))
    $utf8 = New-Object System.Text.UTF8Encoding($false)
    $write = { param($rel, $text) $p = Join-Path $tmp $rel; New-Item -ItemType Directory -Force (Split-Path $p) | Out-Null; [System.IO.File]::WriteAllText($p, $text, $utf8) }
    $run = { param($extra) $o = & pwsh -NoProfile -File $scriptPath @extra 2>&1; $script:lastOut = ($o -join "`n"); return $LASTEXITCODE }
    $cases = @()

    & $write "docs/dev/Backlog.md" "# Backlog`n`n| ID | Hallazgo |`n|---|---|`n| ``FIND-901`` | x |`n"
    & $write "docs/dev/avance/activo/core.md" "# core`n"
    & git -C $tmp init -q 2>$null
    & git -C $tmp -c user.email=t@t -c user.name=t add -A 2>$null
    & git -C $tmp -c user.email=t@t -c user.name=t commit -qm init 2>$null

    # (a) + M3 (untracked) + M4 (FIND-90 vs FIND-901): orphan active task
    & $write "docs/dev/tasks/FIND-90.md" ("## Metadata`n- **Estado:** " + [char]0x23F3 + " IN PROGRESS`n")
    $cases += ,@("e2e (a): untracked active orphan is a violation (FIND-90 vs FIND-901)", ((& $run @("-Diff", "-Root", $tmp)) -eq 1))
    Remove-Item (Join-Path $tmp "docs/dev/tasks/FIND-90.md") -Force

    # (b) non-canonical Estado on a touched task file
    & $write "docs/dev/tasks/FIND-91.md" ("## Metadata`n- **Estado:** " + [char]0x2705 + " Completado (2026-11-25)`n")
    $cases += ,@("e2e (b): non-canonical Estado is a violation", ((& $run @("-Diff", "-Root", $tmp)) -eq 1))
    Remove-Item (Join-Path $tmp "docs/dev/tasks/FIND-91.md") -Force

    # (d) B1' (round 5): a task file that OWNS a Backlog row must pass. Without
    # this case the functions-before-calls bug was invisible: every active file
    # was reported orphan and the other fixtures still went green.
    & $write "docs/dev/tasks/FIND-901.md" ("## Metadata`n- **Estado:** " + [char]0x23F3 + " IN PROGRESS`n")
    $cases += ,@("e2e (d): task file WITH its own Backlog row passes", ((& $run @("-Diff", "-Root", $tmp)) -eq 0))
    Remove-Item (Join-Path $tmp "docs/dev/tasks/FIND-901.md") -Force

    # (b2) FIND-822: a row REWRITTEN in place is not a retirement. `git diff`
    # renders an edited line as `-old` + `+new`, and the old detector read every
    # `-` line as a close: it demanded an avance entry for a row that never left.
    & $write "docs/dev/Backlog.md" "# Backlog`n`n| ID | Hallazgo |`n|---|---|`n| ``FIND-901`` | x reescrita |`n"
    $cases += ,@("e2e (b2): in-place row rewrite is NOT a removal", ((& $run @("-Diff", "-Base", "HEAD", "-Root", $tmp)) -eq 0))

    # (b3) the whole table re-emitted in another ORDER: git renders a reordered
    # block as `-`/`+` for every row, and every row survives. Also not a close.
    & $write "docs/dev/Backlog.md" "# Backlog`n`n| ID | Hallazgo |`n|---|---|`n| ``FIND-901`` | x |`n| ``FIND-902`` | y |`n"
    & git -C $tmp -c user.email=t@t -c user.name=t add -A 2>$null
    & git -C $tmp -c user.email=t@t -c user.name=t commit -qm two 2>$null
    & $write "docs/dev/Backlog.md" "# Backlog`n`n| ID | Hallazgo |`n|---|---|`n| ``FIND-902`` | y |`n| ``FIND-901`` | x |`n"
    $cases += ,@("e2e (b3): reordered table rewrite is NOT a removal", ((& $run @("-Diff", "-Base", "HEAD", "-Root", $tmp)) -eq 0))

    # (c) a Backlog row removed with no avance entry
    & $write "docs/dev/Backlog.md" "# Backlog`n`n| ID | Hallazgo |`n|---|---|`n| ``FIND-901`` | x |`n| ``FIND-902`` | y |`n"
    & git -C $tmp -c user.email=t@t -c user.name=t add -A 2>$null
    & git -C $tmp -c user.email=t@t -c user.name=t commit -qm row 2>$null
    & $write "docs/dev/Backlog.md" "# Backlog`n`n| ID | Hallazgo |`n|---|---|`n| ``FIND-901`` | x |`n"
    $cases += ,@("e2e (c): removed row without avance entry is a violation", ((& $run @("-Diff", "-Base", "HEAD", "-Root", $tmp)) -eq 1))

    # (c') the same close WITH an avance entry passes (the rule is not just "always red")
    & $write "docs/dev/avance/activo/core.md" "# core`n`n- ``FIND-902`` cerrada.`n"
    $cases += ,@("e2e (c'): removed row with avance entry passes", ((& $run @("-Diff", "-Base", "HEAD", "-Root", $tmp)) -eq 0))

    # (c'') the same close with a task file still in PARCIAL: the avance entry is
    # there, the row is out, and the work fell short of its bar. That is how
    # FIND-917 was retired by mistake on 2026-11-30.
    & $write "docs/dev/tasks/FIND-902.md" "---`ntitle: `"FIND-902`"`nkind: task`n---`n`n- **Estado:** ⏳ IN PROGRESS - soak 8,66x contra una vara de 2x`n"
    $cases += ,@("e2e (c''): removed row whose task file says PARCIAL is a violation", ((& $run @("-Diff", "-Base", "HEAD", "-Root", $tmp)) -eq 1))

    # (c''') and the same task file once the work is actually done
    & $write "docs/dev/tasks/FIND-902.md" "---`ntitle: `"FIND-902`"`nkind: task`n---`n`n- **Estado:** ✅ COMPLETED`n"
    $cases += ,@("e2e (c'''): removed row whose task file says COMPLETED passes", ((& $run @("-Diff", "-Base", "HEAD", "-Root", $tmp)) -eq 0))

    Remove-Item $tmp -Recurse -Force -ErrorAction SilentlyContinue

    $failed = 0
    foreach ($c in $cases) {
        Write-Host ("{0}  {1}" -f $(if ($c[1]) { "ok  " } else { "FAIL" }), $c[0])
        if (-not $c[1]) {
            $failed++
            if ($script:lastOut) { Write-Host "-- output --`n$($script:lastOut)" -ForegroundColor DarkGray }
        }
    }
    Write-Host ("`n{0}/{1} end-to-end rules passed" -f ($cases.Count - $failed), $cases.Count)
    if ($failed -gt 0) { exit 1 }
}

if ($SelfTest) { Invoke-SelfTest; Invoke-EndToEnd; if (-not $All -and -not $Diff -and -not $Audit) { exit 0 } }

# -Audit = the wide audit: measure against the branch AND census the whole tree.
if ($Audit) { $All = $true; $Diff = $true }
if (-not $All -and -not $Diff) { $Diff = $true }   # diff-scoped (vs HEAD) is the default
if (-not $Base) { $Base = Resolve-Base }

Write-Host "=== Closure check (H-04) — $(if ($Diff) { "diff vs $Base" } else { 'whole tree' }) ===" -ForegroundColor Cyan

# ── (a) orphans: active task file whose ID is in no Backlog row and no active plan
$backlogPath = Join-Path $root "docs/dev/Backlog.md"
$backlogText = if (Test-Path $backlogPath) { Read-Utf8 $backlogPath } else { "" }
# ACTIVE plans only: an archived plan mentioning the ID is history, not a queue.
# Same rule as check-harness-contract.mjs: absence of `status:` means active.
$planText = ""
$planDir = Join-Path $root "docs/dev/plans"
if (Test-Path $planDir) {
    $planText = (Get-ChildItem $planDir -Filter *.md |
        Where-Object { $s = [regex]::Match((Read-Utf8 $_.FullName), '(?m)^status:\s*([^\s#]+)'); -not $s.Success -or $s.Groups[1].Value -notmatch '^(superseded|archived|done|completed|closed)$' } |
        ForEach-Object { Read-Utf8 $_.FullName }) -join "`n"
}
$backlogIds = $null
$planIds = $null
# Review round 4 (B3) + round 5 (B1'): an ID counts only when it OWNS a row/cell.
# `Test-IdPresent` matched `H-02-H-07` inside FIND-778's row (a mention in its
# `Ver:` cell). PowerShell does NOT hoist functions: these two MUST be defined
# before the calls below, or the calls return $null and every active task file
# is reported orphan (measured: MEMG-03, which has its own row, failed).
function Get-BacklogOwnIds([string]$text) {
    $set = New-Object 'System.Collections.Generic.HashSet[string]'
    foreach ($line in ($text -split "`n")) {
        $m = [regex]::Match($line, '^\s*\|\s*`([^`]+)`\s*\|')
        if ($m.Success) { [void]$set.Add($m.Groups[1].Value) }
    }
    return ,$set
}

function Get-PlanOwnIds([string]$text) {
    $set = New-Object 'System.Collections.Generic.HashSet[string]'
    $lines = $text -split "`n"
    for ($i = 0; $i -lt $lines.Count; $i++) {
        if ($lines[$i] -notmatch '^\s*\|') { continue }
        $hdr = @($lines[$i].Split('|') | ForEach-Object { $_.Trim() })
        $idCol = [Array]::IndexOf($hdr, 'ID')
        if ($idCol -lt 1) { continue }
        for ($j = $i + 2; $j -lt $lines.Count -and $lines[$j] -match '^\s*\|'; $j++) {
            $cells = @($lines[$j].Split('|') | ForEach-Object { $_.Trim() })
            if ($idCol -lt $cells.Count) {
                $c = $cells[$idCol].Trim('`', ' ')
                if ($c) { [void]$set.Add($c) }
            }
        }
    }
    return ,$set
}

$backlogIds = Get-BacklogOwnIds $backlogText
$planIds = Get-PlanOwnIds $planText

$taskFilter = $null
if ($Diff) {
    # A path that does not exist is a typo, and a typo used to switch rule (a)
    # off in silence (review round 3, nit). A path that exists but has nothing
    # pending is simply "nothing to check".
    foreach ($p in $Paths) {
        if (-not (Test-Path (Join-Path $root $p))) {
            Write-Host "ERROR: -Paths names '$p', which does not exist. Nothing was checked." -ForegroundColor Red
            exit 2
        }
    }
    $changed = @(Get-DiffFiles @("docs/dev/tasks"))
    if ($Paths.Count -gt 0 -and $changed.Count -eq 0) {
        Write-Host "  (a) nothing pending under -Paths ($($Paths -join ', ')) — rule (a) not exercised" -ForegroundColor Gray
    }
    $taskFilter = @($changed | Where-Object { $_ -like "docs/dev/tasks/*" })
    if (-not $taskFilter.Count -and $Paths.Count -eq 0) { Write-Host "  (a) no task file in the diff — skipped for this run" -ForegroundColor Gray }
}
$taskFiles = @(Get-TaskFiles $taskFilter)
if ($Diff -and (-not $taskFilter -or $taskFilter.Count -eq 0)) { $taskFiles = @() }
$orphanCount = 0
$legacyNoField = 0
foreach ($f in $taskFiles) {
    $text = Read-Utf8 $f.FullName
    $estado = Get-Estado $text
    if (-not $estado) {
        # A task file you are touching must carry its state; inherited archives
        # without the field are an advisory census, never a new failure.
        if ($Diff) {
            $violations.Add("$($f.Name): task file has no '**Estado:**' field")
        } else {
            $legacyNoField++
        }
        continue
    }
    if (-not (Test-Canonical $estado)) {
        if ($Diff) {
            $violations.Add("$($f.Name): '**Estado:** $estado' is outside the canonical set (PENDING|IN PROGRESS|COMPLETED|FAILED with emoji) — parsers.mjs reads it as PENDING")
        }
        continue
    }
    if (Test-Terminal $estado) { continue }

    $id = [System.IO.Path]::GetFileNameWithoutExtension($f.Name)
    if ($backlogIds.Contains($id)) { continue }
    if ($planIds.Contains($id)) { continue }
    $orphanCount++
    $violations.Add("$id ($estado): active task file whose row is in no Backlog and in no active plan — the closure left this state behind")
}

# ── (b) closure: a row removed from the Backlog needs an avance entry ────────
# Always runs. `-Paths` narrows rule (a) only: a removed row is a closure
# whatever else you scoped, and if the Backlog did not change this returns
# nothing (review round 3: the old guard skipped this rule in silence).
$removedIds = @()
if ($Diff) {
    # FIND-822: subtract the rows that still exist — a rewrite is not a close.
    $removedIds = @(Get-RemovedBacklogIds $backlogIds)
    if (-not $removedIds.Count) { Write-Host "  (b) no Backlog row removed in the diff" -ForegroundColor Gray }
}
foreach ($id in $removedIds) {
    if (Test-AvanceHasId $id) { continue }
    $violations.Add("$id : row removed from docs/dev/Backlog.md with NO entry in docs/dev/avance/ — the close is not registered")
}

# ── (b2) a row removed while its task file says PARCIAL is not a close ───────
# Measured 2026-11-30: FIND-917 was retired with its own task file saying the
# work had fallen short of its bar (soak 8,66x against <=2x). The closure
# invariant was satisfied — row out, avance entry present — and the row still
# had to be restored by hand. The avance entry cannot judge that; the task file
# is the only artefact that knows whether the bar was met.
foreach ($id in $removedIds) {
    $tf = Get-TaskFiles $null | Where-Object { $_.BaseName -eq $id } | Select-Object -First 1
    if (-not $tf) { continue }   # a missing task file is H-08's finding, not this rule's
    $estado = Get-Estado (Read-Utf8 $tf.FullName)
    if ($estado -and $estado -notmatch 'COMPLETED') {
        $violations.Add("$id : row removed while its task file says '$estado' — a row does not close on a partial (restore it, or finish the work)")
    }
}

# ── (c) advisory: whole-tree legacy census (never fails by itself)
if ($All) {
    $legacy = New-Object System.Collections.Generic.List[string]
    foreach ($f in (Get-TaskFiles $null)) {
        $estado = Get-Estado (Read-Utf8 $f.FullName)
        if ($estado -and -not (Test-Canonical $estado)) { $legacy.Add($estado) }
    }
    $kinds = ($legacy | Group-Object | Sort-Object Count -Descending)
    $advisories.Add("$($legacy.Count) task file(s) with non-canonical '**Estado:**' + $legacyNoField without the field — inherited from before 2026-11-26 ($($kinds.Count) distinct forms). Fix the ones you touch; the canonical set is enforced on every touched task file.")
}

# ── report ───────────────────────────────────────────────────────────────────
foreach ($a in $advisories) { Write-Host "  WARN  $a" -ForegroundColor Yellow }
if ($violations.Count -gt 0) {
    foreach ($v in $violations) { Write-Host "  FAIL  $v" -ForegroundColor Red }
    Write-Host "`nCLOSURE: $($violations.Count) violation(s)" -ForegroundColor Red
    exit 1
}
Write-Host "`nCLOSURE OK ($(if ($Diff) { "diff-scoped" } else { 'whole tree' }))" -ForegroundColor Green
exit 0
