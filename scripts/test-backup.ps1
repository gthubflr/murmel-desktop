# Prüft die Sicherung der Einstellungen (verschlüsselt) und Modelldateien, ohne Dateidialog
# (MURMEL_TEST_FILE ersetzt ihn). Ausgabe: PASS/FAIL je Fall.
$ErrorActionPreference = "Stop"
$selftest = Join-Path $PSScriptRoot "selftest.ps1"
$env:MURMEL_MUTE = "1"
$file = Join-Path $env:TEMP "murmel-test-sicherung.murmelbackup"
$settingsFile = Join-Path $env:APPDATA "app.murmel.desktop.test\murmel-settings.json"
$models = Join-Path $env:APPDATA "app.murmel.desktop.test\models"

function Report([bool]$ok, [string]$name, $log = $null) {
  if ($ok) { "PASS: $name" } else {
    "FAIL: $name"
    $log | Select-String "selftest" | ForEach-Object { "  " + $_.Line.Substring(0, [Math]::Min(320, $_.Line.Length)) }
  }
}
function Has([object]$log, [string]$pattern) { [bool]($log | Select-String $pattern -Quiet) }

function Run([hashtable]$request) {
  $request["delay_ms"] = 1500
  $json = ($request | ConvertTo-Json -Compress -Depth 6)
  & $selftest -Json $json -TimeoutSec 120
}

$env:MURMEL_TEST_FILE = $file
Remove-Item $file, $settingsFile -ErrorAction SilentlyContinue

# 1. Export: Einstellungen mit Verknüpfung und Licht (nur für den Test im Speicher) in eine Datei.
$out = Run @{
  links = @(@{ name = "Arbeit"; target = "C:\Test\Arbeit.lnk" })
  shellys = @(@{ id = "shellyplus1-aabbccddeeff"; name = "EG Flur"; password = "geheimes-licht" })
  backup = @{ op = "export"; password = "mein-passwort" }
}
Report ((Has $out "Sicherung export: Ok") -and (Test-Path $file)) "Export schreibt die Datei" $out

# 2. Die Datei ist verschlüsselt: Kopf MURMEL1, kein Klartext.
$bytes = [IO.File]::ReadAllBytes($file)
$head = [Text.Encoding]::ASCII.GetString($bytes[0..6])
$text = [Text.Encoding]::UTF8.GetString($bytes)
Report (($head -eq "MURMEL1") -and ($text -notmatch "geheimes-licht") -and ($text -notmatch "EG Flur")) "Datei ist verschlüsselt (MURMEL1, kein Klartext)"

# 3. Import mit falschem Passwort scheitert, ohne etwas zu ändern.
$out = Run @{ backup = @{ op = "import"; password = "falsches-passwort" } }
Report ((Has $out "Falsches Passwort") -and -not (Test-Path $settingsFile)) "falsches Passwort wird abgelehnt" $out

# 4. Import mit richtigem Passwort übernimmt Verknüpfung und Licht.
$out = Run @{ backup = @{ op = "import"; password = "mein-passwort" } }
$saved = if (Test-Path $settingsFile) { Get-Content $settingsFile -Raw -Encoding UTF8 } else { "" }
Report ((Has $out "Sicherung import: Ok") -and ($saved -match "Arbeit") -and ($saved -match "shellyplus1-aabbccddeeff") -and ($saved -match "geheimes-licht")) "Import übernimmt Verknüpfung und Licht" $out

# 5. Beschädigte und fremde Dateien.
[IO.File]::WriteAllBytes($file, [byte[]](1..40))
$out = Run @{ backup = @{ op = "import"; password = "mein-passwort" } }
Report (Has $out "keine Murmel-Sicherung") "fremde Datei wird abgelehnt" $out
Set-Content -Path $file -Value "" -Encoding ASCII
$out = Run @{ backup = @{ op = "import"; password = "mein-passwort" } }
Report (Has $out "keine Murmel-Sicherung") "leere Datei wird abgelehnt" $out

# 6. Zu kurzes Passwort beim Export.
$out = Run @{ backup = @{ op = "export"; password = "kurz" } }
Report (Has $out "mindestens 6 Zeichen") "zu kurzes Passwort beim Export" $out

# 7. Modell sichern und wieder einlesen. Das Modell liegt im Hugging-Face-Cache (nicht im Ordner models).
$name = "canary-180m-flash-Q8_0.gguf"
$orig = Get-ChildItem (Join-Path $env:USERPROFILE ".cache\huggingface") -Recurse -Filter $name -ErrorAction SilentlyContinue | Select-Object -First 1
if ($orig) {
  $id = "handy-computer/canary-180m-flash-gguf/$name"
  # Die Kopie muss genauso heißen wie im Katalog, sonst gilt sie als unbekanntes Modell.
  $dir = Join-Path $env:TEMP "murmel-test-modell"
  New-Item -ItemType Directory -Force $dir | Out-Null
  $copy = Join-Path $dir $name
  Remove-Item $copy -ErrorAction SilentlyContinue
  $env:MURMEL_TEST_FILE = $copy
  $out = Run @{ backup = @{ op = "export_model"; model_id = $id } }
  # Der Cache-Eintrag ist eine Verknüpfung: Inhalt per Prüfsumme vergleichen.
  $same = (Test-Path $copy) -and ((Get-FileHash $copy).Hash -eq (Get-FileHash $orig.FullName).Hash)
  Report $same "Modell sichern kopiert die Datei (gleiche Prüfsumme, $([int]((Get-Item $copy).Length/1MB)) MB)" $out

  # Einlesen der unveränderten Kopie: Prüfsumme gegen den Katalog bestätigt, Datei im Modellordner.
  $target = Join-Path $models $name
  Remove-Item $target -ErrorAction SilentlyContinue
  $out = Run @{ backup = @{ op = "import_model" } }
  Report ((Test-Path $target) -and (Has $out "Pr.+fsumme best.+tigt")) "Modell einlesen bestätigt die Prüfsumme" $out
  Remove-Item $target -ErrorAction SilentlyContinue

  # Beschädigte Kopie: Prüfsumme stimmt nicht, nichts wird abgelegt.
  $fs = [IO.File]::Open($copy, "Open", "ReadWrite"); [void]$fs.Seek(1000, "Begin"); $fs.WriteByte(0x7F); $fs.Close()
  $out = Run @{ backup = @{ op = "import_model" } }
  Report ((Has $out "Pr.+fsumme stimmt nicht") -and -not (Test-Path $target) -and -not (Test-Path (Join-Path $models "murmel-import.tmp"))) "beschädigte Modelldatei wird verworfen" $out

  # Unbekannte Datei: wird mit Hinweis übernommen (keine Prüfsumme möglich).
  $own = Join-Path $env:TEMP "mein-eigenes-modell.gguf"
  [IO.File]::WriteAllBytes($own, [byte[]](1..200))
  $env:MURMEL_TEST_FILE = $own
  $out = Run @{ backup = @{ op = "import_model" } }
  $ownTarget = Join-Path $models "mein-eigenes-modell.gguf"
  Report ((Test-Path $ownTarget) -and (Has $out "nicht pr.+fbar")) "unbekanntes Modell wird mit Hinweis übernommen" $out
  Remove-Item $ownTarget, $own -ErrorAction SilentlyContinue

  # Keine Modelldatei: wird abgelehnt.
  $txt = Join-Path $env:TEMP "notizen.txt"
  Set-Content $txt "kein modell"
  $env:MURMEL_TEST_FILE = $txt
  $out = Run @{ backup = @{ op = "import_model" } }
  Report (Has $out "keine Modelldatei") "keine Modelldatei wird abgelehnt" $out
  Remove-Item $txt, $copy -ErrorAction SilentlyContinue
  Remove-Item $dir -Recurse -ErrorAction SilentlyContinue
} else {
  "SKIP: Canary-Modell nicht im Hugging-Face-Cache gefunden"
}

Remove-Item $file, $settingsFile -ErrorAction SilentlyContinue
Remove-Item Env:\MURMEL_TEST_FILE -ErrorAction SilentlyContinue
