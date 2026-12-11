# Offline behavioral test of git/post-commit (MGR-22, FIND-299; pwsh port, FIND-1084).
# Usage: pwsh -NoProfile -File skills/vantadb-mcp/assets/hooks/tests/test-git-hook.ps1
# Creates a throwaway git repo and a stub `vanta-cli`: no server, no network.
# Mirrors test-git-hook.sh case by case; the hook is POSIX sh, so it runs via the
# sh that ships with Git (resolved below, no PATH dependency).
$ErrorActionPreference = "Stop"

$here = $PSScriptRoot
$hook = Join-Path (Split-Path $here -Parent) "git/post-commit"
if (-not (Test-Path $hook)) { Write-Host "FAIL missing $hook"; exit 1 }

# The hook is `#!/bin/sh`: needs a POSIX shell to execute it on any OS.
$bash = Get-Command bash -ErrorAction SilentlyContinue
$sh = if ($bash) { Join-Path (Split-Path $bash.Source -Parent) "sh.exe" } else { $null }
if (-not $sh -or -not (Test-Path $sh)) { $sh = if ($bash) { $bash.Source } else { $null } }
if (-not $sh) { Write-Host "FAIL no sh/bash available to run the POSIX hook"; exit 1 }

$tmp = Join-Path ([IO.Path]::GetTempPath()) ("git-hook-" + [guid]::NewGuid().ToString("N"))
New-Item -ItemType Directory -Path $tmp | Out-Null
$pass = 0; $fail = 0
function Ok($n) { $script:pass++; Write-Host "PASS $n" }
function Bad($n, $why) { $script:fail++; Write-Host "FAIL $n -- $why" }
function Req($n, $cond, $why) { if ($cond) { Ok $n } else { Bad $n $why } }

$savedPath = $env:PATH
$savedDb = $env:VANTADB_DB_PATH
$savedCli = $env:VANTADB_CLI
try {
    # Stub CLI: records its argv, always succeeds.
    $bin = Join-Path $tmp "bin"
    New-Item -ItemType Directory -Path $bin | Out-Null
    $log = Join-Path $tmp "calls.log"
    $stub = Join-Path $bin "vanta-cli"
    $stubBody = "#!/bin/sh`nprintf '%s\n' `"`$*`" >> `"$log`"`n"
    Set-Content -Path $stub -Value $stubBody -NoNewline -Encoding utf8
    & $sh -c "chmod +x '$($stub -replace '\\','/')'" 2>$null

    $repo = Join-Path $tmp "repo"
    git init -q $repo | Out-Null
    Push-Location $repo
    git config user.email t@example.com
    git config user.name t
    Copy-Item $hook ".git/hooks/post-commit" -Force
    & $sh -c "chmod +x .git/hooks/post-commit" 2>$null

    $env:VANTADB_CLI = $stub
    $env:VANTADB_DB_PATH = Join-Path $tmp "db"
    function Calls { return @(Get-Content $log -ErrorAction SilentlyContinue).Count }
    function LogText { return (Get-Content -Raw $log -ErrorAction SilentlyContinue) }

    git commit -q --allow-empty -m one
    Req "one call per commit" ((Calls) -eq 1) "got $(Calls)"
    Req "calls code_watch" ((LogText) -like "*code_watch*") (LogText)
    Req "sync:true" ((LogText) -like '*"sync":true*') (LogText)

    # Same HEAD re-run: debounced by the stamp.
    & $sh .git/hooks/post-commit
    Req "debounced on same HEAD" ((Calls) -eq 1) "got $(Calls)"

    # New commit: new HEAD, runs again.
    git commit -q --allow-empty -m two
    Req "runs on new HEAD" ((Calls) -eq 2) "got $(Calls)"

    # No DB path: clean no-op.
    $env:VANTADB_DB_PATH = ""
    & $sh .git/hooks/post-commit
    Req "no-op without DB path" ((Calls) -eq 2) "got $(Calls)"
}
finally {
    $env:PATH = $savedPath
    $env:VANTADB_DB_PATH = $savedDb
    $env:VANTADB_CLI = $savedCli
    try { Pop-Location } catch { }
    Remove-Item -Recurse -Force $tmp -ErrorAction SilentlyContinue
}

Write-Host "----"
Write-Host "PASS=$pass FAIL=$fail"
if ($fail -gt 0) { exit 1 }
Write-Host "ALL PASS"
exit 0
