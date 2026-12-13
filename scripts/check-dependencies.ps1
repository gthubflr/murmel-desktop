# Listet, welche DLLs die App-Dateien laden und ob sie ein Windows-Bestandteil oder mitgeliefert sind.
# Ergebnis: nur Systemabhängigkeiten ist gut; "FEHLT/FREMD" bedeutet, dass etwas nachinstalliert werden müsste.
param([string]$Dir = "")
$ErrorActionPreference = "Stop"
if (-not $Dir) { $Dir = Join-Path (Split-Path -Parent $PSScriptRoot) "src-tauri\target\release" }
$vsPath = & "${env:ProgramFiles(x86)}\Microsoft Visual Studio\Installer\vswhere.exe" -latest -products * -property installationPath
$dumpbin = Get-ChildItem "$vsPath\VC\Tools\MSVC" -Recurse -Filter dumpbin.exe | Where-Object { $_.FullName -like "*Hostx64*x64*" } | Select-Object -First 1
if (-not $dumpbin) { throw "dumpbin nicht gefunden" }

$local = @{}
Get-ChildItem $Dir -Filter *.dll | ForEach-Object { $local[$_.Name.ToLower()] = $true }
$files = @(Get-ChildItem "$Dir\*" -Include handy.exe, murmel*.exe, *.dll -File)
$report = @{}
foreach ($file in $files) {
  $out = & $dumpbin.FullName /dependents $file.FullName 2>&1
  $inList = $false
  foreach ($line in $out) {
    if ($line -match "Image has the following dependencies") { $inList = $true; continue }
    if ($line -match "Summary") { $inList = $false }
    if ($inList -and $line -match "^\s+(\S+\.dll)\s*$") {
      $name = $Matches[1].ToLower()
      if (-not $report.ContainsKey($name)) { $report[$name] = New-Object System.Collections.ArrayList }
      [void]$report[$name].Add($file.Name)
    }
  }
}
$system = @(); $shipped = @(); $problem = @()
foreach ($name in ($report.Keys | Sort-Object)) {
  if ($name -like "api-ms-win-*" -or $name -like "ext-ms-win-*") { $system += $name }
  elseif ($local.ContainsKey($name)) { $shipped += $name }
  elseif (Test-Path (Join-Path $env:WINDIR "System32\$name")) { $system += $name }
  else { $problem += "$name (von: $(($report[$name] | Select-Object -Unique) -join ', '))" }
}
"Windows-Systembibliotheken: $($system.Count)"
"Mitgelieferte DLLs im Ordner: $($shipped.Count) ($($shipped -join ', '))"
if ($problem.Count -eq 0) { "FEHLT/FREMD: keine" } else { "FEHLT/FREMD:"; $problem | ForEach-Object { "  $_" } }
$vc = $system + $shipped | Where-Object { $_ -match "vcruntime|msvcp|vcomp|ucrtbase" }
"VC-Laufzeit als Abhängigkeit: $(if ($vc) { $vc -join ', ' } else { 'keine' })"
