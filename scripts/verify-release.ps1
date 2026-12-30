# verify-release.ps1 — post-release verification for VantaDB (DIST-05).
#
# Checks that a GitHub release is actually COMPLETE: every binary asset and
# wheel is attached to the release, and every published version is live on its
# registry (crates.io / PyPI / npm). With -Smoke it also downloads the current
# platform's archive, verifies its sha256 and runs `vanta-cli --version`.
#
# Usage:
#   pwsh scripts/verify-release.ps1                    # verify the latest release
#   pwsh scripts/verify-release.ps1 -Tag v0.9.0 -Smoke # verify a tag + run the binary
#   pwsh scripts/verify-release.ps1 -Tag v0.9.0 -FixtureAssets "a.zip,a.zip.sha256" -ManifestPath m.json
#                                                      # offline fail-closed probe (FIND-261):
#                                                      # no API, no registries; asserts what must FAIL
#   pwsh scripts/verify-release.ps1 -Tag v0.9.0 -FixtureAssets "a.zip,a.zip.sha256=<64 hex>  a.zip" -ManifestPath m.json
#                                                      # FIND-980: a `name=content` token seeds the
#                                                      # sidecar CONTENT so its validation is testable
#                                                      # offline; a bare name only checks presence.
#   pwsh scripts/verify-release.ps1 -Tag v0.9.0 -CratePath target/package/vantadb-0.9.0.crate
#                                                      # FIND-510: also gates the .crate SIZE
#                                                      # (crates.io 413) against 8 MiB; without
#                                                      # -CratePath the target/package artifact is
#                                                      # measured when present, else SKIPped.
#
# Exit codes: 0 = ALL GREEN, 1 = at least one artifact missing, 2 = bad input.
#
# Known gaps (documented in docs/dev/workflow/PUBLISH.md, Post-release verification):
#   - releases <= v0.7.0 ship no binary assets (pre-`RELEASE_PLZ_TOKEN` cascade);
#   - `vanta-memory` is on hold in release-plz (DIST-01) — not checked.
#
# `vantadb-node` is NOT a gap (FIND-474). It has been on npm since 2026-10-20
# (0.9.0; `git for-each-ref refs/tags/v0.9.0` -> 2026-10-20 02:24:19 -0400, the
# same day the core tag was frozen) and the release driver publishes it per tag
# through the manual lane (`release-npm-node.yml`, workflow_dispatch — the
# fan-out dispatch is commented out in release.yml:198), so `registries` in
# release-manifest.json lists it and this script checks it like any other
# target. Measured 2026-12-04:
#   npm view vantadb-node version dist-tags --json
#   -> { "version": "0.9.0", "dist-tags": { "latest": "0.9.0" } }
#
# Requires PowerShell 5.1+ / 7+ (no external modules). GH_TOKEN is optional
# (raises the GitHub API rate limit; the repo is public — the token is only
# ever sent to api.github.com, never to the registries).
#
# Maintenance: the expected asset/registry list lives in
# `release-manifest.json` (single source of truth, FIND-342) — update it when
# the build matrix changes. This script renders from the manifest, never
# hardcodes the lists.
param(
  [string]$Tag,
  [switch]$Smoke,
  [string]$Repo = "ness-e/Vantadb",
  # Test seams (FIND-261): no invoker passes these, so the release gate is
  # unchanged. -FixtureAssets answers the release-asset question offline
  # (comma-separated in ONE token: under `pwsh -File` extra tokens bind
  # positionally and the 2nd would land on -Repo) and -ManifestPath points at a
  # fixture manifest, so the fail-closed paths can be exercised without a live
  # release. -Smoke is NOT offline: it still downloads from github.com (not the
  # API), so combining it with -FixtureAssets runs a live smoke.
  [string]$FixtureAssets,
  [string]$ManifestPath,
  # Size seam (FIND-510), same idiom as -ManifestPath: point the crates.io 413
  # gate at a fixture .crate (a large file makes it FAIL offline). No invoker
  # passes it; without it the gate measures target/package/vantadb-<version>.crate
  # when it exists, and SKIPs otherwise (a CI checkout has no build artifacts).
  [string]$CratePath
)

$ErrorActionPreference = "Stop"
$script:fail = 0
$script:offline = $PSBoundParameters.ContainsKey('FixtureAssets')
$fixtureNames = @()
# FIND-980: a fixture token may carry a sidecar's content as `name=content`
# (single token, comma-separated list) so the offline probe can seed both a
# valid and a garbage .sha256. A bare token is still just a name (FIND-261):
# its content check is SKIPped, never failed.
$fixtureContents = @{}
if ($FixtureAssets) {
  foreach ($token in ($FixtureAssets -split ',' | ForEach-Object { $_.Trim() } | Where-Object { $_ })) {
    $eq = $token.IndexOf('=')
    if ($eq -ge 0) {
      $fixtureNames += $token.Substring(0, $eq)
      $fixtureContents[$token.Substring(0, $eq)] = $token.Substring($eq + 1)
    }
    else {
      $fixtureNames += $token
    }
  }
}

function Write-Ok([string]$m)   { Write-Host "  OK   $m" -ForegroundColor Green }
function Write-Bad([string]$m)  { Write-Host "  FAIL $m" -ForegroundColor Red; $script:fail++ }
function Write-Skip([string]$m) { Write-Host "  SKIP $m" -ForegroundColor Yellow }

function Invoke-Api([string]$url) {
  $headers = @{ "User-Agent" = "vantadb-verify-release" }
  if ($env:GH_TOKEN -and $url -like "https://api.github.com/*") {
    $headers["Authorization"] = "Bearer $env:GH_TOKEN"
  }
  return Invoke-RestMethod -Uri $url -Headers $headers -UseBasicParsing
}

# --- Manifest claims vs the tree (FIND-980) -----------------------------------
# release-manifest.json declares `documented_only` (artifacts EXCLUDED from the
# check) and `registries` (artifacts EXPECTED live). Both are claims about this
# tree, and nothing crossed them: an exclusion could hide a real artifact
# forever and a registry entry could name a crate that never publishes. These
# helpers read the tree offline (no API, no network).
function Get-CargoCrateIndex([string]$root) {
  $crates = @{}
  # Build/output trees: walking them would take minutes and no crate lives there.
  $skip = @("target", "node_modules", ".git", ".opencode", ".codegraph", "dist", ".venv")
  $stack = [System.Collections.Generic.Stack[string]]::new()
  $stack.Push($root)
  while ($stack.Count -gt 0) {
    $dir = $stack.Pop()
    foreach ($file in @(Get-ChildItem -LiteralPath $dir -Filter Cargo.toml -File -ErrorAction SilentlyContinue)) {
      $text = Get-Content -Raw -LiteralPath $file.FullName
      $pkg = [regex]::Match($text, '(?ms)^\[package\]\s*\r?\n(.*?)(?=^\[|\z)').Groups[1].Value
      $name = [regex]::Match($pkg, '(?m)^name\s*=\s*"([^"]+)"').Groups[1].Value
      if (-not $name) { continue }
      $rel = $file.FullName.Substring($root.Length).TrimStart([char[]]@('\', '/'))
      $crates[$name] = @{
        Path        = $rel
        # publish = false (or an empty registry list) is cargo's "never publish".
        Publishable = -not [regex]::IsMatch($pkg, '(?m)^publish\s*=\s*(false|\[\s*\])')
      }
    }
    foreach ($sub in @(Get-ChildItem -LiteralPath $dir -Directory -ErrorAction SilentlyContinue)) {
      if ($skip -notcontains $sub.Name) { $stack.Push($sub.FullName) }
    }
  }
  return $crates
}

function Get-ReleasePlzHolds([string]$releasePlzToml) {
  $holds = @{}
  if (-not (Test-Path -LiteralPath $releasePlzToml)) { return $holds }
  $text = Get-Content -Raw -LiteralPath $releasePlzToml
  foreach ($m in [regex]::Matches($text, '(?ms)^\[\[package\]\]\s*\r?\n(.*?)(?=^\[|\z)')) {
    $block = $m.Groups[1].Value
    $name = [regex]::Match($block, '(?m)^name\s*=\s*"([^"]+)"').Groups[1].Value
    if ($name -and [regex]::IsMatch($block, '(?m)^release\s*=\s*false')) { $holds[$name] = $true }
  }
  return $holds
}

# Content of a .sha256 sidecar: 64 hex chars, optionally followed by the
# archive name (sha256sum and `$hash | Out-File` both write "<hash>  <name>").
# Returns the lowercase hash, or $null after recording a FAIL.
function Test-Sha256Sidecar([string]$sidecar, [string]$archive, [string]$content) {
  $text = "$content".Trim()
  if ($text -notmatch '^([0-9a-fA-F]{64})(?:\s+\*?(\S.*))?$') {
    # Echo at most 80 chars: the content is remote input and may carry control chars.
    $shown = if ($text.Length -gt 80) { $text.Substring(0, 77) + "..." } else { $text }
    Write-Bad "$sidecar content is not a sha256 (64 hex chars[, archive name]): '$shown'"
    return $null
  }
  $hash = $Matches[1].ToLower()
  $named = $Matches[2]
  if ($named -and $named.Trim() -ne $archive) {
    Write-Bad "$sidecar names '$($named.Trim())' but must describe $archive"
    return $null
  }
  if ($named) { Write-Ok "$sidecar is a well-formed sha256 for $archive" }
  else { Write-Ok "$sidecar is a well-formed sha256 (no archive name to check)" }
  return $hash
}

function Get-RemoteText([string]$url) {
  # -TimeoutSec: 5 sidecar downloads per run; a hung connection must not eat
  # the 15-minute job budget (release-verify.yml:30) without saying why.
  $content = (Invoke-WebRequest -Uri $url -UseBasicParsing -TimeoutSec 30).Content
  if ($content -is [byte[]]) { return [System.Text.Encoding]::UTF8.GetString($content) }
  return "$content"
}

# --- Resolve tag -------------------------------------------------------------
if (-not $Tag) {
  try { $Tag = (Invoke-Api "https://api.github.com/repos/$Repo/releases/latest").tag_name }
  catch {
    Write-Host "FAIL could not resolve the latest release: $($_.Exception.Message)" -ForegroundColor Red
    exit 1
  }
}
if ($Tag -notmatch '^v(\d+\.\d+\.\d+)$') {
  Write-Host "FAIL invalid tag '$Tag' (expected vX.Y.Z)" -ForegroundColor Red
  exit 2
}
$Ver = $Matches[1]
Write-Host "Verifying release $Tag (version $Ver) - $Repo" -ForegroundColor Cyan
Write-Host ""

# --- 0. Expected list: single source of truth (FIND-342) ---------------------
# release-manifest.json owns the channel->name->version map. Fail closed when
# it cannot be read: a hardcoded fallback would be a second mirrored list.
$ManifestPath = if ($ManifestPath) { $ManifestPath } else { Join-Path $PSScriptRoot ".." "release-manifest.json" }
try { $manifest = Get-Content -Raw $ManifestPath | ConvertFrom-Json }
catch {
  Write-Host "FAIL cannot read release-manifest.json ($ManifestPath): $($_.Exception.Message)" -ForegroundColor Red
  exit 2
}

# --- 0b. Manifest claims vs Cargo.toml reality (FIND-980) ---------------------
# documented_only says "not published by the core release" and is then SKIPped;
# registries says "must be live". Cross both against the tree: an exclusion is
# only honest if the crate cannot publish (publish = false or a release-plz
# hold), and a registry entry is only honest if it can. The tree is the
# CHECKOUT's, not the tag's: a historical dispatch against a manifest that
# moved on the branch can FAIL for a reason unrelated to the verified release.
Write-Host "Manifest claims vs Cargo.toml"
$repoRoot = (Resolve-Path (Join-Path $PSScriptRoot "..")).Path
$cargoCrates = Get-CargoCrateIndex $repoRoot
$releasePlzHolds = Get-ReleasePlzHolds (Join-Path $repoRoot "release-plz.toml")

function Assert-ManifestCrateClaim([string]$label, [bool]$expectPublishable) {
  # Only crates.io labels map to a Cargo.toml; PyPI/npm entries are checked by
  # their own registry probe in section 2 (no silent line here). A crates.io
  # label that does not parse IS named: silently ignoring it would look checked.
  if ($label -notmatch '^crates\.io\s+(\S+)$') {
    if ($label -match '^crates\.io') { Write-Skip "$label : crates.io label not parseable - nothing checked" }
    return
  }
  $name = $Matches[1]
  $crate = $cargoCrates[$name]
  $held = [bool]$releasePlzHolds[$name]
  if (-not $crate) {
    Write-Bad "$label : no Cargo.toml declares package '$name' - the manifest names nothing"
  }
  elseif ($expectPublishable) {
    if (-not $crate.Publishable) {
      Write-Bad "$label : expected live, but $($crate.Path) sets publish = false - the registry check can never pass"
    }
    elseif ($held) {
      Write-Bad "$label : expected live, but release-plz.toml holds it (release = false) - it will never be published"
    }
    else {
      Write-Ok "$label : publishable and not held"
    }
  }
  elseif ($crate.Publishable -and -not $held) {
    Write-Bad "$label : documented_only, but $($crate.Path) is publishable and release-plz.toml does not hold it - the exclusion hides a real artifact"
  }
  else {
    $reasons = @()
    if (-not $crate.Publishable) { $reasons += "publish = false" }
    if ($held) { $reasons += "release-plz hold" }
    Write-Ok "$label : exclusion backed by $($reasons -join ' + ')"
  }
}

foreach ($d in @($manifest.documented_only)) {
  if ($d) { Assert-ManifestCrateClaim $d.label $false }
}
foreach ($r in @($manifest.registries)) {
  if ($r) { Assert-ManifestCrateClaim $r.label $true }
}
Write-Host ""

# --- 1. GitHub release: binary assets + wheels --------------------------------
Write-Host "GitHub release assets"
# Fail closed on a manifest that renders no expectations (FIND-261): verifying
# zero artifacts is not the same as verifying all of them, and a gate that
# cannot check must never print ALL GREEN.
if (@($manifest.github.binaries).Count -eq 0) {
  Write-Bad "release-manifest.json declares no github.binaries - no binary can be verified for $Tag"
}
if (@($manifest.github.wheels.platforms).Count -eq 0) {
  Write-Bad "release-manifest.json declares no github.wheels.platforms - wheels cannot be verified for $Tag"
}
if (@($manifest.registries).Count -eq 0) {
  Write-Bad "release-manifest.json declares no registries - published versions cannot be verified for $Tag"
}
if ($script:offline) {
  Write-Host "  FIXTURE mode (-FixtureAssets): GitHub API and registries are NOT queried" -ForegroundColor Yellow
  $assetNames = @($fixtureNames)
} else {
  try { $release = Invoke-Api "https://api.github.com/repos/$Repo/releases/tags/$Tag" }
  catch {
    Write-Host "FAIL release $Tag not found: $($_.Exception.Message)" -ForegroundColor Red
    exit 1
  }
  $assetNames = @($release.assets | ForEach-Object { $_.name })
}

foreach ($b in $manifest.github.binaries) {
  $archive = "vantadb-$($b.target).$($b.ext)"
  $sidecar = "$archive.sha256"
  if ($assetNames -contains $archive) { Write-Ok $archive } else { Write-Bad "$archive missing" }
  if ($assetNames -contains $sidecar) {
    Write-Ok $sidecar
    # FIND-980: presence is not verification. The sidecar CONTENT must be a
    # sha256 that names this archive, for EVERY declared binary - before this,
    # content was only compared in -Smoke, for the runner's platform.
    if ($script:offline) {
      if ($fixtureContents.ContainsKey($sidecar)) {
        Test-Sha256Sidecar $sidecar $archive $fixtureContents[$sidecar] | Out-Null
      }
      else {
        Write-Skip "$sidecar content not provided by the fixture (presence only)"
      }
    }
    else {
      try {
        $raw = Get-RemoteText "https://github.com/$Repo/releases/download/$Tag/$sidecar"
        Test-Sha256Sidecar $sidecar $archive $raw | Out-Null
      }
      catch {
        Write-Bad "$sidecar could not be downloaded for content verification: $($_.Exception.Message)"
      }
    }
  }
  else { Write-Bad "$sidecar missing for $Tag - no checksum sidecar, the archive cannot be verified" }
}
foreach ($b in $manifest.github.binaries_documented_only) {
  Write-Skip "binary $($b.target): listed in the manifest but not built by the pipeline (matrix reduced pre-pub)"
}
foreach ($p in $manifest.github.wheels.platforms) {
  $wheel = ($manifest.github.wheels.template -replace '\{version\}', $Ver) -replace '\{platform\}', $p
  if ($assetNames -contains $wheel) { Write-Ok $wheel } else { Write-Bad "$wheel missing" }
}
foreach ($d in $manifest.documented_only) { Write-Skip "$($d.label): $($d.reason)" }

# --- 2. Registries -------------------------------------------------------------
Write-Host ""
Write-Host "Registries"
function Test-Artifact([string]$label, [string]$url) {
  try { Invoke-Api $url | Out-Null; Write-Ok "$label $Ver is live" }
  catch { Write-Bad "$label $Ver NOT live ($url)" }
}
if ($script:offline) {
  Write-Skip "registries: not queried in FIXTURE mode"
} else {
  foreach ($r in $manifest.registries) {
    Test-Artifact $r.label ($r.url_template -replace '\{version\}', $Ver)
  }
}

# --- 2b. Package size: the crates.io 413 gate (FIND-510) -----------------------
# crates.io rejects uploads over 10 MiB with HTTP 413 (measured 2026-09-20:
# 38 MiB -> 413; the history is in Cargo.toml:13-14). The package is ~1.8 MiB
# today, so 8 MiB is the gate: 20% of margin below the hard limit, and it trips
# on a 4x growth before the publish does. It measures the COMPRESSED .crate
# (the 38 MiB was compressed size), never the unpacked directory.
Write-Host ""
Write-Host "Package size (crates.io 10 MiB limit)"
$maxCrateBytes = 8MB
$maxCrateMiB = $maxCrateBytes / 1MB
$crateFile = $CratePath
if (-not $crateFile) {
  $crateFile = Join-Path $repoRoot "target" "package" "vantadb-$Ver.crate"
}
if (-not (Test-Path -LiteralPath $crateFile -PathType Leaf)) {
  if ($CratePath) {
    Write-Host "FAIL crate not found: $crateFile" -ForegroundColor Red
    exit 2
  }
  Write-Skip "no .crate at $crateFile - run 'cargo package -p vantadb --no-verify' or pass -CratePath to gate its size"
}
else {
  $crateBytes = (Get-Item -LiteralPath $crateFile).Length
  $crateMiB = [math]::Round($crateBytes / 1MB, 2)
  $crateName = Split-Path -Leaf $crateFile
  if ($crateBytes -gt $maxCrateBytes) {
    Write-Bad "$crateName is $crateMiB MiB ($crateBytes bytes) - over the $maxCrateMiB MiB gate; crates.io rejects uploads over 10 MiB with HTTP 413. Remediation: trim Cargo.toml include/exclude or move non-runtime assets out of the package."
  }
  else {
    Write-Ok "$crateName is $crateMiB MiB ($crateBytes bytes) - at or under the $maxCrateMiB MiB gate (crates.io limit 10 MiB)"
  }
}

# --- 3. Smoke: current platform's archive -> sha256 -> run ----------------------
if ($Smoke) {
  Write-Host ""
  Write-Host "Smoke (current platform)"

  $isWin = $true; $isLin = $false; $isMac = $false
  if (Get-Variable IsWindows -ErrorAction SilentlyContinue) {
    $isWin = $IsWindows; $isLin = $IsLinux; $isMac = $IsMacOS
  }
  $arch = [System.Runtime.InteropServices.RuntimeInformation]::OSArchitecture.ToString()
  $target = $null
  if ($isWin -and $arch -eq "X64") { $target = "x86_64-pc-windows-msvc" }
  elseif ($isLin -and $arch -eq "X64") { $target = "x86_64-unknown-linux-gnu" }
  elseif ($isLin -and $arch -eq "Arm64") { $target = "aarch64-unknown-linux-gnu" }
  elseif ($isMac -and $arch -eq "X64") { $target = "x86_64-apple-darwin" }
  elseif ($isMac -and $arch -eq "Arm64") { $target = "aarch64-apple-darwin" }

  if (-not $target) {
    Write-Skip "no released asset for this platform (win=$isWin lin=$isLin mac=$isMac arch=$arch)"
  } else {
    $isZip = $false; $ext = "tar.gz"
    if ($isWin) { $isZip = $true; $ext = "zip" }
    $assetFile = "vantadb-$target.$ext"
    $tmp = Join-Path ([System.IO.Path]::GetTempPath()) ("vanta-verify-" + [System.Guid]::NewGuid().ToString("N"))
    New-Item -ItemType Directory -Force -Path $tmp | Out-Null
    try {
      $dlBase = "https://github.com/$Repo/releases/download/$Tag"
      Invoke-WebRequest -Uri "$dlBase/$assetFile" -OutFile (Join-Path $tmp $assetFile) -UseBasicParsing
      try { $expectedRaw = (Invoke-WebRequest -Uri "$dlBase/$assetFile.sha256" -UseBasicParsing).Content }
      catch { throw "$assetFile.sha256 unusable for $Tag - cannot verify the archive: $($_.Exception.Message)" }
      if ($expectedRaw -is [byte[]]) { $expectedRaw = [System.Text.Encoding]::UTF8.GetString($expectedRaw) }
      $expected = ("$expectedRaw" -split '\s+')[0].Trim().ToLower()
      $computed = (Get-FileHash (Join-Path $tmp $assetFile) -Algorithm SHA256).Hash.ToLower()
      $hashOk = $false
      if ($expected -eq $computed) { Write-Ok "sha256 verified ($assetFile)"; $hashOk = $true }
      else { Write-Bad "sha256 mismatch ($assetFile): expected $expected, got $computed" }

      if ($hashOk) {
        if ($isZip) {
          Expand-Archive -Path (Join-Path $tmp $assetFile) -DestinationPath $tmp -Force
          $binName = "vanta-cli.exe"
        } else {
          & tar -xzf (Join-Path $tmp $assetFile) -C $tmp
          $binName = "vanta-cli"
        }
        # The archive layout is flat today (vanta-cli at the root); older/newer
        # packagers may nest it under release/ — resolve either way.
        $binItem = Get-ChildItem -Path $tmp -Recurse -Filter $binName -File | Select-Object -First 1
        if (-not $binItem) { throw "binary $binName not found in $assetFile (unexpected archive layout)" }
        $bin = $binItem.FullName
        if (-not $isWin) { & chmod +x $bin }
        # Never hand the API token to the child process (defense in depth).
        $savedToken = $env:GH_TOKEN
        $env:GH_TOKEN = $null
        try { $out = (& $bin --version 2>&1 | Out-String).Trim() }
        finally { $env:GH_TOKEN = $savedToken }
        if ($out -match [regex]::Escape($Ver)) { Write-Ok "vanta-cli --version -> $out" }
        else { Write-Bad "vanta-cli --version does not report $Ver (got: $out)" }
      } else {
        Write-Skip "execution skipped (checksum mismatch - refusing to run the binary)"
      }
    } catch {
      Write-Bad "smoke failed: $($_.Exception.Message)"
    } finally {
      Remove-Item -Recurse -Force $tmp -ErrorAction SilentlyContinue
    }
  }
}

# --- Summary --------------------------------------------------------------------
Write-Host ""
if ($script:fail -gt 0) {
  Write-Host "$($script:fail) check(s) FAILED - release $Tag is incomplete." -ForegroundColor Red
  Write-Host "Remediation: docs/dev/workflow/PUBLISH.md (Post-release verification)." -ForegroundColor Yellow
  exit 1
}
if ($script:offline) {
  Write-Host "ALL GREEN (FIXTURE - assets only, no registry check) - $Tag" -ForegroundColor Green
} else {
  Write-Host "ALL GREEN - release $Tag verified (version $Ver)." -ForegroundColor Green
}
exit 0
