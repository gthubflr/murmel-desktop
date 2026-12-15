# Murmel Desktop: Stand

Version 0.1.0, Windows 11. Alle Aufgaben des Plans sind umgesetzt und geprüft (Stand 2026-12-14).

## Prüfergebnisse

| Prüfung | Ergebnis |
|---|---|
| `murmel-logic` (Logik, auch unter Linux) | 122 Tests bestanden |
| Hauptcrate unter Windows (`cargo test --lib`) | 350 bestanden, 20 von Handy selbst ignoriert |
| Fensterbefehle (`test-window-commands.ps1`) | 11/11 |
| Programme, Verknüpfungen, URL (`test-launch-commands.ps1`) | 6/6 |
| Rückmeldung: Töne, Stimme, Blase (`test-feedback.ps1`) | 6/6 |
| Timer und Wecker (`test-timers.ps1`) | 12/12 |
| Sicherung und Modelle (`test-backup.ps1`) | 12/12 |
| Shelly gegen Mock-Gerät (`test-shelly.sh`) | 6/6 |
| Android-Quelltext kompiliert weiter (`cargo check aarch64-linux-android`) | ja |
| Übersetzungen (`check:translations`), Lint, Typen/Vite-Build | grün |

Gesamtlauf (Test-Build `build-windows.ps1 -Test`): `bash scripts/test-all.sh` → 53 bestanden, 0 fehlgeschlagen.
Das ausgelieferte Paket wird ohne Test-Haken gebaut (kein Selbsttest, keine `MURMEL_*`-Variablen). Logiktests: 131.

## Paket

`scripts\package-windows.ps1` baut `paket\Murmel-Desktop\` (36 Dateien, 89 MB) und `paket\Murmel-Desktop-0.1.0.zip` (31 MB).
Abhängigkeiten (`scripts\check-dependencies.ps1`): nur Windows-Systembibliotheken und die mitgelieferte VC-Laufzeit
(`vcruntime140.dll`, `vcruntime140_1.dll`, `msvcp140.dll`). WebView2 wird vorausgesetzt (in Windows 11 enthalten).
Kein PowerShell-Aufruf zur Laufzeit. Start aus einem frisch kopierten Ordner geprüft.

## Messung der Spracherkennung (Canary 180M Q8, 11 s Audio)

| Gerät | Lauf 1 | Lauf 2–4 |
|---|---|---|
| Prozessor | 0,56 s | 0,42 bis 0,50 s |
| Vulkan (Laptop-Grafikkarte) | 9,1 s (Start der Grafikkarten-Berechnung) | 0,26 bis 0,27 s |

Für dieses kleine Modell ist der Prozessor fast so schnell. Die Grafikkarte lohnt sich bei größeren Modellen.
Das Vulkan-Aufwärmen kostet einmalig rund 9 Sekunden bei der ersten Erkennung nach dem Programmstart.

## Nicht auf echten Geräten geprüft (nur der Nutzer kann das)

- Hören: Quittungstöne und Windows-Stimme (erzeugt und als Daten geprüft, nicht abgespielt)
- Echte Sprache über das Mikrofon, auch der Auto-Stopp nach Stille und das Befehls-Tastenkürzel mit Aufnahme
- Echte Shelly-Lichter schalten (nur Mock-Gerät; Windows löst die `.local`-Namen der echten Geräte auf)
- `Arbeit.lnk` (PowerToys Workspaces) starten (Mechanismus mit harmloser Verknüpfung geprüft)
- Taskmanager minimieren (nur per Logiktest, der Taskmanager braucht Administratorrechte)

## Bekannte Grenzen und Hinweise

- Fenster, die als Administrator laufen, kann Murmel nicht schließen oder nach vorn holen.
- Timer und Wecker laufen nur, solange Murmel läuft.
- `bun run check:color-fallbacks` ist rot: die Rückfallwerte für alte macOS-WebKit-Versionen passen nicht zur neuen Palette.
  Betrifft nur macOS, nicht Windows 11.
- `src/mobile` (Android-Oberfläche) ist von der i18n-Regel ausgenommen und läuft in der Desktop-App nicht.
- Das Testprofil `%APPDATA%\app.murmel.desktop` enthält ein ausgewähltes Modell (Canary 180M), damit die Tastenkürzel
  beim Testen aktiv waren.
