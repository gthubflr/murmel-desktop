#!/usr/bin/env bash
# Prüft die Kasa-Steuerung (HS100/HS110) gegen eine Mock-Steckdose (tools/mock_kasa.py) in WSL.
# Läuft aus WSL; die App läuft unter Windows und erreicht den Mock über localhost.
# Nie gegen echte Steckdosen: MURMEL_KASA_HOST lenkt alles auf den Mock.
set -uo pipefail
HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
WINDIR="$(wslpath -w "$HERE")"
PORT=19999
MAC="AA:BB:CC:DD:EE:FF"
pass=0; fail=0
# Der Mock läuft unter Windows (WSL leitet UDP nicht an Windows-localhost weiter) und nur auf Loopback.
WINTEMP="$(powershell.exe -NoProfile -Command '$env:TEMP' | tr -d '\r')"
LOG="$(wslpath "$WINTEMP")/murmel-mock-kasa.log"
LOGWIN="$WINTEMP\\murmel-mock-kasa.log"
MOCKWIN="$(wslpath -w "$HERE/../tools/mock_kasa.py")"

report() { if [ "$1" = ok ]; then echo "PASS: $2"; pass=$((pass+1)); else echo "FAIL: $2"; [ -n "${3:-}" ] && echo "  $3"; fail=$((fail+1)); fi; }

start_mock() {
  : > "$LOG"
  MOCK_PID=$(powershell.exe -NoProfile -Command "(Start-Process python -ArgumentList '$MOCKWIN',$PORT,'$LOGWIN','$MAC','Stehlampe' -WindowStyle Hidden -PassThru).Id" | tr -d '\r')
  sleep 2
}
stop_mock() { powershell.exe -NoProfile -Command "Stop-Process -Id $MOCK_PID -Force -ErrorAction SilentlyContinue" >/dev/null 2>&1; }

run() { # $1 = JSON-Anfrage
  powershell.exe -NoProfile -ExecutionPolicy Bypass -Command "\$env:MURMEL_KASA_HOST='127.0.0.1:$PORT'; \$env:MURMEL_MUTE='1'; & '$WINDIR\\selftest.ps1' -Json '$1' -TimeoutSec 60" 2>&1 | tr -d '\r'
}

# 1. Ohne IP: Murmel sucht das Gerät per UDP über die MAC-Adresse und schaltet es per TCP.
start_mock
out=$(run '{"command":"Ebene 10 Autorisation Stehlampe an","kasa_auth":"Ebene 10 Autorisation","forced":true,"delay_ms":2000,"kasas":[{"name":"Stehlampe","mac":"aa-bb-cc-dd-ee-ff"}]}')
if grep -aq "ckmeldung ok: Stehlampe an" <<<"$out" && grep -q "^udp sysinfo" "$LOG" && grep -q "^tcp relay 1" "$LOG"; then report ok "Stehlampe an: gefunden über MAC, geschaltet"; else report no "Stehlampe an: gefunden über MAC, geschaltet" "$(tail -3 "$LOG"; echo "$out" | grep -a selftest | tail -3)"; fi

# 2. Ausschalten.
out=$(run '{"command":"Ebene zehn Autorisation Stehlampe aus","kasa_auth":"Ebene 10 Autorisation","forced":true,"delay_ms":2000,"kasas":[{"name":"Stehlampe","mac":"AA:BB:CC:DD:EE:FF"}]}')
if grep -aq "ckmeldung ok: Stehlampe aus" <<<"$out" && grep -q "^tcp relay 0" "$LOG"; then report ok "Stehlampe aus"; else report no "Stehlampe aus" "$(tail -3 "$LOG")"; fi

# 3. Mit fester IP: keine Suche nötig.
: > "$LOG"
out=$(run '{"command":"Ebene 10 Autorisation Stehlampe an","kasa_auth":"Ebene 10 Autorisation","forced":true,"delay_ms":2000,"kasas":[{"name":"Stehlampe","mac":"AA:BB:CC:DD:EE:FF","ip":"127.0.0.1"}]}')
if grep -aq "ckmeldung ok: Stehlampe an" <<<"$out" && grep -q "^tcp relay 1" "$LOG" && ! grep -q "^udp" "$LOG"; then report ok "feste IP: ohne Suche geschaltet"; else report no "feste IP: ohne Suche geschaltet" "$(cat "$LOG")"; fi

# 4. „alle Lichter aus“ trifft auch Steckdosen.
out=$(run '{"command":"Ebene 10 Autorisation alle Lichter aus","kasa_auth":"Ebene 10 Autorisation","forced":true,"delay_ms":2000,"kasas":[{"name":"Stehlampe","mac":"AA:BB:CC:DD:EE:FF","ip":"127.0.0.1"}]}')
if grep -aq "ckmeldung ok: Stehlampe aus" <<<"$out" && grep -q "^tcp relay 0" "$LOG"; then report ok "alle Lichter aus schaltet die Steckdose"; else report no "alle Lichter aus schaltet die Steckdose" "$(tail -2 "$LOG")"; fi

# 5. Fremde MAC-Adresse: nicht gefunden, rote Meldung.
out=$(run '{"command":"Ebene 10 Autorisation Stehlampe an","kasa_auth":"Ebene 10 Autorisation","forced":true,"delay_ms":2000,"kasas":[{"name":"Stehlampe","mac":"11:22:33:44:55:66"}]}')
if grep -aq "ckmeldung fail: Stehlampe nicht erreichbar" <<<"$out"; then report ok "fremde MAC: nicht erreichbar gemeldet"; else report no "fremde MAC: nicht erreichbar gemeldet" "$(echo "$out" | grep -a selftest | tail -3)"; fi
stop_mock

# 6. Keine Steckdose läuft (feste IP, nichts hört zu).
out=$(run '{"command":"Ebene 10 Autorisation Stehlampe an","kasa_auth":"Ebene 10 Autorisation","forced":true,"delay_ms":2000,"kasas":[{"name":"Stehlampe","mac":"AA:BB:CC:DD:EE:FF","ip":"127.0.0.1"}]}')
if grep -aq "ckmeldung fail: Stehlampe nicht erreichbar" <<<"$out"; then report ok "Gerät aus: nicht erreichbar gemeldet"; else report no "Gerät aus: nicht erreichbar gemeldet" "$(echo "$out" | grep -a selftest | tail -3)"; fi

# 7. Ohne Autorisierungswort im Satz schaltet Murmel die Steckdose nicht.
start_mock
out=$(run '{"command":"Stehlampe an","forced":true,"delay_ms":2000,"kasa_auth":"Ebene 10 Autorisation","kasas":[{"name":"Stehlampe","mac":"AA:BB:CC:DD:EE:FF","ip":"127.0.0.1"}]}')
if grep -aq "ckmeldung fail: Steckdose braucht das Autorisierungswort" <<<"$out" && ! grep -q "relay" "$LOG"; then report ok "ohne Autorisierungswort: nicht geschaltet"; else report no "ohne Autorisierungswort: nicht geschaltet" "$(cat "$LOG"; echo "$out" | grep -a selftest | tail -3)"; fi

# 8. Falsche Zahl im Autorisierungswort: nicht geschaltet.
out=$(run '{"command":"Ebene 9 Autorisation Stehlampe an","forced":true,"delay_ms":2000,"kasa_auth":"Ebene 10 Autorisation","kasas":[{"name":"Stehlampe","mac":"AA:BB:CC:DD:EE:FF","ip":"127.0.0.1"}]}')
if ! grep -q "relay" "$LOG"; then report ok "falsches Autorisierungswort: nicht geschaltet"; else report no "falsches Autorisierungswort: nicht geschaltet" "$(cat "$LOG")"; fi

# 9. „alle Lichter aus“ ohne Autorisierungswort lässt die Steckdose in Ruhe.
out=$(run '{"command":"alle Lichter aus","forced":true,"delay_ms":2000,"kasa_auth":"Ebene 10 Autorisation","kasas":[{"name":"Stehlampe","mac":"AA:BB:CC:DD:EE:FF","ip":"127.0.0.1"}]}')
if ! grep -q "relay" "$LOG"; then report ok "alle Lichter aus ohne Wort: Steckdose bleibt unberührt"; else report no "alle Lichter aus ohne Wort: Steckdose bleibt unberührt" "$(cat "$LOG")"; fi

# 10. Ohne eingestelltes Wort lässt sich nie eine Steckdose schalten, auch nicht mit dem Satz.
out=$(run '{"command":"Ebene 10 Autorisation Stehlampe an","forced":true,"delay_ms":2000,"kasas":[{"name":"Stehlampe","mac":"AA:BB:CC:DD:EE:FF","ip":"127.0.0.1"}]}')
if ! grep -q "relay" "$LOG"; then report ok "kein Wort eingestellt: nie geschaltet"; else report no "kein Wort eingestellt: nie geschaltet" "$(cat "$LOG")"; fi
stop_mock

echo "Summe: $pass bestanden, $fail fehlgeschlagen"
[ "$fail" = 0 ]
