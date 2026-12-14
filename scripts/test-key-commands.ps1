# Prüft Tasten-, Scroll- und Suchbefehle gegen ein echtes Testfenster, das Tasten, Mausrad und
# getippten Text protokolliert. Braucht den Test-Build (scripts\build-windows.ps1 -Test).
# Aufruf: powershell -NoProfile -ExecutionPolicy Bypass -File scripts\test-key-commands.ps1
$ErrorActionPreference = "Stop"
$selftest = Join-Path $PSScriptRoot "selftest.ps1"
$env:MURMEL_DRY_RUN = "1"
$keyLog = Join-Path $env:TEMP "murmel-key-log.txt"
$keyText = Join-Path $env:TEMP "murmel-key-text.txt"
$keyScript = Join-Path $env:TEMP "murmel-keyfenster.ps1"

function Get-KeyWindow {
  Get-CimInstance Win32_Process -Filter "Name='powershell.exe'" |
    Where-Object { $_.CommandLine -like '*murmel-keyfenster.ps1*' -and $_.ProcessId -ne $PID }
}
function Stop-KeyWindow { Get-KeyWindow | ForEach-Object { Stop-Process -Id $_.ProcessId -Force -ErrorAction SilentlyContinue } }

# Fenster "MurmelTest" mit Textfeld: schreibt Tasten ("KEY:T C=1 S=0 A=0"), Mausrad ("WHEEL:-600") und den Text.
function Start-KeyWindow {
  Remove-Item $keyLog, $keyText -ErrorAction SilentlyContinue
  @'
Add-Type -AssemblyName System.Windows.Forms
Add-Type -AssemblyName System.Drawing
$log = Join-Path $env:TEMP "murmel-key-log.txt"
$textFile = Join-Path $env:TEMP "murmel-key-text.txt"
$f = New-Object System.Windows.Forms.Form
$f.Text = "MurmelTest"
$f.StartPosition = "Manual"
$f.Location = New-Object System.Drawing.Point(150, 150)
$f.Width = 500
$f.Height = 300
$f.KeyPreview = $true
$tb = New-Object System.Windows.Forms.TextBox
$tb.Multiline = $true
$tb.ScrollBars = "Vertical"
$tb.Dock = "Fill"
$tb.Text = ((1..200) -join "`r`n")
$f.Controls.Add($tb)
$f.Add_KeyDown({ param($s, $e)
  Add-Content -Path $log -Value ("KEY:{0} C={1} S={2} A={3}" -f $e.KeyCode, [int]$e.Control, [int]$e.Shift, [int]$e.Alt) -Encoding UTF8 })
$tb.Add_MouseWheel({ param($s, $e) Add-Content -Path $log -Value ("WHEEL:{0}" -f $e.Delta) -Encoding UTF8 })
$tb.Add_TextChanged({ [IO.File]::WriteAllText($textFile, $tb.Text, [Text.Encoding]::UTF8) })
$f.Add_Shown({
  $f.Activate()
  $tb.SelectionStart = 0
  $tb.SelectionLength = 0
  # Mauszeiger über das Fenster, damit das Mausrad hier ankommt.
  [System.Windows.Forms.Cursor]::Position = New-Object System.Drawing.Point(350, 300)
})
[System.Windows.Forms.Application]::Run($f)
'@ | Set-Content -Path $keyScript -Encoding UTF8
  Start-Process powershell -ArgumentList '-NoProfile', '-File', $keyScript | Out-Null
  Start-Sleep -Seconds 3
}

function Run-Case([string]$text, $extra = @{}) {
  $request = @{ command = $text; forced = $true; delay_ms = 10000 } + $extra
  $json = $request | ConvertTo-Json -Compress -Depth 5
  $out = & $selftest -Json $json -TimeoutSec 60 -AfterStart { Start-KeyWindow }
  Start-Sleep -Seconds 1
  $out
}

function Get-Log { if (Test-Path $keyLog) { Get-Content $keyLog -Encoding UTF8 } else { @() } }
function Get-Text { if (Test-Path $keyText) { Get-Content $keyText -Raw -Encoding UTF8 } else { "" } }
function Report([bool]$ok, [string]$name, $detail = $null) {
  if ($ok) { "PASS: $name" } else {
    "FAIL: $name"
    if ($detail) { $detail | Select-String "Befehl|ckmeldung|Fehler|nicht" | ForEach-Object { "  " + $_.Line.Substring(0, [Math]::Min(300, $_.Line.Length)) } }
    "  Protokoll: " + ((Get-Log) -join " | ")
  }
}

Stop-KeyWindow
try {
  $out = Run-Case "Strg Umschalt T"
  Report ((Get-Log) -contains "KEY:T C=1 S=1 A=0") "Strg Umschalt T sendet Strg+Umschalt+T" $out
  Stop-KeyWindow

  $out = Run-Case "Enter"
  Report ((Get-Log) -contains "KEY:Return C=0 S=0 A=0") "Enter sendet die Eingabetaste" $out
  Stop-KeyWindow

  $out = Run-Case "alles markieren"
  Report ((Get-Log) -contains "KEY:A C=1 S=0 A=0") "alles markieren sendet Strg+A" $out
  Stop-KeyWindow

  $out = Run-Case "nächster Tab"
  Report ((Get-Log) -contains "KEY:Tab C=1 S=0 A=0") "nächster Tab sendet Strg+Tab" $out
  Stop-KeyWindow

  $out = Run-Case "Tab drei"
  Report ((Get-Log) -contains "KEY:D3 C=1 S=0 A=0") "Tab drei sendet Strg+3" $out
  Stop-KeyWindow

  $out = Run-Case "drücke Equalizer" @{ key_links = @(@{ name = "Equalizer"; target = "Strg+E" }) }
  Report ((Get-Log) -contains "KEY:E C=1 S=0 A=0") "eigenes Tastenkürzel Equalizer sendet Strg+E" $out
  Stop-KeyWindow

  # Alt+F4 darf nie gesendet werden: das Fenster bleibt offen und bekommt kein F4.
  $out = Run-Case "Alt F4"
  $alive = [bool](Get-KeyWindow)
  Report ($alive -and -not ((Get-Log) -match "F4")) "Alt F4 wird nicht gesendet, das Fenster bleibt offen" $out
  Stop-KeyWindow

  $out = Run-Case "scrolle nach unten"
  Report ((Get-Log) -contains "WHEEL:-600") "scrolle nach unten dreht das Mausrad (fünf Rastungen runter)" $out
  Stop-KeyWindow

  $out = Run-Case "scrolle etwas nach oben"
  Report ((Get-Log) -contains "WHEEL:240") "scrolle etwas nach oben dreht das Mausrad (zwei Rastungen hoch)" $out
  Stop-KeyWindow

  $out = Run-Case "suche in powershell nach Äpfel und Birnen"
  $text = Get-Text
  $keys = Get-Log
  Report (($keys -contains "KEY:L C=1 S=0 A=0") -and ($keys -contains "KEY:Return C=0 S=0 A=0") -and $text.Contains("Äpfel und Birnen")) "Suche: Strg+L, Suchbegriff mit Umlaut getippt, Enter" $out
  Stop-KeyWindow
}
finally {
  Stop-KeyWindow
}
