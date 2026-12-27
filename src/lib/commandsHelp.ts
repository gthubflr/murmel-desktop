// Befehlsliste für „Über“ (Windows). Gleicher Inhalt wie BEFEHLE-WINDOWS.md. Die Sätze sind
// deutsch, weil man sie so spricht.

export interface CommandHelp {
  group: string;
  say: string[];
  what: string;
}

export const COMMANDS: CommandHelp[] = [
  {
    group: "Programme",
    say: ["öffne Rechner", "öffne Firefox", "starte Notepad"],
    what: "Startet ein Programm aus dem Startmenü. Der Name darf ungefähr stimmen.",
  },
  {
    group: "Programme",
    say: ["öffne Arbeit"],
    what: "Startet eine eigene Verknüpfung (Einstellungen, Sprachbefehle, Verknüpfungen), z. B. eine .lnk-Datei von PowerToys Workspaces. Eigene Verknüpfungen haben Vorrang.",
  },
  {
    group: "Fenster",
    say: ["wechsle zu Firefox", "gehe zu Notepad"],
    what: "Holt das offene Fenster nach vorn (auch ein minimiertes).",
  },
  {
    group: "Fenster",
    say: ["nächstes Fenster", "Fenster wechseln"],
    what: "Wie Alt+Tab.",
  },
  {
    group: "Fenster",
    say: ["App schließen", "Firefox schließen"],
    what: "Schickt dem vorderen Fenster eine Schließen-Anfrage (die App fragt selbst nach ungespeicherten Daten). Mit Namen nur, wenn diese App vorn ist. Desktop, Taskleiste und Murmel selbst bleiben unberührt, der Taskmanager wird nur minimiert.",
  },
  {
    group: "Tasten",
    say: ["Enter", "bestätigen", "Escape", "abbrechen"],
    what: "Sendet die Taste an das vordere Fenster.",
  },
  {
    group: "Tasten",
    say: ["kopieren", "einfügen", "ausschneiden", "alles markieren", "rückgängig", "speichern"],
    what: "Strg+C, Strg+V, Strg+X, Strg+A, Strg+Z, Strg+S im vorderen Fenster.",
  },
  {
    group: "Tasten",
    say: ["Strg C", "Strg Umschalt T", "Alt Pfeil links", "drücke F5"],
    what: "Beliebige Kombination aus Strg, Umschalt, Alt und einer Taste. Alt+F4 sendet Murmel nicht, die Windows-Taste gibt es nicht.",
  },
  {
    group: "Tasten",
    say: ["nächster Tab", "vorheriger Tab", "Tab drei", "neuer Tab", "Tab schließen"],
    what: "Wechselt die Tabs im Browser (Strg+Tab, Strg+Umschalt+Tab, Strg+3, Strg+T, Strg+W).",
  },
  {
    group: "Tasten",
    say: ["Pfeil runter", "Seite runter", "Seite hoch", "zur Adressleiste", "Seite neu laden"],
    what: "Pfeiltasten, Bild-hoch/-runter, Strg+L und F5.",
  },
  {
    group: "Tasten",
    say: ["Text löschen", "Entf", "Backspace", "Wort löschen", "die letzten drei Wörter löschen", "Leertaste", "neue Zeile"],
    what: "Bearbeitet das aktuelle Textfeld. „Text löschen“ markiert alles und löscht es (Strg+A, Entf).",
  },
  {
    group: "Tasten",
    say: ["Cursor ans Ende", "Cursor an den Anfang", "Zeilenanfang", "Zeilenende", "Cursor drei Zeichen nach links", "Cursor 5 Zeichen nach rechts"],
    what: "Bewegt den Cursor im aktuellen Textfeld: ans Ende oder an den Anfang des Textes oder der Zeile, oder um Zeichen nach links oder rechts.",
  },
  {
    group: "Tasten",
    say: ["lösche Zeile", "lösche die nächsten zwei Wörter", "nächstes Wort löschen"],
    what: "Löscht die Zeile mit dem Cursor samt Umbruch, oder die Wörter rechts vom Cursor. Die Wörter links davon löschst du mit „die letzten drei Wörter löschen“.",
  },
  {
    group: "Tasten",
    say: ["nächstes Feld", "vorheriges Feld"],
    what: "Springt zum nächsten oder vorherigen Textfeld (Tab, Umschalt+Tab).",
  },
  {
    group: "Tasten",
    say: ["drücke Equalizer"],
    what: "Sendet ein eigenes Tastenkürzel (Einstellungen, Sprachbefehle, Eigene Tastenkürzel), z. B. Strg+E für ein Programm, das Murmel sonst nicht kennt.",
  },
  {
    group: "Scrollen",
    say: ["scrolle nach unten", "scrolle nach oben", "scrolle etwas nach unten", "scrolle weit nach unten", "scrolle ganz nach oben"],
    what: "Dreht das Mausrad. Es scrollt das Fenster, über dem der Mauszeiger steht.",
  },
  {
    group: "Scrollen",
    say: ["Scrolle zum Anfang", "Scrolle zum Ende", "Scrolle 3 Seiten nach unten", "Scrolle eine Seite nach oben"],
    what: "Springt ganz nach oben oder unten (in Impress und PowerPoint zur ersten bzw. letzten Folie) oder um ganze Seiten bzw. Folien weiter (Bild hoch/runter). „Ganz nach oben“ und „ganz nach unten“ gehen auch. Das Scrollen gilt dem Fenster im Vordergrund, nicht dem unter dem Mauszeiger.",
  },
  {
    group: "Web",
    say: ["suche in Firefox nach Wetter Berlin", "suche in Firefox Wetter Berlin", "suche nach Katzen"],
    what: "Holt den Browser nach vorn, springt in die Adressleiste, tippt den Suchbegriff, entfernt eine Autovervollständigung und drückt Enter (mit deiner Standardsuche). Der Suchbegriff geht bis zum Satzende. Läuft der Browser nicht, öffnet Murmel eine Google-Suche.",
  },
  {
    group: "System",
    say: ["zur Startseite", "gehe zum Desktop", "gehe zum Startbildschirm", "Desktop aufrufen", "zeige den Desktop"],
    what: "Zeigt den Desktop (Win+D).",
  },
  {
    group: "System",
    say: ["Startmenü", "öffne das Startmenü"],
    what: "Öffnet das Startmenü.",
  },
  {
    group: "System",
    say: ["suche im Startmenü nach Rechner"],
    what: "Öffnet das Startmenü und tippt den Suchbegriff. Du siehst die Treffer, Enter drückst du selbst (oder sagst „Enter“).",
  },
  { group: "System", say: ["zurück"], what: "Alt+Pfeil links." },
  { group: "System", say: ["Bildschirm sperren"], what: "Sperrt den Rechner." },
  {
    group: "System",
    say: ["Screenshot"],
    what: "Öffnet das Ausschneiden-Werkzeug (Win+Umschalt+S).",
  },
  {
    group: "System",
    say: ["Handy ausschalten", "Rechner herunterfahren"],
    what: "Öffnet nur den Herunterfahren-Dialog von Windows. Du bestätigst selbst.",
  },
  {
    group: "System",
    say: ["Einstellungen öffnen", "WLAN-Einstellungen", "Bluetooth-Einstellungen"],
    what: "Öffnet die Windows-Einstellungen, WLAN oder Bluetooth.",
  },
  {
    group: "System",
    say: ["öffne Windows Update", "Einstellungen Bildschirm", "Soundeinstellungen", "Datenschutz Einstellungen"],
    what: "Öffnet eine bestimmte Einstellungsseite: Windows Update, Anzeige, Sound, Apps, Netzwerk, Personalisierung, Konto, Datenschutz, Energie, Speicher, Standard-Apps, Datum und Uhrzeit, Sprache, Drucker, Maus, Tastatur, Benachrichtigungen, Taskleiste, Autostart, Wiederherstellung, VPN, Hotspot, Flugmodus, Nachtlicht, Systeminfo, Windows-Sicherheit.",
  },
  {
    group: "Musik und Lautstärke",
    say: ["spiele Musik", "Pause", "nächstes Lied", "vorheriges Lied"],
    what: "Medientasten. Wiedergabe und Pause sind bei Windows dieselbe Taste.",
  },
  {
    group: "Musik und Lautstärke",
    say: ["springe 3 Lieder vor", "gehe 2 Lieder zurück", "gehe zum ersten Lied", "gehe zum letzten Lied", "gehe zum Anfang der Playlist"],
    what: "Mehrere Lieder vor oder zurück (die Medientaste „Nächstes/Vorheriges“ mehrfach gedrückt). „Zum ersten/letzten Lied“ geht unter Windows nicht: Player wie AIMP bieten dafür keine Schnittstelle, und die Tasten würden bei eingeschalteter Wiederholung über den Rand hinauslaufen.",
  },
  {
    group: "Musik und Lautstärke",
    say: ["lauter", "leiser"],
    what: "Lautstärke um eine Stufe.",
  },
  {
    group: "Lautstärke und Ton",
    say: ["Lautstärke um 10 Prozent erhöhen", "Ton um 10% lauter stellen", "Ton 20 Prozent leiser", "Lautstärke auf Maximum", "Setze die Lautstärke auf 79%"],
    what: "Ändert die Hauptlautstärke um so viele Prozentpunkte, „Lautstärke auf Maximum“ stellt sie ganz auf, „Lautstärke auf 79 Prozent“ auf einen Zielwert. Auch „Lautstärke senken um 20 Prozent“. Beim Lauterstellen endet eine Stummschaltung.",
  },
  {
    group: "Lautstärke und Ton",
    say: ["Lautstärke auf Null", "Ton stummschalten", "Ton aus"],
    what: "Schaltet die Hauptlautstärke von Windows stumm und merkt sich die bisherigen Lautstärken.",
  },
  {
    group: "Lautstärke und Ton",
    say: ["Lautstärke auf vorherigen Wert", "Ton einschalten", "Stummschaltung aufheben"],
    what: "Stellt die gemerkten Lautstärken wieder her.",
  },
  {
    group: "Selbstzerstörung",
    say: ["Sesam öffne dich, Selbstzerstörungssequenz initiieren, Countdown 00:05:00", "Selbstzerstörungssequenz initiieren, Countdown 15 Sekunden"],
    what: "Fährt nach dem Countdown (Stunden:Minuten:Sekunden oder in Worten) herunter. Die Restzeit steht in einer roten Blase. Gilt nur, wenn im selben Satz das Autorisierungswort aus den Einstellungen (wie bei den Steckdosen) gesagt wird. Es wird ein normales Herunterfahren ausgeführt.",
  },
  {
    group: "Selbstzerstörung",
    say: ["Sesam öffne dich, Selbstzerstörung abbrechen", "Selbstzerstörungssequenz abbrechen"],
    what: "Bricht den laufenden Countdown ab. Verlangt ebenfalls das Autorisierungswort.",
  },
  {
    group: "Timer und Wecker",
    say: ["Timer auf fünf Minuten", "Timer 30 Sekunden", "Timer eine Stunde"],
    what: "Stellt einen Timer. Er läuft in Murmel, solange Murmel läuft.",
  },
  {
    group: "Timer und Wecker",
    say: ["Timer pausieren", "Timer fortsetzen", "Timer löschen", "alle Timer löschen"],
    what: "Steuert den Timer, der als Nächster abläuft.",
  },
  {
    group: "Timer und Wecker",
    say: ["alle Wecker löschen", "alle Timer und alle Wecker löschen"],
    what: "Löscht alle Wecker, oder alle Timer und Wecker zusammen. Die Seite Timer in der App zeigt alles und löscht einzelne.",
  },
  {
    group: "Timer und Wecker",
    say: [
      "Wecker auf sieben Uhr dreißig",
      "Wecker am Mittwoch um sieben Uhr",
      "Wecker 6 Uhr Montag bis Freitag",
      "Wecker von Mo-Di um 7 Uhr",
      "Wecker 7 Uhr täglich",
    ],
    what: "Stellt einen Wecker. Ohne Wochentag klingelt er einmal, mit Wochentag jede Woche. Bei mehreren Tagen („Montag bis Freitag“, „Mo-Di“, „Montag und Mittwoch“, „werktags“, „am Wochenende“, „täglich“) entsteht je Tag ein Wecker. Gibt es einen Wecker zu dieser Zeit und diesem Tag schon, wird nichts doppelt gestellt.",
  },
  {
    group: "Timer und Wecker",
    say: ["Wann klingelt der nächste Wecker", "Weckerliste", "Wecker löschen"],
    what: "Zeigt den nächsten Wecker oder die Liste, löscht den nächsten Wecker. Klingelt es gerade (es endet nach der eingestellten Zahl von Wiederholungen von selbst), beendet „Stopp“, „Timer stoppen“ bzw. „Wecker aus“ das Klingeln.",
  },
  {
    group: "Lichter",
    say: ["Flur an", "schalte Kellerlicht aus", "alle Lichter aus"],
    what: "Schaltet Shelly-Lichter und Steckdosen (Kasa HS100/HS110, experimentell auch Tapo P110/P115 mit TP-Link-Konto nur falls die Suche sie nicht findet) aus den Listen in den Einstellungen. Steckdosen schalten nur, wenn im selben Satz das Autorisierungswort aus den Einstellungen vorkommt, z. B. „Sesam öffne dich, Stehlampe an“. Trifft ein Wort mehrere Lichter (z. B. „Keller“), gehen alle an oder aus. Nur im Heimnetz.",
  },
  {
    group: "Web",
    say: ["öffne URL www.golem.de in Firefox", "öffne golem punkt de"],
    what: "Öffnet die Webseite im genannten Browser, sonst im Standardbrowser. Die Adresse braucht eine Endung wie .de oder .com.",
  },
  {
    group: "Kalender",
    say: ["öffne Kalender"],
    what: "Öffnet Thunderbird mit dem Kalender.",
  },
  {
    group: "Kalender",
    say: [
      "Suche im Kalender nach Zahnarzt",
      "Öffne den Kalender und suche nach Zahnarzt und nenne mir die Ergebnisse",
      "Suche im Kalender nach Zahnarzt und lies sie vor",
    ],
    what: "Sucht in Thunderbird selbst (Terminliste mit Filter „Alle Termine“). Mit „und nenne mir die Ergebnisse“ oder „und lies sie vor“ liest Murmel die Treffer zusätzlich vor, so viele, wie unter Sprachbefehle → Kalender eingestellt sind (0 = alle).",
  },
  {
    group: "Kalender",
    say: ["Welche Termine habe ich morgen im Kalender", "Welche Termine habe ich am 24.12.2026", "Was steht am Montag im Kalender"],
    what: "Liest die Termine dieses Tages vor (heute, morgen, übermorgen, Wochentag oder Datum).",
  },
  {
    group: "Kalender",
    say: ["neuer Termin morgen um 15 Uhr für eine Stunde Zahnarzt", "erstelle einen Termin im Kalender am 24.12.2026 um 15:30 Uhr mit Titel Zahnarzt"],
    what: "Öffnet in Thunderbird „Neuer Termin“ und trägt Titel, Beginn und Ende ein. Gespeichert wird erst mit „Termin speichern“; „Termin verwerfen“ schließt den Dialog ohne Speichern.",
  },
  {
    group: "Kalender",
    say: ["Termin speichern", "Termin verwerfen"],
    what: "Speichert den offenen Termin-Dialog in Thunderbird bzw. verwirft ihn.",
  },
  {
    group: "Sprachausgabe",
    say: ["Sprachausgabe stoppen", "Vorlesen stoppen", "hör auf zu lesen", "sei still"],
    what: "Beendet das Vorlesen. Auch ein Druck auf den Murmel-Knopf bzw. das Tastenkürzel beendet es sofort; ein bloßes „Stopp“ direkt nach dem Vorlesen meint ebenfalls das Vorlesen (sonst die Musik).",
  },
  {
    group: "Mehrere Befehle",
    say: ["öffne Rechner und spiele Musik"],
    what: "Bis zu drei Befehle, verbunden mit „und“ oder „dann“.",
  },
];
