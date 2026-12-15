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
# Strg+A kennt ein mehrzeiliges WinForms-Textfeld nicht von selbst (Word, Browser schon).
$tb.Add_KeyDown({ param($s, $e) if ($e.Control -and $e.KeyCode -eq "A") { $tb.SelectAll(); $e.SuppressKeyPress = $true } })
# Tab verarbeitet WinForms vor KeyDown: nur über PreviewKeyDown zu sehen.
$tb.Add_PreviewKeyDown({ param($s, $e)
  if ($e.KeyCode -eq "Tab" -and -not $e.Control) {
    Add-Content -Path $log -Value ("KEY:Tab C=0 S={0} A=0" -f [int]$e.Shift) -Encoding UTF8
  } })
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
function Get-Text { if (Test-Path $keyText) { [string](Get-Content $keyText -Raw -Encoding UTF8) } else { "" } }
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

  $out = Run-Case "Text löschen"
  $keys = Get-Log
  $left = "" + (Get-Text)
  Report (($keys -contains "KEY:A C=1 S=0 A=0") -and ($keys -contains "KEY:Delete C=0 S=0 A=0") -and ($left.Trim().Length -eq 0)) "Text löschen leert das Textfeld (Strg+A, Entf)" $out
  Stop-KeyWindow

  $out = Run-Case "Entf"
  Report ((Get-Log) -contains "KEY:Delete C=0 S=0 A=0") "Entf sendet die Entf-Taste" $out
  Stop-KeyWindow

  $out = Run-Case "Backspace"
  Report ((Get-Log) -contains "KEY:Back C=0 S=0 A=0") "Backspace sendet die Rücktaste" $out
  Stop-KeyWindow

  $out = Run-Case "Wort löschen"
  Report ((Get-Log) -contains "KEY:Back C=1 S=0 A=0") "Wort löschen sendet Strg+Rücktaste" $out
  Stop-KeyWindow

  $out = Run-Case "die letzten zwei Wörter löschen"
  $backs = @(Get-Log | Where-Object { $_ -eq "KEY:Back C=1 S=0 A=0" }).Count
  Report ($backs -eq 2) "die letzten zwei Wörter löschen sendet zweimal Strg+Rücktaste" $out
  Stop-KeyWindow

  $out = Run-Case "Cursor ans Ende"
  Report ((Get-Log) -contains "KEY:End C=1 S=0 A=0") "Cursor ans Ende sendet Strg+Ende" $out
  Stop-KeyWindow

  $out = Run-Case "Cursor an den Anfang"
  Report ((Get-Log) -contains "KEY:Home C=1 S=0 A=0") "Cursor an den Anfang sendet Strg+Pos1" $out
  Stop-KeyWindow

  $out = Run-Case "Cursor drei Zeichen nach links"
  $lefts = @(Get-Log | Where-Object { $_ -eq "KEY:Left C=0 S=0 A=0" }).Count
  Report ($lefts -eq 3) "Cursor drei Zeichen nach links sendet dreimal Pfeil links" $out
  Stop-KeyWindow

  $out = Run-Case "lösche Zeile"
  $keys = @(Get-Log)
  Report (($keys -contains "KEY:Home C=0 S=0 A=0") -and ($keys -contains "KEY:Down C=0 S=1 A=0") -and ($keys -contains "KEY:Delete C=0 S=0 A=0")) "lösche Zeile sendet Pos1, Umschalt+Runter, Entf" $out
  Stop-KeyWindow

  $out = Run-Case "lösche die nächsten zwei Wörter"
  $dels = @(Get-Log | Where-Object { $_ -eq "KEY:Delete C=1 S=0 A=0" }).Count
  Report ($dels -eq 2) "lösche die nächsten zwei Wörter sendet zweimal Strg+Entf" $out
  Stop-KeyWindow

  $out = Run-Case "nächstes Feld"
  Report ((Get-Log) -contains "KEY:Tab C=0 S=0 A=0") "nächstes Feld sendet Tab" $out
  Stop-KeyWindow

  $out = Run-Case "vorheriges Feld"
  Report ((Get-Log) -contains "KEY:Tab C=0 S=1 A=0") "vorheriges Feld sendet Umschalt+Tab" $out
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

  # Die Autovervollständigung wird vor Enter mit Entf entfernt.
  $out = Run-Case "suche in powershell nach Shelly"
  $keys = @(Get-Log)
  $iDel = [array]::IndexOf($keys, "KEY:Delete C=0 S=0 A=0")
  $iEnter = [array]::IndexOf($keys, "KEY:Return C=0 S=0 A=0")
  Report ((Get-Text).StartsWith("Shelly") -and ($iDel -ge 0) -and ($iEnter -gt $iDel)) "Suche: genau Shelly getippt, Entf (Autovervollständigung) vor Enter" $out
  Stop-KeyWindow
}
finally {
  Stop-KeyWindow
}
