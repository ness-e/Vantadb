#Requires -Version 7.0
<#
.SYNOPSIS
  Asistente de instalacion VantaDB: seleccion de modulos + embeddings locales
  (EMB-11 Q1/Q2 owner; DX-12 seleccion por componente).

.DESCRIPTION
  Deja modelo local funcionando con Enter-Enter. `-NonInteractive` aplica todo
  por default (provider `local`, modelo default del manifest) sin preguntar.
  Modo interactivo: cada prompt muestra su default y Enter = auto.

  SELECCION POR MODULO (DX-12): 7 componentes con estado declarado
  (installable/frozen): motor, MCP, server, proxy, visor desktop, embeddings,
  providers. Interactivo: tabla + un prompt (Enter = defaults actuales).
  No-interactive: `-Modules mcp,server,proxy,embeddings` (o `none`; vacio =
  defaults). Frozen no finge soporte: desktop (viewer) no se instala; proxy
  (Lab) solo escribe su TOML. Disable = no (re)escribir (lo existente no se
  borra). Defaults = comportamiento actual (mcp+server+proxy+embeddings).

  ONNX RUNTIME NATIVO (restriccion EMB-10): `ort` compila ORT_API_VERSION=27 y
  exige onnxruntime nativo >= 1.27. El de System32 (1.17.1) ABORTA el proceso
  (FIND-100) y el de Temp/ es efimero. Este script garantiza un nativo >= 1.27
  en ubicacion persistente y setea ORT_DYLIB_PATH en sesion.

  SECRETS: este script NUNCA escribe secrets a disco. Las keys solo se leen del
  env de sesion ($env:VANTADB_OPENAI_API_KEY / $env:OPENAI_API_KEY) para chequear
  presencia, se muestran maskeadas y jamas se persisten ni loguean en claro.

.EXAMPLE
  pwsh -NoProfile -File setup-embeddings.ps1 -NonInteractive
.EXAMPLE
  pwsh -NoProfile -File setup-embeddings.ps1 -NonInteractive -Modules mcp,server
.EXAMPLE
  pwsh -NoProfile -File setup-embeddings.ps1
#>
[CmdletBinding()]
param(
  [switch]$NonInteractive,
  [switch]$Help,
  [string]$DbPath,
  [string[]]$Modules,
  [switch]$NoProxy,
  [switch]$SkipLiveTest,
  [switch]$AllowUnpinnedOrt
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
$script:onnxOverride = $null

function Get-RepoRoot { (Resolve-Path (Join-Path $PSScriptRoot '..')).Path }

function Get-Manifest {
  $path = Join-Path (Get-RepoRoot) 'embeddings/manifest.json'
  Get-Content -Raw -Path $path | ConvertFrom-Json
}

function Get-ModelOnnxPath($Model, $ModelDir) {
  if (-not $Model.onnx) { return $null }
  Join-Path $ModelDir $Model.onnx
}

function Test-ModelPresent($Model) {
  # Presente = onnx declarado + tokenizer.json (espejo de verify.py).
  if (-not $Model.onnx) { return $false }
  $dir = Join-Path (Get-RepoRoot) "embeddings/models/$($Model.id)"
  $onnx = Get-ModelOnnxPath $Model $dir
  $tok = Join-Path $dir 'tokenizer.json'
  (Test-Path $onnx) -and (Test-Path $tok)
}

function Get-ModelTable($Manifest) {
  foreach ($m in $Manifest.models) {
    $total = ($m.size_onnx_mb ?? 0) + ($m.size_hf_mb ?? 0)
    [pscustomobject]@{
      Id      = $m.id
      Dim     = $m.dim
      TotalMB = $total
      Langs   = ($m.langs -join ',')
      Present = Test-ModelPresent $m
      HasOnnx = (-not [string]::IsNullOrEmpty($m.onnx))
    }
  }
}

function Invoke-DownloadCheck {
  # Verificacion final sin red (contrato EMB-11 / FIND-641): download.py --check + verify.py --check.
  $dl = Join-Path (Get-RepoRoot) 'embeddings/download.py'
  $vf = Join-Path (Get-RepoRoot) 'embeddings/verify.py'
  & python $dl --check
  if ($LASTEXITCODE -ne 0) { throw "download.py --check fallo (exit $LASTEXITCODE)" }
  & python $vf --check
  if ($LASTEXITCODE -ne 0) { throw "verify.py --check fallo (exit $LASTEXITCODE)" }
}

function Invoke-VerifyModel($ModelId) {
  $vf = Join-Path (Get-RepoRoot) 'embeddings/verify.py'
  & python $vf --only $ModelId
  if ($LASTEXITCODE -ne 0) { throw "verify.py --only $ModelId fallo (exit $LASTEXITCODE)" }
}

function Read-WithDefault($Prompt, $Default) {
  # Q1: Enter = auto. Todo prompt muestra su default entre corchetes.
  $ans = Read-Host "$Prompt [$Default]"
  if ([string]::IsNullOrWhiteSpace($ans)) { return $Default }
  $ans.Trim()
}

function Confirm-YesNo($Prompt, $DefaultYes = $true) {
  $hint = $DefaultYes ? 'S/n' : 's/N'
  $ans = Read-Host "$Prompt [$hint]"
  if ([string]::IsNullOrWhiteSpace($ans)) { return $DefaultYes }
  's', 'si', 'sí', 'y', 'yes' -contains $ans.Trim().ToLower()
}

function Get-TimeEstimate($TotalMB) {
  # Heuristica honesta ~10 MB/s, marcada como aproximada (Regla 11).
  $sec = [math]::Max(1, [int]($TotalMB / 10))
  $sec -lt 90 ? "≈$sec s (aprox.)" : "≈$([math]::Round($sec / 60)) min (aprox.)"
}

function Show-ModelTable($Manifest) {
  Write-Host ''
  Write-Host 'Modelos (Q2: 3 en disco + resto solo con aviso de tamaño/tiempo):'
  foreach ($row in (Get-ModelTable $Manifest)) {
    $flag = $row.Present ? '[en disco]' : $row.HasOnnx ? "[descarga: $($row.TotalMB) MB, $(Get-TimeEstimate $row.TotalMB)]" : '[GPU-only sin ONNX, no local]'
    $mark = ($row.Id -eq $Manifest.default) ? ' (default)' : ''
    Write-Host ("  {0,-42} {1}d {2,-8} {3}{4}" -f $row.Id, $row.Dim, $row.Langs, $flag, $mark)
  }
  Write-Host ''
}

function Invoke-DownloadModel($Model) {
  $dl = Join-Path (Get-RepoRoot) 'embeddings/download.py'
  & python $dl --only $Model.id
  if ($LASTEXITCODE -ne 0) { throw "descarga de $($Model.id) fallo (exit $LASTEXITCODE)" }
}

function Test-OllamaServer {
  # Q3: solo probe, NUNCA instala nada externo.
  try {
    $r = Invoke-WebRequest 'http://localhost:11434/api/tags' -TimeoutSec 3 -ErrorAction Stop
    $r.StatusCode -eq 200
  } catch { $false }
}

function Test-OpenAiKey {
  # Solo presencia maskeada; la key NUNCA se pide por teclado (PSReadLine
  # history la escribiria a disco) ni se muestra en claro.
  $present = (-not [string]::IsNullOrEmpty($env:VANTADB_OPENAI_API_KEY)) -or
             (-not [string]::IsNullOrEmpty($env:OPENAI_API_KEY))
  $present ? '***set*** (env de sesion)' : 'not set'
}

$script:ortVersion = '1.30.0'
$script:ortZip = 'onnxruntime-win-x64-1.30.0.zip'
# FIND-641: integridad fail-closed del runtime nativo. El zip de GitHub no
# publica checksum, asi que el pin es el SHA-256 del onnxruntime.dll win-x64
# contenido en el zip (el artefacto que el proceso ejecuta). Procedencia
# verificada: Microsoft.ML.OnnxRuntime 1.30.0 desde nuget.org, nupkg validado
# contra el SHA-512 del catalogo oficial NuGet
# (api.nuget.org/v3/catalog0 .../microsoft.ml.onnxruntime.1.30.0.json).
$script:ortPinnedVersion = [version]'1.30'
$script:ortDllSha256 = '7e39e2bdbba836d98071ef28620735ba36a47c554cf794585269aecc50fab0da'

function Get-OrtStore {
  # Persistente fuera del repo (Temp/ es efimero, repo-local contamina git).
  $base = $env:LOCALAPPDATA
  if ([string]::IsNullOrEmpty($base)) { $base = Join-Path $HOME '.local/share' }
  Join-Path $base 'VantaDB/onnxruntime'
}

function Get-DllVersion($DllPath) {
  # $null si no existe o sin version legible.
  if (-not (Test-Path $DllPath)) { return $null }
  try {
    $v = [Diagnostics.FileVersionInfo]::GetVersionInfo($DllPath).FileVersion
    if ($v -match '(\d+)\.(\d+)') { return [version]"$($Matches[1]).$($Matches[2])" }
    $null
  } catch { $null }
}

function Find-DllUnder($Dir) {
  if (-not (Test-Path $Dir)) { return $null }
  Get-ChildItem -Recurse -Filter 'onnxruntime.dll' $Dir -ErrorAction SilentlyContinue |
    Select-Object -First 1 -ExpandProperty FullName
}

function Test-OrtDllUsable($DllPath) {
  # FIND-641 fail-closed: exige version >= 1.27, major.minor == $script:ortPinnedVersion (1.30)
  # y SHA-256 EXACTO del DLL oficial. Version distinta o sin SHA-256 verificado
  # falla cerrado salvo override explicito (-AllowUnpinnedOrt o VANTADB_ALLOW_UNPINNED_ORT=1).
  $v = Get-DllVersion $DllPath
  if (-not $v -or $v -lt [version]'1.27') { return $false }
  if ($v.Major -eq $script:ortPinnedVersion.Major -and $v.Minor -eq $script:ortPinnedVersion.Minor) {
    $actual = (Get-FileHash -Path $DllPath -Algorithm SHA256).Hash.ToLowerInvariant()
    if ($actual -ne $script:ortDllSha256) {
      Write-Host "[setup] ERROR: $DllPath NO supera el SHA-256 fijado para ORT v$($script:ortVersion) (esperado $($script:ortDllSha256.Substring(0,16))..., got $($actual.Substring(0,16))...) -> rechazado (fail-closed)." -ForegroundColor Red
      return $false
    }
    return $true
  }
  $override = $AllowUnpinnedOrt -or ($env:VANTADB_ALLOW_UNPINNED_ORT -eq '1')
  if ($override) {
    Write-Host "[setup] AVISO (override explicito): ORT $v distinto del fijado ($($script:ortVersion)); aceptado sin SHA-256 pinneado." -ForegroundColor Yellow
    return $true
  }
  Write-Host "[setup] ERROR: ORT $v distinto del fijado ($($script:ortVersion)) sin SHA-256 verificado -> rechazado (fail-closed). Usa -AllowUnpinnedOrt o VANTADB_ALLOW_UNPINNED_ORT=1 para override explicito." -ForegroundColor Red
  return $false
}

function Install-OrtStore($FromDll, $AllowDownload) {
  $store = Get-OrtStore
  if ($FromDll) {
    if (-not (Test-OrtDllUsable $FromDll)) {
      throw "DLL origen '$FromDll' no supera la verificacion de integridad (fail-closed, sin cambios)."
    }
    New-Item -ItemType Directory -Force $store | Out-Null
    Copy-Item $FromDll (Join-Path $store 'onnxruntime.dll') -Force
    return (Join-Path $store 'onnxruntime.dll')
  }
  if (-not $AllowDownload) { throw 'ORT >=1.27 no encontrado y descarga no confirmada (sin cambios).' }
  $url = "https://github.com/microsoft/onnxruntime/releases/download/v$($script:ortVersion)/$($script:ortZip)"
  Write-Host "[setup] bajando onnxruntime v$($script:ortVersion) (~80 MB, una vez)..."
  New-Item -ItemType Directory -Force $store | Out-Null
  $zip = Join-Path $store $script:ortZip
  try {
    Invoke-WebRequest $url -OutFile $zip -ErrorAction Stop
    Expand-Archive $zip -DestinationPath (Join-Path $store 'pkg') -Force
    $dll = Find-DllUnder (Join-Path $store 'pkg')
    if (-not $dll) { throw 'zip sin onnxruntime.dll' }
    # FIND-641: SHA-256 del DLL extraido contra el pin oficial; mismatch -> aborta.
    if (-not (Test-OrtDllUsable $dll)) {
      Remove-Item (Join-Path $store 'pkg') -Recurse -Force -ErrorAction SilentlyContinue
      throw "onnxruntime.dll descargado NO coincide con el SHA-256 fijado (posible artefacto corrupto o manipulado). Abortando fail-closed."
    }
    Write-Host '[setup] integridad ORT verificada: SHA-256 del DLL coincide con el pin oficial.'
    Copy-Item $dll (Join-Path $store 'onnxruntime.dll') -Force
    Remove-Item $zip -ErrorAction SilentlyContinue
    return (Join-Path $store 'onnxruntime.dll')
  } catch { throw "descarga ORT fallo: $($_.Exception.Message)" }
}

function Ensure-OrtNative($AutoDownload) {
  # Garantiza nativo >=1.27 y deja ORT_DYLIB_PATH en sesion apuntando al ARCHIVO
  # .dll (nunca al directorio del store: `ort` carga un archivo — FIND-176).
  # Orden: store persistente -> ORT_DYLIB_PATH ya seteado -> cache Temp EMB-10
  # (copia, offline-friendly) -> System32 (casi siempre 1.17.1, se rechaza) -> GitHub.
  $need = [version]'1.27'
  $store = Get-OrtStore
  $dll = Join-Path $store 'onnxruntime.dll'
  if ((Get-DllVersion $dll) -ge $need) {
    if (Test-OrtDllUsable $dll) {
      Write-Host "[setup] ORT nativo $((Get-DllVersion $dll)) en store persistente."
      $env:ORT_DYLIB_PATH = $dll
      return
    }
    Write-Host '[setup] DLL del store rechazado por integridad -> se reinstala.' -ForegroundColor Yellow
    Remove-Item $dll -Force -ErrorAction SilentlyContinue
  }
  if ($env:ORT_DYLIB_PATH) {
    $cur = $env:ORT_DYLIB_PATH
    if (Test-Path $cur -PathType Leaf) { $cur = Split-Path $cur }
    $found = Find-DllUnder $cur
    if ($found -and ((Get-DllVersion $found) -ge $need) -and (Test-OrtDllUsable $found)) {
      $env:ORT_DYLIB_PATH = $found  # normaliza a archivo (FIND-176: `ort` carga un archivo, no un directorio)
      Write-Host "[setup] ORT nativo $((Get-DllVersion $found)) via ORT_DYLIB_PATH existente."
      return
    }
  }
  $cache = Find-DllUnder (Join-Path $env:TEMP 'opencode/ort130')
  if ($cache -and ((Get-DllVersion $cache) -ge $need)) {
    Write-Host '[setup] ORT en cache Temp (efimero) -> copiando a store persistente...'
    $dll = Install-OrtStore $cache $false
    $env:ORT_DYLIB_PATH = $dll
    Write-Host "[setup] ORT nativo $((Get-DllVersion $dll)) instalado en $store."
    return
  }
  $sys = Join-Path $env:SystemRoot 'System32/onnxruntime.dll'
  $sysV = Get-DllVersion $sys
  if ($sysV -and ($sysV -lt $need)) {
    Write-Host "[setup] AVISO: System32 trae onnxruntime $sysV (<1.27, ABORTA con ort) -> se ignora, uso dedicado."
  }
  if (-not $AutoDownload) {
    $ok = Confirm-YesNo 'Bajar onnxruntime v1.30.0 oficial (~80 MB, una vez)?'
    if (-not $ok) { throw 'ORT >=1.27 requerido y no confirmado (sin cambios).' }
  }
  $dll = Install-OrtStore $null $true
  $env:ORT_DYLIB_PATH = $dll
  Write-Host "[setup] ORT nativo $((Get-DllVersion $dll)) instalado en $store."
  Write-Host '[setup] ORT_DYLIB_PATH seteado en SESION (no persistente: re-ejecuta este script o exportalo vos).'
}

function Get-DefaultDbPath {
  $homeDir = $HOME
  if ([string]::IsNullOrEmpty($homeDir)) { $homeDir = $env:USERPROFILE }
  Join-Path $homeDir '.vantadb'
}

function Write-TextIfChanged($Path, $Content) {
  # Idempotente: no toca el archivo si el contenido es identico.
  # Si existe y cambia -> backup .bak fechado antes de sobrescribir.
  $existing = $null
  if (Test-Path $Path) { $existing = Get-Content -Raw -Path $Path }
  if ($existing -eq $Content) { return 'unchanged' }
  if (Test-Path $Path) {
    $stamp = Get-Date -Format 'yyyyMMdd-HHmmss'
    Copy-Item $Path "$Path.bak-$stamp" -Force
  }
  $dir = Split-Path $Path -Parent
  if ($dir -and -not (Test-Path $dir)) { New-Item -ItemType Directory -Force $dir | Out-Null }
  Set-Content -Path $Path -Value $Content -Encoding UTF8 -NoNewline
  return ($null -eq $existing) ? 'created' : 'updated-backup'
}

function Get-LauncherPath {
  $vantaBin = Join-Path $env:USERPROFILE '.vanta\bin'
  if (-not (Test-Path $vantaBin)) {
    New-Item -ItemType Directory -Force -Path $vantaBin | Out-Null
  }
  $dest = Join-Path $vantaBin 'vanta-mcp-local.ps1'
  $src = Join-Path (Get-RepoRoot) 'vanta-mcp-local.ps1'
  if (-not (Test-Path $src)) {
    $src = Join-Path $PSScriptRoot 'vanta-mcp-local.ps1'
  }
  if (Test-Path $src) {
    Copy-Item -Path $src -Destination $dest -Force -ErrorAction SilentlyContinue
  }
  return $dest
}

function Get-McpBlock($Client, $Launcher, $Db) {
  $escLauncher = $Launcher -replace '\\', '/'
  $escDb = $Db -replace '\\', '/'
  switch ($Client) {
    'opencode' {
      return @"
{
  "mcp": {
    "vantadb": {
      "type": "local",
      "command": ["pwsh", "-NoProfile", "-File", "$escLauncher", "-DbPath", "$escDb"],
      "enabled": true
    }
  }
}
"@
    }
    'claude' {
      return @"
{
  "mcpServers": {
    "vantadb": {
      "command": "pwsh",
      "args": ["-NoProfile", "-File", "$escLauncher", "-DbPath", "$escDb"],
      "env": { "VANTADB_MEMORY_LIMIT": "512MB", "VANTADB_MCP_PROFILE": "brain" }
    }
  }
}
"@
    }
    'cursor' {
      return @"
{
  "mcpServers": {
    "vantadb": {
      "command": "pwsh",
      "args": ["-NoProfile", "-File", "$escLauncher", "-DbPath", "$escDb"],
      "env": { "VANTADB_MEMORY_LIMIT": "512MB", "VANTADB_MCP_PROFILE": "brain" }
    }
  }
}
"@
    }
    default { throw "cliente '$Client' desconocido (opencode/claude/cursor; codex es manual, ver assets/install/codex-manual.md)" }
  }
}

function Install-McpBlocks($Db) {
  # Escribe bloques MCP personalizados (rutas absolutas launcher+Db) junto a la
  # DB (<Db>/mcp-opencode.json, etc.) — NUNCA a .opencode/ vivo ni sobre las
  # plantillas versionadas skills/vantadb-mcp/assets/install/ (placeholders).
  # Idempotente con backup.
  $launcher = Get-LauncherPath
  foreach ($c in @('opencode', 'claude', 'cursor')) {
    $block = Get-McpBlock $c $launcher $Db
    $out = Join-Path $Db "mcp-$c.json"
    $st = Write-TextIfChanged $out $block
    Write-Host "[setup] MCP $c -> $out ($st)"
  }
  Write-Host '[setup] Plantillas versionadas: skills/vantadb-mcp/assets/install/ (placeholders <REPO>/<DB_PATH>).'
  Write-Host '[setup] Codex: sin formato verificable -> ver skills/vantadb-mcp/assets/install/codex-manual.md (documentado-manual, no bloquea).'
}

$script:agentRuleLine = 'VantaDB es memoria persistente: ante cada mensaje hace memory_recall con el texto verbatim (scope agent, top_k 5) e inyecta prepend_context; al cerrar captura el turno con thread_send (proxy-turns se cura via inbox, nunca auto-promote).'

function Install-AgentRule {
  # Append idempotente de 1 linea a ./AGENTS.md y ./CLAUDE.md del CWD
  # (proyecto TARGET, nunca al repo VantaDB). Crea el archivo si no existe.
  foreach ($name in @('AGENTS.md', 'CLAUDE.md')) {
    $p = Join-Path (Get-Location) $name
    $line = $script:agentRuleLine
    if (Test-Path $p) {
      $content = Get-Content -Raw -Path $p
      if ($content -match [regex]::Escape($line)) {
        Write-Host "[setup] regla ya presente en $name (sin cambios)."
        continue
      }
      Copy-Item -Path $p -Destination "$p.bak" -Force
      Add-Content -Path $p -Value "`n$line`n" -Encoding UTF8
      Write-Host "[setup] regla agregada a $name (backup en $name.bak)."
    } else {
      Set-Content -Path $p -Value "# Agent notes`n`n$line`n" -Encoding UTF8
      Write-Host "[setup] $name creado con regla VantaDB."
    }
  }
}

# --- DX-12: seleccion por modulo (enable/disable por componente) ---
# Tabla estatica de los 7 componentes del owner (lista cerrada; ponytail:
# extraer a manifest si crece). engine = core (siempre); desktop = frozen.
$script:moduleTable = @(
  [pscustomobject]@{ Id = 'engine';     Name = 'Motor (core)';           State = 'installable'; Note = 'vanta-cli: WAL+HNSW+BM25+RRF (instalado por el instalador; siempre presente)' }
  [pscustomobject]@{ Id = 'mcp';        Name = 'MCP (agent door)';       State = 'installable'; Note = 'bloques MCP por cliente (opencode/claude/cursor) en la DB + regla agente' }
  [pscustomobject]@{ Id = 'server';     Name = 'Server HTTP/MCP';        State = 'installable'; Note = 'incluido en vanta-cli (server --http|--mcp); sin artefacto extra' }
  [pscustomobject]@{ Id = 'proxy';      Name = 'Proxy LLM';              State = 'frozen';      Note = 'Lab: binario no publicado hasta 1.0.0; el wizard solo escribe vanta-proxy.toml' }
  [pscustomobject]@{ Id = 'desktop';    Name = 'Visor desktop (Studio)'; State = 'frozen';      Note = 'viewer Tauri frozen; no instalable desde el wizard' }
  [pscustomobject]@{ Id = 'embeddings'; Name = 'Embeddings locales';     State = 'installable'; Note = 'modelo ONNX + ORT nativo + provider local' }
  [pscustomobject]@{ Id = 'providers';  Name = 'Providers remotos';      State = 'installable'; Note = 'ollama/openai (config; nada que instalar; requiere servicio/key)' }
)
$script:defaultModules = @('mcp', 'server', 'proxy', 'embeddings')  # defaults actuales (contrato DX-12 back-compat)

function Resolve-Modules($Raw) {
  # CSV -> set de ids validos. Vacio = defaults actuales; 'none' = ninguno.
  # Desconocidos: warn + ignore (nunca rompe el flujo).
  $valid = @($script:moduleTable | ForEach-Object { $_.Id })
  if ([string]::IsNullOrWhiteSpace($Raw)) { return ,@($script:defaultModules) }
  if ($Raw.Trim().ToLowerInvariant() -eq 'none') { return ,@() }
  $sel = @()
  foreach ($part in ($Raw -split ',')) {
    $id = $part.Trim().ToLowerInvariant()
    if (-not $id) { continue }
    if ($valid -notcontains $id) {
      Write-Host "[setup] AVISO: modulo '$id' desconocido (validos: $($valid -join ', '), none) -> ignorado." -ForegroundColor Yellow
      continue
    }
    if ($sel -notcontains $id) { $sel += $id }
  }
  return ,$sel
}

function Test-Module($Modules, $Id) { $Modules -contains $Id }

function Show-ModuleTable($Modules) {
  Write-Host ''
  Write-Host 'Modulos (seleccion por componente; estado installable/frozen):'
  foreach ($m in $script:moduleTable) {
    $on = (Test-Module $Modules $m.Id) -or ($m.Id -eq 'engine')
    $mark = $on ? '[x]' : '[ ]'
    Write-Host ("  {0} {1,-10} {2,-22} {3,-11} {4}" -f $mark, $m.Id, $m.Name, $m.State, $m.Note)
  }
  Write-Host ''
}

# --- main ---
if ($Help) {
  Get-Help $PSCommandPath -Detailed
  exit 0
}

# --- DX-12: resolver seleccion de modulos (flag o prompt interactivo) ---
$modulesRaw = ($Modules -join ',')
$moduleSet = Resolve-Modules $modulesRaw
if (-not $NonInteractive -and [string]::IsNullOrWhiteSpace($modulesRaw)) {
  Show-ModuleTable $moduleSet
  $answer = Read-WithDefault 'Modulos a habilitar (csv; none = ninguno)' ($moduleSet -join ',')
  $moduleSet = Resolve-Modules $answer
}
if ($NoProxy -and ($moduleSet -contains 'proxy')) {
  $moduleSet = @($moduleSet | Where-Object { $_ -ne 'proxy' })
  Write-Host '[setup] -NoProxy: proxy fuera de la seleccion.'
}
$mcpOn = Test-Module $moduleSet 'mcp'
$serverOn = Test-Module $moduleSet 'server'
$proxyOn = Test-Module $moduleSet 'proxy'
$embeddingsOn = Test-Module $moduleSet 'embeddings'
$providersOn = Test-Module $moduleSet 'providers'
if (Test-Module $moduleSet 'desktop') {
  Write-Host '[setup] AVISO: visor desktop esta frozen (viewer Tauri, README): no hay nada que instalar.'
}
$moduleLabel = ($moduleSet.Count -gt 0) ? ($moduleSet -join ',') : 'none'
Write-Host "[setup] modules=$moduleLabel (engine siempre; desktop frozen)"

$manifest = Get-Manifest
$defaultId = $manifest.default
$model = $manifest.models | Where-Object { $_.id -eq $defaultId }
if (-not $model) { throw "default '$defaultId' no esta en manifest.json" }
$provider = 'local'
$autoDownload = $NonInteractive  # NonInteractive: default sin preguntar.

if (-not $embeddingsOn) {
  Write-Host '[setup] embeddings OFF: sin modelo local ni provider (modo fail-closed por defecto con strict_embeddings=true; opt-out explicito via VANTADB_ALLOW_DUMMY_EMBEDDINGS=true).'
  if ($providersOn) { Write-Host '[setup] AVISO: providers sin embeddings no aplica (el provider es de embeddings).' }
} elseif (-not $NonInteractive) {
  if ($providersOn) {
    $provider = (Read-WithDefault 'Provider (local/ollama/openai)' 'local').ToLower()
  } else {
    Write-Host '[setup] providers OFF: provider=local (para ollama/openai habilita el modulo providers).'
  }
  if ($provider -notin @('local', 'ollama', 'openai')) {
    Write-Host "[setup] provider '$provider' desconocido -> uso 'local'."
    $provider = 'local'
  }
  if ($provider -eq 'ollama') {
    $up = Test-OllamaServer
    Write-Host ($up ? '[setup] ollama responde en localhost:11434.'
                    : '[setup] AVISO: ollama NO responde en localhost:11434 (requisito). Sigo sin instalar nada; activalo vos e reintenta.')
  }
  if ($provider -eq 'openai') {
    Write-Host ("[setup] OPENAI key: " + (Test-OpenAiKey))
    if ((Test-OpenAiKey) -eq 'not set') {
      Write-Host '[setup] AVISO: sin key en env de sesion (requisito). Seteala vos: $env:VANTADB_OPENAI_API_KEY="..." (nunca la pegues aca ni en archivos).'
    }
  }
  if ($provider -eq 'local') {
    Show-ModelTable $manifest
    $wanted = Read-WithDefault 'Modelo' $defaultId
    $model = $manifest.models | Where-Object { $_.id -eq $wanted }
    if (-not $model) {
      Write-Host "[setup] id '$wanted' no existe -> uso default '$defaultId'."
      $model = $manifest.models | Where-Object { $_.id -eq $defaultId }
    }
    if (-not (Test-ModelPresent $model)) {
      if (-not $model.onnx) {
        Write-Host "[setup] $($model.id): GPU-only sin ONNX ($($model.exception)). No descargable para uso local; elijo default '$defaultId'."
        $model = $manifest.models | Where-Object { $_.id -eq $defaultId }
      } else {
        $total = ($model.size_onnx_mb ?? 0) + ($model.size_hf_mb ?? 0)
        $ok = Confirm-YesNo "Bajar $($model.id) ($total MB, $(Get-TimeEstimate $total))?"
        if (-not $ok) { throw 'cancelado por usuario (sin descarga, sin cambios).' }
        $autoDownload = $true
      }
    }
    $dirDefault = Join-Path (Get-RepoRoot) "embeddings/models/$($model.id)/onnx"
    $dirAns = Read-WithDefault 'Carpeta ONNX del modelo' $dirDefault
    if (-not (Test-Path $dirAns)) {
      Write-Host "[setup] AVISO: '$dirAns' no existe. Uso default del repo."
    } else { $script:onnxOverride = (Resolve-Path $dirAns).Path }
  }
}

$mode = $NonInteractive ? 'defaults, -NonInteractive' : 'interactivo'
if ($embeddingsOn) {
  Write-Host "[setup] provider=$provider model=$($model.id) ($mode)"
  if ($provider -eq 'local' -and -not (Test-ModelPresent $model)) {
    if (-not $autoDownload) { throw "modelo $($model.id) no presente (interactivo cancelado)." }
    Write-Host "[setup] descargando $($model.id)..."
    Invoke-DownloadModel $model
  }

  $onnxDir = Join-Path (Get-RepoRoot) "embeddings/models/$($model.id)/onnx"
  if ($script:onnxOverride) { $onnxDir = $script:onnxOverride }
  $env:VANTADB_EMBEDDING_PROVIDER = $provider
  if ($provider -eq 'local') {
    $env:VANTADB_LOCAL_MODEL = (Resolve-Path $onnxDir).Path
    Write-Host "[setup] VANTADB_EMBEDDING_PROVIDER=local"
    Write-Host "[setup] VANTADB_LOCAL_MODEL=$env:VANTADB_LOCAL_MODEL"
  } else {
    Write-Host "[setup] VANTADB_EMBEDDING_PROVIDER=$provider (requisito marcado arriba; sin modelo local que verificar)"
  }

  Invoke-DownloadCheck
  if ($provider -eq 'local') {
    Invoke-VerifyModel $model.id
    Ensure-OrtNative $NonInteractive
    Write-Host "[setup] ORT_DYLIB_PATH=$env:ORT_DYLIB_PATH (solo sesion)"
    Write-Host "[setup] OK modelo $($model.id) dim=$($model.dim) langs=$($model.langs -join ',') presente y verificado (verify.py)."
  }
}

# --- S1: carpeta de base + bloques MCP + regla agente (FIND-104) ---
if ([string]::IsNullOrWhiteSpace($DbPath)) {
  $DbPath = $NonInteractive ? (Get-DefaultDbPath) : (Read-WithDefault 'Carpeta de base VantaDB' (Get-DefaultDbPath))
}
if (-not (Test-Path $DbPath)) {
  New-Item -ItemType Directory -Force $DbPath | Out-Null
  Write-Host "[setup] DB creada: $DbPath"
} else { Write-Host "[setup] DB existente (re-ejecutable, sin romper): $DbPath" }

# --- S1b (FIND-697): modelo alcanzable desde el data dir ---
# El binario resuelve un `local_model_path` relativo contra el cwd, el dir del
# ejecutable y el data dir ($HOME/.vantadb). Sin esto, un cliente lanzado desde
# otro directorio —o Scopegrain, que solo conoce `storagePath`— reporta el modelo
# como ausente aunque esté instalado. Junction y no copia: mismos bytes, cero
# duplicación (823 MB).
if ($env:VANTADB_EMBEDDING_PROVIDER -eq 'local') {
  $repoEmbeddings = Join-Path (Get-RepoRoot) 'embeddings'
  $modelLink = Join-Path $DbPath 'embeddings'
  if (-not (Test-Path $modelLink) -and (Test-Path $repoEmbeddings)) {
    try {
      New-Item -ItemType Junction -Path $modelLink -Target $repoEmbeddings -ErrorAction Stop | Out-Null
      Write-Host "[setup] modelo enlazado: $modelLink -> $repoEmbeddings (junction, sin duplicar bytes)"
    } catch {
      Write-Host "[setup] AVISO: no se pudo enlazar $modelLink ($($_.Exception.Message)). Exporta VANTADB_LOCAL_MODEL=$($env:VANTADB_LOCAL_MODEL) en tu cliente MCP."
    }
  }
}

if ($mcpOn) {
  Install-McpBlocks $DbPath
  if ($NonInteractive) {
    Write-Host '[setup] -NonInteractive: omito regla AGENTS.md/CLAUDE.md (ejecuta interactivo para agregarla).'
  } else {
    if (Confirm-YesNo 'Agregar linea de regla VantaDB a ./AGENTS.md y ./CLAUDE.md (idempotente)?') { Install-AgentRule }
    else { Write-Host '[setup] regla agente omitida (re-ejecuta para agregarla).' }
  }
} else {
  Write-Host '[setup] MCP OFF: sin bloques MCP ni regla agente (artefactos existentes intactos).'
}

# --- S1c (FIND-120 fase e): "indexar este repo" ---
# La oferta del onboarding que faltaba. No inventa un pipeline: llama a lo que
# ya existe — el tool MCP `wiki_ingest` via `vanta-cli mcp-call` (scan -> chunk
# -> merge sobre la DB de esta corrida). El scan respeta el `.gitignore` del
# repo (FIND-120a) ademas de la denylist (node_modules/target/dist/locks). La
# primera indexacion puede tardar, y sin LLM el build completa en modo
# degradado (paginas nuevas verbatim, sin merge): por eso el default es No.
function Get-VantaCli {
  # Mismo orden que la prueba viva: target/debug primero, despues PATH.
  $cli = Join-Path (Get-RepoRoot) 'target/debug/vanta-cli.exe'
  if (-not (Test-Path $cli)) {
    $cmd = Get-Command 'vanta-cli' -ErrorAction SilentlyContinue
    if ($cmd) { $cli = $cmd.Source }
  }
  (Test-Path $cli) ? $cli : $null
}

function Get-RepoWikiSlug($Path) {
  # Slug seguro e idempotente: minusculas [a-z0-9-] (raiz de disco -> 'repo').
  $leaf = Split-Path $Path -Leaf
  if ([string]::IsNullOrEmpty($leaf)) { return 'repo' }
  $slug = ($leaf.ToLowerInvariant() -replace '[^a-z0-9-]+', '-').Trim('-')
  $slug ? $slug : 'repo'
}

$repoRoot = (Get-Location).Path
$indexArgs = @{
  namespace = 'repo'
  slug      = (Get-RepoWikiSlug $repoRoot)
  root      = $repoRoot
} | ConvertTo-Json -Compress
if ($NonInteractive) {
  Write-Host "[setup] indexar repo: omitido (-NonInteractive). A mano: vanta-cli --db `"$DbPath`" mcp-call --tool wiki_ingest --args '$indexArgs'"
} elseif (Confirm-YesNo "Indexar este repo al wiki (scan gitignore-aware; la primera vez puede tardar)?" $false) {
  $cli = Get-VantaCli
  if (-not $cli) {
    Write-Host '[setup] AVISO: vanta-cli no encontrado (cargo build --bin vanta-cli); indexado omitido.' -ForegroundColor Yellow
  } else {
    # Prerrequisito medido (FIND-120): `wiki_ingest` exige un wiki YA creado y
    # hoy no hay superficie de producto que lo cree (ni tool MCP, ni subcomando
    # CLI, ni SDK: solo `WikiStore::create` desde Rust). Sin este probe la
    # oferta fallaria con 'wiki not found' y pareceria un bug del wizard.
    $scopeArgs = @{ namespace = 'repo'; slug = (Get-RepoWikiSlug $repoRoot) } | ConvertTo-Json -Compress
    $probe = (& $cli --db $DbPath mcp-call --tool wiki_list --args $scopeArgs 2>&1) -join "`n"
    $probeCode = $LASTEXITCODE
    if ($probeCode -ne 0) {
      if ($probe -match 'wiki not found') {
        Write-Host "[setup] AVISO: el wiki repo/$(Get-RepoWikiSlug $repoRoot) no existe; el indexado necesita uno creado." -ForegroundColor Yellow
        Write-Host '[setup] Falta la superficie de creacion (delta FIND-120); cuando exista, el comando es el de abajo.'
      } else {
        Write-Host "[setup] AVISO: no pude consultar el wiki (exit $probeCode); indexado omitido." -ForegroundColor Yellow
      }
      Write-Host "[setup] Indexar a mano: vanta-cli --db `"$DbPath`" mcp-call --tool wiki_ingest --args '$indexArgs'"
    } else {
      Write-Host "[setup] wiki_ingest $indexArgs"
      $out = (& $cli --db $DbPath mcp-call --tool wiki_ingest --args $indexArgs 2>&1) -join "`n"
      $code = $LASTEXITCODE
      if ($code -eq 0 -and $out -match '"run_id"\s*:\s*"([^"]+)"') {
        $runId = $Matches[1]
        Write-Host "[setup] wiki_ingest lanzado (run_id=$runId, estado pending)."
        Write-Host "[setup] Sigue: vanta-cli --db `"$DbPath`" mcp-call --tool wiki_ingest_status --args '{`"run_id`":`"$runId`"}'"
        Write-Host '[setup] Sin LLM configurado el build completa en modo degradado (paginas nuevas verbatim, sin merge).'
      } else {
        Write-Host "[setup] AVISO: wiki_ingest no devolvio run_id (exit $code)." -ForegroundColor Yellow
        if ($out) { Write-Host $out }
      }
    }
  }
} else { Write-Host '[setup] indexado omitido (re-ejecuta interactivo para agregarlo).' }

# --- S2: proxy (modulo) + TOML minima + guia + resumen (FIND-104, SPEC Q4; DX-12) ---
if ($proxyOn) {
  Write-Host '[setup] Proxy vanta-proxy: proceso extra :8096 que captura turnos a proxy-turns (curaduria a hilos via inbox, nunca auto-promote). Apagado facil: no arranques el proxy o Ctrl+C.'
  Write-Host '[setup] Proxy estado: frozen (Lab) — binario no publicado hasta 1.0.0 (README); TOML listo para cuando lo compiles del repo.'
  $proxyToml = Join-Path $DbPath 'vanta-proxy.toml'
  if (-not (Test-Path $proxyToml)) {
    $proxyContent = @'
# vanta-proxy config minima (FIND-104 default-on). Start: vanta-proxy "<esta-ruta>"
# Stop: Ctrl+C (no arrancar = proxy off). Captura turnos a namespace proxy-turns;
# curalos a hilos con thread_send via inbox (nunca auto-promote, ver recall-policy §6).

[server]
host = "127.0.0.1"
port = 8096
rate_limit_per_minute = 60

[upstream]
url = "https://api.anthropic.com"
api_key = ""
forward_timeout_secs = 600
models = []
'@
    Write-TextIfChanged $proxyToml $proxyContent | Out-Null
    Write-Host "[setup] proxy TOML creada: $proxyToml"
  } else { Write-Host "[setup] proxy TOML existente (sin overwrite): $proxyToml" }
  Write-Host '[setup] PROXY base_url por cliente: http://127.0.0.1:8096 (OpenAI-compat: --base-url / baseURL / openai.api_base).'
  Write-Host '[setup] Curaduria: memory_list en proxy-turns (keys {ms}-{seq}) -> propuesta thread_send -> inbox aprueba/rechaza.'
} else { Write-Host '[setup] proxy OFF (modulo no seleccionado; un vanta-proxy.toml existente no se borra; re-ejecuta con proxy en -Modules para prenderlo).' }

# --- DX-12: server (subcomando del binario unificado; sin artefacto) ---
if ($serverOn) {
  Write-Host '[setup] server ON: incluido en vanta-cli (`vanta-cli server --http` o `--mcp`); no requiere instalacion extra.'
}

Write-Host ''
Write-Host '========== RESUMEN =========='
$providerLabel = $embeddingsOn ? $provider : 'off'
$modelLabel = $embeddingsOn ? $model.id : 'off'
Write-Host "[setup] modules=$moduleLabel | provider=$providerLabel model=$modelLabel db=$DbPath proxy=$(($proxyOn) ? 'ON :8096' : 'OFF')"
if ($mcpOn) {
  Write-Host "[setup] MCP bloques: $DbPath/mcp-opencode.json, mcp-claude.json, mcp-cursor.json (+ plantillas skills/vantadb-mcp/assets/install/)"
}
$nextProxy = ''
if ($proxyOn) { $nextProxy = " + (proxy ON) base_url http://127.0.0.1:8096 + arranca: vanta-proxy `"$DbPath/vanta-proxy.toml`"" }
Write-Host "[setup] Siguiente: apunta tu cliente al bloque MCP$nextProxy"
Write-Host '============================='

# --- S4: prueba viva final put->get->search (FIND-104) ---
function Invoke-LiveTest($Db) {
  $cli = Get-VantaCli
  if (-not $cli) { throw 'prueba viva: vanta-cli no encontrado (cargo build --bin vanta-cli).' }
  $ns = 'wizard/selftest'
  $key = 'hello'
  $payload = 'wizard live test memory'
  & $cli --db $Db put --namespace $ns --key $key --payload $payload | Out-Null
  if ($LASTEXITCODE -ne 0) { throw 'prueba viva: put fallo.' }
  $got = & $cli --db $Db get --namespace $ns --key $key
  if ($LASTEXITCODE -ne 0) { throw 'prueba viva: get fallo.' }
  if ("$got" -notmatch [regex]::Escape($payload)) { throw 'prueba viva: get no devuelve el payload.' }
  & $cli --db $Db search --namespace $ns --query 'live test' --limit 3 | Out-Null
  if ($LASTEXITCODE -ne 0) { throw 'prueba viva: search fallo.' }

  # Verifica el estado de embeddings reportado por `status --json` (fail-closed por defecto con strict_embeddings=true).
  $status = (& $cli --db $Db status --json) -join "`n"
  if ($LASTEXITCODE -eq 0 -and $status) {
    try {
      $emb = ($status | ConvertFrom-Json).embedding
      if ($emb -and $emb.fallback -eq $true) {
        Write-Host "[setup] AVISO: $($emb.notice)"
      } elseif ($emb -and $emb.fallback -eq $false) {
        Write-Host '[setup] embeddings locales activos (modelo + ORT OK).'
      }
    } catch {
      Write-Host "[setup] AVISO: no pude leer el estado de embeddings: $($_.Exception.Message)"
    }
  } else {
    Write-Host "[setup] AVISO: no pude leer estado de embeddings (status exit=$LASTEXITCODE)."
  }

  Write-Host '[setup] PRUEBA VIVA verde: put->get->search OK.'
}
if (-not $SkipLiveTest) { Invoke-LiveTest $DbPath }
else { Write-Host '[setup] prueba viva omitida (-SkipLiveTest).' }
