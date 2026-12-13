# Prüft die Windows-Befehle gegen echte Fenster (Notepad, Explorer). Ausgabe: PASS/FAIL je Fall.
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

function Run-Command([string]$text, [int]$delayMs = 3000, [bool]$forced = $true) {
  $json = (@{ command = $text; forced = $forced; delay_ms = $delayMs } | ConvertTo-Json -Compress)
  & $selftest -Json $json -TimeoutSec 60
}

function Report([bool]$ok, [string]$name) {
  if ($ok) { "PASS: $name" } else { "FAIL: $name" }
}

# 1. „schließe Editor“ schließt das Notepad im Vordergrund.
Get-Process notepad -ErrorAction SilentlyContinue | Stop-Process -Force
Start-Process notepad
Start-Sleep -Seconds 3
$out = Run-Command "schließe Editor" 3000
Start-Sleep -Seconds 2
$still = Get-Process notepad -ErrorAction SilentlyContinue
Report (-not $still) "schließe Editor beendet Notepad"
if ($still) { $still | Stop-Process -Force }

# 2. „schließe Firefox“ bei Notepad im Vordergrund tut nichts.
Start-Process notepad
Start-Sleep -Seconds 3
$out = Run-Command "schließe Firefox" 3000
Start-Sleep -Seconds 1
$still = Get-Process notepad -ErrorAction SilentlyContinue
Report ([bool]$still) "schließe Firefox lässt Notepad offen"

# 3. „wechsle zu Editor“ holt Notepad nach vorn, obwohl der Explorer oben liegt.
Start-Process explorer.exe "C:\Windows"
Start-Sleep -Seconds 3
$before = Get-ForegroundProcessName
$out = Run-Command "wechsle zu Editor" 3000
Start-Sleep -Seconds 1
$after = Get-ForegroundProcessName
Report ($after -like "*otepad*") "wechsle zu Editor (vorher: $before, nachher: $after)"

# 4. Sperren und Herunterfahren-Dialog nur im Trockenlauf.
$out = Run-Command "Bildschirm sperren" 500
Report ([bool]($out | Select-String "Trockenlauf: Bildschirm sperren" -Quiet)) "Sperren (Trockenlauf)"
$out = Run-Command "Handy ausschalten" 500
Report ([bool]($out | Select-String "Trockenlauf: Herunterfahren-Dialog" -Quiet)) "Herunterfahren-Dialog (Trockenlauf)"

# 5. Lautstärke leiser und wieder lauter: Rückmeldung ok.
$out = Run-Command "leiser" 500
Report ([bool]($out | Select-String "ckmeldung ok" -Quiet)) "leiser"
$out = Run-Command "lauter" 500
Report ([bool]($out | Select-String "ckmeldung ok" -Quiet)) "lauter"

# 6. Taskleiste/Desktop: Taschenlampe gibt es nicht.
$out = Run-Command "Taschenlampe an" 500
Report ([bool]($out | Select-String "ckmeldung fail" -Quiet)) "Taschenlampe nicht verfügbar"

Get-Process notepad -ErrorAction SilentlyContinue | Stop-Process -Force
Get-Process explorer -ErrorAction SilentlyContinue | Where-Object { $_.MainWindowTitle -eq "Windows" } | Out-Null
