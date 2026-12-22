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
    -Close   (H3-08) the closure SEQUENCE, in order, for every row retired in
             the diff: verify -> review -> commit -> learnings -> state ->
             progreso -> retrospectiva. Implies -Diff. Each step is judged by the
             artefact it leaves, never by a copy of another gate's rule; each
             step prints ok/FAIL/SKIP with its evidence, and a skipped step NAMES
             itself. -Skip <step>[,<step>] opts out explicitly.
    -SelfTest  prove each rule can fail: regex fixtures + end-to-end rules in a
             throw-away git repo.

  Rules (-Diff: a, b, c; -Close adds d and hands b/b2 to its steps):
    (a) task file in the diff with no `**Estado:**`, a non-canonical one, or
        non-terminal while its ID is in no Backlog row and no active plan;
    (b) a Backlog row ABSENT from the file being committed needs an entry in
        docs/dev/avance/ — an edited/rewritten row is not a removal (FIND-822);
    (c) whole-tree census of inherited state (advisory).
    (d) -Close only: a retired row declares a closure, and the closure must be
        COMPLETE in order (see -Close). With -Paths (the hook passes the range's
        task files) the sequence only judges closures whose task file is in that
        set, so uncommitted foreign work cannot turn it red (FIND-792/829).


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
  In -Close it also scopes the SEQUENCE to closures whose task file is in the
  set. Naming paths that match nothing is an error (exit 2), never a silent green.

.PARAMETER Audit
  Wide audit: base = origin/develop (fallback HEAD~1) and rule (c) enabled.

.PARAMETER Close
  The closure SEQUENCE (H3-08) over the rows retired in the diff. Runs verify
  (dev-tools/verify.ps1) unless -Skip verify.

.PARAMETER Skip
  Steps to skip by name: verify, review, commit, learnings, state, progreso,
  retrospectiva. A skipped step NAMES itself; skipping is never silent.

.PARAMETER ReviewJson
  The ACCEPT review payload (`{mode, reviewer, reviewer_context,
  author_context, verdict[, waiver]}`). Validated by the CANONICAL guard
  validateReviewAccept (`.opencode/task-system/config/state-tools.mjs`) when
  the payload is supplied.

.EXAMPLE
  pwsh dev-tools/check-closure.ps1 -Diff -Paths docs/dev/tasks/H-02-H-07.md
  pwsh dev-tools/check-closure.ps1 -Audit
  pwsh dev-tools/check-closure.ps1 -Close -ReviewJson '{"mode":"fresh","reviewer":"vanta-review","reviewer_context":"ses_a","author_context":"ses_b","verdict":"approve"}'
#>
param(
    [switch]$Diff,
    [switch]$All,
    [switch]$Audit,
    [switch]$SelfTest,
    [switch]$Close,
    [string[]]$Skip = @(),
    [string]$ReviewJson = "",
    [string]$Base = "",
    [string]$Root = "",
    [string[]]$Paths = @()
)
$Paths = @($Paths | ForEach-Object { $_ -split ',' } | Where-Object { $_ } | ForEach-Object { $_.Replace('\', '/').Trim('/') })
$SkipSet = @{}
foreach ($entry in $Skip) { foreach ($id in ($entry -split ',')) { $t = $id.Trim().ToLower(); if ($t) { $SkipSet[$t] = $true } } }

# Stop, not Continue (H3-08): with `Continue` a cmdlet error was written and the
# run carried on, so an instrument failure could end in a green exit. Native
# commands (git, node, pwsh) still report through $LASTEXITCODE, which every
# call site below checks explicitly.
$ErrorActionPreference = "Stop"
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

# ONE lookup for an ID's task file (H3-08): live tree first, then the archives.
# Same resolution the MCP uses to find a task and H-08 uses to demand one:
# a rule that only looks at the live tree goes blind the moment the closure is
# archived - which is exactly when the closure is being judged.
function Get-TaskFileById([string]$id) {
    foreach ($rel in @("docs/dev/tasks/$id.md", "docs/dev/tasks/complete/$id.md", "docs/dev/tasks/closed/$id.md")) {
        $p = Join-Path $root $rel
        if (Test-Path $p) { return [pscustomobject]@{ Path = $p; Rel = $rel } }
    }
    return $null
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

# ONE row parser for both sides of the invariant (H3-08). A Backlog row is
# `| `ID` | ...`; the worktree reader (Get-BacklogOwnIds) and the diff reader
# (Get-RemovedBacklogIds) MUST agree on that shape, or a rewrite reads as a
# removal on one side and as a survivor on the other (the FIND-822 class).
function Get-RowIds([string[]]$Lines) {
    foreach ($line in $Lines) {
        $m = [regex]::Match($line, '^\s*\|\s*`([^`]+)`\s*\|')
        if ($m.Success) { $m.Groups[1].Value }
    }
}

# IDs that OWN a Backlog row (never a mention in another row's cell: review
# round 4/5 measured `H-02-H-07` matching inside FIND-778's `Ver:` cell).
# Defined here, before its callers (SelfTest fixture and rule (a)): PowerShell
# does NOT hoist functions.
function Get-BacklogOwnIds([string]$text) {
    $set = New-Object 'System.Collections.Generic.HashSet[string]'
    foreach ($id in (Get-RowIds @($text -split "`n"))) { [void]$set.Add($id) }
    return ,$set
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
        if ($line -notmatch '^-' -or $line -match '^---') { continue }
        # strip the diff marker so BOTH sides go through the same row regex
        foreach ($id in (Get-RowIds @($line.Substring(1)))) {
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

# §Review of a task file, as data (H3-08). The closure sequence judges the
# REGISTRATION (verdict, premise, reviewer), never the prose: a review that says
# "changes-required" or refutes the premise must not close a task.
function Get-ReviewBlock([string]$text) {
    $m = [regex]::Match($text, '(?ms)^##\s+Review\b[^\n]*\n(.*?)(?=^##\s|\z)')
    if (-not $m.Success) { return $null }
    $body = $m.Groups[1].Value
    $pick = { param($re) $x = [regex]::Match($body, $re); if ($x.Success) { $x.Groups[1].Value.Trim() } else { $null } }
    return [pscustomobject]@{
        Verdict  = & $pick '(?m)^\s*-\s*\*\*Veredicto:\*\*\s*(.+)$'
        Reviewer = & $pick '(?m)^\s*-\s*\*\*Revisor:\*\*\s*(.+)$'
        Premise  = & $pick '(?m)^\s*-\s*\*\*Premisa[^:]*:\*\*\s*(.+)$'
    }
}

# ── Self-test: each rule must be able to fail ───────────────────────────────
function Invoke-SelfTest {
    $sample = "## Metadata`n- **Estado:** " + [char]0x23F3 + " IN PROGRESS`n"
    # The fixtures call the REAL functions (H3-08): a fixture that re-implements
    # the regex it tests can stay green while the script's copy is broken.
    $diffLines = @("-| ``FIND-999`` | x | y |", "-| ``FIND-998`` | x | y |", "+| ``FIND-997`` | new |")
    $removedIds = @()
    foreach ($line in $diffLines) {
        if ($line -notmatch '^-' -or $line -match '^---') { continue }
        $removedIds += Get-RowIds @($line.Substring(1))
    }
    $worktreeIds = Get-BacklogOwnIds "| ``FIND-999`` | x |`n| ``FIND-997`` | new |`ntexto sin fila"
    $reviewOk = Get-ReviewBlock "## Review`n`n- **Revisor:** vanta-review`n- **Premisa (H-07):** confirmada`n- **Veredicto:** $([char]0x2705) approve`n"
    $reviewNo = Get-ReviewBlock "## Review`n`n- **Veredicto:** $([char]0x274C) cambios requeridos`n"

    $cases = @(
        @("terminal: COMPLETED is terminal", (Test-Terminal ([string][char]0x2705 + " COMPLETED"))),
        @("terminal: FAILED is terminal", (Test-Terminal ([string][char]0x274C + " FAILED"))),
        @("terminal: IN PROGRESS is not", (-not (Test-Terminal ([string][char]0x23F3 + " IN PROGRESS")))),
        @("canonical: PENDING accepted", (Test-Canonical ([string][char]0x2B1C + " PENDING"))),
        @("canonical: 'Completado (date)' rejected", (-not (Test-Canonical ([string][char]0x2705 + " Completado (2026-11-25)")))),
        @("canonical: bare 'IN PROGRESS' rejected", (-not (Test-Canonical "IN PROGRESS"))),
        @("estado: parsed from metadata", ($null -ne (Get-Estado $sample))),
        @("estado: absent -> null", ($null -eq (Get-Estado "no field here"))),
        @("closure: removed rows parsed", ($removedIds.Count -eq 2 -and $removedIds[0] -eq "FIND-999")),
        @("closure: worktree rows parsed", ($worktreeIds.Count -eq 2 -and $worktreeIds.Contains("FIND-997"))),
        @("closure: ONE parser reads both sides", (@($removedIds | Where-Object { $worktreeIds.Contains($_) }).Count -eq 1)),
        @("review: approve parsed", ($reviewOk -and $reviewOk.Verdict -match 'approve' -and $reviewOk.Premise -eq 'confirmada' -and $reviewOk.Reviewer -eq 'vanta-review')),
        @("review: rejected verdict parsed", ($reviewNo -and $reviewNo.Verdict -match 'cambios requeridos'))
    )

    # HARD-07 CLI: validate payloads with the REAL guard when this checkout has it.
    $guard = Join-Path $PSScriptRoot "../.opencode/task-system/config/state-tools.mjs"
    if ((Test-Path $guard) -and (Get-Command node -ErrorAction SilentlyContinue)) {
        $null = & node $guard --validate-review '{"mode":"fresh","reviewer":"vanta-review","reviewer_context":"ses_reviewer","author_context":"ses_author","verdict":"approve"}' 2>&1
        $cases += , @("review cli: fresh payload accepted", ($LASTEXITCODE -eq 0))
        $null = & node $guard --validate-review '{"mode":"degraded","verdict":"approve"}' 2>&1
        $cases += , @("review cli: degraded without waiver blocked", ($LASTEXITCODE -eq 1))
        $null = & node $guard --validate-review '{"mode":"fresh","reviewer":"x","reviewer_context":"ses_same","author_context":"ses_same","verdict":"approve"}' 2>&1
        $cases += , @("review cli: same context blocked (P2-01)", ($LASTEXITCODE -eq 1))
    } else {
        Write-Host "skip  review cli: .opencode guard absent (.opencode is local-only) or node missing" -ForegroundColor DarkGray
    }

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

    # ── -Close (H3-08): the closure SEQUENCE must fail STEP BY STEP ──────────
    # A gate that cannot fail is not a gate: every step gets a fixture that
    # breaks exactly one thing, checks the RIGHT step is named, and restores it.
    $mark = [string][char]0x2705
    $reviewOk = "## Review`n`n- **Revisor:** vanta-review`n- **Premisa (H-07):** confirmada`n- **Veredicto:** $mark approve`n"
    $taskOk = "---`ntitle: `"X`"`nkind: task`n---`n`n- **Estado:** $mark COMPLETED`n`n$reviewOk"
    & $write "docs/dev/Backlog.md" "# Backlog`n`n| ID | Hallazgo |`n|---|---|`n| ``FIND-911`` | x |`n| ``FIND-912`` | y |`n"
    & $write ".opencode/task-system/memory/lessons.md" "- d | FIND-911 | l | ref: x`n- d | FIND-912 | l | ref: y`n"
    & $write "docs/dev/avance/activo/core.md" "# core`n`n- ``FIND-911`` cerrada.`n- ``FIND-912`` cerrada.`n"
    & $write "docs/dev/tasks/complete/FIND-911.md" $taskOk
    & $write "docs/dev/tasks/complete/FIND-912.md" $taskOk
    & git -C $tmp -c user.email=t@t -c user.name=t add -A 2>$null
    & git -C $tmp -c user.email=t@t -c user.name=t commit -qm "feat: FIND-911 FIND-912 - closure fixtures" 2>$null
    # the rows retire (a close declares itself); the task files stay committed
    & $write "docs/dev/Backlog.md" "# Backlog`n`n| ID | Hallazgo |`n|---|---|`n"

    $rc = & $run @("-Close", "-Skip", "verify", "-Root", $tmp)
    $cases += ,@("e2e (d1): a complete closure sequence passes", ($rc -eq 0 -and $script:lastOut -match 'CLOSURE SEQUENCE: 2 closure'))
    # d1b: verify is EXECUTED by default and fails CLOSED when the instrument is absent
    $rc = & $run @("-Close", "-Root", $tmp)
    $cases += ,@("e2e (d1b): -Close without -Skip verify fails closed when verify.ps1 is absent", ($rc -eq 1 -and $script:lastOut -match 'verify\s+FAIL'))

    # d2: the review says changes-required -> the review step, not a crash
    & $write "docs/dev/tasks/complete/FIND-912.md" "---`ntitle: `"FIND-912`"`nkind: task`n---`n`n- **Estado:** $mark COMPLETED`n`n## Review`n`n- **Veredicto:** $([char]0x274C) cambios requeridos`n"
    $rc = & $run @("-Close", "-Skip", "verify", "-Root", $tmp)
    $cases += ,@("e2e (d2): a rejected review does not close", ($rc -eq 1 -and $script:lastOut -match 'FIND-912\s+review\s+FAIL'))
    & $write "docs/dev/tasks/complete/FIND-912.md" $taskOk

    # d3: no learnings entry for FIND-912
    & $write ".opencode/task-system/memory/lessons.md" "- d | FIND-911 | l | ref: x`n"
    $rc = & $run @("-Close", "-Skip", "verify", "-Root", $tmp)
    $cases += ,@("e2e (d3): missing learnings entry fails", ($rc -eq 1 -and $script:lastOut -match 'FIND-912\s+learnings\s+FAIL'))
    & $write ".opencode/task-system/memory/lessons.md" "- d | FIND-911 | l | ref: x`n- d | FIND-912 | l | ref: y`n"

    # d3b: no avance entry for FIND-912 -> the progreso step (the rule (b) invariant)
    & $write "docs/dev/avance/activo/core.md" "# core`n`n- ``FIND-911`` cerrada.`n"
    $rc = & $run @("-Close", "-Skip", "verify", "-Root", $tmp)
    $cases += ,@("e2e (d3b): missing avance entry fails the progreso step", ($rc -eq 1 -and $script:lastOut -match 'FIND-912\s+progreso\s+FAIL'))
    & $write "docs/dev/avance/activo/core.md" "# core`n`n- ``FIND-911`` cerrada.`n- ``FIND-912`` cerrada.`n"

    # d4: the closure file is not committed (untracked) -> the commit step
    & $write "docs/dev/Backlog.md" "# Backlog`n`n| ID | Hallazgo |`n|---|---|`n| ``FIND-913`` | z |`n"
    & git -C $tmp -c user.email=t@t -c user.name=t add -A 2>$null
    & git -C $tmp -c user.email=t@t -c user.name=t commit -qm "row 913" 2>$null
    & $write "docs/dev/tasks/complete/FIND-913.md" $taskOk
    & $write ".opencode/task-system/memory/lessons.md" "- d | FIND-911 | l | ref: x`n- d | FIND-912 | l | ref: y`n- d | FIND-913 | l | ref: z`n"
    & $write "docs/dev/avance/activo/core.md" "# core`n`n- ``FIND-911`` cerrada.`n- ``FIND-912`` cerrada.`n- ``FIND-913`` cerrada.`n"
    & $write "docs/dev/Backlog.md" "# Backlog`n`n| ID | Hallazgo |`n|---|---|`n"
    $rc = & $run @("-Close", "-Skip", "verify", "-Root", $tmp)
    $cases += ,@("e2e (d4): an uncommitted closure file fails the commit step", ($rc -eq 1 -and $script:lastOut -match 'FIND-913\s+commit\s+FAIL'))
    # d4b: -Paths scopes the sequence to the closures that travel: the hook's
    # mitigation for the shared-Backlog cross-lane red (FIND-792/829).
    $cases += ,@("e2e (d4b): -Paths leaves a foreign closure out of scope", ((& $run @("-Close", "-Skip", "verify", "-Paths", "docs/dev/tasks/complete/FIND-911.md", "-Root", $tmp)) -eq 0))
    # d5: the skip is explicit and NAMED, never silent
    $rc = & $run @("-Close", "-Skip", "verify,commit", "-Root", $tmp)
    $cases += ,@("e2e (d5): -Skip commit names the skip and passes", ($rc -eq 0 -and $script:lastOut -match 'commit\s+SKIP'))

    # d6: the same closure once its file is committed
    & git -C $tmp -c user.email=t@t -c user.name=t add docs/dev/tasks/complete/FIND-913.md 2>$null
    & git -C $tmp -c user.email=t@t -c user.name=t commit -qm "feat: FIND-913 - closure" 2>$null
    $cases += ,@("e2e (d6): the same closure committed passes", ((& $run @("-Close", "-Skip", "verify", "-Root", $tmp)) -eq 0))

    # d7/d8: the retrospective at plan end (Start/Stop/Continue + one measured action)
    & $write "docs/dev/plans/p-close.md" "---`ntitle: `"p`"`nkind: plan`nstatus: active`n---`n`n# p`n"
    & git -C $tmp -c user.email=t@t -c user.name=t add -A 2>$null
    & git -C $tmp -c user.email=t@t -c user.name=t commit -qm "plan active" 2>$null
    & $write "docs/dev/plans/p-close.md" "---`ntitle: `"p`"`nkind: plan`nstatus: completed`n---`n`n# p`n"
    & git -C $tmp -c user.email=t@t -c user.name=t add docs/dev/plans/p-close.md 2>$null
    $rc = & $run @("-Close", "-Skip", "verify", "-Root", $tmp)
    $cases += ,@("e2e (d7): a completed plan without a retrospective fails", ($rc -eq 1 -and $script:lastOut -match 'retrospectiva\s+FAIL'))
    & $write "docs/dev/plans/p-close.md" "---`ntitle: `"p`"`nkind: plan`nstatus: completed`n---`n`n# p`n`n## Retrospectiva (Start/Stop/Continue)`n`n- Start: x`n- Stop: y`n- Continue: z`n- Accion medible: retries/tarea`n"
    & git -C $tmp -c user.email=t@t -c user.name=t add docs/dev/plans/p-close.md 2>$null
    $cases += ,@("e2e (d8): the retrospective turns it green", ((& $run @("-Close", "-Skip", "verify", "-Root", $tmp)) -eq 0))

    # d8b: a FOREIGN uncommitted plan does not red the sequence even when the
    # caller names the whole plans directory, and -Paths narrows it (H2)
    & $write "docs/dev/plans/p2.md" "---`ntitle: `"p2`"`nkind: plan`nstatus: completed`n---`n`n# p2`n"
    & git -C $tmp -c user.email=t@t -c user.name=t add docs/dev/plans/p2.md 2>$null
    $cases += ,@("e2e (d8b): -Paths keeps a foreign plan out of the retrospective step", ((& $run @("-Close", "-Skip", "verify", "-Paths", "docs/dev/tasks/complete/FIND-911.md", "-Root", $tmp)) -eq 0))
    & git -C $tmp reset -q -- docs/dev/plans/p2.md 2>$null
    Remove-Item (Join-Path $tmp "docs/dev/plans/p2.md") -Force

    # d9: a retired row whose task file is still ACTIVE -> the state step (last: leaves the repo dirty on purpose)
    & $write "docs/dev/tasks/FIND-914.md" $taskOk
    & $write "docs/dev/Backlog.md" "# Backlog`n`n| ID | Hallazgo |`n|---|---|`n| ``FIND-914`` | w |`n"
    & git -C $tmp -c user.email=t@t -c user.name=t add -A 2>$null
    & git -C $tmp -c user.email=t@t -c user.name=t commit -qm "row 914" 2>$null
    & $write ".opencode/task-system/memory/lessons.md" "- d | FIND-914 | l | ref: w`n"
    & $write "docs/dev/avance/activo/core.md" "# core`n`n- ``FIND-914`` cerrada.`n"
    & $write "docs/dev/Backlog.md" "# Backlog`n`n| ID | Hallazgo |`n|---|---|`n"
    $rc = & $run @("-Close", "-Skip", "verify", "-Root", $tmp)
    $cases += ,@("e2e (d9): a completed task file still ACTIVE fails the state step", ($rc -eq 1 -and $script:lastOut -match 'FIND-914\s+state\s+FAIL'))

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

if ($SelfTest) { Invoke-SelfTest; Invoke-EndToEnd; if (-not $All -and -not $Diff -and -not $Audit -and -not $Close) { exit 0 } }

# -Close (H3-08) is diff-scoped by definition: it judges closures that travel.
if ($Close) { $Diff = $true }
# -Audit = the wide audit: measure against the branch AND census the whole tree.
if ($Audit) { $All = $true; $Diff = $true }
if (-not $All -and -not $Diff) { $Diff = $true }   # diff-scoped (vs HEAD) is the default
if (-not $Base) { $Base = Resolve-Base }
# M2 (review H3-08): an unresolvable -Base used to fail OPEN - every `git diff`
# below returned nothing and the gate went green while measuring nothing. The
# header promises exit 2 for usage/IO errors; honour it.
& git -C $root rev-parse --verify --quiet "$Base^{commit}" *> $null
if ($LASTEXITCODE -ne 0) {
    Write-Host "ERROR: -Base '$Base' is not a git ref. Nothing was checked." -ForegroundColor Red
    exit 2
}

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
# `Ver:` cell). Get-BacklogOwnIds lives above (before its callers): PowerShell
# does NOT hoist functions.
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
# Always runs in -Diff. `-Paths` narrows rule (a) only: a removed row is a
# closure whatever else you scoped, and if the Backlog did not change this
# returns nothing (review round 3: the old guard skipped this rule in silence).
# In -Close mode the closure sequence owns this rule (step `progreso`): one
# owner per invariant, and the sequence is the mode that can be skipped by name.
$removedIds = @()
if ($Diff) {
    # FIND-822: subtract the rows that still exist — a rewrite is not a close.
    $removedIds = @(Get-RemovedBacklogIds $backlogIds)
    if (-not $removedIds.Count) { Write-Host "  (b) no Backlog row removed in the diff" -ForegroundColor Gray }
}
if (-not $Close) {
    foreach ($id in $removedIds) {
        if (Test-AvanceHasId $id) { continue }
        $violations.Add("$id : row removed from docs/dev/Backlog.md with NO entry in docs/dev/avance/ — the close is not registered")
    }
}

# ── (b2) a row removed while its task file says PARCIAL is not a close ───────
# Measured 2026-11-30: FIND-917 was retired with its own task file saying the
# work had fallen short of its bar (soak 8,66x against <=2x). The closure
# invariant was satisfied — row out, avance entry present — and the row still
# had to be restored by hand. The avance entry cannot judge that; the task file
# is the only artefact that knows whether the bar was met.
# The lookup stays root-only in -Diff on purpose: the archives are history and a
# moved legacy file with a non-canonical `Estado` would turn the shared commit
# gate red for every lane (measured 2026-12-22: H3-05 archived, row retired,
# `✅ DONE (date)` outside the canonical set). -Close's `state` step goes through
# Get-TaskFileById and judges the archived file where the closure is declared.
if (-not $Close) {
    foreach ($id in $removedIds) {
        $tf = Get-TaskFiles $null | Where-Object { $_.BaseName -eq $id } | Select-Object -First 1
        if (-not $tf) { continue }   # a missing task file is H-08's finding, not this rule's
        $estado = Get-Estado (Read-Utf8 $tf.FullName)
        if ($estado -and $estado -notmatch 'COMPLETED') {
            $violations.Add("$id : row removed while its task file says '$estado' — a row does not close on a partial (restore it, or finish the work)")
        }
    }
}

# ── (d) closure sequence (H3-08) ─────────────────────────────────────────────
# The closure is a SEQUENCE and it lived only as prose (pipeline-full.md
# §Cierre): verify -> review -> commit -> learnings -> state -> progreso, plus
# the retrospective when the plan ends. Each step is judged by the durable
# artefact it leaves behind, never by a copy of another gate's rule:
#   verify        dev-tools/verify.ps1 (the canonical Rust gate) — opt out -Skip verify
#   review        the task file's §Review: an approve verdict, not a refuted
#                 premise; -ReviewJson goes through validateReviewAccept
#   commit        the closure file is in HEAD (or staged): the closure is history
#   learnings     memory/*.md names the ID (campaign_memory_write leaves it)
#   state         COMPLETED and ARCHIVED (complete/), not still active
#   progreso      an entry in docs/dev/avance/ names the ID (rule (b))
#   retrospectiva a plan completed in the diff carries Start/Stop/Continue
#                 (pipeline-run §8 / progreso D2), or avance/meta.md does
# Every step prints ok/FAIL/SKIP/WARN with its evidence (`n/a` when there is
# nothing to judge); a skip NAMES itself.
$sequenceRows = New-Object System.Collections.Generic.List[object]
$sequenceViolations = New-Object System.Collections.Generic.List[string]
function Add-SequenceRow {
    param([string]$Id, [string]$Step, [string]$Status, [string]$Detail)
    $sequenceRows.Add([pscustomobject]@{ Id = $Id; Step = $Step; Status = $Status; Detail = $Detail })
}
function Add-SequenceFail {
    param([string]$Id, [string]$Step, [string]$Detail)
    Add-SequenceRow $Id $Step "FAIL" $Detail
    $sequenceViolations.Add("$(if ($Id) { "$Id " })[$Step] $Detail")
}
function Test-SkipStep([string]$id) { return $SkipSet.ContainsKey($id) }

$closeIds = @()
if ($Close) {
    $knownSteps = @("verify", "review", "commit", "learnings", "state", "progreso", "retrospectiva")
    foreach ($k in @($SkipSet.Keys)) {
        if ($knownSteps -notcontains $k) {
            Write-Host "  WARN  -Skip '$k' names no closure step (known: $($knownSteps -join ', '))" -ForegroundColor Yellow
        }
    }
    # Scope: with -Paths (the hook passes the range's task files) only closures
    # whose task file travels are judged. Foreign uncommitted work in the shared
    # worktree stays out (FIND-792/829) instead of turning this red for everyone.
    $closeIds = @($removedIds | Where-Object {
            if ($Paths.Count -eq 0) { return $true }
            $tf = Get-TaskFileById $_
            if (-not $tf) { return $false }
            return [bool]($Paths | Where-Object { $tf.Rel -eq $_ -or $tf.Rel.StartsWith($_ + '/') })
        })

    Write-Host "`n=== Closure sequence (H3-08) ===" -ForegroundColor Cyan
    # M4 (review): the hook scopes the sequence, so say WHICH closures were left
    # out instead of letting them disappear - a filtered-out close is named.
    $outOfScope = @($removedIds | Where-Object { $closeIds -notcontains $_ })
    if ($outOfScope.Count) {
        Add-SequenceRow "" "sequence" "SKIP" "$($outOfScope.Count) closure(s) out of scope under -Paths ($($outOfScope -join ', ')) - not judged (foreign or untravelled work)"
    }
    if (-not $closeIds.Count) {
        Add-SequenceRow "" "sequence" "SKIP" "no closure in scope: a close declares itself by retiring its Backlog row$(if ($Paths.Count) { " under -Paths ($($Paths -join ', '))" })"
    }

    # 1/7 verify - the only step that is EXECUTED, not inspected.
    if (Test-SkipStep "verify") {
        Add-SequenceRow "" "verify" "SKIP" "-Skip verify: the caller runs the canonical gate itself (pre-push runs verify.ps1 right after readiness)"
    } elseif ($closeIds.Count) {
        $verifyScript = Join-Path $root "dev-tools/verify.ps1"
        if (-not (Test-Path $verifyScript)) {
            Add-SequenceFail "" "verify" "dev-tools/verify.ps1 not found under $root - run it yourself or pass -Skip verify"
        } else {
            $psExe = (Get-Command pwsh -ErrorAction SilentlyContinue).Source
            if (-not $psExe) { $psExe = (Get-Process -Id $PID).Path }
            Write-Host "  [verify] running the canonical Rust gate: dev-tools/verify.ps1 ..." -ForegroundColor Yellow
            & $psExe -NoProfile -File $verifyScript
            if ($LASTEXITCODE -ne 0) { Add-SequenceFail "" "verify" "dev-tools/verify.ps1 exited $LASTEXITCODE - a red verify blocks the closure (the remaining steps still report)" }
            else { Add-SequenceRow "" "verify" "ok" "dev-tools/verify.ps1 passed" }
        }
    }

    # 2/7 review - the optional ACCEPT payload, through the CANONICAL guard once.
    if ($ReviewJson) {
        if (Test-SkipStep "review") {
            Add-SequenceRow "" "review" "SKIP" "-Skip review: -ReviewJson was NOT validated"
        } else {
            $guard = Join-Path $root ".opencode/task-system/config/state-tools.mjs"
            $nodeExe = (Get-Command node -ErrorAction SilentlyContinue).Source
            if (-not (Test-Path $guard) -or -not $nodeExe) {
                Add-SequenceRow "" "review" "SKIP" "-ReviewJson not validated: the canonical guard is unavailable here (.opencode is local-only, or node is missing)"
            } else {
                $guardOut = & $nodeExe $guard --validate-review $ReviewJson 2>&1
                if ($LASTEXITCODE -ne 0) { Add-SequenceFail "" "review" "validateReviewAccept rejected the payload: $guardOut" }
                else { Add-SequenceRow "" "review" "ok" "validateReviewAccept accepted the payload" }
            }
        }
    }

    foreach ($id in $closeIds) {
        $tf = Get-TaskFileById $id
        $tfRel = if ($tf) { $tf.Rel } else { "" }
        $tfText = if ($tf) { Read-Utf8 $tf.Path } else { "" }
        $estado = if ($tfText) { Get-Estado $tfText } else { $null }

        # 2/7 review (per closure)
        if (Test-SkipStep "review") {
            Add-SequenceRow $id "review" "SKIP" "-Skip review"
        } elseif (-not $tf) {
            Add-SequenceRow $id "review" "WARN" "no task file in root|complete|closed - H-08 owns a closure without a contract; not judged here"
        } else {
            $rv = Get-ReviewBlock $tfText
            if (-not $rv) {
                Add-SequenceRow $id "review" "WARN" "no '## Review' section in $tfRel (legacy file? the P2-01 gate enforces it at ACCEPT)"
            } elseif (-not $rv.Verdict) {
                # M6 (review): missing evidence is a WARN (legacy), a verdict that
                # says NO is a FAIL - absence must not be greener than partial.
                Add-SequenceRow $id "review" "WARN" "§Review in $tfRel has no '**Veredicto:**' line (incomplete review evidence)"
            } elseif ($rv.Verdict -match '(?i)changes?.required|cambios requeridos' -or $rv.Verdict.Trim().StartsWith([string][char]0x274C)) {
                Add-SequenceFail $id "review" "verdict '$($rv.Verdict)' - a rejected review does not close"
            } elseif (-not ($rv.Verdict -match '(?i)approve' -or $rv.Verdict.Trim().StartsWith([string][char]0x2705))) {
                Add-SequenceFail $id "review" "verdict '$($rv.Verdict)' is not an approve"
            } elseif ($rv.Premise -and $rv.Premise -match '(?i)^(refutada|no verific)') {
                Add-SequenceFail $id "review" "premise '$($rv.Premise)' - a refuted premise does not close (H-07)"
            } elseif (-not $rv.Reviewer -or $rv.Reviewer.StartsWith('[')) {
                Add-SequenceRow $id "review" "WARN" "verdict approve, but the reviewer is not named (P2-01 asks for a DISTINCT agent)"
            } else {
                Add-SequenceRow $id "review" "ok" "§Review: approve$(if ($rv.Premise) { ", premise confirmed" }) · reviewer: $($rv.Reviewer)"
            }
        }

        # 3/7 commit - the closure is in history (HEAD) or about to be (staged).
        if (Test-SkipStep "commit") {
            Add-SequenceRow $id "commit" "SKIP" "-Skip commit"
        } elseif (-not $tf) {
            Add-SequenceRow $id "commit" "SKIP" "no task file to look for in HEAD"
        } else {
            & git -C $root cat-file -e "HEAD:$tfRel" 2>$null | Out-Null
            $inHead = ($LASTEXITCODE -eq 0)
            $staged = $false
            if (-not $inHead) {
                $stagedOut = & git -C $root diff --cached --name-only -- $tfRel 2>$null
                $staged = @($stagedOut) -contains $tfRel
            }
            if (-not $inHead -and -not $staged) {
                Add-SequenceFail $id "commit" "$tfRel is neither in HEAD nor staged - the closure is not in history"
            } else {
                $msg = & git -C $root log --fixed-strings --grep=$id --format=%h -1 2>$null
                if ($msg) { Add-SequenceRow $id "commit" "ok" "in history; a commit message names $id ($msg)" }
                else { Add-SequenceRow $id "commit" "WARN" "in history, but no commit message names $id (conventional commit 'feat: <ID> - ...')" }
            }
        }

        # 4/7 learnings - the memory entry campaign_memory_write leaves behind.
        if (Test-SkipStep "learnings") {
            Add-SequenceRow $id "learnings" "SKIP" "-Skip learnings"
        } elseif (-not $tf) {
            Add-SequenceRow $id "learnings" "SKIP" "no task file: not a task closure (H-08 owns it)"
        } else {
            $memDir = Join-Path $root ".opencode/task-system/memory"
            if (-not (Test-Path $memDir)) {
                Add-SequenceRow $id "learnings" "SKIP" "memory store absent (.opencode is local-only) - not verifiable here"
            } else {
                $hits = @(Get-ChildItem $memDir -Recurse -Filter *.md | Where-Object { Test-IdMentioned (Read-Utf8 $_.FullName) $id } | ForEach-Object { $_.Name })
                if ($hits.Count) { Add-SequenceRow $id "learnings" "ok" "named in $($hits -join ', ')" }
                else { Add-SequenceFail $id "learnings" "no entry in memory/*.md names $id - write it (campaign_memory_write file=lessons)" }
            }
        }

        # 5/7 state - terminal AND archived; a row does not close on a partial.
        # M7 (review): an ARCHIVED file is history (the same rule
        # check-staged-frontmatter states: complete/ and closed/ encode the state),
        # so a legacy non-canonical terminal value there is a WARN; the canonical
        # set is enforced on the LIVE tree, and a non-terminal value still fails
        # wherever it lives.
        if (Test-SkipStep "state") {
            Add-SequenceRow $id "state" "SKIP" "-Skip state"
        } elseif (-not $tf) {
            Add-SequenceRow $id "state" "WARN" "no task file in root|complete|closed - H-08 owns a closure without a contract"
        } elseif (-not $estado) {
            Add-SequenceFail $id "state" "$tfRel has no '**Estado:**' field"
        } elseif (-not (Test-Terminal $estado)) {
            Add-SequenceFail $id "state" "$tfRel says '$estado' - a row does not close on a partial (restore it, or finish the work)"
        } elseif ($estado.Trim().StartsWith([string][char]0x274C)) {
            Add-SequenceFail $id "state" "$tfRel says '$estado' - a FAILED task is reopened or stays; it does not close as completed"
        } elseif (-not (Test-Canonical $estado)) {
            if ($tfRel -eq "docs/dev/tasks/$id.md") { Add-SequenceFail $id "state" "'**Estado:** $estado' is outside the canonical set on a LIVE task file" }
            else { Add-SequenceRow $id "state" "WARN" "$tfRel says '$estado' (non-canonical) - archived history; canonicalise if you touch it" }
        } elseif ($tfRel -eq "docs/dev/tasks/$id.md") {
            Add-SequenceFail $id "state" "task file is still ACTIVE after its row was retired - campaign_update_task_state completed archives it to complete/"
        } else {
            Add-SequenceRow $id "state" "ok" "$estado in $($tfRel.Substring('docs/dev/tasks/'.Length))"
        }

        # 6/7 progreso - the avance registry (rule (b), owned here in -Close).
        if (Test-SkipStep "progreso") {
            Add-SequenceRow $id "progreso" "SKIP" "-Skip progreso"
        } elseif (Test-AvanceHasId $id) {
            Add-SequenceRow $id "progreso" "ok" "avance entry present"
        } else {
            Add-SequenceFail $id "progreso" "no entry in docs/dev/avance/ names $id - the close is not registered"
        }
    }

    # 7/7 retrospectiva - plan end: Start/Stop/Continue + one measured action.
    if (Test-SkipStep "retrospectiva") {
        Add-SequenceRow "" "retrospectiva" "SKIP" "-Skip retrospectiva"
    } else {
        # Ownership (review H2): a plan is judged only when its change TRAVELS -
        # committed in $Base..HEAD or staged - and, when -Paths is given, only if
        # it is named there. A foreign uncommitted plan in the shared worktree
        # must not turn this red for everyone (FIND-792/829).
        $planPaths = @(
            (& git -C $root diff --name-only "$Base..HEAD" -- docs/dev/plans 2>$null) +
            (& git -C $root diff --cached --name-only -- docs/dev/plans 2>$null)
        ) | Where-Object { $_ } | Sort-Object -Unique
        if ($Paths.Count -gt 0) {
            $planPaths = @($planPaths | Where-Object { $p = $_; [bool]($Paths | Where-Object { $p -eq $_ -or $p.StartsWith($_ + '/') }) })
        }
        $completedPlans = @()
        foreach ($p in $planPaths) {
            $full = Join-Path $root $p
            if (-not (Test-Path $full)) { continue }   # a moved plan is judged at its new path
            $ptext = Read-Utf8 $full
            if ($ptext -match '(?m)^status:\s*completed\b') { $completedPlans += , @($p, $ptext) }
        }
        if (-not $completedPlans.Count) {
            Add-SequenceRow "" "retrospectiva" "n/a" "no plan completed in the diff"
        } else {
            $metaPath = Join-Path $root "docs/dev/avance/meta.md"
            $metaText = if (Test-Path $metaPath) { Read-Utf8 $metaPath } else { "" }
            $hasRetro = { param($t) (($t -match '(?i)retrospectiva') -or (($t -match '(?i)\bstart\b') -and ($t -match '(?i)\bstop\b') -and ($t -match '(?i)\bcontinue\b'))) }
            foreach ($cp in $completedPlans) {
                $p = $cp[0]; $ptext = $cp[1]; $stem = [IO.Path]::GetFileNameWithoutExtension($p)
                if ((& $hasRetro $ptext) -or (($metaText -match [regex]::Escape($stem)) -and (& $hasRetro $metaText))) {
                    Add-SequenceRow "" "retrospectiva" "ok" "$stem carries Start/Stop/Continue (plan or meta.md)"
                } else {
                    Add-SequenceFail "" "retrospectiva" "$stem is completed with no retrospective (Start/Stop/Continue + one measured action) - pipeline-run §8 / progreso D2"
                }
            }
        }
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
if ($Close -and $sequenceRows.Count) {
    Write-Host "`n--- closure sequence ---" -ForegroundColor Cyan
    foreach ($r in $sequenceRows) {
        $color = switch ($r.Status) { "ok" { "Green" } "FAIL" { "Red" } "WARN" { "Yellow" } default { "DarkGray" } }
        Write-Host ("  {0,-10} {1,-14} {2,-5} {3}" -f $r.Id, $r.Step, $r.Status, $r.Detail) -ForegroundColor $color
    }
    $nFail = @($sequenceRows | Where-Object { $_.Status -eq "FAIL" }).Count
    $nSkip = @($sequenceRows | Where-Object { $_.Status -eq "SKIP" }).Count
    $nWarn = @($sequenceRows | Where-Object { $_.Status -eq "WARN" }).Count
    Write-Host ("CLOSURE SEQUENCE: {0} closure(s) in scope, {1} failed, {2} skipped, {3} warned" -f $closeIds.Count, $nFail, $nSkip, $nWarn) -ForegroundColor $(if ($nFail) { "Red" } else { "Green" })
}
foreach ($a in $advisories) { Write-Host "  WARN  $a" -ForegroundColor Yellow }
$totalViolations = $violations.Count + $sequenceViolations.Count
if ($totalViolations -gt 0) {
    foreach ($v in $violations) { Write-Host "  FAIL  $v" -ForegroundColor Red }
    Write-Host "`nCLOSURE: $totalViolations violation(s)$(if ($sequenceViolations.Count) { " ($($sequenceViolations.Count) from the closure sequence - listed above)" })" -ForegroundColor Red
    exit 1
}
Write-Host "`nCLOSURE OK ($(if ($Diff) { "diff-scoped" } else { 'whole tree' }))" -ForegroundColor Green
exit 0
