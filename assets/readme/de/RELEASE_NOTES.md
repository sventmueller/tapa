## Tabs und Fenster

- „Nächsten Tab zeigen“ und „Vorherigen Tab zeigen“ (⇧⌘] und ⇧⌘[) wirken jetzt auch, während das Einstellungsfenster vorne ist.
- Ein Menübefehl, den man wählt, während Tapa hinter einer anderen App liegt, geht nicht mehr an ein Fenster, das nicht auf dem Bildschirm ist.

## Einstellungen

- Die Seite „Agenten“ hält ihre Register-Zeile und ihre Agenten auch dann aktuell, wenn das Einstellungsfenster ein zweites Mal geöffnet wird.
- Eine falsch geschriebene Einstellung wird mit ihrem vollen Namen gemeldet, etwa `window.sidbar`, und ein falscher Wert setzt nur diese Einstellung zurück statt ihres ganzen Abschnitts.
- Zahlen außerhalb ihres Bereichs, etwa null Spalten oder eine negative Schriftgröße, werden mit einer Warnung in den Bereich geholt.
- Ein gescheitertes Schreiben kann die Einstellungsdatei nicht mehr leer zurücklassen.

## Wiederhergestellte Fenster

- Ein beschädigter Schlüssel im Schlüsselbund verhindert die Wiederherstellung der Fenster nicht mehr dauerhaft; Tapa legt einen neuen Schlüssel an, und nur der unter dem beschädigten gespeicherte Stand geht verloren.

## Mitteilungen

- Buttons und Rückmeldungen von Mitteilungen, die Programme senden, gehen nicht mehr verloren, sobald mehr als 256 gezeigt wurden.
