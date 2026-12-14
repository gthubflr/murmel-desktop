# Prüft eigene Timer und Wecker: Ablauf, Pausieren/Fortsetzen/Löschen, Speichern über einen
# Neustart, Wochentag, beschädigte Datei. Ausgabe: PASS/FAIL je Fall. Nichts wird abgespielt.
$ErrorActionPreference = "Stop"
$selftest = Join-Path $PSScriptRoot "selftest.ps1"
$env:MURMEL_MUTE = "1"
$file = Join-Path $env:APPDATA "app.murmel.desktop.test\timers.json"

function Report([bool]$ok, [string]$name, $log = $null) {
  if ($ok) { "PASS: $name" } else {
    "FAIL: $name"
    $log | Select-String "selftest" | ForEach-Object { "  " + $_.Line.Substring(0, [Math]::Min(300, $_.Line.Length)) }
  }
}

function Run-Command([string]$text, [int]$wait = 0) {
  # Klingeln kurz einstellen: 2 Töne im Abstand von 1 s.
  $json = (@{ command = $text; forced = $true; delay_ms = 2500; wait_ms = $wait; ring = @{ repeats = 2; gap_secs = 1 } } | ConvertTo-Json -Compress)
  & $selftest -Json $json -TimeoutSec 90
}

function Has([object]$log, [string]$pattern) { [bool]($log | Select-String $pattern -Quiet) }

Remove-Item $file -ErrorAction SilentlyContinue

# 1. Ein Timer läuft ab und klingelt.
$out = Run-Command "Timer 3 Sekunden" 12000
Report (Has $out "Klingeln: Timer abgelaufen") "Timer 3 Sekunden klingelt" $out
# Das Klingeln endet von selbst nach der eingestellten Zahl (hier 2), es ist keine Endlosschleife.
$rings = @($out | Select-String "Klingeln \d+/2").Count
Report (($rings -eq 2) -and (Has $out "Klingeln 2/2") -and -not (Has $out "Klingeln 3/")) "Klingeln endet von selbst nach 2 Wiederholungen" $out
$content = if (Test-Path $file) { Get-Content $file -Raw } else { "" }
Report ($content -notmatch '"kind":"timer"') "abgelaufener Timer ist aus der Datei" $out

# 2. Pausieren, Fortsetzen, Löschen in einem Satz.
$out = Run-Command "Timer 60 Sekunden und Timer pausieren und Timer fortsetzen und Timer löschen"
Report ((Has $out "Timer pausiert") -and (Has $out "Timer l.+ft weiter") -and (Has $out "Timer gel.+scht")) "Timer pausieren, fortsetzen, löschen" $out
$content = Get-Content $file -Raw
Report ($content -notmatch '"kind":"timer"') "nach dem Löschen ist kein Timer übrig" $out

# 3. Alle Timer löschen.
$out = Run-Command "Timer 60 Sekunden und Timer 90 Sekunden und alle Timer löschen"
Report (Has $out "Alle Timer gel") "alle Timer löschen" $out

# 4. Ein Wecker überlebt den Neustart; „nächster Wecker“ nennt ihn.
$out = Run-Command "Wecker auf 23 Uhr 59"
Report (Has $out "ckmeldung ok: Wecker 23:59") "Wecker auf 23 Uhr 59 gestellt" $out
$out = Run-Command "Wann klingelt der nächste Wecker"
Report (Has $out "N.+chster Wecker: (Heute|Morgen), 23:59 Uhr") "nächster Wecker nach Neustart" $out
$out = Run-Command "Wecker löschen"
Report (Has $out "Wecker gel.+scht") "Wecker löschen" $out
$out = Run-Command "Wann klingelt der nächste Wecker"
Report (Has $out "Kein Wecker gestellt") "danach kein Wecker mehr" $out

# 4b. Alle Wecker löschen, und alle Timer und Wecker zusammen (das „und“ trennt hier nicht).
$out = Run-Command "Wecker auf 22 Uhr 10 und Wecker auf 22 Uhr 20"
$out = Run-Command "alle Wecker löschen"
Report (Has $out "Alle Wecker gel") "alle Wecker löschen" $out
$out = Run-Command "Wann klingelt der nächste Wecker"
Report (Has $out "Kein Wecker gestellt") "danach kein Wecker mehr" $out
$out = Run-Command "Timer 60 Sekunden und Wecker auf 21 Uhr 30"
$out = Run-Command "alle Timer und alle Wecker löschen"
Report (Has $out "Alle Timer und Wecker gel") "alle Timer und alle Wecker löschen" $out
$out = Run-Command "Weckerliste"
Report (Has $out "Keine Timer oder Wecker") "danach ist die Liste leer" $out

# 5. Wecker für einen Wochentag und die Liste.
$out = Run-Command "Wecker am Mittwoch um sieben Uhr"
$out = Run-Command "Weckerliste"
Report (Has $out "Wecker Mittwoch, 07:00 Uhr") "Wecker am Mittwoch, Weckerliste zeigt ihn" $out
$out = Run-Command "Wecker löschen"

# 6. Beschädigte Datei: kein Absturz, leere Liste.
Set-Content -Path $file -Value "{kaputt" -Encoding ASCII
$out = Run-Command "Weckerliste"
Report ((Has $out "Keine Timer oder Wecker") -and (Has $out "selftest: fertig")) "beschädigte Datei wird ignoriert" $out

# 7. Wecker ohne Treffer.
$out = Run-Command "Timer löschen"
Report (Has $out "ckmeldung fail: Kein Timer vorhanden") "Timer löschen ohne Timer meldet Fehler" $out

Remove-Item $file -ErrorAction SilentlyContinue
