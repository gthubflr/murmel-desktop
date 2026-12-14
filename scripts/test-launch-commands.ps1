# Prüft „öffne …“: Startmenü-App, eigene Verknüpfung, Einstellungsseite, Webadresse (Trockenlauf).
# Ausgabe: PASS/FAIL je Fall. Es werden nur harmlose Programme gestartet (Rechner, Einstellungen).
$ErrorActionPreference = "Stop"
$selftest = Join-Path $PSScriptRoot "selftest.ps1"
$env:MURMEL_DRY_RUN = "1"

function Report([bool]$ok, [string]$name, $log = $null) {
  if ($ok) { "PASS: $name" } else {
    "FAIL: $name"
    $log | Select-String "Rückmeldung|Trockenlauf|behandelt" | ForEach-Object { "  " + $_.Line.Substring(0, [Math]::Min(300, $_.Line.Length)) }
  }
}

function Run-Command([string]$text, $links = @()) {
  $json = (@{ command = $text; forced = $true; delay_ms = 4000; links = $links } | ConvertTo-Json -Compress -Depth 4)
  & $selftest -Json $json -TimeoutSec 60
}

function Wait-Process-Named([string]$pattern, [int]$sec = 12) {
  $end = (Get-Date).AddSeconds($sec)
  while ((Get-Date) -lt $end) {
    $p = Get-Process -ErrorAction SilentlyContinue | Where-Object { $_.ProcessName -like $pattern }
    if ($p) { return $p }
    Start-Sleep -Milliseconds 500
  }
  return $null
}

# 1. Startmenü-App: Rechner (englisch/deutsch je nach System: "Rechner" oder "Calculator").
Get-Process -ErrorAction SilentlyContinue | Where-Object { $_.ProcessName -like "Calculator*" -or $_.ProcessName -like "CalculatorApp*" } | Stop-Process -Force
$out = Run-Command "oeffne Rechner"
$p = Wait-Process-Named "Calculator*"
Report ([bool]$p) "oeffne Rechner startet den Rechner" $out
Get-Process -ErrorAction SilentlyContinue | Where-Object { $_.ProcessName -like "Calculator*" } | Stop-Process -Force

# 2. Eigene Verknüpfung: eine harmlose .lnk auf den Rechner.
$lnk = Join-Path $env:TEMP "Testlink.lnk"
$shell = New-Object -ComObject WScript.Shell
$sc = $shell.CreateShortcut($lnk)
$sc.TargetPath = "$env:WINDIR\System32\calc.exe"
$sc.Save()
$out = Run-Command "oeffne Testlink" @(@{ name = "Testlink"; target = $lnk })
$p = Wait-Process-Named "Calculator*"
Report ([bool]$p) "oeffne Testlink startet die Verknuepfung" $out
Get-Process -ErrorAction SilentlyContinue | Where-Object { $_.ProcessName -like "Calculator*" } | Stop-Process -Force
Remove-Item $lnk -ErrorAction SilentlyContinue

# 3. Einstellungsseite WLAN.
Get-Process SystemSettings -ErrorAction SilentlyContinue | Stop-Process -Force
$out = Run-Command "WLAN Einstellungen"
$p = Wait-Process-Named "SystemSettings"
Report ([bool]$p) "WLAN Einstellungen oeffnet die Einstellungen" $out
Get-Process SystemSettings -ErrorAction SilentlyContinue | Stop-Process -Force

# 3b. Bestimmte Einstellungsseite: "öffne Windows Update" meldet die Seite und startet die Einstellungen.
Get-Process SystemSettings -ErrorAction SilentlyContinue | Stop-Process -Force
$out = Run-Command "öffne Windows Update"
$p = Wait-Process-Named "SystemSettings"
Report (([bool]$p) -and [bool]($out | Select-String "ckmeldung ok: .ffne Windows Update" -Quiet)) "oeffne Windows Update oeffnet die Update-Seite" $out
Get-Process SystemSettings -ErrorAction SilentlyContinue | Stop-Process -Force

# 4. Webadresse im Standardbrowser (Trockenlauf, öffnet nichts).
$out = Run-Command "oeffne URL golem punkt de"
Report ([bool]($out | Select-String "Trockenlauf: .+ffne https://golem.de" -Quiet)) "oeffne URL golem punkt de (Trockenlauf)" $out

# 5. Webadresse in Firefox (Trockenlauf).
$out = Run-Command "oeffne URL www.golem.de in Firefox"
Report ([bool]($out | Select-String "Trockenlauf: .+ffne firefox https://www.golem.de" -Quiet)) "oeffne URL ... in Firefox (Trockenlauf)" $out

# 6. Unbekanntes Programm: rote Meldung.
$out = Run-Command "oeffne Tanzprogramm"
Report ([bool]($out | Select-String "ckmeldung fail" -Quiet)) "oeffne unbekanntes Programm meldet Fehler" $out
