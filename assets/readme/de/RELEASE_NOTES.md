## Sicherheit

In einem Arbeitsbereich, dem du nicht vertraust, führt Git kein Programm mehr aus, das in den Einstellungen eines Submoduls steht, das `.gitmodules` nicht nennt, und die Einstellungen eines Repositorys können Tapa nicht mehr Gigabytes lesen lassen. Tapa liest die `.git`-Dateien eines Repositorys jetzt genau so wie Git.

## Fehlerbehebungen

Ein Fenster zu vergrößern oder zu verkleinern, während im Verlauf zurückgescrollt ist, bringt Tapa nicht mehr zum Absturz. Ein Programm, das mehr als 64 KB in die Zwischenablage schickt, hinterlässt dort keinen abgeschnittenen Teil mehr; Tapa übergeht die ganze Anfrage. Die Anmeldung bei Codex oder über Codex bei einem MCP-Server meldet jetzt, ob sie geklappt hat, und eine offene Liste der MCP-Server zeigt den neuen Stand. Geht etwas schief, während Tapa nach ungesicherten Dateien fragt, bleibt das Fenster offen, statt sich ohne die Frage zu schließen. Ein seltener Fall, in dem das Terminal nach dem Scrollen oder einer Größenänderung kurz einen älteren Bildschirm zeigte, ist behoben.

## Zuverlässiger

Ein Fehler, während Tapa eine Nachricht eines Agenten verarbeitet, beendet keine Codex- oder OpenCode-Sitzung mehr. Fehler im Hintergrund landen jetzt im Systemprotokoll, wo die Konsole sie zeigt, statt verloren zu gehen. Eine Änderung im Einstellungsfenster wird einmal statt zweimal übernommen.
