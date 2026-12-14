## Fenster
- Wechselst du im Vollbild vom letzten Tab eines Fensters weg, bleibt kein Standbild mehr über dem Space stehen; das Fenster schließt sich erst, wenn der neue vordere Tab ausgewählt ist.
- Das Einstellungsfenster folgt der Textgröße der Oberfläche, und das Konten-Symbol in der Symbolleiste zeigt eine Person.

## Terminals und Agenten
- Während Agenten streamen und Terminals ausgeben, haben deine Eingaben Vorrang: Aktualisierungen von Terminals ohne Fokus und von AI-Tabs warten auf deine Eingabe und kommen weiter voran.
- Bei Speicherknappheit gibt Tapa die Agenten-Verläufe, Editor-Layouts und Browserseiten von Tabs frei, die eine Weile nicht zu sehen waren, neben den Fenstern von Arbeitsbereichen außerhalb des Bildschirms; Verlauf, Terminalinhalt, Auswahlen und ungesicherter Text bleiben erhalten.
- Geschlossene Terminals und AI-Tabs geben ihren Speicher sofort frei, und der Kopiermodus des Terminals hält keine zweite Kopie des Verlaufs mehr.
- Der Schlüssel des Kontos wird abseits des Hauptthreads gelesen, und Mitschnitte des Agentenverkehrs werden nach 7 Tagen gelöscht.

## iPhone
- Das iPhone wechselt zwischen deinen Agenten-Konten und zeigt den Verbrauch jeder Anmeldung.
- Freigabeanfragen von Claude-Sitzungen lassen sich auf dem iPhone mit jeder Option der Karte beantworten, etwa einen Befehl für die ganze Sitzung zu erlauben.

## Zuverlässigkeit
- Eine abgeschnittene oder zu große Ausgabe von Git und der Befehlsvorschläge gilt als Fehler statt als Teilergebnis.
- Eine geänderte Einstellung gilt, sobald sie gesichert ist; schlägt das Sichern fehl, bleibt der bisherige Wert, und Tapa wartet beim Beenden, bis die Einstellungen geschrieben sind.
- Diagnosedaten werden in app.log geschrieben.
