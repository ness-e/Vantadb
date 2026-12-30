# DIST-07 test: git-backup must refuse a same-volume DEFAULT destination
# (no -Dest) and keep the two contracts that already existed: an internal,
# non-ignored destination exits 1, and an explicit -Dest keeps working and
# only reports success after `git bundle verify` exits 0.
#
# Run: pwsh -NoProfile -File dev-tools/tests/git-backup.tests.ps1
#
# Self-contained: each scenario builds a throwaway git repo under $env:TEMP and
# runs a COPY of the script at <repo>/scripts/ (the script resolves the repo as
# its own parent), with $HOME redirected so the real backup folder is never
# touched.

$ErrorActionPreference = "Stop"

$SOURCE = (Resolve-Path (Join-Path $PSScriptRoot ".." ".." "scripts" "git-backup.ps1")).Path
$ROOT = Join-Path $env:TEMP ("dist07-" + [guid]::NewGuid().ToString("N").Substring(0, 8))

$fail = 0
function Check([bool]$cond, [string]$what) {
  if ($cond) { Write-Host "  PASS  $what" -ForegroundColor Green }
  else { Write-Host "  FAIL  $what" -ForegroundColor Red; $script:fail++ }
}

function New-TestRepo([string]$name) {
  $dir = Join-Path $ROOT $name
  New-Item -ItemType Directory -Force (Join-Path $dir "scripts") | Out-Null
  Copy-Item -LiteralPath $SOURCE -Destination (Join-Path $dir "scripts/git-backup.ps1")
  git -C $dir init -q
  if ($LASTEXITCODE -ne 0) { throw "git init failed in $dir" }
  git -C $dir config user.email "dist07@test.invalid"
  git -C $dir config user.name "DIST-07"
  git -C $dir config commit.gpgsign false
  Set-Content -LiteralPath (Join-Path $dir "readme.txt") -Value "dist-07"
  git -C $dir add -A
  git -C $dir commit -qm "init"
  return $dir
}

# Runs the copied script. $HomeDir is the redirect target for the child's $HOME (the default
# destination) and is verified BEFORE any backup runs, so scenario (b) can
# never write to the real backup folder.
function Invoke-Backup([string]$repo, [string[]]$scriptArgs, [string]$HomeDir) {
  $savedProfile = $env:USERPROFILE
  $savedDrive = $env:HOMEDRIVE
  $savedPath = $env:HOMEPATH
  try {
    if ($HomeDir) {
      New-Item -ItemType Directory -Force $HomeDir | Out-Null
      $env:USERPROFILE = $HomeDir
      $env:HOMEDRIVE = [System.IO.Path]::GetPathRoot($HomeDir).TrimEnd("\")
      $env:HOMEPATH = $HomeDir.Substring([System.IO.Path]::GetPathRoot($HomeDir).Length - 1)
      $childHome = (& pwsh -NoProfile -Command '$HOME' 2>&1 | Out-String).Trim()
      if ($childHome -ne $HomeDir) { throw "HOME redirect failed: child HOME=$childHome" }
    }
    $out = & pwsh -NoProfile -File (Join-Path $repo "scripts/git-backup.ps1") @scriptArgs 2>&1
    return [pscustomobject]@{ Code = $LASTEXITCODE; Out = ($out -join "`n") }
  } finally {
    $env:USERPROFILE = $savedProfile
    $env:HOMEDRIVE = $savedDrive
    $env:HOMEPATH = $savedPath
  }
}

try {
  # (a) internal, non-ignored destination -> exit 1 (pre-existing contract)
  $r = New-TestRepo "internal"
  $res = Invoke-Backup $r @("-Dest", (Join-Path $r "backup-inside"))
  Check ($res.Code -eq 1) "internal destination exits 1 (got $($res.Code))"
  Check ($res.Out -match "inside the repo") "names the reason: inside the repo"
  Check (-not (Test-Path (Join-Path $r "backup-inside"))) "nothing written for an internal destination"

  # (b) DEFAULT destination on the repo's own volume -> exit 1 (DIST-07 policy)
  $r = New-TestRepo "default-same-volume"
  $fakeHome = Join-Path $ROOT "home"
  $res = Invoke-Backup $r @() $fakeHome
  Check ($res.Code -eq 1) "same-volume default destination exits 1 (got $($res.Code))"
  Check ($res.Out -match "pass -Dest") "explains the policy (external/synced destination required)"
  Check (@(Get-ChildItem (Join-Path $fakeHome "VantaDB-Backups") -Filter *.bundle -ErrorAction SilentlyContinue).Count -eq 0) "no bundle written under the refused default"

  # (c) explicit -Dest on the same volume -> exit 0 + a verifiable bundle
  $r = New-TestRepo "explicit"
  $dest = Join-Path $ROOT "explicit-backup"
  $res = Invoke-Backup $r @("-Dest", $dest)
  Check ($res.Code -eq 0) "explicit -Dest exits 0 (got $($res.Code))"
  Check ($res.Out -match "Same volume as the repo") "explicit -Dest only warns about the same volume"
  $bundles = @(Get-ChildItem $dest -Filter 'vantadb-*.bundle' -ErrorAction SilentlyContinue)
  Check ($bundles.Count -eq 1) "exactly one bundle written (got $($bundles.Count))"
  if ($bundles.Count -eq 1) {
    & git -C $r bundle verify $bundles[0].FullName *> $null
    Check ($LASTEXITCODE -eq 0) "git bundle verify accepts the bundle"
  }
  Check ($res.Out -match "Backup verified") "only reports success after verify"
}
finally {
  Remove-Item -LiteralPath $ROOT -Recurse -Force -ErrorAction SilentlyContinue
}

Write-Host ""
if ($fail -gt 0) { Write-Host "FAILED: $fail assertion(s)." -ForegroundColor Red; exit 1 }
Write-Host "OK: git-backup destination policy holds." -ForegroundColor Green
exit 0
