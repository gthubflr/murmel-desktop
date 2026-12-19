# Kalender-Suche (Android und Desktop)

Stand: 2026-12-19. Entwurf zur Freigabe.

## Worum es geht und warum

Der Nutzer will per Sprache im Kalender suchen und das Ergebnis dort sehen, wo er seine Termine
ohnehin liest. Auf dem Handy sind das der Standardkalender und aCalendar, auf dem Rechner der
Kalender in Thunderbird (ein Netzkalender, vermutlich CalDAV). Heute kann Murmel auf Android nur
einen Termin vorbereiten ("Neuer Termin ...", dann "speichern" oder "abbrechen") und den Kalender
öffnen. Lesen oder Suchen gibt es nicht. Auf dem Desktop gibt es gar keine Kalender-Befehle.

Der Nutzer hat gesagt:

- "Suche im Kalender nach X" öffnet den Kalender und zeigt die Treffer **in der App**. Es wird
  nichts vorgelesen.
- "Öffne den Kalender und suche nach X und nenne mir die Ergebnisse" tut dasselbe und **liest die
  Ergebnisse zusätzlich vor**.
- Die Kalender-App ist der Standardkalender oder aCalendar (die Kalender-App aus den
  Einstellungen, wie bei "Neuer Termin").
- Auf dem Desktop soll Thunderbird der Kalender sein, mit allem, was Android schon kann
  (Kalender öffnen, Termin anlegen, suchen).
- In Thunderbird wird kein `.ics` importiert. Ein Termin entsteht **über den eingebauten Kalender**
  (Termin-Dialog von Thunderbird).

## Ziele

1. Android: `Suche im Kalender nach X` (und Varianten) zeigt die Treffer in der Kalender-App.
2. Android: mit "nenne mir die Ergebnisse" (oder "lies sie vor", "sag mir die Ergebnisse") werden die Treffer
   zusätzlich vorgelesen.
3. Desktop: dieselben Befehle auf Thunderbird: Kalender öffnen, Termin anlegen (mit
   "speichern" / "abbrechen" wie auf Android), im Kalender suchen und Treffer vorlesen.
4. Befehlslisten (`commandsHelp.ts`, `BEFEHLE.md`, `BEFEHLE-WINDOWS.md`) bleiben vollständig.

## Keine Ziele

- Termine ändern oder löschen.
- Zeiträume und Filter ("morgen", "diese Woche") in der ersten Fassung. Die Suche geht über
  Titel, Ort und Beschreibung in einem festen Zeitraum.
- Eigene Anmeldung an CalDAV oder Google. Murmel liest nur, was Android oder Thunderbird schon lokal
  haben.
- Linux und macOS.

## Was den Nutzer ärgern würde, auch wenn es technisch läuft

- Murmel schreibt etwas in den Kalender, das nicht ausdrücklich mit "speichern" bestätigt wurde.
- Kalenderinhalte verlassen das Gerät (kein Netz, keine Cloud-Sprachausgabe).
- Die Suche ändert still, welche Kalender-App Murmel für Termine nutzt.

## Randbedingungen

- Es gibt keinen Standard-Aufruf "suche im Kalender", den fremde Kalender-Apps verstehen.
- Android: Termine lesen geht nur mit der Berechtigung `READ_CALENDAR`. Der Nutzer erteilt sie in
  Murmel (wie "Anrufe und Kontakte"). Ohne sie sagt Murmel, was fehlt.
- aCalendar und der Standardkalender liegen beide in der gemeinsamen Kalenderdatenbank
  (`CalendarContract`). Das Vorlesen kann also unabhängig von der App aus der Datenbank kommen.
- Ob die Such-Taste einer Kalender-App sich per Bedienungshilfe finden lässt, hängt von deren
  Beschriftung ab und lässt sich ohne aCalendar im Emulator nicht prüfen.
- Thunderbird ist bei dem Nutzer installiert (`C:\Program Files\Mozilla Thunderbird`). Sein
  Kalender ist ein Netzkalender. Thunderbird legt solche Kalender in einer Zwischenspeicher-Datenbank im
  Profilordner ab (`calendar-data`). Ein Termin-Dialog lässt sich nicht per Befehlszeile füllen.

## Wege, die geprüft wurden

**Android, Treffer in der App anzeigen**
1. Murmel bedient die Kalender-App selbst (öffnen, Such-Taste antippen, Begriff eintippen,
   bestätigen) mit der Bedienungshilfe, wie schon bei "Termin speichern". Gewählt.
2. Android-Aufruf `ACTION_SEARCH`: zu wenige Apps verstehen ihn, aCalendar vermutlich nicht.
   Verworfen.
3. Eigene Trefferliste von Murmel: zuverlässig, aber nicht in der Kalender-App. Gewählt **nur als
   Rückfall**, wenn die Such-Taste nicht gefunden wird.

**Desktop, Termin anlegen**
- `.ics` zum Importieren: vom Nutzer ausgeschlossen.
- Bedienung des Termin-Dialogs von Thunderbird (Windows-UI-Automatisierung): gewählt.
- Netz-Zugriff per CalDAV: nicht gewählt (Anmeldung, nicht lokal).

**Desktop, Suchen und Vorlesen**
- Lesen der Thunderbird-Datenbank im Profilordner, nur lesend: gewählt.
- Die Suchzeile von Thunderbird bedienen: nicht gewählt, weil sie sich nicht zuverlässig finden
  und auslesen lässt.

## Entwurf

### Befehle (gemeinsam, `murmel-logic`)
Neuer Befehl `CalendarSearch { query, read_aloud, app }`. Der Parser versteht (Groß-/Kleinschreibung
egal, Spracherkennungs-Zeichen wie "Kalender" / "A-Kalender" wie bei "Neuer Termin"):
- "Suche im Kalender nach X", "Suche im Kalender X", "Kalender durchsuchen nach X",
  "Suche in A-Kalender nach X".
- "Öffne den Kalender und suche nach X", mit oder ohne "und nenne mir die Ergebnisse" / "und lies sie
  vor" / "und sag mir die Ergebnisse". Dann ist `read_aloud` wahr.
- "Suche im Kalender nach X und nenne mir die Ergebnisse".
Der Parser läuft **vor** dem allgemeinen "suche nach X" und vor "Öffne Kalender", damit keiner von
beiden den Satz abfängt. Tests zuerst (Tabelle mit Sätzen und erwarteten Befehlen).

### Was auf dem Desktop schon da ist
`murmel-logic` (Parser, Befehle) wird von Android und Windows gemeinsam benutzt: Der Satz "Neuer
Termin ..." wird auf dem Desktop schon erkannt, aber dort nicht ausgeführt (Meldung "nur Android").
Es gibt unter Windows außerdem eine Blase (`win/bubble.rs`), eine Sprachausgabe (`win/speech.rs`) und
das Programmstarten (`win/launch.rs`). **Neu zu bauen** ist die Ausführung der Kalender-Befehle für
Windows (`CalendarOpen`, `CalendarEvent`, `CalendarSave`, `CalendarCancel`, `CalendarSearch`), samt dem
Zustand "ein Termin ist vorbereitet" für "speichern" und "abbrechen".

### Das Feld `app`
`app` im Befehl ist die Kalender-App, die im Satz genannt wird ("in A-Kalender"). Auf Android
überschreibt sie die Einstellung "Kalender-App". Auf dem Desktop wird sie ignoriert (es gibt nur
Thunderbird).

### Android
- **Lesen (`CalendarSearch.kt`):** Fragt `CalendarContract.Instances` von 30 Tagen zurück bis
  365 Tage voraus ab. Treffer, wenn der Suchbegriff (ohne Groß-/Kleinschreibung) in Titel, Ort oder
  Beschreibung vorkommt. Sortiert nach Beginn, höchstens 10 Treffer, Termine in der Zukunft zuerst.
- **Berechtigung:** Statuszeile "Kalender lesen" bei "Anrufe und Kontakte" in den Einstellungen,
  Anfrage in der App. Die Suche **in der Kalender-App** braucht sie nicht. Vorlesen und die eigene
  Trefferliste (Rückfall) brauchen sie. Fehlt sie dann, sagt Murmel "Kalender lesen ist nicht erlaubt"
  und die Suche in der App läuft trotzdem, falls möglich.
- **Anzeigen:** Kalender-App öffnen (die in den Einstellungen gewählte, sonst Standard),
  warten, Such-Taste suchen (Bezeichnung enthält "Such", "Search", Lupe), antippen, Begriff in das Feld
  mit Fokus setzen, bestätigen. Dauert die Suche in der App länger als ein paar Sekunden oder wird
  die Such-Taste nicht gefunden, zeigt Murmel stattdessen die **eigene Trefferliste** als
  Fläche über dem Bildschirm (Tippen schließt sie) und sagt es in der Blase.
- **Vorlesen:** nur bei `read_aloud`. Murmel spricht mit der vorhandenen Sprachausgabe, unabhängig von
  der Einstellung "Rückmeldung", einen Satz je Treffer ("Zahnarzt, am Montag, 15 Uhr"), höchstens
  drei Treffer, dann "und noch 4 weitere". Keine Treffer: "Nichts gefunden."
- **Hilfe:** Befehlsliste und `BEFEHLE.md` ergänzen.

### Desktop (Windows, Thunderbird)
- **Thunderbird finden:** Pfad aus der Registry (`App Paths\thunderbird.exe`), Rückfall
  `C:\Program Files\Mozilla Thunderbird`. Profil aus `profiles.ini` des Standardprofils.
- **Kalender öffnen:** Thunderbird mit `-calendar` starten (läuft es schon, holt der Aufruf das
  Fenster nach vorn).
- **Termin anlegen:** wie auf Android (aber noch zu bauen, siehe oben): "Neuer Termin ..." öffnet Thunderbird, dann den
  Termin-Dialog des Kalenders (Tastenkürzel oder Menü), füllt Titel, Beginn und Ende per
  Windows-UI-Automatisierung. Der Termin kommt in den Kalender, den der Dialog von sich aus vorschlägt; Murmel wählt
  keinen anderen. Gespeichert wird erst mit "speichern" (Murmel drückt die Schaltfläche) oder vom
  Nutzer selbst. "abbrechen" / "verwerfen" schließt den Dialog.
- **Frühe Prüfung (vor dem Rest des Desktops):** zuerst klären, ob `cache.sqlite` des Nutzers
  für den Netzkalender gefüllt ist und wie die Tabellen aussehen (nur Aufbau, dann gezielt Titel und
  Zeiten). Ist sie leer oder nicht lesbar, sagt Murmel "Der Thunderbird-Kalender lässt sich nicht lesen", öffnet
  aber trotzdem den Kalender.
- **Suchen:** `calendar-data/cache.sqlite` (Netzkalender) und `local.sqlite` werden **nur lesend**
  geöffnet (als Kopie, wenn Thunderbird sie sperrt). Tabelle `cal_events` (Titel, Beginn, Ende),
  Orte und Beschreibungen aus `cal_properties`, wiederkehrende Termine aus `cal_recurrence`
  (einfache Wiederholungen: täglich, wöchentlich, monatlich, jährlich, Intervall, Ende).
- **Anzeigen:** Thunderbird-Kalender öffnen und die Treffer in einer **eigenen Liste** von Murmel zeigen
  (Fenster am Rand, wie die Blase, mit Liste). Vorlesen mit den Windows-Stimmen bei `read_aloud`.
- **Hilfe:** `BEFEHLE-WINDOWS.md` und Befehlsliste ergänzen. In der Beschreibung steht, dass der Desktop die
  Treffer nicht in Thunderbird selbst filtert.

### Tests und Prüfung
- Logik: Tabelle der Sätze (Parser), Suche und Sortierung über eine Liste von Beispieltermine,
  Wiederholungen (Regeln und Beispieltage).
- Android: Emulator mit Standardkalender: Berechtigung, Treffer aus der Datenbank, eigene Trefferliste als
  Rückfall. aCalendar ist nicht verfügbar: dort muss der Nutzer die Bedienung prüfen. Murmel schreibt
  ein Protokoll der gefundenen Beschriftungen, wie beim Speichern, damit eine Anpassung möglich ist.
- Desktop: Datenbank-Lesen gegen eine Beispieldatei mit demselben Aufbau. Termin-Dialog: nur
  öffnen, ausfüllen, schließen, ohne zu speichern, sobald der Nutzer das auf seinem Rechner erlaubt.

## Entscheidungen, die ich getroffen habe (bitte prüfen)

- Zeitraum der Suche: 30 Tage zurück bis 1 Jahr voraus, höchstens 10 Treffer.
- Vorlesen: höchstens 3 Treffer, immer mit der Sprachausgabe, auch wenn "Rückmeldung" aus ist.
- Rückfall bei fehlender Such-Taste: eigene Trefferliste von Murmel.
- Desktop zeigt Treffer in einer eigenen Liste und filtert nicht in Thunderbird selbst.
- Reihenfolge der Umsetzung: erst Android, dann Desktop (zwei getrennte Auslieferungen).

## Offen für den, der es baut

- Genaue Suchformulierungen und Sprachvarianten (Kalender / Kalender-App / Termine).
- Wie die Such-Taste in der Kalender-App zuverlässig erkannt wird (weitere Bezeichnungen sammeln).
- Wie der Termin-Dialog von Thunderbird per UI-Automatisierung am sichersten gefunden und gefüllt wird.
- Aufbau der Thunderbird-Datenbank der installierten Version (nur Tabellenaufbau prüfen, keine
  Inhalte lesen), und wie wiederkehrende Termine am einfachsten aufgelöst werden.
