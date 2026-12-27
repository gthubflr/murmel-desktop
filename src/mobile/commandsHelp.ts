// Liste der Sprachbefehle für den Info-Reiter. Gleicher Inhalt wie BEFEHLE.md.

export interface CommandHelp {
  group: string;
  say: string[]; // Beispiele, wie man es sagt
  what: string; // was passiert
}

export const COMMANDS: CommandHelp[] = [
  {
    group: "Apps",
    say: ["öffne Aimp", "starte die App Blue Mail", "Kamera öffnen"],
    what: "Öffnet die App. Der Name darf ungefähr stimmen.",
  },
  {
    group: "Kalender",
    say: ["öffne Kalender", "öffne A-Kalender"],
    what: "„Kalender“ öffnet die Standard-Kalender-App, sonst die App mit dem genannten Namen.",
  },
  {
    group: "Kalender",
    say: [
      "neuer Termin morgen um 15 Uhr für eine Stunde Zahnarzt",
      "Termin am Montag um halb vier für 90 Minuten Besprechung",
      "Termin am 3. Januar um 9:30 Uhr",
      "Termin in A-Kalender übermorgen um 8 Uhr Arzt",
      "Termin morgen um Viertel nach drei Titel Zahnarzt bei Müller",
      "Neuer Termin am 17. Dezember von 14:30 Uhr bis 15:45 Uhr",
      "Stelle neuen Termin am 3.1. ein, Start 15:30 Uhr, Dauer 2 Stunden",
    ],
    what: "Öffnet den neuen Termin vorausgefüllt (Titel, Datum, Beginn, Ende) in der Kalender-App. Sagst du „Titel“ oder „Betreff“, wird alles danach der Titel. Das Ende geht mit „von … bis …“ oder „Dauer …“; ohne beides: eine Stunde. Das Datum geht auch als „17.12.“. Uhrzeiten von 1 bis 6 gelten nachmittags, außer du sagst „morgens“. Ohne Tag: heute, oder morgen, wenn die Zeit vorbei ist.",
  },
  {
    group: "Kalender",
    say: [
      "Suche im Kalender nach Zahnarzt",
      "Suche in A-Kalender nach Geburtstag",
      "Öffne den Kalender und suche nach Zahnarzt und nenne mir die Ergebnisse",
      "Suche im Kalender nach Zahnarzt und lies sie vor",
    ],
    what: "Öffnet die Kalender-App und sucht dort nach dem Begriff (Such-Taste und Eingabe übernimmt Murmel über die Bedienungshilfe). Mit „und nenne mir die Ergebnisse“ (oder „lies sie vor“, „sag mir die Ergebnisse“) werden die Treffer vorgelesen; dafür braucht Murmel die Berechtigung „Kalender lesen“. Findet Murmel die Such-Taste nicht, zeigt es die Treffer selbst. Wie viele Treffer vorgelesen werden, steht in den Einstellungen (0 = alle).",
  },
  {
    group: "Kalender",
    say: ["speichern", "Termin speichern", "abbrechen", "Abbruch", "verwerfen", "Termin verwerfen"],
    what: "Solange der neue Termin offen ist (15 Minuten), ohne Schlüsselwort: „speichern“ tippt auf Speichern in der Kalender-App, „abbrechen“, „Abbruch“ oder „verwerfen“ schließt ihn, ohne zu speichern. Braucht die Bedienungshilfe.",
  },
  {
    group: "Telefon",
    say: ["rufe Kontakt Anna an", "Anna Müller anrufen", "rufe Papa an"],
    what: "Ruft den Kontakt direkt an. Vor- oder Nachname allein genügt, ähnlich klingende Schreibweisen (Meier, Mayer) werden gefunden. Braucht die Berechtigung „Anrufe und Kontakte“ (Start, Einrichtung). Bei mehreren Nummern oder Treffern nennt Murmel sie, auch gesprochen, und hört danach selbst wieder zu (der Knopf wird blau): einfach „Nummer 2“ sagen.",
  },
  {
    group: "Telefon",
    say: ["Nummer 1", "Nummer 2 anrufen", "die zweite Nummer"],
    what: "Antwort auf die Rückfrage, 45 Sekunden lang, ohne Schlüsselwort. Murmel hört nach der Rückfrage von selbst zu. Ruft diese Nummer an.",
  },
  {
    group: "Apps",
    say: ["App schließen", "Aimp schließen", "schließe die App"],
    what: "Zeigt die Startseite, aber nur wenn die App im Vordergrund ist. Sonst passiert nichts.",
  },
  {
    group: "Text",
    say: ["alles markieren", "kopieren", "einfügen", "ausschneiden"],
    what: "Wirkt im Eingabefeld, das gerade den Fokus hat. Braucht die Bedienungshilfe.",
  },
  {
    group: "Text",
    say: ["Backspace", "Entf", "Wort löschen", "die letzten drei Wörter löschen", "Text löschen"],
    what: "Löscht im aktuellen Eingabefeld: ein Zeichen, ein Wort, die letzten Wörter oder den ganzen Text.",
  },
  {
    group: "Text",
    say: ["Cursor ans Ende", "Cursor an den Anfang", "Zeilenanfang", "Zeilenende", "Cursor drei Zeichen nach links", "Cursor 5 Zeichen nach rechts"],
    what: "Bewegt den Cursor im aktuellen Eingabefeld: ans Ende oder an den Anfang des Textes oder der Zeile, oder um Zeichen nach links oder rechts.",
  },
  {
    group: "Text",
    say: ["lösche Zeile", "lösche die nächsten zwei Wörter", "nächstes Wort löschen"],
    what: "Löscht die Zeile mit dem Cursor samt Umbruch, oder die Wörter rechts vom Cursor. Die Wörter links davon löschst du mit „die letzten drei Wörter löschen“.",
  },
  {
    group: "Text",
    say: ["Leertaste", "neue Zeile", "Enter"],
    what: "Fügt ein Leerzeichen oder einen Zeilenumbruch ein, oder bestätigt (Enter).",
  },
  {
    group: "Navigation",
    say: ["scrolle nach unten", "scrolle nach oben", "scrolle ganz nach oben", "scrolle etwas nach unten"],
    what: "Wischt über den Bildschirm und scrollt so die App im Vordergrund.",
  },
  {
    group: "Navigation",
    say: ["Scrolle zum Anfang", "Scrolle zum Ende", "Scrolle 3 Seiten nach unten", "Scrolle eine Seite nach oben"],
    what: "Springt ganz nach oben oder unten oder scrollt um ganze Seiten (jeweils ein großer Wisch).",
  },
  {
    group: "Navigation",
    say: ["zur Startseite", "Startbildschirm"],
    what: "Zeigt die Startseite.",
  },
  { group: "Navigation", say: ["zurück"], what: "Zurück-Taste." },
  {
    group: "Navigation",
    say: ["Bildschirm sperren"],
    what: "Sperrt das Handy.",
  },
  {
    group: "Navigation",
    say: ["Screenshot", "mach einen Screenshot"],
    what: "Macht ein Bildschirmfoto.",
  },
  {
    group: "Taschenlampe",
    say: ["Taschenlampe an", "Taschenlampe aus", "Taschenlampe"],
    what: "Schaltet die Taschenlampe ein, aus oder um.",
  },
  {
    group: "Kalender",
    say: ["Welche Termine habe ich morgen im Kalender", "Welche Termine habe ich am 24.12.2026", "Was steht am Montag im Kalender"],
    what: "Liest die Termine dieses Tages vor (heute, morgen, übermorgen, Wochentag oder Datum). Braucht „Kalender lesen“. Wie viele Termine vorgelesen werden, steht in den Einstellungen (0 = alle).",
  },
  {
    group: "Sprachausgabe",
    say: ["Sprachausgabe stoppen", "Vorlesen stoppen", "hör auf zu lesen", "sei still"],
    what: "Beendet das Vorlesen. Schon der Druck auf den Murmel-Knopf beendet es sofort; ein bloßes „Stopp“ direkt nach dem Vorlesen meint ebenfalls das Vorlesen (sonst die Musik).",
  },
  {
    group: "Musik",
    say: ["spiele Musik", "Musik abspielen"],
    what: "Wiedergabe starten (Medientaste).",
  },
  {
    group: "Musik",
    say: ["Pause", "Musik stopp"],
    what: "Wiedergabe anhalten.",
  },
  {
    group: "Musik",
    say: ["nächstes Lied", "vorheriges Lied", "Lied zurück"],
    what: "Zum nächsten oder vorherigen Titel.",
  },
  {
    group: "Musik",
    say: ["springe 3 Lieder vor", "gehe 2 Lieder zurück", "gehe zum ersten Lied", "gehe zum letzten Lied", "gehe zum Anfang der Playlist"],
    what: "Mehrere Lieder vor oder zurück (die Medientaste „Nächstes/Vorheriges“ mehrfach gedrückt). „Zum ersten/letzten Lied“ springt direkt in der Wiedergabeliste des Players, braucht aber den „Wiedergabe-Zugriff“ (Start, Berechtigungen) und einen Player, der seine Liste bereitstellt (z. B. AIMP).",
  },
  {
    group: "Lautstärke",
    say: ["lauter", "leiser", "Lautstärke erhöhen", "Lautstärke runter"],
    what: "Medienlautstärke um eine Stufe ändern.",
  },
  {
    group: "Lautstärke und Ton",
    say: ["Lautstärke um 10 Prozent erhöhen", "Ton um 10% lauter stellen", "Ton 20 Prozent leiser", "Lautstärke auf Maximum", "Setze die Lautstärke auf 79%"],
    what: "Ändert die Medienlautstärke um so viele Prozent des Bereichs, mindestens um eine Stufe. „Lautstärke auf Maximum“ stellt die Medienlautstärke ganz auf, „Lautstärke auf 79 Prozent“ auf einen Zielwert (gerundet auf die Stufen des Handys). Auch „Lautstärke senken um 20 Prozent“.",
  },
  {
    group: "Lautstärke und Ton",
    say: ["Lautstärke auf Null", "Ton stummschalten", "Ton aus"],
    what: "Schaltet Medien, Klingelton und Benachrichtigungen stumm und merkt sich die bisherigen Lautstärken. Die Wecker-Lautstärke bleibt unberührt.",
  },
  {
    group: "Lautstärke und Ton",
    say: ["Lautstärke auf vorherigen Wert", "Ton einschalten", "Stummschaltung aufheben"],
    what: "Stellt die gemerkten Lautstärken wieder her.",
  },
  {
    group: "Selbstzerstörung",
    say: ["Sesam öffne dich, Selbstzerstörungssequenz initiieren, Countdown 00:05:00", "Selbstzerstörungssequenz initiieren, Countdown 15 Sekunden"],
    what: "Fährt nach dem Countdown (Stunden:Minuten:Sekunden oder in Worten) herunter. Die Restzeit steht in einer roten Blase. Gilt nur, wenn im selben Satz das Autorisierungswort aus den Einstellungen (wie bei den Steckdosen) gesagt wird. Am Ende öffnet Murmel das Ausschaltmenü und tippt „Ausschalten“ über die Bedienungshilfe (hängt vom Gerät ab).",
  },
  {
    group: "Selbstzerstörung",
    say: ["Sesam öffne dich, Selbstzerstörung abbrechen", "Selbstzerstörungssequenz abbrechen"],
    what: "Bricht den laufenden Countdown ab. Verlangt ebenfalls das Autorisierungswort.",
  },
  {
    group: "Timer und Wecker",
    say: ["Timer auf fünf Minuten", "Timer 30 Sekunden", "Timer eine Stunde"],
    what: "Stellt einen Timer.",
  },
  {
    group: "Timer und Wecker",
    say: ["Timer stoppen", "Timer löschen"],
    what: "Öffnet die Uhr-App und tippt selbst auf Pause bzw. Löschen (der erste Timer in der Liste). Dauert ein bis zwei Sekunden.",
  },
  {
    group: "Timer und Wecker",
    say: ["Timer pausieren", "Timer fortsetzen", "alle Timer löschen"],
    what: "Pausiert, setzt fort oder löscht alle Timer, ebenfalls durch Bedienen der Uhr-App.",
  },
  {
    group: "Timer und Wecker",
    say: ["Wecker auf sieben Uhr dreißig", "Wecker auf 7:30", "Wecker auf halb acht"],
    what: "Stellt einen Wecker.",
  },
  {
    group: "Timer und Wecker",
    say: ["Wecker aus", "Wecker löschen"],
    what: "Stoppt oder löscht den nächsten Wecker. Das hängt von der Uhr-App ab.",
  },
  {
    group: "Timer und Wecker",
    say: ["Alle Wecker abschalten", "Alle Wecker um 7:30 deaktivieren", "Alle Wecker aktivieren"],
    what: "Schaltet alle Wecker oder alle Wecker einer Uhrzeit aus bzw. ein, ohne sie zu löschen. Aktivieren und einschalten sowie deaktivieren und ausschalten sind gleichbedeutend. Murmel bedient dazu die Weckerliste der Uhr-App.",
  },
  {
    group: "Timer und Wecker",
    say: [
      "Wecker am Mittwoch um sieben Uhr",
      "Wecker 6 Uhr Montag bis Freitag",
      "Wecker von Mo-Di um 7 Uhr",
      "Wecker 9 Uhr am Wochenende",
      "Wecker 7 Uhr täglich",
    ],
    what: "Stellt einen Wecker für einen oder mehrere Wochentage (Bereich „Montag bis Freitag“, „Mo-Di“, Liste „Montag und Mittwoch“, „werktags“, „am Wochenende“, „täglich“). Murmel sieht vorher in der Uhr-App nach: gibt es den Wecker schon und ist er aus, schaltet es ihn ein; ist er schon an, tut es nichts. Nur wenn es ihn nicht gibt, wird er gestellt. Ohne eingeschaltete Bedienungshilfe wird immer neu gestellt.",
  },
  {
    group: "Timer und Wecker",
    say: ["Wecker 6 Uhr Montag bis Freitag ausschalten", "Wecker um 6 Uhr einschalten"],
    what: "Schaltet den Wecker zu dieser Uhrzeit (und diesen Tagen) aus oder ein, ohne ihn zu löschen. Murmel prüft in der Uhr-App, ob er so steht, und meldet „war schon aus“ bzw. „Kein Wecker gefunden“.",
  },
  {
    group: "Timer und Wecker",
    say: ["Wann klingelt der nächste Wecker"],
    what: "Zeigt (und liest bei Sprachausgabe vor), wann der nächste Wecker klingelt.",
  },
  {
    group: "Timer und Wecker",
    say: ["Welche Wecker habe ich", "zeige meine Wecker"],
    what: "Öffnet die Weckerliste der Uhr-App. Android gibt nur den nächsten Wecker heraus, nicht alle.",
  },
  {
    group: "Web",
    say: ["suche in Firefox nach Wetter Berlin", "suche nach Katzen"],
    what: "Öffnet den Browser mit einer Google-Suche. Ohne Browsernamen nimmt Murmel den Standardbrowser.",
  },
  {
    group: "Lichter",
    say: ["Flur an", "schalte Kellerlicht aus", "Wohnzimmer Lampe an", "alle Lichter aus"],
    what: "Schaltet Shelly-Lichter und Steckdosen (Kasa HS100/HS110, experimentell auch Tapo P110/P115 mit TP-Link-Konto nur falls die Suche sie nicht findet) aus den Listen in den Einstellungen. Steckdosen schalten nur, wenn im selben Satz das Autorisierungswort aus den Einstellungen vorkommt, z. B. „Sesam öffne dich, Stehlampe an“. Trifft ein Wort mehrere Lichter (z. B. „Keller“), gehen alle an oder aus. Nur im Heim-WLAN.",
  },
  {
    group: "Web",
    say: ["öffne URL www.golem.de in Firefox", "öffne golem punkt de"],
    what: "Öffnet die Webseite im genannten Browser, sonst im Standardbrowser. Die Adresse muss eine Endung wie .de oder .com haben.",
  },
  {
    group: "System",
    say: ["Handy ausschalten", "schalte das Smartphone aus", "Handy neu starten"],
    what: "Öffnet nur das Ausschaltmenü. Du tippst selbst.",
  },
  {
    group: "System",
    say: ["Einstellungen öffnen", "WLAN-Einstellungen", "Bluetooth-Einstellungen"],
    what: "Öffnet die Einstellungsseite. Ein- oder Ausschalten tippst du selbst.",
  },
  {
    group: "Mehrere Befehle",
    say: ["öffne Aimp und spiele Musik", "lauter und dann nächstes Lied"],
    what: "Bis zu drei Befehle, verbunden mit „und“ oder „dann“.",
  },
];
