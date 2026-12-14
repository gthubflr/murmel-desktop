# Baut Murmel Desktop unter Windows (ohne Installer): src-tauri\target\release\handy.exe
# Aufruf: powershell -NoProfile -ExecutionPolicy Bypass -File scripts\build-windows.ps1 [-Debug] [-Test]   (-Test: mit Selbsttest-Haken fuer scripts\test-*.ps1; ohne -Test = Auslieferung)
param([switch]$Debug, [switch]$Test)
$ErrorActionPreference = "Stop"

# Frisch installierte Werkzeuge stehen nicht in der geerbten Umgebung (z. B. aus WSL): neu laden.
$machine = [Environment]::GetEnvironmentVariable("Path", "Machine")
$user = [Environment]::GetEnvironmentVariable("Path", "User")
$env:Path = "$machine;$user;$env:USERPROFILE\.cargo\bin"
foreach ($name in "VULKAN_SDK") {
  $value = [Environment]::GetEnvironmentVariable($name, "Machine")
  if (-not $value) { $value = [Environment]::GetEnvironmentVariable($name, "User") }
  if ($value) { Set-Item -Path "Env:$name" -Value $value }
}

Set-Location (Split-Path -Parent $PSScriptRoot)
bun install
if ($LASTEXITCODE -ne 0) { throw "bun install fehlgeschlagen" }
$mode = if ($Debug) { "--debug" } else { "" }
# Test-Build: eigene Kennung (und damit eigener Datenordner %APPDATA%\app.murmel.desktop.test und eigene
# Einzelinstanz), damit die Tests weder eine laufende Murmel-Instanz noch deren Daten berühren.
$features = if ($Test) { @("--features", "selftest", "--config", "src-tauri\tauri.test.conf.json") } else { @() }
if ($Test) {
  $testData = Join-Path $env:APPDATA "app.murmel.desktop.test"
  $realData = Join-Path $env:APPDATA "app.murmel.desktop"
  New-Item -ItemType Directory -Force $testData | Out-Null
  # Das Testprofil braucht die Handy-Grundeinstellungen (gewähltes Modell, Einrichtung erledigt).
  $store = Join-Path $testData "settings_store.json"
  if (-not (Test-Path $store) -and (Test-Path (Join-Path $realData "settings_store.json"))) {
    Copy-Item (Join-Path $realData "settings_store.json") $store
  }
}
bun run tauri build --no-bundle $mode @features
if ($LASTEXITCODE -ne 0) { throw "tauri build fehlgeschlagen" }

# Ohne Installer liegen die Ressourcen (Tray-Symbole, Töne, VAD-Modell) neben der Exe.
$mode_dir = if ($Debug) { "debug" } else { "release" }
$out = "src-tauri\target\$mode_dir"
if (Test-Path "$out\resources") { Remove-Item "$out\resources" -Recurse -Force }
Copy-Item "src-tauri\resources" "$out\resources" -Recurse
