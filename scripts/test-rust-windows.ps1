# Führt Rust-Tests des Hauptcrates unter Windows aus (die sich unter Linux nicht bauen lassen).
# Beispiel: test-rust-windows.ps1 -Filter audio_toolkit::audio::sink
param([string]$Filter = "")
$ErrorActionPreference = "Stop"
$machine = [Environment]::GetEnvironmentVariable("Path", "Machine")
$user = [Environment]::GetEnvironmentVariable("Path", "User")
$env:Path = "$machine;$user;$env:USERPROFILE\.cargo\bin"
foreach ($name in "VULKAN_SDK") {
  $value = [Environment]::GetEnvironmentVariable($name, "Machine")
  if (-not $value) { $value = [Environment]::GetEnvironmentVariable($name, "User") }
  if ($value) { Set-Item -Path "Env:$name" -Value $value }
}
Set-Location (Join-Path (Split-Path -Parent $PSScriptRoot) "src-tauri")
cargo test --lib $Filter
if ($LASTEXITCODE -ne 0) { throw "cargo test fehlgeschlagen" }
