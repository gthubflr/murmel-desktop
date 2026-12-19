# Murmel Desktop

Murmel Desktop ist die Windows-11-Version von Murmel, einem Fork von [Handy](https://github.com/cjpais/Handy) (Sprache zu Text, MIT-Lizenz). Alles, was das Desktop-Handy kann, bleibt erhalten. Dazu kommen die Funktionen der Android-App von Murmel: Sprachbefehle, Rückmeldung, Shelly-Lichter, verschlüsselte Sicherung und das Murmel-Design.

Alles läuft auf dem Rechner. Es gibt keine Cloud und keinen externen KI-Dienst. Netzwerk wird nur für den Download der Sprachmodelle benutzt (und für Shelly-Lichter im eigenen WLAN, wenn du sie einrichtest).

*Dies ist ein privates Hobbyprojekt ohne Garantie, MIT-lizenziert (siehe unten).*

**Ein Quelltext, zwei Apps:** Dieses Repository enthält Murmel Desktop (Windows 11) und Murmel für Android. Beide benutzen dieselbe Logik (`src-tauri/murmel-logic`). Die Android-App und ihr Bau stehen in [ANDROID.md](ANDROID.md). Der Quelltext liegt auch unter [gthubflr/murmel](https://github.com/gthubflr/murmel) (Android) und [gthubflr/murmel-desktop](https://github.com/gthubflr/murmel-desktop) (Desktop).

## Was neu ist gegenüber Handy

- **Sprachbefehle** (Einstellungen → Sprachbefehle, standardmäßig aus):
  Programme und eigene Verknüpfungen öffnen (auch `.lnk`-Dateien, z. B. PowerToys Workspaces), zwischen offenen Fenstern wechseln, Fenster schließen, Desktop zeigen, Sperren, Screenshot, Medien und Lautstärke, eigene Timer und Wecker, Webseiten öffnen, Windows-Einstellungsseiten öffnen, Shelly-Lichter schalten.
  Auslöser: das Schlüsselwort „Computer“ am Satzanfang (einstellbar) oder das Befehls-Tastenkürzel (Standard Strg+Alt+M). Bis zu drei Befehle in einem Satz mit „und“ oder „dann“. Die Befehlsliste steht in der App unter **Info** (mit Filter) und in [BEFEHLE-WINDOWS.md](BEFEHLE-WINDOWS.md).
- **Rückmeldung**: Blase unten mittig (grün = verstanden, gelb = bitte wiederholen, rot = nicht möglich), dazu wahlweise Quittungstöne oder Sprachausgabe mit den Windows-Stimmen.
- **Aufnahme endet nach einer Pause** (Einstellungen → Allgemein → Aufnahme).
- **Sicherung** (Einstellungen → Sicherung): alle Murmel-Einstellungen und das gewählte Modell in einer mit Passwort verschlüsselten Datei. Das Dateiformat ist dasselbe wie in der Android-App, die Dateien lassen sich also austauschen. Außerdem Modelldateien sichern und wieder einlesen (mit Prüfsumme).
- **Murmel-Design und Logo**, Auto-Update ist aus.

## Voraussetzungen

- Windows 11 (64 Bit). WebView2 ist enthalten.
- Keine Installation, keine Administratorrechte. Es gibt keine PowerShell-Abhängigkeit.
- Spracherkennung: Ein Modell wird beim ersten Start heruntergeladen. Mit einer passenden Grafikkarte kann die Erkennung über Vulkan laufen (Einstellungen → Modelle), sonst läuft sie auf dem Prozessor.

## Benutzen

1. `Murmel.exe` aus dem Ordner `Murmel-Desktop` starten. Alle Dateien im Ordner gehören zusammen.
2. Ein Modell wählen und herunterladen (der Assistent führt durch den ersten Start).
3. Diktieren wie bei Handy (Standard: Strg+Leertaste).
4. Sprachbefehle: Einstellungen → Sprachbefehle einschalten. Dann „Computer, öffne Rechner“ sagen oder Strg+Alt+M halten und „öffne Rechner“ sagen.

Log und Debug-Seite: Mit **Strg+Umschalt+D** blendest du die versteckte Seite „Debug“ ein oder aus. Dort stellst du das **Log-Level** ein. Der Standard ist „Debug“ (ausführlich). Mit „Error“ werden nur noch Fehler protokolliert. Das Log-Verzeichnis steht unter Info.

Grenzen, die sich aus Windows ergeben:
- Fenster, die als Administrator laufen (z. B. der Taskmanager), kann Murmel nicht schließen oder nach vorn holen. Der Taskmanager wird nur minimiert.
- Timer und Wecker laufen nur, solange Murmel läuft. Sie überstehen einen Neustart von Murmel, klingeln aber nicht, wenn Murmel nicht läuft.
- Die Windows-Uhr hat keine Schnittstelle, deshalb verwaltet Murmel Timer und Wecker selbst.

## Bauen

Voraussetzungen unter Windows: Rust (MSVC), Visual Studio Build Tools mit „Desktopentwicklung mit C++“, CMake, Bun, das Vulkan-SDK.

```powershell
scripts\build-windows.ps1        # baut die Auslieferung (src-tauri\target\release\handy.exe), ohne Test-Haken
scripts\build-windows.ps1 -Test  # Test-Build mit Selbsttest-Haken, nötig für scripts\test-all.sh
scripts\package-windows.ps1      # portables Paket und ZIP in paket\
```

Aus WSL lassen sich beide Skripte mit `powershell.exe -ExecutionPolicy Bypass -File …` starten.

## Automatisch bauen (GitHub Actions)

Der Workflow `.github/workflows/build.yml` baut das Windows-Paket (ZIP) und beide Android-APKs.
Starten: Reiter Actions → „Murmel bauen“ → Run workflow. Die Ergebnisse hängen dann als Artefakte am Lauf.
Ein Tag wie `v0.9.0` startet den Bau ebenfalls und legt zusätzlich ein Release mit ZIP, APKs und
`SHA256SUMS` an. Für installierbare APKs braucht das Repository die vier Secrets, die am Kopf der Datei stehen
(der Signierschlüssel gehört nie ins Repository). Ohne sie entstehen nur nicht signierte APKs.

## Prüfen

```bash
bash scripts/test-all.sh                       # alle Windows-Prüfungen (Test-Build nötig, Desktop entsperrt)
cd src-tauri/murmel-logic && cargo test        # reine Logik, läuft auch unter Linux (122 Tests)
powershell scripts\test-rust-windows.ps1       # Rust-Tests des Hauptcrates unter Windows
```

Die Prüfungen nutzen einen Selbsttest-Haken (`scripts/selftest.ps1`), der Befehle und Erkennung ohne Mikrofon auslöst. Ton, Stimme und echte Sprache über das Mikrofon prüft man von Hand.

## Aufbau

- `src-tauri/murmel-logic/`: reine, getestete Logik (Befehlsleser, Fenster- und Programmauswahl, Timer, Verschlüsselung, Satzauswahl)
- `src-tauri/src/win/`: Windows-Bausteine (Tasten, Fenster, Programme, Rückmeldung, Stimme)
- `src-tauri/src/voice_commands.rs`, `timers.rs`, `shelly.rs`, `backup.rs`: Ablauf der Befehle, Timer, Lichter, Sicherung
- `src/components/settings/commands`, `backup`: neue Einstellungsseiten
- Die Android-Teile des Forks (`src-tauri/gen/android`, `android_bridge.rs`) bleiben im Quelltext und kompilieren weiter.

## Lizenz und Dank

MIT-Lizenz, siehe [LICENSE](LICENSE). Murmel Desktop baut auf [Handy](https://github.com/cjpais/Handy) von CJ Pais auf. Die Handy-README steht in [README.handy.md](README.handy.md).
