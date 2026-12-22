---
title: Workflows — Durable rules
kind: runbook
status: active
description: "One verifiable rule per high-severity audit finding. Each rule states Must / Must not / Why, a good/bad example, and a mechanical check. If the check fails, the PR fails"
tags: [vantadb, ci, workflows, rules, policy]
---

# Workflows — Durable rules

> **Scope:** `.github/workflows/` (27 files, names as on disk 2026-09-22) + `docs/dev/workflow/*` + `docs/dev/operations/CI_POLICY.md`
> **No tocar aquí:** engine code, bindings, release versioning (see release-ci rules); procedure lives in `RUNBOOK.md`, trigger matrix in `TRIGGERS.md`, publish chain in `PUBLISH.md`
> **Status:** 🟢 Vigente
> **Fuentes:** FIND-134/135/136/139/140/141/146 + renames FIND-142 (commit `97a3a03c`); matrix `TRIGGERS.md` (2026-10-02, post FIND-228); rule 1 completion: FIND-228 (2026-10-02); rule 8: HARD-03 (owner decision 2026-09-26 — push deferred to plan close, bundles as loss mitigation); rule 9: HARD-07 (review gate mechanized — `reviewer_context ≠ author_context`, 2026-09-27); rule 10: FIND-760 (pre-push judges the range, 2026-11-26); rule 10 advisory: FIND-754 (2026-11-26); rule 11: FIND-753 (private index + content verification, 2026-11-26); rule 12: FIND-764 + FIND-771 (concurrency per event, 2026-11-26); rule 15: FIND-791 (required check de una lane que puede saltarse, 2026-12-20)

One verifiable rule per high-severity audit finding. Each rule states **Must / Must not / Why**, a good/bad example, and a mechanical check. If the check fails, the PR fails.

## Exception — filenames pinned by external trusted publishers (non-negotiable)

`release.yml`, `release-npm-61.yml`, `release-npm-node.yml` are **never renamed**. crates.io and npm Trusted Publishing bind OIDC to the filename; renaming breaks publish. Decreed by lead, recorded in FIND-142 (`97a3a03c`). All other workflows dropped their numeric suffix in that same commit.

## Rules

### 1 — Triggers: validate integrated code on `develop` and `main`

- **Must:** scope CI `push`/`pull_request` with appropriate `branches` and `paths`; validate directly integrated `develop` code on push and post-merge `main` code on push.
- **Must not:** rely on `pull_request` alone to validate direct pushes to `develop`, or remove a `push` branch without checking the integration flow.
- **Por qué:** a direct push does not itself create a PR targeting `develop`; path filters still determine which checks run.

```yaml
# BAD: no CI signal for direct pushes to develop
on:
  push:
    branches: [main]
  pull_request:
    branches: [main, develop]

# GOOD (ci-rust.yml pattern): validate direct pushes and PRs
on:
  push:
    branches: [main, develop]
    paths: ["src/**", "Cargo.*"]
  pull_request:
    branches: [main, develop]
    paths: ["src/**", "Cargo.*"]
```

- **Verify:** inspect each workflow's `on:` and path filters; after a direct push to `develop`, check matching workflow runs for the SHA (`gh run list --commit <sha>`).

> **Amendment 2026-11-16 (owner):** el owner integra directamente en `develop` por push (bypass de admin admitido por el remoto), sin que un `pull_request` dirigido a `develop` dé señal de esa integración. Los CI que validan código integrado en `develop` listan esa rama en `push.branches` como excepción intencional: `ci-rust.yml`, `demo-acceptance.yml`, `docs-gates.yml`, `platform-ops.yml` y `ci-fleet.yml`. `perf-bench.yml` ya no existe en `.github/workflows/`. El defecto TS de `211d9d6bd` (FFI-02) permaneció 9 días en `origin/develop` sin CI de bindings. Con un PR `develop → main` abierto, un push puede producir un par push+PR si coinciden los filtros; la `concurrency` por `github.ref` cancela runs obsoletos de la misma ref **en `pull_request`** (en `push` ya no se cancela: §12), pero no deduplica necesariamente el push de rama y el PR, que tienen refs distintas.
>
> **Amendment 2026-10-02 (FIND-228), histórico:** los 15 workflows CI/demo/gate pasaron entonces a `push: [main]`, con `perf-bench.yml` como excepción. Esta enmienda ya no describe el estado real ni la política vigente.

### 2 — Timeouts: every job has `timeout-minutes`

- **Must:** set `timeout-minutes` on every job, calibrated to real duration + margin (FIND-135: values = measured wall time + headroom).
- **Must not:** leave a job without a timeout, including informational/bot jobs.
- **Por qué:** a hung runner burns minutes silently; the timeout is the kill-switch.

```yaml
# BAD
jobs:
  build:
    runs-on: ubuntu-latest
    steps: [...]

# GOOD
jobs:
  build:
    runs-on: ubuntu-latest
    timeout-minutes: 15
    steps: [...]
```

- **Verify:** `Select-String -Path .github/workflows/*.yml -Pattern "timeout-minutes"` covers every `jobs:` entry; no file without a hit except `ci-gate.yml` (reusable, inherits caller timeout).

### 3 — Pins: SHA, zero floating tags

- **Must:** pin every third-party `uses:` to a full commit SHA with a `# vX.Y.Z` comment (e.g. `actions/checkout@3d3c42e5... # v7.0.1`).
- **Must not:** use floating tags (`@v4`, `@main`, `@latest`) or `npm install -g <pkg>@latest` — pin the version (`1.12.9` pattern).
- **Por qué:** floating tags move under you; SHA is the only immutable reference.

```yaml
# BAD
- uses: actions/checkout@v4
- run: npm install -g ocr-review@latest

# GOOD
- uses: actions/checkout@3d3c42e5aac5ba805825da76410c181273ba90b1 # v7.0.1
- run: npm install -g ocr-review@1.12.9
```

- **Verify:** `Select-String -Pattern "uses:.*@(v\\d|main|master|latest)"` returns 0 hits.

### 4 — Permissions: least privilege, OIDC before tokens

- **Must:** declare minimal `permissions:` per workflow/job (`contents: read` by default; `id-token: write` only where Trusted Publishing needs it; `contents: write` only on `release.yml` release-plz job).
- **Must not:** use broad `permissions: write-all`, long-lived PATs, or `secrets.*` for publishing — publish is 100% tokenless OIDC (`gh secret list` empty at repo level is correct).
- **Por qué:** least privilege bounds blast radius; OIDC removes secret rotation and leak surface.

```yaml
# BAD
permissions: write-all

# GOOD (publish job)
permissions:
  contents: write
  id-token: write # Required for trusted publishing (OIDC)
```

- **Verify:** every workflow has a `permissions:` block; `Select-String -Pattern "secrets\\."` on publish workflows returns 0 hits for publish steps.

### 5 — Publish: only where it must, gated, namespaced tags

- **Must:** publish only on its lane — `release.yml` on `push: branches: [main]`; wheels/npm/adapters/sbom on their tag namespaces (`v*.*.*`, `node-v*.*.*`, `adapters-v*.*.*`, `v*`); binaries on `release: [published]`; prod PyPI/npm behind `environment: pypi|npm` + OIDC + `version-exists`/`skip-existing` gate so re-runs never double-publish.
- **Must not:** mix branch CI and tag publish in one `push:` block (`tags` never evaluate `branches`/`paths` — branch CI for the same area goes through `pull_request`).
- **Por qué:** a mis-scoped trigger publishes from a branch or rebuilds artifacts only to discard them.

```yaml
# BAD: branch push can reach publish steps
on:
  push:
    branches: [main]
    tags: ["v*.*.*"]

# GOOD (release-npm-61.yml pattern): tags publish, PR validates
on:
  push:
    tags: ["v*.*.*"]
  pull_request:
    paths: ["vantadb/wasm/**", "vantadb/ts/**"]
```

- **Verify:** `TRIGGERS.md` release table matches each file's `on:` block; tag namespaces in `PUBLISH.md` (`v*.*.*` → wheels/npm, `node-v*.*.*` → npm-node, `adapters-v*.*.*` → adapters, `v*` → sbom, `release.published` → binaries).

### 6 — No silent failures: `continue-on-error` always carries a `CATEGORY`

- **Must:** tag every `continue-on-error: true` with an inline `# CATEGORY: EXPERIMENTAL | BEST-EFFORT | NON-CRITICAL | INFORMATIONAL` justification; informational workflows (`arch-metrics-informational.yml`, `bench-canonical-p99-informational.yml`, `ocr-delegate.yml`) keep it on every step and stay out of branch protection.
- **Must not:** add un-tagged `continue-on-error`, or `|| echo` / `|| true` swallowing real failures outside informational lanes.
- **Por qué:** untagged green hides red; the category tells the reader whether the failure is signal or noise.

```yaml
# BAD
- run: cargo fuzz --run 60
  continue-on-error: true

# GOOD
- run: cargo fuzz --run 60
  continue-on-error: true # CATEGORY: BEST-EFFORT - nightly corpus, never blocks merge
```

- **Verify:** every `continue-on-error: true` line has a `CATEGORY:` comment on the same or adjacent line; `actionlint` 0.

### 7 — Branch scoping: `pull_request` declares `branches` in a two-branch repo

- **Must:** declare `branches: [main]` (or `[main, develop]` where dual validation is intentional: `ci-rust.yml`) on every `pull_request:` trigger; PR-only informational jobs (`arch-metrics`, `bench-informational`, `ocr-delegate` in `nightly.yml`) and path-scoped lanes (`certification.yml`) document why they omit it.
- **Must not:** leave `pull_request:` bare without a reason — in a `main`/`develop` repo an unscoped PR trigger fires on branches that never merge.
- **Por qué:** explicit branches make the merge contract reviewable; bare triggers are implicit allow-lists.

```yaml
# BAD (in a main/develop repo, no intent recorded)
on:
  pull_request:
    paths: ["src/**"]

# GOOD
on:
  pull_request:
    branches: [main]
    paths: ["src/**"]
```

- **Verify:** `TRIGGERS.md` matrix `pull_request` column matches each file's `on:` block; intentionally unscoped rows carry a note (informational / path-scoped).

### 8 — Local continuity: verified `git bundle` backups; releases ride fixed trains

- **Must:** keep an off-repo, verified backup current while work accumulates as local-only commits (push happens only on explicit owner instruction — `.opencode/AGENTS.md` Regla 7 §Política de git): run `pwsh scripts/git-backup.ps1` (default `$HOME\VantaDB-Backups`, refused when it lands on the repo's own volume; `-Dest` for an external or synced private folder, `-Keep` for retention, default 7). The script is fail-closed — it only reports success after `git bundle verify` exits 0, and never overwrites an existing bundle.
- **Must:** treat releases as pre-committed trains, not ad-hoc bumps: **0.8.0 after F3** (schema cut, via release-plz after SCH-08) and **1.0** only when the HARD-01 exit criteria are met (`docs/api/COMPATIBILITY.md`, `docs/api/VERSIONING.md`). Version, tag and changelog stay 100% release-plz-owned.
- **Must not:** keep the only backup on the repo's own volume (single point of failure — the script refuses the default destination there), commit bundles to the repo, or restate the push/commit policy in this rule or `CONTRIBUTING.md` — the normative text lives in `.opencode/AGENTS.md` Regla 7; both cross-reference it.
- **Por qué:** with push deferred to the end of the plan, the working tree runs days ahead of any remote (31 local commits measured 2026-09-27) — R2 (GitLab 2017): backups that fail silently destroy weeks of work. A bundle is self-contained, offline-verifiable and restorable (`git clone <bundle>`); trains keep 0.8.0/1.0 from drifting into ad-hoc releases.

```powershell
# BAD: live copy of .git, same disk, never verified, no restore path
Copy-Item -Recurse . ..\VantaDB-copy

# GOOD: timestamped bundle, fail-closed verify, off-volume destination
pwsh scripts/git-backup.ps1 -Dest D:\VantaDB-Backups   # exit 0 only after `git bundle verify` exit 0
git clone D:\VantaDB-Backups\vantadb-20260927-0033.bundle C:\tmp\restore-test   # restorable
```

- **Verify:** `pwsh scripts/git-backup.ps1 -Dest <off-repo-folder>` exits 0 and `git bundle verify <bundle>` exits 0; `Select-String -Path docs/dev/workflow/RULES.md -Pattern 'git-backup.ps1'` finds rule 8; train milestones match `docs/dev/plans/2026-09-26-master-roadmap.md` §Gates por fase.

### 9 — Review gate: ACCEPT requires `reviewer_context ≠ author_context` (mechanized)

- **Must:** close a task (`campaign_update_task_state(completed)`) with a valid `review` payload in the recitation (HARD-07): `mode:'fresh'` with `reviewer_context ≠ author_context` (reviewer distinct from the implementer, P2-01) and `verdict:'approve'`; or `mode:'degraded'` **only** with an owner `waiver: {owner, ref}` — the waiver is registered in the trace (`review.waiver`) and `.opencode/task-system/memory/decisions.md`, never a silent bypass.
- **Must not:** let a degraded review without waiver reach ACCEPT (the write is blocked: `updated:false` + `reviewBlocked:true` with an actionable message), or pass `reviewer_context` equal to `author_context` (degradation in disguise).
- **Por qué:** API-09 incident — a degraded round (same context) was accepted while fresh subagent capacity existed and had to be fixed by hand; without mechanical enforcement the gate degrades silently (self-preference bias, arXiv 2404.13076). Source of truth: `validateReviewAccept` (`.opencode/task-system/config/state-tools.mjs`).

```jsonc
// BAD (degraded, no waiver — blocked by validateReviewAccept)
review: { mode: "degraded", verdict: "approve" }

// GOOD (fresh — reviewer in a distinct context)
review: { mode: "fresh", reviewer: "vanta-review", reviewer_context: "ses_abc", author_context: "ses_xyz", verdict: "approve" }

// GOOD (degraded — owner waiver registered)
review: { mode: "degraded", verdict: "approve", waiver: { owner: "Eros", ref: "2026-09-27 owner decision" } }
```

- **Verify:** `node --test .opencode/task-system/mcp/review-gate.test.mjs` → 5/5 (T1–T4 canónicos + T5 regresión del guard); waiver visible in `traces/<campaignId>.jsonl` (`review.waiver`) + `.opencode/task-system/memory/decisions.md`.
- **Rollout:** el enforcement vive en `campaign-server.mjs`; the running MCP process keeps the previous code — the gate activates on process restart.

### 10 — The pre-push gate judges the range that travels, not the working tree

- **Must:** scope a pre-push gate to the files the push carries (`git diff --name-only @{u}..HEAD`). `fmt` runs per range file (`rustfmt --check --edition 2021 --config skip_children=true <file>`); a gate that cannot be file-scoped (`check`, `clippy`, `audit`, `deny`, `nextest`) runs only when the range touches Rust, and keeps measuring the whole crate because a crate compiles as a unit and a test has no owning file. `fmt` also measures with **the toolchain the CI `fmt` job declares**, read out of `ci-rust.yml` at run time — never a hardcoded literal — and **names the instrument** (rustfmt version + toolchain) on every run, because a green from a different `rustfmt` does not mean the same thing as CI's green (`FIND-762`: measured 0 of 739 files differed, which is exactly why nobody could tell).
- **Must not:** run a whole-tree formatter/linter as a **pre-push** gate (it blocks every lane on the slowest lane's WIP), or quietly drop a gate to make a push pass. Use the granular `SKIP=<gate>` and let the hook **name** the skipped gate — `SKIP` is ignored when `CI` is set.
- **Advisory (never a verdict):** a check whose subject is a **locally installed artifact** runs in pre-push as advisory — `scripts/check-cli-fresh.ps1 -Advisory` (`FIND-754`) prints nothing when the binary is absent or already matches `HEAD`, names both commits when it is stale, and prints the reason when it cannot read it; it never changes the exit code, and it is not called at all when `CI` is set (a runner has no `~/.cargo/bin`). Blocking there would stop a push for a binary the pusher may never have installed.
- **Por qué:** FIND-760, measured. The push of `FIND-152` (2 commits, both fmt-clean: `cargo fmt --check -p vantadb-wasm` → 0) was blocked by unformatted WIP **from another lane** (`vanta-memory/src/core/conversation/consolidation.rs`, `vantadb-mcp/src/memory_scheduler.rs`), because the hook ran `verify.ps1` on the working tree. The hook had no `SKIP`, so the only exits were `--no-verify` (kills every gate) or waiting — and 4 live lanes make every push hostage to the slowest one. Tree-wide `fmt` stays covered by CI (the `fmt` job of `ci-rust.yml`).

```sh
# BAD: measures the tree — another lane's WIP decides whether you can push
cargo fmt --all -- --check

# GOOD (.githooks/pre-push): measures what travels — the hook feeds the shas git
# gives it on stdin, which is right for new branches and multi-ref pushes too.
printf '%s\n' "$local_sha" | while IFS= read -r s; do
    git diff --name-only "$base..$s" | grep '\.rs$' | while IFS= read -r f; do
        rustfmt --check --edition 2021 --config skip_children=true "$f" || exit 1
    done
done
```

- **Verify:** `bash -n .githooks/pre-push` → 0; two-sided proof — (a) an unformatted `.rs` **outside** the range in the working tree → hook exits 0; (b) an unformatted `.rs` **inside** the range → hook exits ≠ 0 and names the file. `SKIP=<id>[,<id>…] git push` widens: a **single** id and a **comma list** must both name the skipped gate (a comma list that silently matches nothing is the same bug as no waiver at all — measured and fixed 2026-11-26).
- **Rollout:** `FIND-760` (2026-11-26).

### 11 — Commits go through a private index and are proven by content

- **Must:** a commit made while other lanes work on the same checkout uses a **private index** (exact command below) — never the shared `.git/index` — and **verifies the result by content** (`git show HEAD:<file>`), not by exit code.
- **Must not:** trust `git commit`'s exit code as evidence, or use `git commit -a` / a bare `git commit` with other lanes' work staged. Also: do **not** use the private index for `git add -p` interactive staging, for a merge commit (`MERGE_HEAD` must be in the index), or when the commit must carry what is already staged deliberately in the shared index - use `git commit -- <paths>` there. `--amend` is out of scope **and outright forbidden on the shared tree by §13**.
- **Must:** create the commit with **plumbing**, not with `git commit` — for every commit the helper handles: `git write-tree` from the private index, `git commit-tree <tree> -p HEAD -m <msg>`, then a compare-and-swap `git update-ref HEAD <new> <old>` — and run the gate **explicitly and first**: `git hook run pre-commit` with `GIT_INDEX_FILE` still on the private index. `dev-tools/git-commit-isolated.ps1` does all of it; use the helper. **Why the shape and not `git commit`:** `git commit` reads the index after the hooks, so a kill between "index written" and "index read" commits the canonical **EMPTY tree** and the guard that would catch it never runs, because the process running the guards is already dead (`FIND-780`). With `commit-tree` the tree is an object and the index is never read again; with `update-ref` the only mutation of `HEAD` is atomic. A kill therefore leaves either the old SHA or the finished commit — the empty tree is not detected and undone, it is **never created**.
- **Must not:** swap that plumbing back for `git commit`, or run the hooks "later"/not at all. The gate is the reason the private index is safe to use: `git hook run` is the same entry point git uses (same `core.hooksPath`, same staged list, because `GIT_INDEX_FILE` already points at the private index), so no gate is lost by not calling `git commit`. Do not re-list the gates from the hook shim in the helper — the day the shim gains one, the copy silently misses it.
- **Must (expectations are read from the BLOB, never from the console — `FIND-793`):** verify against the **object database** (`git cat-file blob`, `git rev-parse <commit>:<path>`, `git hash-object <file>`), and normalise both sides to **NFC**. `git show HEAD:<path>` piped into PowerShell decodes with the console codepage: a UTF-8 accent arrives as mojibake and the check fails **after** the commit exists (`NOT COMMITTED: '60/60 despu\uFFFDs' is missing`, exit 1, with the right commit on `HEAD` — indistinguishable from absent content). Nothing that reads a blob for verification may go through a PowerShell pipe, and nothing that WRITES a shared file may be reconstructed with `git show`: the round trip double-encoded a 1428-char row into 1519 chars (CP437) in the same incident.
- **Must (the expectation list has no ambiguous separator — `FIND-795`):** pass the list as an **array** (`-ExpectPresent @('a','b')`); an array element is never split, so a comma inside the text is text. `dev-tools/git-commit-isolated.ps1` still accepts the legacy comma-joined argument for the lanes that use it, but only splits it when **every** part has the `<path>::` shape; otherwise the whole argument is verified as ONE literal and a NOTE says so. A separator that can appear in the content must never be the separator of the list — the old blind split passed by matching a fragment (`verbatim`) that existed in an unrelated line.
- **Must (three diagnosed states, and no cause that was not measured — `FIND-796`):** a failed expectation reports exactly one of: (i) the text is **not** in the commit's blob → content failure, exit 1; (ii) the text is there but **not attributable to this commit** — it matches more than one site, or the matched line is byte-identical in the parent — `AMBIGUOUS EXPECTATION` with `file:line` of every site, exit 7; (iii) the commit or the path is not there → said explicitly. **Must not** print `REVERTED: the commit did not carry your edit` (or any other verdict form) without the measurement: in the measured case `git show <commit>:<path>` had the content and the tree was intact (2379 files), so the sentence sent the operator to redo work — or to `--amend`, which is forbidden — on a correct commit.
- **Must (no foreign rows in a shared file — `FIND-792`):** before creating the commit, diff `docs/dev/Backlog.md` between `HEAD` and the staged tree, count removed rows (`| ID |` rows) and **abort** (exit 9, nothing created) if a removed row's ID is not named by an expectation, unless `-AllowForeignRows` is passed. `-Paths` commits the **whole working copy** of that file, so a row another lane retired — code still uncommitted — rides along and the backlog asserts a closure that is not in history (measured three times: `6e4119c8d` took `FIND-775`, `d15564b06` took `FIND-788`, `a476e190c` took `FIND-774`). The old check could not see it because it verified **its** row. Two edges proved in review: the guard keys on the **staged set of the private index**, never on the arguments (`-Paths docs/dev` — or `docs\dev\Backlog.md` — stages the Backlog without spelling it, and a `$Paths -contains` test was a silent bypass with `OK` at the end), and a row whose ID still appears anywhere in the new blob is **reformatted or moved**, not retired. The rule is exact about Backlog rows and silent about every other path on purpose: aborting on any undeclared hunk would refuse normal commits.
- **Must (exit codes carry the class):** `0` ok · `1` content · `2` nothing created (bad argument or a gate refusal) · `3` commit ok but the SHARED index refresh failed · `4` refused by the result guards · `5` the restore of `HEAD` itself failed · `6` another lane's commit on `HEAD` · `7` ambiguous (the commit exists and is not wrong) · `8` expectation untrustworthy: encoding/transport (the commit exists — **do not retry**, that duplicates it) · `9` foreign hunk (nothing created). An orchestrator must not retry 7/8; retrying is only safe for 2/9.
- **Must not (historia, `FIND-780`):** pipe `git-commit-isolated.ps1` into `Select-Object -First N` (or `head`). Between `FIND-753` and `FIND-780` that terminated the pipeline, the `finally` deleted the private index while the `git commit` **child was still running**, and git committed the **EMPTY tree** (2,365 paths deleted, worktree intact, `HEAD` moved after your next command read it). Measured three times on 2026-11-26 (`72643d9df`, `290df23d0`, `5766654ee`), each reported as "commit failed". The helper no longer calls `git commit`, so the window is gone — but capturing into a variable (`$out = & ./dev-tools/git-commit-isolated.ps1 ... 2>&1; $out | Select-String ...`) is still the right habit: it costs nothing and it is what the old rule protected.

```powershell
# The `git commit` lines below predate FIND-780: they show the INDEX discipline,
# which is unchanged. To actually commit, use the helper (plumbing + explicit
# hook) or reproduce its tail: git commit-tree <tree> -p HEAD -m "…" then
# git update-ref HEAD <new> <old>. Plain `git commit` here still has the kill
# window the helper closed.
# GOOD: private index, named paths only, then a content check, then sync the index
$idx = "$env:TEMP\opencode\idx-$(Get-Random)"       # your file, no globbing of others'
$env:GIT_INDEX_FILE = $idx
git read-tree HEAD
git add -- docs/dev/Backlog.md .githooks/pre-push
git commit -m "fix(ci): …"
Remove-Item Env:GIT_INDEX_FILE
Remove-Item $idx -ErrorAction SilentlyContinue      # the temp index FILE, not just the env var
git show HEAD:docs/dev/Backlog.md | rg 'FIND-760'   # expect 0 hits, not just exit 0
git add -- docs/dev/Backlog.md .githooks/pre-push   # REQUIRED: sync the shared index
# or, one step (does all of the above): pwsh dev-tools/git-commit-isolated.ps1 -Message "…" -Paths … -ExpectAbsent docs/dev/Backlog.md::FIND-760

# GOOD (shared file that another lane is ALSO editing): take the content from HEAD
# plus your edit — never the possibly-dirty working copy (that is how a stale copy
# gets baked in).
git show HEAD:docs/dev/Backlog.md > $env:TEMP\b.md   # edit $env:TEMP\b.md, then:
$blob = (git hash-object -w $env:TEMP\b.md).Trim()
$env:GIT_INDEX_FILE = "$env:TEMP\opencode\idx-$(Get-Random)"; git read-tree HEAD
git update-index --cacheinfo "100644,$blob,docs/dev/Backlog.md"
git commit -m "fix(ci): …"

# BAD: shared index — whatever another lane staged rides along, and a concurrent
# commit can bake a stale copy of a shared file and revert your edit WITH EXIT 0
git commit -a -m "fix(ci): …"
```

- **Por qué:** FIND-753, measured three times in one day. (1) `Unable to create .git/index.lock` on 8 consecutive attempts with 4 lanes; (2) a concurrent commit baked a **stale** `docs/dev/Backlog.md` and a row another lane had just deleted **reappeared in HEAD** — detected by re-reading the fragment from HEAD (exit code was 0); (3) the index held another lane's pre-staged `tests/cli_tests.rs` (−92 lines), so a `git commit -a` would have deleted committed work. **The trap is the exit code:** a reverting commit succeeds.
- **Por qué el `git add` final no es cosmético (medido al cerrar esta misma regla, `cff8fa626`):** con `GIT_INDEX_FILE`, `.git/index` **no se actualiza**; justo después del commit, `git diff --cached` mostró el commit entero como staged-para-revertirse. Cualquier `git commit` sin pathspec de otro carril lo habría revertido. Es el mismo fallo que esta regla previene, causado por la herramienta que lo previene.
- **Un blob derivado de `HEAD` es TOCTOU — verificá el DELTA, no solo tus fragmentos (`cff8fa626`):** ese commit construyó `Backlog.md` como `HEAD` + su edición, pero otro carril commiteó entre construir y commitear: el resultado horneó la copia anterior y **borró 9 líneas ajenas** (`FIND-761`, recién creada) además de las propias. La verificación por fragmento **pasó** porque solo miraba las marcas propias. Los dos chequeos que lo cazan:
  - `git rev-parse <commit>^` == el `HEAD` con el que construiste el blob (si no, otro carril commiteó en medio: rehacé el blob desde el nuevo `HEAD`);
  - `git diff <base>..HEAD -- <fichero>` contiene **solo tus hunks** y **0 adiciones** cuando tu cambio es puramente de borrado. `git diff --numstat` lo dice en una línea (`0  13  docs/dev/Backlog.md`).
  - Reparación medida en `30fdc9c42` (9 líneas restauradas, 0 adiciones). Y ojo con el inverso: `git hash-object <worktree>` == `git rev-parse HEAD:<path>` solo prueba que el worktree coincide con HEAD, **no** que tu commit no haya revertido a otro.
- **Por qué `git commit` se fue (`FIND-780`, reproducido, no razonado):** las guardas de `FIND-778` eran correctas pero estaban **después** del commit y **dentro** del proceso. Cortar el pipe ejecuta el `finally`, borra el índice privado, y el **hijo** `git commit` —que sobrevive a su padre en Windows— lee un índice vacío y crea el commit con el árbol vacío; las guardas no corren porque el proceso que las corre ya no existe. Reproducido en el test, escenario 10: `Stop-Process` sobre el helper con el hook en vuelo. Con el script antiguo sale `[master 711a687] killtest / 60 files changed, 60 deletions(-)` y `HEAD` avanza a `4b825dc…`; con el nuevo `HEAD` no se mueve y **no se crea ningún commit**. `commit-tree` lee un **objeto** árbol, nunca el índice, y `update-ref` es atómico: no hay ventana que matar.
- **Verify:** the content check returns 0 hits for a fragment you removed and ≥1 for one you added; a deliberately wrong `-ExpectAbsent` makes `dev-tools/git-commit-isolated.ps1` exit 1; and `git diff --cached -- <your paths>` is **empty** right after the commit (if it is not, the shared index is stale — run the `git add` above). **And the property, not the report:** `dev-tools/tests/git-commit-isolated.tests.ps1` scenario 10 kills the helper with `Stop-Process -Force` while the pre-commit hook is running and requires `HEAD` at the previous SHA, the tree unchanged and **no commit created**; scenario 11 fails statically if any `& git commit` invocation comes back (the hybrid the kill cannot see); scenarios 12 and 13 require `HEAD` **restored** when a hook passes the gate and moves it to an empty-tree commit — and the whole suite fails against the pre-`FIND-780` helper (`$env:FIND780_HELPER=<old script>`). **The verification's own expectations are proved too:** scenarios 16-20 (`FIND-792/793/795/796`) cover a comma inside the expected text, an NFD expectation against an NFC blob, a double-encoded expectation and a diacritic-only difference (both exit 8, not 1), a fragment matching two sites (exit 7 with both `file:line`s) and a `Backlog.md` commit that would retire another lane's row (exit 9, nothing created) — plus the precision case that retires only its own row and commits. Against the pre-fix helper those five scenarios produce **33 FAILED assertions** and scenarios 1-15 stay green; against the helper of `c7689bcce` (round 1, after the first iteration) the three scenarios added in review — `18b` (a line shifted by a deletion is still ambiguous), `19c` (`-Paths docs` reaches the guard) and `19d` (a reformatted row is not a retirement) — produce **11 FAILED assertions**, which is the measurement that separates a real fix from a cosmetic one: `pwsh -File <tests> ` with `$env:FIND780_HELPER=<git show HEAD:dev-tools/git-commit-isolated.ps1>`.
- **Techo declarado:** el índice privado reduce la ventana de carrera a `add`+`tree` (milisegundos) y **detecta** una reversión de contenido; no la **previene** — eso necesitaría un lock de wave, que no existe (`FIND-753`). Lo que sí quedó **prevenido por estructura** es la clase del árbol vacío (`FIND-780`): después de `write-tree` ningún paso lee el índice. Un hook que borre el índice se rechaza **antes** de crear el commit (exit 4), no después.

### 12 — `cancel-in-progress`: only where the next push rebuilds the ref

- **Must:** cancel superseded runs only on the event whose ref the next push **recreates** (`pull_request` → `refs/pull/N/merge`). On `push` the group is the branch and the SHA stays in history, so the run that gets cancelled is the only run **of that workflow** that will ever report for that commit. The rule covers the **job-level** `concurrency` blocks too, not just the workflow-level one: same group key, same damage to a required job.
- **Must not:** leave `cancel-in-progress: true` on a workflow that also runs on `push`. The result is a commit on `develop` whose suite **never executed**: `cancelled` after N minutes of compiling, no `error:`, no `test result` — and the run summary cannot tell "I cancelled it" from "the diff broke something". It also cannot tell *which* mechanism cancelled it: of the two cancellations on `cd7d8c5f7`, only one carries a reason.

```yaml
# GOOD (FIND-764 in ci-rust.yml, FIND-771 in docs-gates.yml)
on: [push, pull_request]
concurrency:
  group: ${{ github.workflow }}-${{ github.ref }}
  cancel-in-progress: ${{ github.event_name == 'pull_request' }}
jobs:
  lint:
    concurrency:                     # job-level blocks carry the same expression
      group: lint-${{ github.ref }}
      cancel-in-progress: ${{ github.event_name == 'pull_request' }}

# BAD: on push this kills the only run of this workflow that will report for that SHA
concurrency:
  group: ${{ github.workflow }}-${{ github.ref }}
  cancel-in-progress: true
```

- **Por qué:** measured twice in one day, one class, two workflows. `docs-gates.yml` killed 6m01s of rustdoc on `337ee7963` (`FIND-771`). On `cd7d8c5f7` (`FIND-764`, 1 of 9 runs that day) `Tests (Windows)` died at **35m23s** and its check-run annotation names the mechanism — *"Canceling since a higher priority waiting request for CI: Rust — Build & Lint + Tests-refs/heads/develop exists"* — while `Tests (Linux)` had already died at **17m53s**, compiling and without a `test result`, with **no ci-rust run in existence at that time**: attributed to nothing. Two dead jobs, one SHA without a suite, and the summary shows the same word for both.
- **Verify:** `grep -n 'cancel-in-progress' .github/workflows/<file>` → in a workflow with `push:`, **no** occurrence is `true` (every one is `false` or an expression that is false for `push`), workflow-level and job-level alike. Behaviour check, because the list alone does not see job state: `gh run view <id> --json jobs` on the run that was superseded → no job of it in `cancelled`.
- **Techo declarado:** on `push` GitHub keeps at most **one running + one pending** per group (`queue: single` is the default): a third arrival cancels the **pending** one, whose SHA is already superseded by the one that cancelled it. On `ci-rust.yml` (2026-11-26) **1 of 8** gaps fell inside the preceding run — measured — and **0 of the 7 consecutive pairs** would have hit this one — **derived, not measured** (8 gaps give 7 pairs; a pending entry is displaced only if the next push also arrives inside the window). `concurrency.queue: max` exists (up to 100 pending) if every push ever needs its own run — with 24m–69m runs, queueing more than one is queueing dead SHAs. Events that are neither `push` nor `pull_request` (`workflow_dispatch`, `schedule`) evaluate the expression to **false**, so they never cancel an **in-progress** run; that is not protection for the *pending* slot — `queue: single` displaces a pending entry whatever the flag says — and a `workflow_dispatch` on a branch shares `refs/heads/<branch>` with that branch's pushes.
- **Rollout:** `FIND-771` (2026-11-26, `docs-gates.yml`) · `FIND-764` (2026-11-26, `ci-rust.yml`, workflow + 5 job blocks).

### 13 — History is append-only on the shared tree: no `amend`, no `commit-tree` replacement, no `update-ref` that moves `HEAD`

- **Must:** fix a wrong message, or add a file a commit missed, with a **follow-up commit**. The history the other lanes are building on is not this lane's to rewrite.
- **Must not:** run `git commit --amend`; run `git commit-tree` to **replace** an existing commit (the commit it creates is not a child of the commit it displaces); or run `git update-ref HEAD <new> <old>` where `<new>` does **not** descend from `<old>`. Creating a **new** commit whose parent is the current `HEAD` (`git commit-tree <tree> -p HEAD` + `update-ref HEAD <new> <old>`, §11) is **append** and stays allowed — that is exactly what `dev-tools/git-commit-isolated.ps1` does, and §11 is not weakened by this rule.
- **Por qué (medido 2026-11-30, y es la trampa):** one lane ran `amend` and another rewrote a message with `commit-tree`+`update-ref` on the shared checkout. The **content was identical**, so every check this repo has passed: the blobs matched, the trees matched, the fragment expectations matched. That is the point — a rewrite is invisible to content checks *because* it preserves content, and the only thing that reports it is the SHA. What it invalidates is everything keyed on the old SHA: another lane's private index was built with `git read-tree <old HEAD>` (§11), and after the rewrite that object is no longer the parent of `HEAD`, so `git diff --cached` presents work that is **already committed** as staged-for-revert — the failure mode §11 measured as `cff8fa626`, reachable again without anyone touching the shared index. The commit count does not move either: the rewrite removes one SHA and adds another, so `git log --oneline | wc -l` says nothing changed.
- **Verify:** `git reflog -n 20 --format='%h %gs'` on `develop` → the string `commit (amend)` appears **0** times; and after your commit, `git rev-parse <sha>^` equals the `HEAD` you read **before** committing (a rewrite of a commit you did not create breaks this from someone else's side, which is the case it exists for). Cheap detector for a lane's own work: `git log --format='%h' <base>..HEAD | sort` before and after — a rewrite changes the set while leaving the count.
- **Rollout:** decisión owner 2026-11-30, tras dos reescrituras en el mismo día (un `amend`, un `commit-tree`+`update-ref`). El prompt de cierre (`pipeline-full.md`, paso de commit) nombra esta regla para que llegue a los carriles, no solo a quien lea el runbook.

### 14 — `develop` integra con CI post-hoc; `main` es la puerta. Y el push a `develop` tiene dueño

- **Estado de los dos rulesets (verificado 2026-12-01):**
  - `main` (`16844590`): reglas `deletion`, `non_fast_forward`, **`pull_request`**, `required_status_checks` (**19** checks, `strict: true`). **Ahí se entra por PR.** Bypass `always` para el rol Admin y un usuario concreto.
  - `develop` (`23692587`): reglas `deletion`, `non_fast_forward`, `required_status_checks` (**15** checks, `strict: true`), **sin** regla `pull_request`, bypass `always` para el rol Admin.
- **Must:** el push a `develop` lo hace **sólo el owner**, **una vez por lote**, con **la máquina en silencio** (0 `cargo`, 0 `rustc` — un `cargo` vivo hace que `public_api` pase de 43 s a >180 s y el pre-push lo mata) y con **`dev-tools/readiness.ps1` en verde**. El CI de `develop` es una **alarma posterior**, no una puerta.
- **Must not:** leer el aviso `Bypassed rule violations … required status checks are expected` como rutina. Significa que el push **entró sin veredicto**: el veredicto llega después, y hasta entonces esos commits están en la rama sin certificar.
- **Por qué `develop` no exige PR (medido y decidido el 2026-12-01):** GitHub evalúa los checks requeridos contra **runs que ya existen**. Un commit nuevo no tiene ninguno, así que *"exigir checks"* es, en la práctica, *"exigir PR"*: no hay una tercera vía. Se probó acotar el bypass a `pull_request` durante unas horas (el push de 37 commits del 30-nov había entrado sin gate y el CI corrió **~59 min después**) y se revirtió:
  - **Coste:** con `strict: true`, cada PR tiene que estar al día, así que al mergear uno el siguiente necesita actualizarse y **volver a correr CI**. Un lote de 40 commits = **~85 min de espera obligatoria** antes de poder mergear, por lote.
  - **Coste oculto:** `docs/dev/Backlog.md` es el fichero compartido que ya bloqueó carriles doce veces en un día; con PRs, los carriles en paralelo producen **conflictos de merge** en él, no sólo sobreescrituras.
  - **Beneficio:** ninguno que no dé ya el gate local. Los defectos que se cazaron ese día los encontró `readiness`/`check-closure`/el hook de pre-push, no el CI remoto; el único rojo remoto fue un flaky de ASan.
  - **Riesgo aceptado, escrito:** un rojo puede aterrizar en `develop` y arreglarse en el commit siguiente. Es aceptable porque **nadie publica desde `develop`**.
- **Cuándo se revisa esta decisión (disparador explícito):** el día que se publique un pre-release (tag, imagen, paquete) **desde `develop`** en vez de desde `main`. Ese día el riesgo cambia de naturaleza y la variante "PR a `develop`" vuelve a la mesa con el comando ya probado.
- **Verify:** `gh api repos/<owner>/<repo>/rulesets/23692587 --jq '.bypass_actors'` → `"always"`; `…/rulesets/16844590 --jq '.rules[].type'` → incluye `"pull_request"`. Y en el pre-push: `pre-push: barrier passed`. Si un push a `develop` **falla** con `GH013`, el bypass volvió a acotarse y el flujo de PR es obligatorio otra vez.
- **Rollback / artefactos:** `.opencode/ops/ruleset-23692587.before.json` (estado previo completo, 1598 B), `…revert.json` (el `PUT` de vuelta, 2097 B) y `…restored.json` (la respuesta). El `GET` **omite** `bypass_actors` si el token no puede escribir el ruleset: sin ese campo en el backup no hay rollback, y ése es el paso 0 de cualquier cambio.

### 15 — Required checks always report on the event the ruleset gates

- **Must:** before adding a context to a ruleset, prove that its workflow creates a check-run on every event that can deliver a commit into the protected branch (a PR merge or a direct push, per rule 14's split), and that the check is not a vacuous green: no `paths:` filter on that event (`branches` stays, rule 7), and the job carrying the name either runs or has a measured reason to be skipped (`FIND-787`).
- **Must not:** require (a) a path-filtered workflow — no run means the context stays `Pending` forever (`FIND-765`); (b) a matrix-expanded name — on a PR a skipped matrix job publishes the **literal** `Adapter compat (${{ matrix.adapter }}/${{ matrix.framework_version }})` as `skipped` (`FIND-791`, measured on `43e41f055`), so the expanded contexts never exist there; (c) a job gated to schedule/dispatch **as if it were a gate** — on a PR it is skipped, and `skipped` satisfies a required check, so the ruleset would claim a gate that never ran (`FIND-787`). If the skip is a deliberate measured decision, the check must be a guard that fails when the suite was expected, not the matrix job itself.
- **CERT (`Linux Snapshot Certification`) is NOT required today** — absent from both rulesets (measured 2026-12-20: `develop` `23692587` 15 contexts, `main` `16844590` 19; the sets do not contain each other). Making it required needs either `on.pull_request.paths` removed (19 entries at 2026-12-20, including the counter gate's own script) or a scope guard inside the workflow (`FIND-770` pattern). Measured cost of a PR run: 4 sampled jobs 533 s–1782 s (8m53s–29m42s), reference run `47817504292` = 22m21s, and it is paid again on every base update because both rulesets are `strict: true`. The ruleset is owner-only (`FIND-1012`).
- **Por qué:** GitHub evaluates required checks against runs that already exist. The deadlock is silent for the admin (who bypasses) and permanent for everyone else: PRs `#242`/`#257` needed an admin bypass (`ci-fleet.yml`, cabecera de triggers), and `43e41f055` shows the other half — CERT ran, failed, and blocked nothing because it is not required (`FIND-787`).
- **Verify:** `gh api repos/ness-e/Vantadb/rulesets/<id> --jq '[.rules[]|select(.type=="required_status_checks")|.parameters.required_status_checks[].context]'` and cross-check each context against its workflow's `on:` block and job `if:`; `gh api "repos/ness-e/Vantadb/commits/<sha>/check-runs?per_page=100&filter=latest" --jq '.check_runs[]|select(.name|startswith("<job>"))|{name,conclusion}'` (the 100 is not cosmetic: the default page is 30 and a busy SHA has 61).
- **Rollout:** `FIND-791` (2026-12-20).

## See also

- [README.md](./README.md) — inventory (27 active)
- [TRIGGERS.md](./TRIGGERS.md) — full trigger matrix (source of truth is each file's `on:` block)
- [PUBLISH.md](./PUBLISH.md) — publish flow per registry + tag namespaces
- [RUNBOOK.md](./RUNBOOK.md) — re-run and approvals
- [FAQ.md](./FAQ.md) — duplicates, cancel-in-progress, skipped vs required
- `docs/dev/operations/CI_POLICY.md` — Fast Gate vs Heavy split, coverage policy
