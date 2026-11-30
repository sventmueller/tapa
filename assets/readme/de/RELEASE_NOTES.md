## Kleinere Updates

Updates laden jetzt nur noch, was sich geändert hat, statt des ganzen Disk-Images, und das Disk-Image selbst ist rund ein Viertel kleiner.

## Schneller

Tippen am Prompt wartet nicht mehr auf die Festplatte: Vervollständigungen, Befehlsverlauf und Befehlsfarben werden im Hintergrund vorbereitet. Tasten erreichen ein Programm auch dann, wenn es das Terminal mit Ausgabe flutet, und reine Textausgabe ist wieder so schnell wie vor 1.0.10. Der Wechsel zwischen Tabs hat weniger zu tun, und Agent-Tabs bauen ein Gespräch nicht mehr bei jedem Wort einer langen Antwort oder jeder Zeile eines laufenden Befehls neu auf.

## Weniger Speicher

Alle Terminals teilen sich einen Glyphen-Zwischenspeicher mit einem Viertel der bisherigen Größe. Verborgene und verdeckte Fenster geben ihren Grafikspeicher zurück, das Git-Panel entsteht erst beim Öffnen, und die Fenster eines Arbeitsbereichs, der 15 Minuten nicht zu sehen war, werden freigegeben. Agent-Gespräche halten weniger fertige Ansichten vor.

## Zuverlässiger

Programme können Tapa nicht mehr mit Bildern, registrierten Glyphen oder 3D-Modellen einfrieren oder zum Absturz bringen: Dateien und Bilder laden im Hintergrund mit einer Zeitgrenze, und Animationen, Glyphen und Modelle bleiben in festen Speichergrenzen. Arbeitsbereiche werden 30 Sekunden nach einer Änderung gesichert, nicht erst beim Beenden, und ein gesicherter Zustand, der sich nicht lesen lässt, wird beiseitegelegt statt überschrieben. Beschädigte Einstellungsdateien der Agenten werden nicht mehr zurückgesetzt, und eine zweite Tapa-Instanz übernimmt nicht mehr die SSH-Passwortabfragen der ersten. Scheitert ein Teil von Tapa im Hintergrund, endet der betroffene Tab sauber und der Fehler landet im Protokoll.
