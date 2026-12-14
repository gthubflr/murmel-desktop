# Prüft die Windows-Befehle gegen echte Fenster (eigenes Testfenster, Explorer). Ausgabe: PASS/FAIL je Fall.
# Aufruf: powershell -NoProfile -ExecutionPolicy Bypass -File scripts\test-window-commands.ps1
$ErrorActionPreference = "Stop"
$selftest = Join-Path $PSScriptRoot "selftest.ps1"
$env:MURMEL_DRY_RUN = "1"

Add-Type @"
using System;
using System.Runtime.InteropServices;
public static class Fg {
  [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
  [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
}
"@

function Get-ForegroundProcessName {
  $h = [Fg]::GetForegroundWindow()
  $procId = 0
  [void][Fg]::GetWindowThreadProcessId($h, [ref]$procId)
  (Get-Process -Id $procId -ErrorAction SilentlyContinue).ProcessName
}

# $prepare läuft, nachdem Murmel gestartet ist (Murmels eigenes Fenster liegt zunächst vorn).
function Run-Command([string]$text, [int]$delayMs = 3000, [bool]$forced = $true, [scriptblock]$prepare = $null) {
  $json = (@{ command = $text; forced = $forced; delay_ms = $delayMs } | ConvertTo-Json -Compress)
  if ($prepare) { $result = & $selftest -Json $json -TimeoutSec 60 -AfterStart $prepare }
  else { $result = & $selftest -Json $json -TimeoutSec 60 }
  if ($env:MURMEL_TEST_VERBOSE -eq "1") {
    $result | Select-String "Vordergrund|PostMessage|noch da|behandelt|ckmeldung" | ForEach-Object { Write-Host ("  > " + $_.Line.Substring(0, [Math]::Min(260, $_.Line.Length))) }
  }
  $result
}

# Ein eigenes Fenster mit festem Titel (eigener Prozess), damit der Test nicht von Notepad abhängt.
function Start-TestWindow {
  $file = Join-Path $env:TEMP "murmel-testfenster.ps1"
  @'
Add-Type -AssemblyName System.Windows.Forms
$f = New-Object System.Windows.Forms.Form
$f.Text = "Zebrafenster"
$f.Width = 400
$f.Height = 200
$f.ShowInTaskbar = $true
$f.Add_Shown({ $f.Activate() })
[System.Windows.Forms.Application]::Run($f)
'@ | Set-Content -Path $file -Encoding UTF8
  Start-Process powershell -ArgumentList '-NoProfile', '-File', $file | Out-Null
  Start-Sleep -Seconds 3
  if (-not (Get-TestWindow)) { "FAIL: Testfenster wurde nicht gestartet" }
}
function Get-TestWindow {
  Get-CimInstance Win32_Process -Filter "Name='powershell.exe'" |
    Where-Object { $_.CommandLine -like '*murmel-testfenster.ps1*' -and $_.ProcessId -ne $PID }
}
function Stop-TestWindow { Get-TestWindow | ForEach-Object { Stop-Process -Id $_.ProcessId -Force -ErrorAction SilentlyContinue } }

# Schließt nur die vom Test geöffneten Explorer-Fenster (Ordner C:\Windows), nie andere.
function Close-TestExplorer {
  $shell = New-Object -ComObject Shell.Application
  foreach ($w in @($shell.Windows())) {
    try { if ($w.LocationURL -eq "file:///C:/Windows") { $w.Quit() } } catch { }
  }
}
Close-TestExplorer

function Report([bool]$ok, [string]$name, $log = $null) {
  if ($ok) { "PASS: $name" } else {
    "FAIL: $name"
    # Bei Fehlern die Diagnosezeilen der App mit ausgeben.
    $log | Select-String "Fenster:|Vordergrund|PostMessage|noch da|Rückmeldung" | ForEach-Object { "  " + $_.Line.Substring(0, [Math]::Min(3000, $_.Line.Length)) }
  }
}

# 1. „schliesse Zebrafenster“ schließt das Testfenster im Vordergrund.
Stop-TestWindow
$out = Run-Command "schliesse Zebrafenster" 12000 $true { Start-TestWindow }
Start-Sleep -Seconds 2
$still = Get-TestWindow
Report (-not $still) "schliesse Zebrafenster schließt das Fenster" $out
Stop-TestWindow

# 2. „schliesse Firefox“ bei anderem Fenster im Vordergrund tut nichts.
$out = Run-Command "schliesse Firefox" 12000 $true { Start-TestWindow }
Start-Sleep -Seconds 1
$still = Get-TestWindow
Report ([bool]$still) "schliesse Firefox lässt das Fenster offen"

# 3. „wechsle zu Zebrafenster“ holt das Testfenster nach vorn, obwohl der Explorer oben liegt.
$out = Run-Command "wechsle zu Zebrafenster" 14000 $true { Start-TestWindow; Start-Process explorer.exe "C:\Windows"; Start-Sleep -Seconds 3 }
$after = (($out | Select-String "Fenster:") -ne $null)
Start-Sleep -Seconds 1
$after = Get-ForegroundProcessName
$before = "explorer"
Report ($after -eq "powershell") "wechsle zu Zebrafenster (vorher: $before, nachher: $after)" $out

# 3b. Mit Schlüsselwort (ohne Befehlsmodus): „Computer, wechsle zu Zebrafenster“ wechselt ebenfalls.
Stop-TestWindow
Close-TestExplorer
$out = Run-Command "Computer, wechsle zu Zebrafenster" 14000 $false { Start-TestWindow; Start-Process explorer.exe "C:\Windows"; Start-Sleep -Seconds 3 }
Start-Sleep -Seconds 1
$after = Get-ForegroundProcessName
Report ($after -eq "powershell") "Schlüsselwort Computer wechselt das Fenster (nachher: $after)" $out
Stop-TestWindow
Close-TestExplorer

# 3c. Normaler Satz ohne Schlüsselwort wird nicht als Befehl behandelt (landet im Diktat).
$out = Run-Command "Heute ist ein schoener Tag" 500 $false
Report ([bool]($out | Select-String "behandelt: false" -Quiet)) "normaler Satz bleibt Diktat" $out

# 3d. Schlüsselwort mit unbekanntem Rest bleibt Diktat (Review-Focus 1).
$out = Run-Command "Computer sind nuetzlich" 500 $false
Report ([bool]($out | Select-String "behandelt: false" -Quiet)) "Computer ohne Befehl bleibt Diktat" $out

# 4. Sperren und Herunterfahren-Dialog nur im Trockenlauf.
$out = Run-Command "Bildschirm sperren" 500
Report ([bool]($out | Select-String "Trockenlauf: Bildschirm sperren" -Quiet)) "Sperren (Trockenlauf)"
$out = Run-Command "Handy ausschalten" 500
Report ([bool]($out | Select-String "Trockenlauf: Herunterfahren-Dialog" -Quiet)) "Herunterfahren-Dialog (Trockenlauf)"

# 4b. Desktop-Synonyme sind Win+D (Trockenlauf), das Startmenü öffnet sich nur gemeldet.
foreach ($phrase in "gehe zum Desktop", "gehe zum Startbildschirm", "Desktop aufrufen", "zur Startseite") {
  $out = Run-Command $phrase 500
  Report ([bool]($out | Select-String "Trockenlauf: Desktop zeigen" -Quiet)) "$phrase zeigt den Desktop (Trockenlauf)" $out
}
$out = Run-Command "Startmenü" 500
Report ([bool]($out | Select-String "Trockenlauf: Startmen" -Quiet)) "Startmenü (Trockenlauf)" $out
$out = Run-Command "Suche im Startmenü nach Rechner" 500
Report ([bool]($out | Select-String "Trockenlauf: Startmen.+-Suche Rechner" -Quiet)) "Suche im Startmenü nach Rechner (Trockenlauf)" $out

# 5. Lautstärke leiser und wieder lauter: Rückmeldung ok.
$out = Run-Command "leiser" 500
Report ([bool]($out | Select-String "ckmeldung ok" -Quiet)) "leiser"
$out = Run-Command "lauter" 500
Report ([bool]($out | Select-String "ckmeldung ok" -Quiet)) "lauter"

# 6. Taskleiste/Desktop: Taschenlampe gibt es nicht.
$out = Run-Command "Taschenlampe an" 500
Report ([bool]($out | Select-String "ckmeldung fail" -Quiet)) "Taschenlampe nicht verfügbar"

Stop-TestWindow
Close-TestExplorer
