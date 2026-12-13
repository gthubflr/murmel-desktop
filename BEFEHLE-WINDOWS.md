# Murmel Desktop: Sprachbefehle (Windows 11)

Erst unter **Einstellungen → Sprachbefehle** einschalten. Befehle gehen auf zwei Wegen:

1. **Schlüsselwort** am Satzanfang (Standard „Computer“): „Computer, öffne Rechner“. Ist der Rest kein bekannter Befehl, wird der ganze Satz normal getippt.
2. **Befehls-Tastenkürzel** (Standard Strg+Alt+M): halten, den Befehl sagen. Ein Schlüsselwort ist dann nicht nötig, und der Satz wird nie getippt.

Bis zu drei Befehle lassen sich mit „und“ oder „dann“ verbinden: „öffne Rechner und spiele Musik“.

Rückmeldung: Blase (grün = verstanden, gelb = bitte wiederholen, rot = nicht möglich), dazu wahlweise Quittungston oder Sprachausgabe.

| Gruppe | So sagen | Was passiert |
|---|---|---|
| Programme | „öffne Rechner“, „starte Notepad“ | Startet ein Programm aus dem Startmenü. Der Name darf ungefähr stimmen |
| Programme | „öffne Arbeit“ | Startet eine eigene Verknüpfung (Einstellungen → Sprachbefehle → Verknüpfungen), z. B. `.lnk` von PowerToys Workspaces. Eigene Verknüpfungen haben Vorrang |
| Fenster | „wechsle zu Firefox“, „gehe zu Notepad“ | Holt das offene Fenster nach vorn (auch ein minimiertes) |
| Fenster | „nächstes Fenster“, „Fenster wechseln“ | Wie Alt+Tab |
| Fenster | „App schließen“, „Firefox schließen“ | Schickt dem vorderen Fenster eine Schließen-Anfrage (die App fragt selbst nach ungespeicherten Daten). Mit Namen nur, wenn diese App vorn ist. Desktop, Taskleiste und Murmel selbst bleiben unberührt, der Taskmanager wird nur minimiert |
| System | „zur Startseite“, „Startbildschirm“ | Desktop zeigen (Win+D) |
| System | „zurück“ | Alt+Pfeil links |
| System | „Bildschirm sperren“ | Sperrt den Rechner |
| System | „Screenshot“ | Ausschneiden-Werkzeug (Win+Umschalt+S) |
| System | „Rechner herunterfahren“, „Handy ausschalten“ | Öffnet nur den Herunterfahren-Dialog, du bestätigst selbst |
| System | „Einstellungen öffnen“, „WLAN-Einstellungen“, „Bluetooth-Einstellungen“ | Öffnet die Windows-Einstellungsseite |
| Musik | „spiele Musik“, „Pause“, „nächstes Lied“, „vorheriges Lied“ | Medientasten (Wiedergabe und Pause sind bei Windows dieselbe Taste) |
| Lautstärke | „lauter“, „leiser“ | Eine Stufe |
| Timer | „Timer auf fünf Minuten“, „Timer 30 Sekunden“, „Timer eine Stunde“ | Stellt einen Timer (läuft in Murmel) |
| Timer | „Timer pausieren“, „Timer fortsetzen“, „Timer löschen“, „alle Timer löschen“ | Steuert den Timer, der als Nächster abläuft |
| Wecker | „Wecker auf sieben Uhr dreißig“, „Wecker am Mittwoch um sieben Uhr“ | Stellt einen Wecker. Ohne Wochentag klingelt er einmal, mit Wochentag jede Woche |
| Wecker | „Wann klingelt der nächste Wecker“, „Weckerliste“, „Wecker löschen“ | Zeigt den nächsten Wecker bzw. die Liste, löscht den nächsten Wecker |
| Klingeln | „Timer stoppen“, „Wecker aus“ | Beendet das Klingeln |
| Lichter | „Flur an“, „schalte Kellerlicht aus“, „alle Lichter aus“ | Schaltet Shelly-Lichter aus der Liste. Trifft ein Wort mehrere Lichter („Keller“), gehen alle an oder aus. Nur im Heimnetz |
| Web | „öffne URL www.golem.de in Firefox“, „öffne golem punkt de“ | Öffnet die Seite im genannten Browser, sonst im Standardbrowser (Endung wie .de/.com nötig) |

Nicht möglich unter Windows: Taschenlampe, Vibration, Zugriff auf die Timer der Windows-Uhr.
