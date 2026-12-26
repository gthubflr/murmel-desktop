# Übersetzung (Sprache und Text) – Entwurf

Stand: 2026-12-26. Gilt für die Windows-App (Desktop, Version 0.6.x) und die Android-App (0.14.x), ein gemeinsamer Quelltext.

## Absicht und Warum

Der Nutzer will mit Murmel übersetzen, ohne Cloud und ohne Konto: sprechen, der Text erscheint in einer wählbaren Zielsprache. Ein Gesprächsmodus ermöglicht zwei Personen mit verschiedenen Sprachen, abwechselnd zu sprechen, die Übersetzung wird als Text gezeigt und auf Wunsch vorgelesen. Auch eingefügter Text lässt sich übersetzen. Der Zielrechner ist ein schwaches Android-Handy (Doogee Blade 10 Energy, Android 15). Die Übersetzung hat ein eigenes Modell. Befehle und Diktat behalten ihre Modelle.

Messwerte des Nutzers (10 s Sprache, Zeit zur Erkennung): Canary 180M Flash 2,6 s, Cohere Transcribe 2 Nano 4,7 s, Canary 1B Flash 7,4 s. Canary 1B v2 wurde nicht gemessen und ist für den Start nicht vorgesehen.

## Ziele

1. Neuer Bereich „Übersetzung“: Windows als Eintrag in der Seitenleiste, Android als neuer Reiter.
2. **Eigenes Spracherkennungsmodell** nur für diesen Bereich (zunächst Canary 180M Flash, wechselbar).
3. **Eigener Textübersetzer** (offline) mit CTranslate2: macht beliebige Sprachpaare und Textübersetzung möglich.
4. Eingabe: sprechen (eigener Mikrofonknopf) oder Text einfügen. Ausgabe: Text in der Zielsprache.
5. Eingabe- und Zielsprache wählbar. Die Eingabesprache kann „automatisch“ sein, wenn das Erkennungsmodell Spracherkennung hat (z. B. Cohere Transcribe 2 Nano); sonst wählt der Nutzer sie.
6. **Gesprächsmodus:** zwei Sprachen A und B, je ein Knopf; Text der Übersetzung immer sichtbar; Vorlesen der Übersetzung als Schalter (Systemstimme).
7. Die neuen Einstellungen stehen in der verschlüsselten Sicherung.
8. Alle bisherigen Funktionen bleiben in Desktop und Android unverändert (Befehle, Diktat, Wecker, Lichter, Steckdosen, Sicherung usw.).
9. Vorbereitet für spätere Modellwechsel: Sprachen und gültige Paare kommen aus den Fähigkeiten des gewählten Modells, nicht aus festen Listen.

## Nicht-Ziele

- Streaming/Live-Übersetzung während des Sprechens.
- Sprechererkennung, eigene Wortlisten.
- Cloud-Dienste, Konten, Internetverbindung zum Übersetzen (nur der einmalige Modell-Download).
- Übersetzen anderer Apps (Bildschirm lesen) oder Einfügen der Übersetzung in andere Apps als Zwischenablage.
- Eigene Befehlsabläufe („Guten Morgen“) – anderes Vorhaben.

## Anti-Ziele (wäre ein Misserfolg, auch wenn es technisch läuft)

- Befehle oder Diktat funktionieren nach der Änderung schlechter oder gar nicht mehr (auch nur auf einer Plattform).
- Das Handy wird beim Übersetzen so überlastet, dass die App abstürzt (zwei große Modelle gleichzeitig im Speicher).
- Ein Build bricht, weil die neue native Bibliothek auf einer Plattform nicht baut.
- Persönliche Daten (Name, Konto, Pfade) landen im Quelltext oder in Veröffentlichungen.

## Randbedingungen

- Nur Windows x64 und Android arm64 (und das kompatible 32-Bit-APK) sind Ziele. Der Windows-Hauptcrate lässt sich lokal nicht kompilieren, nur in der Cloud (GitHub Actions).
- Neue Logik, die ohne Tauri testbar ist, gehört in `murmel-logic` (mit Tests zuerst).
- Texte in de und en, die anderen Sprachen über `scripts/add-locale-keys.py`; Befehlslisten und `BEFEHLE*.md` ergänzen, wo sich Sprachbefehle ändern.
- Veröffentlichung nur auf ausdrückliche Zustimmung des Nutzers; vor jedem Push auf persönliche Angaben prüfen.
- Lizenzhinweis: NLLB-200 ist CC-BY-NC 4.0 (nur nicht-kommerziell). Opus-MT ist CC-BY 4.0. Der Katalog nennt die Lizenz jedes Modells in der Oberfläche.

## Ansätze

Für den **Textübersetzer** (die Spracherkennung läuft weiter über `transcribe-cpp`):

1. **CTranslate2 über `ct2rs`** (gewählt): NLLB-200-distilled-600M (int8, rund 600 MB; ein Modell für rund 200 Sprachen, alle EU-Sprachen, beliebige Paare) und optional kleine Opus-MT-Modelle je Paar (rund 80 MB). Schnell auf Handy-CPU. Nachteil: schwerer nativer Build (C++/CMake; Windows mit MKL/oneDNN, Android mit NDK und `ruy`); nur in der Cloud prüfbar.
2. **Candle mit Opus-MT (Marian)**: reines Rust, einfacher Build, aber ein Modell je Sprachpaar (über Englisch als Zwischenschritt viele Modelle), nur f32, langsamer.
3. Ein LLM (llama.cpp): verworfen. Doppelte ggml-Symbole mit `transcribe-cpp`, hoher Speicherbedarf.

**Entscheidung des Nutzers:** Ansatz 1. Wegen des Build-Risikos beginnt die Arbeit mit einem **Probebau** (Phase 0). Schlägt er auf einer Plattform fehl, wird Ansatz 2 mit eingeschränkter Sprachabdeckung als Rückfall mit dem Nutzer besprochen.

## Entwurf

### Aufbau (zwei austauschbare Schritte)

```
Mikrofon -> [Erkennungsmodell: transcribe-cpp] -> Text in Sprache X
                |                                      |
                | (Modell mit eigener Übersetzung,     v
                |  Paar X->Y erlaubt)         [Textübersetzer: CTranslate2] -> Text in Sprache Y
                v
        Text in Sprache Y (direkt)
Eingefügter Text ---------------------------> [Textübersetzer] -> Text in Sprache Y
```

Wahl des Wegs je Anfrage (`murmel-logic`, getestet):
- Quelle == Ziel: nur erkennen (Diktat, keine Übersetzung).
- Das Erkennungsmodell lässt das Paar (Quelle, Ziel) laut `translation.pairs` zu: **direkt** übersetzen (ein Schritt, schnell).
- Sonst, wenn ein Textübersetzer installiert ist und beide Sprachen kann: **erkennen** (Quelle -> Quelle), dann **Text übersetzen**.
- Sonst: klare Meldung („Paar nicht möglich, bitte Textübersetzer installieren“), kein stilles Falsches.

### Modelle

- **Erkennungsmodell Übersetzung:** eine eigene Einstellung (`translate_stt_model`), unabhängig vom Modell für Befehle/Diktat. Auswahl aus den installierten Sprachmodellen (Katalog, `role: asr`). Voreinstellung: Canary 180M Flash.
- **Textübersetzer:** neuer, kleiner Katalog `translators.json` (Modell-ID, Name, Repository und Revision bei Hugging Face, Dateien mit Größe und SHA-256, Lizenz, Sprachen). Einträge: NLLB-200-distilled-600M (CTranslate2, int8) und Opus-MT-Paare nach Bedarf. Download wie bei den Sprachmodellen, mit Fortschritt, Prüfsumme und Löschen.
- Die Modellfähigkeiten (Sprachen, Paare, Spracherkennung vorhanden?) liest die Oberfläche aus dem Katalog, nicht aus festen Listen.

### Laden und Speicher (schwaches Handy)

- Immer nur **ein** großes Modell im Speicher. Beim Öffnen des Bereichs „Übersetzung“ (oder beim ersten Mikrofon-Druck dort) wird das Befehlsmodell entladen und das Übersetzungsmodell geladen. Beim Verlassen des Bereichs wird zurückgetauscht.
- Der Textübersetzer wird erst bei der ersten Übersetzung geladen und beim Verlassen freigegeben.
- Eine Einstellung „Modelle geladen lassen“ (aus) ist vorgesehen, aber erst nach Messung auf dem Handy relevant.
- Läuft gerade ein Befehl (Diktat/Befehlsaufnahme), startet die Übersetzung nicht; umgekehrt blockiert ein laufender Übersetzungsvorgang nicht die App.

### Oberfläche

**Windows (Seitenleiste „Übersetzung“) und Android (Reiter „Übersetzen“)**, gleiche Inhalte:
- Modellwahl: Erkennungsmodell und Textübersetzer (mit Größe, Lizenz, Herunterladen).
- Eingabesprache (mit „Automatisch“, wenn das Modell Spracherkennung hat) und Zielsprache, dazwischen ein Tausch-Knopf ⇄. Nur gültige Ziele werden angeboten; erlaubt ein Paar nur der Zwei-Schritt-Weg, steht „über Textübersetzer“.
- Eingabefeld (Text, auch einfügbar) mit eigenem **Mikrofonknopf** und Ausgabefeld (Übersetzung) mit „Kopieren“ und „Vorlesen“.
- **Gesprächsmodus:** zwei Sprachen A und B, zwei große Knöpfe („Deutsch“ / „Français“). Der Knopf von A nimmt A auf und zeigt B; der von B umgekehrt. Verlauf als Liste (Sprecher, Original, Übersetzung). Schalter „Übersetzung vorlesen“ (aus/an, Systemstimme der Zielsprache, soweit installiert).
- Die Aufnahme läuft nicht über den schwebenden Knopf oder das Tastenkürzel.

### Daten und Sicherung

Neue Felder in `MurmelSettings` (mit sicherer Voreinstellung, `#[serde(default)]`): `translate_stt_model`, `translate_text_model`, `translate_source` (inkl. „auto“), `translate_target`, `conv_lang_a`, `conv_lang_b`, `translate_speak`, `translate_keep_loaded`. Sie stehen in `Backup.murmel` und werden beim Import wie die anderen Felder behandelt (fehlt ein Feld in einer älteren Sicherung, bleibt der aktuelle Wert, siehe `missing_keys`). Die Modelldateien selbst sind nicht in der Sicherung.

### Phasen

0. **Probebau (Bedingung für alles Weitere):** CTranslate2 (`ct2rs`) hinter einem Cargo-Schalter `translate-text` in beiden Builds (Windows x64, Android arm64) kompilieren; ein Selbsttest übersetzt „Bonjour“ fr→de mit einem kleinen Opus-MT-Modell. Ergebnis und Zeiten auf dem Handy messen (Test-APK).
1. **Logik:** Wahl des Wegs, Paare, Sprachlisten, Gesprächsablauf in `murmel-logic` mit Tests.
2. **Textübersetzer und Modellverwaltung:** Katalog, Download, Laden/Entladen, Übersetzen (Rust).
3. **Erkennung/Übersetzung zusammenführen:** eigenes Modell pro Bereich, Speicherwechsel.
4. **Oberfläche:** Windows-Seitenleiste, Android-Reiter, Gesprächsmodus, Vorlesen.
5. **Sicherung, Texte (de/en + Sprachen), Befehlslisten/Doku, Tests, Version.**

Jede Phase endet mit grünen Tests und einem Cloud-Bau beider Plattformen. Der Schalter `translate-text` wird erst nach Phase 0 für die Release-Builds eingeschaltet.

### Tests

- `murmel-logic`: Wegwahl (direkt/Zwei-Schritt/nicht möglich), Sprachlisten und Paare aus Katalogdaten, Gesprächsablauf, Sicherungs-Felder.
- Selbsttest im Windows-Build und Emulator für Übersetzen mit kleinem Modell.
- Regression: die bestehenden 235 Tests bleiben grün; Befehle/Diktat/Lichter laufen unverändert (Cloud-Bau und, soweit möglich, Emulator).

## Bleibt dem Bauenden überlassen

- Auswahl der CTranslate2-Modellquellen (fertig umgewandelte Repos oder eigene Umwandlung), Quantisierung (int8) und Prüfsummen.
- Genaue Build-Einstellungen von `ct2rs` je Plattform (BLAS/ruy/MKL) und die Android-ABI.
- Sprachcodes zwischen Katalog (ISO 639-1) und NLLB (z. B. `fra_Latn`) abbilden.
- Wie der Sprachmodell-Worker und der Textübersetzer den Speicher teilen, Details der Entlade-Reihenfolge.
- Gestaltung im Rahmen der bestehenden Oberfläche; Vorlesen über die vorhandene Sprachausgabe (Windows `SpeechSynthesizer`, Android Systemstimme).

## Offene Risiken

- Der Android-Bau von CTranslate2 ist in der Anbindung nicht ausdrücklich beschrieben (für ARM-Linux ja). Phase 0 klärt das.
- Geschwindigkeit und Speicher auf dem Zielhandy sind geschätzt, nicht gemessen.
- NLLB-Lizenz (nicht-kommerziell): nur für private/nichtkommerzielle Nutzung; im Download-Dialog anzeigen.

## Festlegungen aus der Prüfung des Entwurfs (Annahmen des Entwurfsverfassers, bitte prüfen)

1. **Speicher:** Das Befehlsmodell wird beim Öffnen des Bereichs entladen. Erkennungsmodell (Canary 180M, rund 0,2 GB) und Textübersetzer (NLLB int8, rund 0,6 bis 1,2 GB) dürfen **gemeinsam** geladen bleiben, solange der Bereich offen ist, wenn der freie Arbeitsspeicher dafür reicht (Prüfung über Android-Speicherinfo bzw. Windows-Speicherstatus, Schwelle in Phase 0 an der Messung festlegen). Reicht er nicht, wird nach jeder Äußerung getauscht (langsamer, aber sicher). **Offen: RAM-Größe des Zielhandys.**
2. **Plattformweise verschieden:** Zulässig. Phase 1 und 2 definieren eine gemeinsame Schnittstelle `TextTranslator`. Klappt der Probebau nur auf einer Plattform, wird dort der Rückfall (Candle/kleineres Modell) bzw. „ohne Textübersetzer“ gewählt, mit dem Nutzer abgestimmt.
3. **Bauziele:** Die Builds sind arm64-v8a (normal und „kompatibel“, nur andere CPU-Optionen) und Windows x64. Ein 32-Bit-armv7-Bau existiert nicht. Kein Zusatzfall.
4. **„Automatisch“:** `transcribe-cpp` liefert die erkannte Sprache (`model_detected_language` in `managers/transcription.rs`). „Automatisch“ ist nur wählbar, wenn das Erkennungsmodell `languageDetection: true` hat (z. B. Cohere Transcribe 2 Nano). Bei Canary muss der Nutzer die Eingabesprache wählen.
5. **Wegwahl:** Direkt über das Erkennungsmodell, wenn es das Paar kann (schnell); sonst erkennen und Text übersetzen. Dazu eine Einstellung „Immer über den Textübersetzer“ (Voreinstellung aus), falls der Nutzer die bessere Qualität des Textübersetzers vorzieht.
6. **Vorlesen:** Die Sprachausgabe gibt es schon (Windows `SpeechSynthesizer` in `win/speech.rs`, Android Systemstimme, Einstellung `speech_voice`). Neu ist die Wahl der Stimme je **Zielsprache** und die Meldung, wenn für die Zielsprache keine Stimme installiert ist.
