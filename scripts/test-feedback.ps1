# Prüft die Rückmeldung ohne etwas abzuspielen (MURMEL_MUTE=1): Töne und Stimme werden erzeugt und
# protokolliert. Dazu ein Bildschirmausschnitt der Blase (nur unten mittig) nach $env:TEMP.
$ErrorActionPreference = "Stop"
$selftest = Join-Path $PSScriptRoot "selftest.ps1"
$env:MURMEL_MUTE = "1"

function Report([bool]$ok, [string]$name, $log = $null) {
  if ($ok) { "PASS: $name" } else {
    "FAIL: $name"
    $log | Select-String "selftest" | ForEach-Object { "  " + $_.Line.Substring(0, [Math]::Min(300, $_.Line.Length)) }
  }
}

function Run-Feedback([string]$kind, [string]$text, [string]$mode, [scriptblock]$after = $null, [int]$delay = 500) {
  $json = (@{ feedback = @{ kind = $kind; text = $text; mode = $mode }; delay_ms = $delay } | ConvertTo-Json -Compress -Depth 4)
  if ($after) { & $selftest -Json $json -TimeoutSec 60 -AfterStart $after } else { & $selftest -Json $json -TimeoutSec 60 }
}

# Töne: Größe = 44 Byte Kopf + 2 Byte je Wert (Längen wie in Chirps.kt).
$out = Run-Feedback "ok" "Home" "tones"
Report ([bool]($out | Select-String "Ton ok: 7494 Bytes WAV" -Quiet)) "Ton ok" $out
$out = Run-Feedback "repeat" "Bitte wiederholen" "tones"
Report ([bool]($out | Select-String "Ton repeat: 13712 Bytes WAV" -Quiet)) "Ton repeat" $out
$out = Run-Feedback "fail" "Das geht nicht" "tones"
Report ([bool]($out | Select-String "Ton fail: 18564 Bytes WAV" -Quiet)) "Ton fail" $out

# Aus: kein Ton.
$out = Run-Feedback "ok" "Home" "off"
Report (-not [bool]($out | Select-String "Ton ok" -Quiet)) "Modus aus: kein Ton" $out

# Stimme: es wird Sprache erzeugt (deutsche Stimme bevorzugt).
$out = Run-Feedback "info" "Nächster Wecker Mittwoch" "voice"
$line = ($out | Select-String "Stimme .+ sagt" | Select-Object -First 1)
$bytes = if ($line -and $line.Line -match "(\d+) Bytes") { [int]$Matches[1] } else { 0 }
Report ($bytes -gt 2000) "Stimme erzeugt Sprache ($bytes Bytes)" $out
Report ($line.Line -match "Katja|Hedda") "Standardstimme ist weiblich (Katja oder Hedda)" $out
if ($line) { "  " + ($line.Line -replace "sagt .*", "sagt ...") }

# Blase: Ausschnitt unten mittig, während sie sichtbar ist.
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
$shot = Join-Path $env:TEMP "murmel-bubble.png"
Remove-Item $shot -ErrorAction SilentlyContinue
$capture = {
  Start-Sleep -Seconds 3.5
  $b = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
  $w = 700; $h = 150
  $x = $b.X + [int](($b.Width - $w) / 2)
  $y = $b.Y + $b.Height - $h - 60
  $bmp = New-Object System.Drawing.Bitmap $w, $h
  $g = [System.Drawing.Graphics]::FromImage($bmp)
  $g.CopyFromScreen($x, $y, 0, 0, $bmp.Size)
  $bmp.Save($using:shot)
}
$shotPath = $shot
$out = Run-Feedback "ok" "Größe: Nächster Wecker – Übung äöüß" "off" ({
  Start-Sleep -Seconds 3.5
  $b = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
  $w = 700; $h = 150
  $x = $b.X + [int](($b.Width - $w) / 2)
  $y = $b.Y + $b.Height - $h - 60
  $bmp = New-Object System.Drawing.Bitmap $w, $h
  $g = [System.Drawing.Graphics]::FromImage($bmp)
  $g.CopyFromScreen($x, $y, 0, 0, $bmp.Size)
  $bmp.Save((Join-Path $env:TEMP "murmel-bubble.png"))
}) 9000
Report (Test-Path $shot) "Bildschirmausschnitt der Blase: $shot"
