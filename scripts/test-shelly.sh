#!/usr/bin/env bash
# Prüft die Shelly-Steuerung gegen einen Mock-Shelly (tools/mock_shelly.py) in WSL.
# Läuft aus WSL; die App läuft unter Windows und erreicht den Mock über localhost.
set -uo pipefail
HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
WINDIR="$(wslpath -w "$HERE")"
LOG=/tmp/murmel-mock-shelly.log
PORT=18080
pass=0; fail=0

report() { if [ "$1" = ok ]; then echo "PASS: $2"; pass=$((pass+1)); else echo "FAIL: $2"; shift; shift; [ -n "${3:-}" ] && echo "  $3"; fail=$((fail+1)); fi; }

start_mock() { # $1 = Passwort (optional)
  pkill -f "mock_shelly.py $PORT" 2>/dev/null || true
  : > "$LOG"
  python3 "$HERE/../tools/mock_shelly.py" "$PORT" "$LOG" "${1:-}" &
  MOCK_PID=$!
  sleep 1
}

stop_mock() { kill "$MOCK_PID" 2>/dev/null || true; }

run() { # $1 = JSON-Anfrage
  powershell.exe -NoProfile -ExecutionPolicy Bypass -Command "\$env:MURMEL_SHELLY_HOST='127.0.0.1:$PORT'; \$env:MURMEL_MUTE='1'; & '$WINDIR\\selftest.ps1' -Json '$1' -TimeoutSec 60" 2>&1 | tr -d '\r'
}

DEV='{"id":"shellyplus1-aabbccddeeff","name":"EG Flur","password":"%s"}'

# 1. Ohne Passwort.
start_mock ""
out=$(run '{"command":"Flur an","forced":true,"delay_ms":2000,"shellys":[{"id":"shellyplus1-aabbccddeeff","name":"EG Flur"}]}')
if grep -aq "ckmeldung ok: EG Flur an" <<<"$out" && grep -q "^200 /rpc/Switch.Set?id=0&on=true auth=nein" "$LOG"; then report ok "Flur an ohne Passwort"; else report no "Flur an ohne Passwort" "$(echo "$out" | grep -a 'selftest' | tail -3)"; fi
stop_mock

# 2. Mit Passwort (Digest).
start_mock "geheim"
out=$(run '{"command":"Flur aus","forced":true,"delay_ms":2000,"shellys":[{"id":"shellyplus1-aabbccddeeff","name":"EG Flur","password":"geheim"}]}')
if grep -aq "ckmeldung ok: EG Flur aus" <<<"$out" && grep -q "^401 /rpc" "$LOG" && grep -q "^200 /rpc/Switch.Set?id=0&on=false auth=ja" "$LOG"; then report ok "Flur aus mit Passwort (Digest)"; else report no "Flur aus mit Passwort (Digest)" "$(cat "$LOG" | tail -3)"; fi

# 3. Falsches Passwort.
out=$(run '{"command":"Flur an","forced":true,"delay_ms":2000,"shellys":[{"id":"shellyplus1-aabbccddeeff","name":"EG Flur","password":"falsch"}]}')
if grep -aq "ckmeldung fail: EG Flur nicht erreichbar" <<<"$out"; then report ok "falsches Passwort meldet Fehler"; else report no "falsches Passwort meldet Fehler" "$(echo "$out" | grep -a 'ckmeldung' | tail -2)"; fi
stop_mock

# 4. Unbekanntes Licht und mehrere Treffer.
start_mock ""
out=$(run '{"command":"Garten an","forced":true,"delay_ms":2000,"shellys":[{"id":"a1","name":"EG Flur"}]}')
if grep -aq "ckmeldung fail: Welches Licht? (geh" <<<"$out"; then report ok "unbekanntes Licht fragt nach"; else report no "unbekanntes Licht fragt nach" "$(echo "$out" | grep -a 'ckmeldung' | tail -2)"; fi
: > "$LOG"
out=$(run '{"command":"Kellerlicht aus","forced":true,"delay_ms":2000,"shellys":[{"id":"k1","name":"Keller vorn"},{"id":"k2","name":"Keller hinten"},{"id":"f1","name":"EG Flur"}]}')
n=$(grep -c "^200 /rpc/Switch.Set?id=0&on=false" "$LOG")
if [ "$n" = 2 ] && grep -aq "ckmeldung ok: 2 Lichter aus" <<<"$out"; then report ok "Kellerlicht aus schaltet beide Kellerlichter"; else report no "Kellerlicht aus schaltet beide Kellerlichter" "Anfragen: $n; $(echo "$out" | grep -a 'ckmeldung' | tail -1)"; fi
stop_mock

# 5. Nicht erreichbar (nichts hört zu).
out=$(run '{"command":"Flur an","forced":true,"delay_ms":2000,"shellys":[{"id":"shellyplus1-aabbccddeeff","name":"EG Flur"}]}')
if grep -aq "ckmeldung fail: EG Flur nicht erreichbar" <<<"$out"; then report ok "nicht erreichbares Gerät"; else report no "nicht erreichbares Gerät" "$(echo "$out" | grep -a 'ckmeldung' | tail -2)"; fi

echo "Ergebnis: $pass bestanden, $fail fehlgeschlagen"
[ "$fail" = 0 ]
