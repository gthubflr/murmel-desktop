# Hält Anzeige und Sitzung wach (kein Bildschirmschoner, kein Ausschalten der Anzeige), solange das
# Skript läuft. Für Oberflächentests, damit sich Windows nicht wegen Leerlauf sperrt.
# Beenden: Prozess beenden oder Strg+C. Es ändert keine Einstellungen von Windows.
param([int]$Minutes = 120)
Add-Type -Namespace Win -Name Power -MemberDefinition @"
[System.Runtime.InteropServices.DllImport("kernel32.dll")]
public static extern uint SetThreadExecutionState(uint esFlags);
"@
$ES_CONTINUOUS = 0x80000000
$ES_SYSTEM_REQUIRED = 0x00000001
$ES_DISPLAY_REQUIRED = 0x00000002
[void][Win.Power]::SetThreadExecutionState($ES_CONTINUOUS -bor $ES_SYSTEM_REQUIRED -bor $ES_DISPLAY_REQUIRED)
$end = (Get-Date).AddMinutes($Minutes)
while ((Get-Date) -lt $end) { Start-Sleep -Seconds 30 }
[void][Win.Power]::SetThreadExecutionState($ES_CONTINUOUS)
