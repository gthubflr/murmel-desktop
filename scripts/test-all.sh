#!/usr/bin/env bash
# Führt alle Prüfungen nacheinander aus und zählt PASS/FAIL. Läuft aus WSL; die App muss gebaut sein
# (scripts/build-windows.ps1). Der Windows-Desktop muss entsperrt sein (Fenstertests).
# Ausgabe: je Skript eine Zeile "<Name>: <bestanden>/<gesamt>" und am Ende eine Summe.
set -uo pipefail
HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
WINDIR="$(wslpath -w "$HERE")"
total_pass=0; total_fail=0

run_ps() { # $1 = Skriptname
  local out pass fail
  out=$(powershell.exe -NoProfile -ExecutionPolicy Bypass -File "$WINDIR\\$1" 2>&1 | tr -d '\r')
  pass=$(grep -ac '^PASS' <<<"$out"); fail=$(grep -ac '^FAIL' <<<"$out")
  echo "$1: $pass bestanden, $fail fehlgeschlagen"
  grep -a '^FAIL' <<<"$out" | sed 's/^/    /'
  total_pass=$((total_pass+pass)); total_fail=$((total_fail+fail))
}

# Rechner entsperrt halten, solange die Tests laufen.
powershell.exe -NoProfile -Command "Start-Process powershell -WindowStyle Hidden -ArgumentList '-NoProfile','-ExecutionPolicy','Bypass','-File','$WINDIR\\keep-awake.ps1','-Minutes','60'" >/dev/null 2>&1

for script in test-window-commands.ps1 test-launch-commands.ps1 test-feedback.ps1 test-key-commands.ps1 test-timers.ps1 test-backup.ps1; do
  run_ps "$script"
done

out=$(bash "$HERE/test-shelly.sh" 2>&1)
pass=$(grep -c '^PASS' <<<"$out"); fail=$(grep -c '^FAIL' <<<"$out")
echo "test-shelly.sh: $pass bestanden, $fail fehlgeschlagen"
grep '^FAIL' <<<"$out" | sed 's/^/    /'
total_pass=$((total_pass+pass)); total_fail=$((total_fail+fail))

out=$(bash "$HERE/test-kasa.sh" 2>&1)
pass=$(grep -c '^PASS' <<<"$out"); fail=$(grep -c '^FAIL' <<<"$out")
echo "test-kasa.sh: $pass bestanden, $fail fehlgeschlagen"
grep '^FAIL' <<<"$out" | sed 's/^/    /'
total_pass=$((total_pass+pass)); total_fail=$((total_fail+fail))

echo "Summe: $total_pass bestanden, $total_fail fehlgeschlagen"
[ "$total_fail" = 0 ]
