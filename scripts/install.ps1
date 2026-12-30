# VantaDB installer for Windows PowerShell.
# Downloads the release zip and extracts vanta-cli.exe to $HOME/.vanta/bin.
#
# One-liner (no clone, no rustup):
#   irm https://raw.githubusercontent.com/ness-e/Vantadb/main/scripts/install.ps1 | iex
# Flags: -DryRun (simulate, no effects) -NoWizard (suppress the embeddings note)
#        -Version <tag> (pin a release)
#        -InstallDir <path> (override the default $HOME\.vanta\bin)
#        -WizardNonInteractive / -Modules <csv> (accepted, NOT applied: see below)
# Embeddings: the interactive setup wizard (scripts/setup-embeddings.ps1) is NOT
# part of any tagged release — it only exists in the repository — so this
# installer no longer downloads it. It prints the two commands that do work.
# Trust: TLS 1.2 + official repo URL + sha256 of the payload verified
# in-script (fail-closed: aborts if the .sha256 asset is missing or mismatches).
# To verify manually, download the file and compare its hash
# against the published .sha256 asset before piping to iex.
# Compat: Windows PowerShell 5.1+ and PowerShell 7+ (DIST-05).
param(
  [switch]$NoWizard,
  [switch]$DryRun,
  [switch]$WizardNonInteractive,
  [string]$Version,
  [string]$InstallDir,
  [string[]]$Modules
)

$ErrorActionPreference = "Stop"

if (-not $installDir) { $installDir = "$HOME\.vanta\bin" }
$binaryName = "vanta-cli.exe"

if ($DryRun) {
    Write-Host "[dry-run] install.ps1 -DryRun: no changes, no network." -ForegroundColor Cyan
    if ($Version) {
        Write-Host "[dry-run] would: use pinned tag $Version (-Version)"
    } else {
        Write-Host "[dry-run] would: fetch latest tag (api.github.com/repos/ness-e/Vantadb/releases/latest)"
    }
    Write-Host "[dry-run] would: download vantadb-x86_64-pc-windows-msvc.zip + .sha256, verify checksum"
    Write-Host "[dry-run] would: backup $installDir\$binaryName (.bak-<stamp>) + install"
    if (-not $NoWizard) {
        Write-Host "[dry-run] note: embeddings wizard is not a release asset — the installer prints the" -ForegroundColor Yellow
        Write-Host "[dry-run]       manual commands (clone + pwsh scripts/setup-embeddings.ps1) instead" -ForegroundColor Yellow
        if ($Modules) { Write-Host "[dry-run] note: -Modules '$($Modules -join ',')' would NOT be applied" -ForegroundColor Yellow }
    } else {
        Write-Host "[dry-run] note: embeddings note suppressed (-NoWizard)"
        if ($Modules) { Write-Host "[dry-run] note: -Modules '$($Modules -join ',')' ignored (-NoWizard)" -ForegroundColor Yellow }
    }
    Write-Host "[dry-run] chain OK: installer -> vanta-cli (simulated, exit 0)" -ForegroundColor Green
    exit 0
}

# Create destination folder
if (!(Test-Path $installDir)) {
    New-Item -ItemType Directory -Force -Path $installDir | Out-Null
}

if ($Version) {
    if ($Version -notmatch '^v\d+\.\d+\.\d+$') {
        Write-Host "❌ Invalid -Version '$Version': expected a release tag like v0.8.0" -ForegroundColor Red
        exit 1
    }
    $latestRelease = $Version
    Write-Host "📌 Pinned release: $latestRelease (-Version)" -ForegroundColor Cyan
} else {
    Write-Host "🔍 Fetching latest VantaDB release version..." -ForegroundColor Cyan
    $latestRelease = $null
    try {
        [Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
        $releases = Invoke-RestMethod -Uri "https://api.github.com/repos/ness-e/Vantadb/releases/latest" -UseBasicParsing
        $latestRelease = $releases.tag_name
    } catch {
        Write-Host "❌ Could not fetch the latest release from the GitHub API (offline or rate-limited)." -ForegroundColor Red
        Write-Host "   Browse https://github.com/ness-e/Vantadb/releases, then re-run with an explicit tag:" -ForegroundColor Yellow
        Write-Host "   pwsh install.ps1 -Version v0.8.0" -ForegroundColor Yellow
        exit 1
    }
}

$zipName = "vantadb-x86_64-pc-windows-msvc.zip"
$downloadUrl = "https://github.com/ness-e/Vantadb/releases/download/$latestRelease/$zipName"
$checksumUrl = "$downloadUrl.sha256"

Write-Host "📥 Downloading VantaDB CLI ($latestRelease) for Windows..." -ForegroundColor Cyan

$tmpDir = [System.IO.Path]::GetTempPath() + [System.Guid]::NewGuid().ToString()
New-Item -ItemType Directory -Force -Path $tmpDir | Out-Null
$zipPath = Join-Path $tmpDir $zipName

try {
    Invoke-WebRequest -Uri $downloadUrl -OutFile $zipPath -UseBasicParsing
} catch {
    Write-Host "❌ Failed to download from $downloadUrl" -ForegroundColor Red
    Write-Host "   If this is a 404: the release has no Windows binary asset (binaries ship from v0.8.0 on)." -ForegroundColor Yellow
    Write-Host "   Check https://github.com/ness-e/Vantadb/releases/tag/$latestRelease — or pin a release that has it with -Version." -ForegroundColor Yellow
    Remove-Item -Recurse -Force $tmpDir -ErrorAction SilentlyContinue
    Exit 1
}

# Verify checksum (FIND-641 fail-closed: missing .sha256 or mismatch -> abort)
try {
    $expected = (Invoke-RestMethod -Uri $checksumUrl -UseBasicParsing).Split()[0]
} catch {
    Write-Host "❌ No checksum file at $checksumUrl — aborting (fail-closed)" -ForegroundColor Red
    Write-Host "   The release must publish $zipName.sha256; refusing to install an unverifiable binary." -ForegroundColor Yellow
    Remove-Item -Recurse -Force $tmpDir -ErrorAction SilentlyContinue
    Exit 1
}
if ([string]::IsNullOrWhiteSpace($expected) -or $expected -notmatch '^[0-9a-fA-F]{64}$') {
    Write-Host "❌ Checksum asset at $checksumUrl is not a valid SHA-256 — aborting (fail-closed)" -ForegroundColor Red
    Remove-Item -Recurse -Force $tmpDir -ErrorAction SilentlyContinue
    Exit 1
}
$computed = (Get-FileHash $zipPath -Algorithm SHA256).Hash.ToLower()
if ($expected.ToLower() -ne $computed) {
    Write-Host "❌ Checksum mismatch!" -ForegroundColor Red
    Remove-Item -Recurse -Force $tmpDir -ErrorAction SilentlyContinue
    Exit 1
}
Write-Host "✅ Checksum verified" -ForegroundColor Green

# Extract vanta-cli.exe and vantadb-server.exe from zip
Expand-Archive -Path $zipPath -DestinationPath $tmpDir -Force

$binariesToInstall = @("vanta-cli.exe", "vantadb-server.exe")
$installedCount = 0

foreach ($bName in $binariesToInstall) {
    $binItem = Get-ChildItem -Path $tmpDir -Recurse -Filter $bName -File | Select-Object -First 1
    if ($binItem) {
        $existing = Join-Path $installDir $bName
        if (Test-Path $existing) {
            $stamp = Get-Date -Format 'yyyyMMdd-HHmmss'
            Copy-Item $existing "$existing.bak-$stamp" -Force
            Write-Host "💾 Backed up previous binary to $bName.bak-$stamp" -ForegroundColor Cyan
        }
        Copy-Item $binItem.FullName $installDir -Force
        Write-Host "✨ $bName successfully installed to $installDir\$bName" -ForegroundColor Green
        $installedCount++
    }
}

if ($installedCount -eq 0) {
    Write-Host "❌ $binaryName not found inside the downloaded zip (unexpected archive layout)" -ForegroundColor Red
    Remove-Item -Recurse -Force $tmpDir -ErrorAction SilentlyContinue
    Exit 1
}

Remove-Item -Recurse -Force $tmpDir -ErrorAction SilentlyContinue

# --- Embeddings setup ---
# There is no wizard in the release assets. `scripts/setup-embeddings.ps1` lives
# only in the repository (it is not in any tag), so the previous
# `raw.githubusercontent.com/.../$latestRelease/scripts/setup-embeddings.ps1`
# fetch was a guaranteed 404 reported as "Wizard did not run", after telling the
# user to run a file they never received. Release the claim, not the 404.
if ($NoWizard) {
    Write-Host ""
    Write-Host "⏭️  Embeddings setup note suppressed (-NoWizard)." -ForegroundColor Cyan
} else {
    Write-Host ""
    Write-Host "📎 Embeddings (optional) are not bundled with release ${latestRelease}:" -ForegroundColor Cyan
    Write-Host "   the setup wizard ships in the repository only, never as a release asset." -ForegroundColor Cyan
    Write-Host "   To configure them, from a clone:" -ForegroundColor Cyan
    Write-Host "     git clone https://github.com/ness-e/Vantadb; cd Vantadb" -ForegroundColor Yellow
    Write-Host "     pwsh scripts/setup-embeddings.ps1 -NonInteractive" -ForegroundColor Yellow
    Write-Host "   The CLI and server work without it. Vector search needs vectors: pass them" -ForegroundColor Cyan
    Write-Host "   explicitly (vanta-cli put --vector ...) or configure an embedding provider." -ForegroundColor Cyan
    if ($Modules) { Write-Host "   (-Modules '$($Modules -join ',')' needs the wizard: NOT applied)" -ForegroundColor Yellow }
    if ($WizardNonInteractive) { Write-Host "   (-NonInteractive is a wizard flag: nothing here to apply it to)" -ForegroundColor Yellow }
}
# --- Environment persistence (FIND-384) ---
try {
    $userPath = [Environment]::GetEnvironmentVariable('Path', 'User')
    $pathParts = if ($userPath) { $userPath -split ';' } else { @() }
    if ($pathParts -notcontains $installDir) {
        $newPath = if ($userPath) { "$userPath;$installDir" } else { $installDir }
        [Environment]::SetEnvironmentVariable('Path', $newPath, 'User')
        Write-Host "✅ Added $installDir to User PATH permanently" -ForegroundColor Green
    } else {
        Write-Host "ℹ️ $installDir is already in User PATH" -ForegroundColor Cyan
    }

    $vantaHome = [Environment]::GetEnvironmentVariable('VANTADB_HOME', 'User')
    $defaultVantaHome = "$HOME\.vanta"
    if (-not $vantaHome) {
        [Environment]::SetEnvironmentVariable('VANTADB_HOME', $defaultVantaHome, 'User')
        $env:VANTADB_HOME = $defaultVantaHome
        Write-Host "✅ Set VANTADB_HOME=$defaultVantaHome in User environment" -ForegroundColor Green
    }

    # Also activate in current session
    if (($env:Path -split ';') -notcontains $installDir) {
        $env:Path += ";$installDir"
    }
} catch {
    Write-Host "⚠️ Could not persist environment variables automatically: $_" -ForegroundColor Yellow
}

# --- Local telemetry (DEF-08 §6): local-only JSONL, never network. ---
# Opt-out with DO_NOT_TRACK=1 or VANTADB_TELEMETRY=0. Best-effort: never fails
# the install. Delete the log with: Remove-Item "$HOME\.vantadb\telemetry-events.jsonl"
try {
    $dnt = if ($env:DO_NOT_TRACK) { $env:DO_NOT_TRACK.Trim().ToLower() } else { "" }
    $tel = if ($env:VANTADB_TELEMETRY) { $env:VANTADB_TELEMETRY.Trim().ToLower() } else { "" }
    if (($dnt -notin @("1", "true")) -and ($tel -notin @("0", "false"))) {
        # Closed field set only: validated version, mapped arch, fixed os/channel.
        $telVersion = "unknown"
        if ($latestRelease -match '^v([0-9]+\.[0-9]+\.[0-9]+)$') { $telVersion = $Matches[1] }
        $telArch = switch ($env:PROCESSOR_ARCHITECTURE) {
            "AMD64" { "x86_64" }
            "ARM64" { "aarch64" }
            default { "unknown" }
        }
        $telLine = '{"schema_version":"1.0.0","event":"install_completed","version":"' + $telVersion + '","os":"windows","arch":"' + $telArch + '","channel":"one-liner"}'
        $telDir = Join-Path $HOME '.vantadb'
        $telLog = Join-Path $telDir 'telemetry-events.jsonl'
        New-Item -ItemType Directory -Force -Path $telDir | Out-Null
        $telSize = if (Test-Path $telLog) { (Get-Item $telLog).Length } else { 0 }
        if ($telSize -lt 1048576) {
            [System.IO.File]::AppendAllText($telLog, $telLine + "`n")
            Write-Host "Local install log: $telLog (never sent; opt out with DO_NOT_TRACK=1; delete: Remove-Item `"$telLog`")" -ForegroundColor DarkGray
        }
    }
} catch {
    # best-effort: telemetry never fails an install
}

Write-Host ""
Write-Host "💡 VantaDB CLI is ready to use in this session." -ForegroundColor Cyan
Write-Host "   (Note: Open a new terminal window for changes to take full effect across all processes)" -ForegroundColor Yellow

