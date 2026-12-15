# Murmel für Android

Murmel diktiert in jede App: ein schwebender Knopf startet und beendet die Aufnahme, der Text wird in das Eingabefeld mit Fokus eingefügt. Dazu kommen Sprachbefehle (Apps öffnen, Musik, Timer, Wecker, Lichter und Steckdosen schalten, Text bearbeiten, scrollen, suchen) und eine verschlüsselte Sicherung der Einstellungen. Die Erkennung läuft auf dem Handy, es gibt keine Cloud. Netzwerk wird nur für den Download der Sprachmodelle und für Lichter und Steckdosen im eigenen WLAN benutzt.

Die Befehlsliste steht in der App unter Info und in [BEFEHLE.md](BEFEHLE.md).

## Installieren

1. APK installieren (`murmel.apk`; läuft sie nicht, die kompatible Variante `murmel-compat.apk`).
2. Die App führt durch die Einrichtung: Mikrofon, Anzeige über anderen Apps (für den Knopf), Bedienungshilfe (zum Einfügen des Textes und für Textbefehle und Scrollen), Benachrichtigungen. Bei Apps aus anderen Quellen nennt Android die Bedienungshilfe zuerst grau: In den App-Einstellungen oben rechts „Eingeschränkte Einstellungen zulassen“.
3. Ein Modell wählen und laden (Reiter Modelle).

Nach einem Update die Bedienungshilfe einmal aus- und wieder einschalten, damit neue Fähigkeiten (z. B. Wischgesten) aktiv werden.

## Grenzen

- Tastenkürzel und Tabs in anderen Apps gibt es auf Android nicht (Android erlaubt das nicht).
- Textbefehle wirken nur in Feldern, die Android der Bedienungshilfe zeigt. Passwortfelder lässt Murmel aus.

## Bauen

Voraussetzungen: Rust mit Ziel `aarch64-linux-android`, Android SDK und NDK, Bun, ein Java-JDK.

```bash
bun install
# Zuerst das Hilfsprogramm der Erkennung bauen und in die App legen:
cd src-tauri && cargo build --release --target aarch64-linux-android --bin murmel_worker
cp target/aarch64-linux-android/release/murmel_worker gen/android/app/src/main/jniLibs/arm64-v8a/libmurmel_worker.so
cd ..
# Dann die App (die Android-Einstellungen: Name, Kennung app.murmel, Version):
bun run tauri android build --apk --target aarch64 --config src-tauri/tauri.android.conf.json
```

Die APK muss mit einem eigenen Schlüssel ausgerichtet (`zipalign`) und signiert (`apksigner`) werden. Den Schlüssel gibt es nicht im Repository und gehört nie hinein. Updates über eine bestehende Installation gehen nur mit demselben Schlüssel.

Der Bau braucht die Linux-Umgebung (WSL), die Windows-Pakete in `node_modules` passen nicht. Die Tests für Textbefehle und Scrollen laufen gegen einen Emulator und benutzen die Selbsttest-Haken der App (`/data/local/tmp/murmel-selftest.json`).
