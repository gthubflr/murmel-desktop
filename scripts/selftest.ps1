# Selbsttest ohne Mikrofon: schreibt die Anfrage, startet die App, wartet auf "fertig" im Protokoll.
# Beispiel: selftest.ps1 -Json '{"command":"Taschenlampe an","forced":true}'
param(
  [Parameter(Mandatory = $true)][string]$Json,
  [int]$TimeoutSec = 60,
  [string]$Exe = "",
  [scriptblock]$AfterStart = $null,
  [int]$AfterStartDelaySec = 6
)
$ErrorActionPreference = "Stop"
if (-not $Exe) { $Exe = Join-Path (Split-Path -Parent $PSScriptRoot) "src-tauri\target\release\handy.exe" }
$request = Join-Path $env:TEMP "murmel-selftest.json"
$log = Join-Path $env:TEMP "murmel-selftest.log"
Remove-Item $log -ErrorAction SilentlyContinue
[IO.File]::WriteAllText($request, $Json, (New-Object Text.UTF8Encoding($false)))

Get-Process handy -ErrorAction SilentlyContinue | Stop-Process -Force
$p = Start-Process -FilePath $Exe -ArgumentList "--start-hidden" -PassThru -WorkingDirectory (Split-Path -Parent $Exe)
try {
if ($AfterStart) { Start-Sleep -Seconds $AfterStartDelaySec; & $AfterStart }
$deadline = (Get-Date).AddSeconds($TimeoutSec)
$done = $false
while ((Get-Date) -lt $deadline -and -not $p.HasExited) {
  Start-Sleep -Milliseconds 500
  if ((Test-Path $log) -and (Select-String -Path $log -Pattern "selftest: fertig" -Quiet)) { $done = $true; break }
}
if (Test-Path $log) { Get-Content $log -Encoding UTF8 }
if (-not $done) { "selftest: TIMEOUT oder Prozess beendet (exit=" + $p.HasExited + ")" }

} finally {
  if (-not $p.HasExited) { Stop-Process -Id $p.Id -Force }
}
