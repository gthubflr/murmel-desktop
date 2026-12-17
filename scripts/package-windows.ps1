# Baut das portable Paket: paket\Murmel-Desktop\ (Murmel.exe, DLLs, resources, VC-Laufzeit) und die ZIP-Datei.
# Voraussetzung: scripts\build-windows.ps1 ist gelaufen. Ohne Installer, ohne Registry.
param([string]$Version = "0.2.0")
$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $PSScriptRoot
$release = Join-Path $root "src-tauri\target\release"
$out = Join-Path $root "paket\Murmel-Desktop"
if (-not (Test-Path (Join-Path $release "handy.exe"))) { throw "Erst scripts\build-windows.ps1 ausführen" }

Remove-Item $out -Recurse -Force -ErrorAction SilentlyContinue
New-Item -ItemType Directory -Force $out | Out-Null
Copy-Item (Join-Path $release "handy.exe") (Join-Path $out "Murmel.exe")
Get-ChildItem $release -Filter *.dll -File | Copy-Item -Destination $out

# Mit zwischengespeichertem Bau (CI) liegen die Spracherkennungs-DLLs nicht im Hauptordner, sondern nur
# im Ausgabeordner des Build-Skripts: dort holen. Ohne transcribe.dll startet Murmel nicht, dann lieber abbrechen.
if (-not (Test-Path (Join-Path $out "transcribe.dll"))) {
  Get-ChildItem (Join-Path $release "build") -Recurse -Filter *.dll -File -ErrorAction SilentlyContinue |
    Where-Object { $_.FullName -match "transcribe-cpp-sys" -and $_.FullName -match "[\\/]out[\\/]bin[\\/]" } |
    Copy-Item -Destination $out -Force
}
if (-not (Test-Path (Join-Path $out "transcribe.dll"))) { throw "transcribe.dll fehlt im Paket" }
if (-not (Test-Path (Join-Path $out "ggml.dll"))) { throw "ggml.dll fehlt im Paket" }
Copy-Item (Join-Path $root "src-tauri\resources") (Join-Path $out "resources") -Recurse

# VC++-Laufzeit app-lokal (wie Handy es vorsieht): sonst brauchen frische Windows-Installationen das Redistributable.
$vs = & "${env:ProgramFiles(x86)}\Microsoft Visual Studio\Installer\vswhere.exe" -latest -products * -property installationPath
$crt = Get-ChildItem "$vs\VC\Redist\MSVC" -Directory | Sort-Object Name -Descending |
  ForEach-Object { Get-ChildItem (Join-Path $_.FullName "x64") -Directory -Filter "Microsoft.VC*.CRT" -ErrorAction SilentlyContinue } |
  Select-Object -First 1
if (-not $crt) { throw "VC-Laufzeit (Redist) nicht gefunden" }
foreach ($name in "vcruntime140.dll", "vcruntime140_1.dll", "msvcp140.dll") {
  Copy-Item (Join-Path $crt.FullName $name) $out -Force
}

@"
Murmel Desktop $Version (Windows 11)

Start: Murmel.exe doppelklicken. Es ist keine Installation nötig. Murmel läuft im Infobereich der Taskleiste.
Alles in diesem Ordner gehört zusammen (DLLs und der Ordner resources). Ordner verschieben ist möglich.

Voraussetzung: WebView2 (in Windows 11 enthalten).
Spracherkennung: Modelle lädt Murmel beim ersten Start unter Modelle herunter.
Sprachbefehle: Einstellungen -> Sprachbefehle einschalten. Die Befehlsliste steht unter Info.
Daten und Einstellungen: %APPDATA%\app.murmel.desktop
"@ | Set-Content (Join-Path $out "LIESMICH.txt") -Encoding UTF8

$zip = Join-Path $root "paket\Murmel-Desktop-$Version.zip"
Remove-Item $zip -ErrorAction SilentlyContinue
Compress-Archive -Path $out -DestinationPath $zip
$files = (Get-ChildItem $out -Recurse -File | Measure-Object)
"Paket: $out ($($files.Count) Dateien, $([int]((Get-ChildItem $out -Recurse -File | Measure-Object Length -Sum).Sum / 1MB)) MB)"
"ZIP: $zip ($([int]((Get-Item $zip).Length / 1MB)) MB)"
