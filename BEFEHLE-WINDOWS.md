# Murmel Desktop: Sprachbefehle (Windows 11)

Erst unter **Einstellungen → Sprachbefehle** einschalten. Befehle gehen auf zwei Wegen:

1. **Schlüsselwort** am Satzanfang (Standard „Computer“): „Computer, öffne Rechner“. Ist der Rest kein bekannter Befehl, wird der ganze Satz normal getippt.
2. **Befehls-Tastenkürzel** (Standard Strg+Alt+M): halten, den Befehl sagen. Ein Schlüsselwort ist dann nicht nötig, und der Satz wird nie getippt.

Bis zu drei Befehle lassen sich mit „und“ oder „dann“ verbinden: „öffne Rechner und spiele Musik“.

Im Befehlsmodus ist die Aufnahmeanzeige blau statt violett.

Rückmeldung: Blase (grün = verstanden, gelb = bitte wiederholen, rot = nicht möglich), dazu wahlweise Quittungston oder Sprachausgabe.

| Gruppe | So sagen | Was passiert |
|---|---|---|
| Programme | „öffne Rechner“, „starte Notepad“ | Startet ein Programm aus dem Startmenü. Der Name darf ungefähr stimmen |
| Programme | „öffne Arbeit“ | Startet eine eigene Verknüpfung (Einstellungen → Sprachbefehle → Verknüpfungen), z. B. `.lnk` von PowerToys Workspaces. Eigene Verknüpfungen haben Vorrang |
| Fenster | „wechsle zu Firefox“, „gehe zu Notepad“ | Holt das offene Fenster nach vorn (auch ein minimiertes) |
| Fenster | „nächstes Fenster“, „Fenster wechseln“ | Wie Alt+Tab |
| Fenster | „App schließen“, „Firefox schließen“ | Schickt dem vorderen Fenster eine Schließen-Anfrage (die App fragt selbst nach ungespeicherten Daten). Mit Namen nur, wenn diese App vorn ist. Desktop, Taskleiste und Murmel selbst bleiben unberührt, der Taskmanager wird nur minimiert |
| System | „zur Startseite“, „gehe zum Desktop“, „gehe zum Startbildschirm“, „Desktop aufrufen“, „zeige den Desktop“, „Arbeitsfläche“ | Desktop zeigen (Win+D) |
| System | „Startmenü“, „öffne das Startmenü“ | Öffnet das Startmenü |
| System | „suche im Startmenü nach Rechner“ | Öffnet das Startmenü und tippt den Suchbegriff (ohne Enter, du siehst die Treffer) |
| System | „zurück“ | Alt+Pfeil links |
| System | „Bildschirm sperren“ | Sperrt den Rechner |
| System | „Screenshot“ | Ausschneiden-Werkzeug (Win+Umschalt+S) |
| System | „Rechner herunterfahren“, „Handy ausschalten“ | Öffnet nur den Herunterfahren-Dialog, du bestätigst selbst |
| System | „Einstellungen öffnen“, „WLAN-Einstellungen“, „Bluetooth-Einstellungen“ | Öffnet die Windows-Einstellungen, WLAN oder Bluetooth |
| System | „öffne Windows Update“, „Einstellungen Bildschirm“, „Soundeinstellungen“, „Datenschutz Einstellungen“ | Öffnet eine bestimmte Einstellungsseite: Windows Update, Anzeige, Sound, Apps, Netzwerk, Personalisierung, Konto, Datenschutz, Energie, Speicher, Standard-Apps, Datum und Uhrzeit, Sprache, Drucker, Maus, Tastatur, Benachrichtigungen, Taskleiste, Autostart, Wiederherstellung, VPN, Hotspot, Flugmodus, Nachtlicht, Systeminfo, Windows-Sicherheit |
| Kalender | „öffne Kalender“ | Öffnet Thunderbird mit dem Kalender |
| Kalender | „Suche im Kalender nach Zahnarzt“ | Öffnet den Kalender und sucht in Thunderbird selbst (Terminliste, Filter „Alle Termine“, Suchtext eingetragen). Es wird nichts vorgelesen |
| Kalender | „Öffne den Kalender und suche nach Zahnarzt und nenne mir die Ergebnisse“, „… und lies sie vor“ | Wie oben, liest zusätzlich die Treffer vor (auch bei Rückmeldung „Töne“). Wie viele, steht unter Sprachbefehle → Kalender (0 = alle). Gelesen wird aus der Thunderbird-Datenbank im Profil, nur lesend; nichts verlässt den Rechner |
| Kalender | „Welche Termine habe ich morgen im Kalender“, „… am 24.12.2026“, „Was steht am Montag im Kalender“ | Liest die Termine dieses Tages vor (heute, morgen, übermorgen, Wochentag oder Datum) |
| Kalender | „neuer Termin morgen um 15 Uhr für eine Stunde Zahnarzt“, „erstelle einen Termin im Kalender am 24.12.2026 um 15:30 Uhr mit Titel Zahnarzt“ | Öffnet in Thunderbird „Neuer Termin“ und trägt Titel, Beginn und Ende ein (über die Windows-Bedienungshilfen). Gespeichert wird erst mit „Termin speichern“ (Knopf „Speichern und schließen“); „Termin verwerfen“ schließt den Dialog ohne Speichern |
| Sprachausgabe | „Sprachausgabe stoppen“, „Vorlesen stoppen“, „hör auf zu lesen“, „sei still“ | Beendet das Vorlesen. Auch der Druck auf den Murmel-Knopf oder das Tastenkürzel beendet es sofort; ein bloßes „Stopp“ direkt nach dem Vorlesen meint das Vorlesen, sonst die Musik |
| Musik | „spiele Musik“, „Pause“, „nächstes Lied“, „vorheriges Lied“ | Medientasten (Wiedergabe und Pause sind bei Windows dieselbe Taste) |
| Musik | „springe 3 Lieder vor“, „gehe 2 Lieder zurück“, „gehe zum ersten Lied“, „gehe zum letzten Lied“, „gehe zum Anfang/Ende der Playlist“ | Mehrfach „Nächstes/Vorheriges“; „erstes/letztes Lied“ und „Anfang/Ende der Playlist“ gehen unter Windows nicht (Player wie AIMP bieten keine Schnittstelle dafür) |
| Lautstärke | „lauter“, „leiser“ | Eine Stufe |
| Lautstärke | „Lautstärke um 10 Prozent erhöhen“, „Ton 20 Prozent leiser“, „Ton um 10% lauter stellen“, „Lautstärke auf Maximum“, „Setze die Lautstärke auf 79%“ | Hauptlautstärke um Prozentpunkte, ganz auf oder auf einen Zielwert |
| Ton | „Lautstärke auf Null“, „Ton stummschalten“, „Ton aus“ | Schaltet die Hauptlautstärke stumm und merkt sich die Lautstärken |
| Ton | „Lautstärke auf vorherigen Wert“, „Ton einschalten“, „Stummschaltung aufheben“ | Stellt die gemerkten Lautstärken wieder her |
| Selbstzerstörung | „Sesam öffne dich, Selbstzerstörungssequenz initiieren, Countdown 00:05:00“, „… Countdown 15 Sekunden“ | Fährt nach dem Countdown (Stunden:Minuten:Sekunden oder in Worten) herunter, Restzeit in roter Blase. Nur mit dem Autorisierungswort der Steckdosen im selben Satz |
| Selbstzerstörung | „Sesam öffne dich, Selbstzerstörung abbrechen“ | Bricht den Countdown ab (ebenfalls mit Autorisierungswort) |
| Timer | „Timer auf fünf Minuten“, „Timer 30 Sekunden“, „Timer eine Stunde“ | Stellt einen Timer (läuft in Murmel) |
| Timer | „Timer pausieren“, „Timer fortsetzen“, „Timer löschen“, „alle Timer löschen“ | Steuert den Timer, der als Nächster abläuft |
| Wecker | „Wecker auf sieben Uhr dreißig“, „Wecker am Mittwoch um sieben Uhr“, „Wecker 6 Uhr Montag bis Freitag“, „Wecker von Mo-Di um 7 Uhr“, „Wecker 7 Uhr täglich“ | Stellt einen Wecker. Ohne Wochentag klingelt er einmal, mit Wochentag jede Woche, bei mehreren Tagen entsteht je Tag ein Wecker. Gibt es ihn schon, wird nichts doppelt gestellt |
| Wecker | „Wecker 6 Uhr Montag bis Freitag ausschalten“ | Löscht die passenden Wecker (Windows kennt keinen ausgeschalteten Wecker); meldet, wenn es keinen gibt |
| Wecker | „Wann klingelt der nächste Wecker“, „Weckerliste“, „Wecker löschen“ | Zeigt den nächsten Wecker bzw. die Liste, löscht den nächsten Wecker |
| Klingeln | „Timer stoppen“, „Wecker aus“, „stopp“ | Beendet das Klingeln früher. Es endet sonst nach der eingestellten Zahl von Wiederholungen von selbst (Seite Timer: Ton, Datei, Wiederholungen, Pause) |
| Wecker, Timer | „alle Wecker löschen“, „alle Timer löschen“, „alle Timer und alle Wecker löschen“ | Löscht sie. Die Seite Timer zeigt alle laufenden Timer und Wecker und löscht einzelne |
| Tasten | „Enter“, „bestätigen“, „Escape“, „abbrechen“ | Sendet die Taste an das vordere Fenster |
| Tasten | „kopieren“, „einfügen“, „ausschneiden“, „alles markieren“, „rückgängig“, „speichern“ | Strg+C, Strg+V, Strg+X, Strg+A, Strg+Z, Strg+S |
| Tasten | „Strg C“, „Strg Umschalt T“, „Alt Pfeil links“, „drücke F5“ | Beliebige Kombination aus Strg, Umschalt, Alt und einer Taste. Alt+F4 sendet Murmel nie, die Windows-Taste gibt es nicht |
| Tasten | „nächster Tab“, „vorheriger Tab“, „Tab drei“, „neuer Tab“, „Tab schließen“ | Tabs im Browser (Strg+Tab, Strg+Umschalt+Tab, Strg+3, Strg+T, Strg+W) |
| Tasten | „Pfeil runter“, „Seite runter“, „Seite hoch“, „zur Adressleiste“, „Seite neu laden“ | Pfeiltasten, Bild hoch/runter, Strg+L, F5 |
| Tasten | „Text löschen“, „Entf“, „Backspace“, „Wort löschen“, „die letzten drei Wörter löschen“, „Leertaste“, „neue Zeile“ | Bearbeitet das aktuelle Textfeld. „Text löschen“ markiert alles und löscht es (Strg+A, Entf) |
| Tasten | „Cursor ans Ende“, „Cursor an den Anfang“, „Zeilenanfang“, „Zeilenende“, „Cursor drei Zeichen nach links“, „Cursor 5 Zeichen nach rechts“ | Bewegt den Cursor im aktuellen Textfeld (Strg+Ende, Strg+Pos1, Pos1, Ende, Pfeiltasten) |
| Tasten | „lösche Zeile“, „lösche die nächsten zwei Wörter“, „nächstes Wort löschen“ | Löscht die Zeile mit dem Cursor samt Umbruch (Pos1, Umschalt+Runter, Entf), oder die Wörter rechts vom Cursor (Strg+Entf) |
| Tasten | „nächstes Feld“, „vorheriges Feld“ | Springt zum nächsten oder vorherigen Textfeld (Tab, Umschalt+Tab) |
| Tasten | „drücke Equalizer“ | Eigenes Tastenkürzel (Einstellungen → Sprachbefehle → Eigene Tastenkürzel), z. B. Strg+E für ein Programm, das Murmel sonst nicht kennt |
| Scrollen | „Scrolle zum Anfang“, „Scrolle zum Ende“, „Scrolle 3 Seiten nach unten“, „Scrolle eine Seite nach oben“ | Ganz nach oben/unten (in Impress/PowerPoint erste/letzte Folie) bzw. um ganze Seiten (Bild hoch/runter); gilt dem Fenster im Vordergrund |
| Scrollen | „scrolle nach unten“, „scrolle nach oben“, „scrolle etwas nach unten“, „scrolle weit nach unten“, „scrolle ganz nach oben“ | Dreht das Mausrad. Es scrollt das Fenster, über dem der Mauszeiger steht (ganz nach oben/unten: Strg+Pos1/Ende) |
| Web | „suche in Firefox nach Wetter Berlin“, „suche in Firefox Wetter Berlin“, „suche nach Katzen“ | Holt den Browser nach vorn, Adressleiste (Strg+L), tippt den Suchbegriff, entfernt eine Autovervollständigung (Entf) und drückt Enter. Der Suchbegriff geht bis zum Satzende („und“ trennt hier nicht). Mit der Standardsuche des Browsers. Läuft der Browser nicht, öffnet Murmel eine Google-Suche |
| Lichter | „Flur an“, „schalte Kellerlicht aus“, „alle Lichter aus“ | Schaltet Shelly-Lichter und Steckdosen (Kasa HS100/HS110, experimentell auch Tapo P110/P115 mit TP-Link-Konto nur falls die Suche sie nicht findet) aus den Listen in den Einstellungen. Steckdosen schalten nur, wenn im selben Satz das Autorisierungswort aus den Einstellungen vorkommt, z. B. „Sesam öffne dich, Stehlampe an“ (ohne eingestelltes Wort nie) Trifft ein Wort mehrere Lichter („Keller“), gehen alle an oder aus. Nur im Heimnetz |
| Web | „öffne URL www.golem.de in Firefox“, „öffne golem punkt de“ | Öffnet die Seite im genannten Browser, sonst im Standardbrowser (Endung wie .de/.com nötig) |

Nicht möglich unter Windows: Taschenlampe, Vibration, Zugriff auf die Timer der Windows-Uhr.
