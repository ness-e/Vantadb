<#
.SYNOPSIS
    Informe HTML de uso de disco: que carpetas ocupan mas espacio.

.DESCRIPTION
    Recorre cada raiz UNA sola vez, suma el tamano de los archivos por carpeta,
    propaga los totales a las carpetas padre y escribe un HTML con:
      - resumen por unidad
      - top 100 carpetas por tamano
      - arbol colapsable con barras proporcionales

    No sigue junctions ni symlinks (evita contar dos veces y bucles infinitos).

.PARAMETER Root
    Carpetas o unidades a escanear. Por defecto: todas las unidades fijas.

.PARAMETER Depth
    Niveles de arbol que se dibujan en el HTML. Default 4.

.PARAMETER TopN
    Maximo de subcarpetas mostradas por nivel. Default 12.

.PARAMETER MinShare
    Porcentaje minimo respecto al padre para que aparezca una subcarpeta. Default 1.

.PARAMETER OutFile
    Ruta del HTML. Default: Escritorio.

.PARAMETER Open
    Abre el HTML al terminar.

.PARAMETER SelfTest
    Verifica la logica de suma y rollup con un arbol temporal y sale.

.EXAMPLE
    powershell -ExecutionPolicy Bypass -File .\UsoDeDisco.ps1

.EXAMPLE
    powershell -ExecutionPolicy Bypass -File .\UsoDeDisco.ps1 -Root C:\Users\Eros -Depth 6 -Open
#>

[CmdletBinding()]
param(
    [string[]]$Root,
    [int]$Depth = 4,
    [int]$TopN = 12,
    [double]$MinShare = 1.0,
    [string]$OutFile,
    [switch]$Open,
    [switch]$SelfTest
)

# ---------------------------------------------------------------- utilidades

function Format-Size {
    param([int64]$Bytes)
    if ($Bytes -ge 1TB) { return ('{0:N2} TB' -f ($Bytes / 1TB)) }
    if ($Bytes -ge 1GB) { return ('{0:N2} GB' -f ($Bytes / 1GB)) }
    if ($Bytes -ge 1MB) { return ('{0:N1} MB' -f ($Bytes / 1MB)) }
    if ($Bytes -ge 1KB) { return ('{0:N0} KB' -f ($Bytes / 1KB)) }
    return ('{0} B' -f $Bytes)
}

function Format-Pct {
    param([double]$Value)
    if ($Value -ge 10) { return ('{0:N0}%' -f $Value) }
    if ($Value -ge 1) { return ('{0:N1}%' -f $Value) }
    return ('{0:N2}%' -f $Value)
}

function Enc {
    param([string]$Text)
    if ([string]::IsNullOrEmpty($Text)) { return '' }
    return [System.Net.WebUtility]::HtmlEncode($Text)
}

function Inv {
    param([double]$Value, [string]$Format = '0.#')
    return $Value.ToString($Format, [System.Globalization.CultureInfo]::InvariantCulture)
}

function Get-NormalizedRoot {
    param([string]$Path)
    $full = [System.IO.Path]::GetFullPath($Path)
    if ($full.Length -gt 3) { $full = $full.TrimEnd('\') }
    return $full
}

# ---------------------------------------------------------------- escaneo

function Get-UsageIndex {
    param([string[]]$Roots)

    $nodes = @{}
    $stack = New-Object 'System.Collections.Generic.Stack[string]'
    $fileCount = [int64]0
    $dirCount = 0
    $lastTick = [DateTime]::UtcNow

    foreach ($r in $Roots) {
        $full = Get-NormalizedRoot $r
        if ([System.IO.Directory]::Exists($full)) { $stack.Push($full) }
    }

    while ($stack.Count -gt 0) {
        $dir = $stack.Pop()
        if ($nodes.ContainsKey($dir)) { continue }

        $own = [int64]0
        try {
            foreach ($f in [System.IO.Directory]::EnumerateFiles($dir)) {
                try {
                    $own += ([System.IO.FileInfo]::new($f)).Length
                    $fileCount++
                } catch { }
            }
        } catch { }

        try {
            foreach ($d in [System.IO.Directory]::EnumerateDirectories($dir)) {
                try {
                    $attrs = [System.IO.File]::GetAttributes($d)
                    if (($attrs -band [System.IO.FileAttributes]::ReparsePoint) -ne 0) { continue }
                } catch { continue }
                $stack.Push($d)
            }
        } catch { }

        $leaf = [System.IO.Path]::GetFileName($dir)
        if ([string]::IsNullOrEmpty($leaf)) { $leaf = $dir }

        $nodes[$dir] = @{
            Path  = $dir
            Name  = $leaf
            Own   = $own
            Total = $own
        }
        $dirCount++

        if (([DateTime]::UtcNow - $lastTick).TotalSeconds -ge 2) {
            Write-Host ('  ... {0:N0} carpetas, {1:N0} archivos' -f $dirCount, $fileCount)
            $lastTick = [DateTime]::UtcNow
        }
    }

    # rollup: el peso propio de cada nodo sube por toda la cadena de padres
    foreach ($n in $nodes.Values) {
        $own = [int64]$n['Own']
        $path = $n['Path']
        $parent = [System.IO.Path]::GetDirectoryName($path)
        while ($parent -and $parent -ne $path -and $nodes.ContainsKey($parent)) {
            $p = $nodes[$parent]
            $p['Total'] = [int64]$p['Total'] + $own
            if ($parent.Length -le 3) { break }
            $parent = [System.IO.Path]::GetDirectoryName($parent)
        }
    }

    # hijos por padre (para dibujar el arbol)
    $childrenOf = @{}
    foreach ($n in $nodes.Values) {
        $parent = [System.IO.Path]::GetDirectoryName($n['Path'])
        if ($parent -and $parent -ne $n['Path'] -and $nodes.ContainsKey($parent)) {
            if (-not $childrenOf.ContainsKey($parent)) {
                $childrenOf[$parent] = New-Object System.Collections.ArrayList
            }
            [void]$childrenOf[$parent].Add($n)
        }
    }

    return [pscustomobject]@{
        Nodes      = $nodes
        ChildrenOf = $childrenOf
        FileCount  = $fileCount
        DirCount   = $dirCount
    }
}

# ---------------------------------------------------------------- render

function Render-Node {
    param($Node, [int]$Level, [double]$ParentTotal)

    $total = [double]$Node['Total']
    $name = Enc $Node['Name']
    $path = Enc $Node['Path']
    $size = Format-Size ([int64]$total)

    $pctParent = 0.0
    if ($ParentTotal -gt 0) { $pctParent = 100.0 * $total / $ParentTotal }
    $barW = Inv ([math]::Max(0.4, [math]::Min(100.0, $pctParent)))

    $row = '<span class="nm" title="{0}">{1}</span><span class="bar"><i style="width:{2}%"></i></span><span class="sz">{3}</span><span class="pc" title="porcentaje sobre la carpeta padre">{4}</span>' -f $path, $name, $barW, $size, (Format-Pct $pctParent)

    $kids = @()
    if ($Level -lt $Depth -and $script:childrenOf.ContainsKey($Node['Path'])) {
        $floor = $ParentTotal * ($MinShare / 100.0)
        $kids = @(
            $script:childrenOf[$Node['Path']] |
                Where-Object { [double]$_['Total'] -ge $floor -and [double]$_['Total'] -gt 0 } |
                Sort-Object { [double]$_['Total'] } -Descending |
                Select-Object -First $TopN
        )
    }

    if ($kids.Count -eq 0) {
        return '<div class="row"><span class="caret"></span>' + $row + '</div>'
    }

    $sb = New-Object System.Text.StringBuilder
    [void]$sb.Append('<details><summary><span class="caret">&#9656;</span>').Append($row).Append('</summary><div class="kids">')
    foreach ($k in $kids) {
        [void]$sb.Append((Render-Node -Node $k -Level ($Level + 1) -ParentTotal $total))
    }
    [void]$sb.Append('</div></details>')
    return $sb.ToString()
}

# ---------------------------------------------------------------- self test

if ($SelfTest) {
    $tmp = Join-Path ([System.IO.Path]::GetTempPath()) ('uso-disco-test-' + [guid]::NewGuid().ToString('N'))
    $deep = Join-Path $tmp 'a\nested'
    New-Item -ItemType Directory -Force -Path $deep | Out-Null
    New-Item -ItemType Directory -Force -Path (Join-Path $tmp 'b') | Out-Null
    [System.IO.File]::WriteAllBytes((Join-Path $tmp 'a\x.bin'), (New-Object byte[] 1024))
    [System.IO.File]::WriteAllBytes((Join-Path $deep 'y.bin'), (New-Object byte[] 2048))
    [System.IO.File]::WriteAllBytes((Join-Path $tmp 'b\z.bin'), (New-Object byte[] 4096))

    $key = Get-NormalizedRoot $tmp
    $data = Get-UsageIndex -Roots @($tmp)
    $fails = @()

    $checks = @(
        @{ Path = $key;                        Expected = 7168; Label = 'raiz' },
        @{ Path = (Join-Path $key 'a');        Expected = 3072; Label = 'a' },
        @{ Path = (Join-Path $key 'a\nested'); Expected = 2048; Label = 'a\nested' },
        @{ Path = (Join-Path $key 'b');        Expected = 4096; Label = 'b' }
    )
    foreach ($c in $checks) {
        $node = $data.Nodes[$c.Path]
        if ($null -eq $node) { $fails += ('{0}: nodo no encontrado' -f $c.Label); continue }
        $got = [int64]$node['Total']
        if ($got -ne $c.Expected) { $fails += ('{0}: {1} esperado {2}' -f $c.Label, $got, $c.Expected) }
    }
    if ((Format-Size 1024) -ne '1 KB') { $fails += ('Format-Size 1024 = {0}' -f (Format-Size 1024)) }

    Remove-Item -LiteralPath $tmp -Recurse -Force

    if ($fails.Count -gt 0) {
        Write-Host 'SELFTEST FALLIDO' -ForegroundColor Red
        $fails | ForEach-Object { Write-Host ('  ' + $_) }
        exit 1
    }
    Write-Host 'SELFTEST OK (suma por carpeta, rollup a padres, formato)' -ForegroundColor Green
    exit 0
}

# ---------------------------------------------------------------- raices

$driveInfo = @()
if (-not $Root -or $Root.Count -eq 0) {
    try {
        $fixed = @(Get-CimInstance -ClassName Win32_LogicalDisk -Filter 'DriveType=3' -ErrorAction Stop)
        if ($fixed.Count -gt 0) {
            $Root = @($fixed | ForEach-Object { $_.DeviceID + '\' })
            $driveInfo = $fixed
        }
    } catch { }
    if (-not $Root -or $Root.Count -eq 0) {
        $Root = @(Get-PSDrive -PSProvider FileSystem | Where-Object { $_.Root -match '^[A-Za-z]:\\$' } | ForEach-Object { $_.Root })
    }
}

if (-not $Root -or $Root.Count -eq 0) {
    Write-Host 'No encontre unidades para escanear. Usa -Root C:\' -ForegroundColor Red
    exit 1
}

if (-not $OutFile) {
    $desktop = [Environment]::GetFolderPath('Desktop')
    if (-not $desktop) { $desktop = $env:USERPROFILE }
    $OutFile = Join-Path $desktop ('UsoDeDisco-{0:yyyy-MM-dd-HHmm}.html' -f (Get-Date))
}
$OutFile = [System.IO.Path]::GetFullPath($OutFile)

# ---------------------------------------------------------------- scan

Write-Host ''
Write-Host ('Escaneando: {0}' -f ($Root -join ', '))
$sw = [System.Diagnostics.Stopwatch]::StartNew()
$data = Get-UsageIndex -Roots $Root
$sw.Stop()
Write-Host ('  listo en {0:N0}s: {1:N0} carpetas, {2:N0} archivos' -f $sw.Elapsed.TotalSeconds, $data.DirCount, $data.FileCount)

$all = @($data.Nodes.Values)

$treeRoots = @()
foreach ($n in $all) {
    $parent = [System.IO.Path]::GetDirectoryName($n['Path'])
    if (-not $parent -or -not $data.Nodes.ContainsKey($parent)) { $treeRoots += $n }
}
$treeRoots = @($treeRoots | Sort-Object { [double]$_['Total'] } -Descending)

$grandTotal = [int64]0
foreach ($r in $treeRoots) { $grandTotal += [int64]$r['Total'] }
$maxRoot = [int64]1
if ($treeRoots.Count -gt 0) { $maxRoot = [math]::Max(1, [int64]$treeRoots[0]['Total']) }

$script:childrenOf = $data.ChildrenOf

$top = @($all | Where-Object { [double]$_['Total'] -gt 0 } | Sort-Object { [double]$_['Total'] } -Descending | Select-Object -First 100)

# ---------------------------------------------------------------- html

$topRows = New-Object System.Text.StringBuilder
$i = 0
foreach ($n in $top) {
    $i++
    $pct = 0.0
    if ($grandTotal -gt 0) { $pct = 100.0 * [double]$n['Total'] / $grandTotal }
    [void]$topRows.Append(('<tr><td class="num dim">{0}</td><td class="path">{1}</td><td class="num">{2}</td><td class="num dim">{3}</td></tr>' -f $i, (Enc $n['Path']), (Format-Size ([int64]$n['Total'])), (Format-Pct $pct)))
}
if ($i -eq 0) { $topRows.Append('<tr><td colspan="4">Sin datos</td></tr>') | Out-Null }

$treeRows = New-Object System.Text.StringBuilder
foreach ($r in $treeRoots) {
    [void]$treeRows.Append((Render-Node -Node $r -Level 0 -ParentTotal $maxRoot))
}

$cards = New-Object System.Text.StringBuilder
foreach ($r in $treeRoots) {
    $path = $r['Path']
    $cap = $null
    foreach ($d in $driveInfo) {
        if (($d.DeviceID + '\') -eq $path) { $cap = $d; break }
    }
    $sub = 'sin datos de la unidad'
    if ($cap -and $cap.Size) {
        $sub = '{0} libres de {1}' -f (Format-Size ([int64]$cap.FreeSpace)), (Format-Size ([int64]$cap.Size))
    }
    [void]$cards.Append(('<div class="card"><div class="k">{0}</div><div class="v">{1}</div><div class="f">{2}</div></div>' -f (Enc $path), (Format-Size ([int64]$r['Total'])), (Enc $sub)))
}

$meta = '{0}  -  {1}  -  {2:N0} carpetas  -  {3:N0} archivos  -  {4}  -  {5:N0}s' -f (Get-Date).ToString('yyyy-MM-dd HH:mm'), ($Root -join ' + '), $data.DirCount, $data.FileCount, (Format-Size $grandTotal), $sw.Elapsed.TotalSeconds

$css = @'
:root{--bg:#fbfbfa;--fg:#1b1b1a;--dim:#75756e;--line:#e4e3de;--soft:#f2f1ed;--bar:#3b6ea5}
*{box-sizing:border-box}
body{margin:0;background:var(--bg);color:var(--fg);font:14px/1.55 ui-sans-serif,system-ui,"Segoe UI",Roboto,Arial,sans-serif}
.wrap{max-width:1100px;margin:0 auto;padding:34px 20px 70px}
h1{font-size:23px;margin:0 0 4px;letter-spacing:-.01em}
h2{font-size:12px;text-transform:uppercase;letter-spacing:.09em;color:var(--dim);margin:38px 0 12px;font-weight:600}
.meta{color:var(--dim);font-size:12.5px;margin:0}
.cards{display:grid;grid-template-columns:repeat(auto-fill,minmax(210px,1fr));gap:12px;margin-top:22px}
.card{border:1px solid var(--line);border-radius:10px;padding:12px 14px;background:#fff}
.card .k{font-size:12px;color:var(--dim)}
.card .v{font-size:19px;font-weight:650;font-variant-numeric:tabular-nums}
.card .f{font-size:11.5px;color:var(--dim)}
table{width:100%;border-collapse:collapse;font-size:13px;background:#fff;border:1px solid var(--line);border-radius:10px;overflow:hidden}
th,td{text-align:left;padding:7px 12px;border-bottom:1px solid var(--soft)}
tr:last-child td{border-bottom:none}
th{font-size:10.5px;text-transform:uppercase;letter-spacing:.07em;color:var(--dim);font-weight:600;background:#fcfcfb}
td.num{text-align:right;font-variant-numeric:tabular-nums;white-space:nowrap}
td.dim{color:var(--dim)}
td.path{font-family:ui-monospace,Consolas,monospace;font-size:11.5px;word-break:break-all}
.tree{border:1px solid var(--line);border-radius:10px;background:#fff;padding:4px 16px 12px}
details{padding:1px 0}
summary{list-style:none;cursor:pointer;display:flex;align-items:center;gap:10px;padding:6px 0;border-bottom:1px solid var(--soft)}
summary::-webkit-details-marker{display:none}
.summary::marker{content:''}
.row{display:flex;align-items:center;gap:10px;padding:6px 0;border-bottom:1px solid var(--soft)}
.caret{width:11px;color:var(--dim);font-size:10px;flex:none;transition:transform .15s ease}
details[open]>summary .caret{transform:rotate(90deg)}
.nm{flex:1 1 auto;min-width:0;overflow:hidden;text-overflow:ellipsis;white-space:nowrap}
.bar{flex:0 0 150px;height:6px;background:#eeede8;border-radius:99px;overflow:hidden}
.bar i{display:block;height:100%;background:var(--bar);border-radius:99px;opacity:.85}
.sz{flex:0 0 80px;text-align:right;font-variant-numeric:tabular-nums;font-size:12.5px}
.pc{flex:0 0 44px;text-align:right;color:var(--dim);font-size:11.5px;font-variant-numeric:tabular-nums}
.kids{padding-left:15px;border-left:1px solid var(--soft);margin-left:5px}
footer{margin-top:34px;color:var(--dim);font-size:12px;border-top:1px solid var(--line);padding-top:14px}
code{font-family:ui-monospace,Consolas,monospace;background:var(--soft);padding:1px 5px;border-radius:4px;font-size:11.5px}
@media (max-width:640px){.bar{display:none}.wrap{padding:20px 12px 50px}}
'@

$html = New-Object System.Collections.Generic.List[string]
$html.Add('<!doctype html>')
$html.Add('<html lang="es"><head><meta charset="utf-8">')
$html.Add('<meta name="viewport" content="width=device-width,initial-scale=1">')
$html.Add('<title>Uso de disco</title>')
$html.Add('<style>')
$html.Add($css)
$html.Add('</style></head><body><div class="wrap">')
$html.Add('<h1>Uso de disco</h1>')
$html.Add(('<p class="meta">{0}</p>' -f (Enc $meta)))
$html.Add('<div class="cards">' + $cards.ToString() + '</div>')
$html.Add('<h2>Top 100 carpetas</h2>')
$html.Add('<table><thead><tr><th>#</th><th>Carpeta</th><th class="num">Tama&ntilde;o</th><th class="num">%</th></tr></thead><tbody>')
$html.Add($topRows.ToString())
$html.Add('</tbody></table>')
$html.Add('<h2>Jerarqu&iacute;a</h2>')
$html.Add('<div class="tree">' + $treeRows.ToString() + '</div>')
$html.Add(('<footer>El escaneo mide todo el disco; el arbol solo dibuja {0} niveles. Para ver mas detalle vuelve a ejecutar con <code>-Depth 8</code>. Junction points y symlinks se omiten para no contar dos veces.</footer>' -f $Depth))
$html.Add('</div></body></html>')

$text = $html -join "`n"

try {
    $enc = New-Object System.Text.UTF8Encoding($false)
    [System.IO.File]::WriteAllText($OutFile, $text, $enc)
} catch {
    Write-Host ('No pude escribir {0}: {1}' -f $OutFile, $_.Exception.Message) -ForegroundColor Red
    exit 1
}

Write-Host ''
Write-Host ('HTML: {0}' -f $OutFile) -ForegroundColor Green

if ($Open) { Start-Process $OutFile }
