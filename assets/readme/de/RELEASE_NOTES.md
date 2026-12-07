## Agenten

- In einem Claude-Tab öffnet /mcp die MCP-Übersicht und ein bloßes /config die Einstellungen, seit Claude Code beide selbst anbietet; lange Namen in den Agenten-Dialogen werden umbrochen statt abgeschnitten.
- Eine fortgesetzte Claude-Sitzung behält die eigene Uhrzeit jedes Eintrags, eine umbenannte Claude-Sitzung kommt nach einem Neustart wieder, und ein gescheiterter Start von Claude zeigt seinen Fehler nur einmal.
- Ein zurückgespulter Codex- oder OpenCode-Tab kommt nach einem Neustart mit seinem eigenen Agenten zurück, und die Liste der fortsetzbaren Sitzungen zeigt jede Unterhaltung nur einmal.
- Ein Fehler von OpenCode erscheint nur einmal und bietet nicht mehr an, sich bei Claude anzumelden.

## Editor

- Shift-Tab rückt die betroffenen Zeilen in einem einzigen Rückgängig-Schritt um eine Ebene aus, sodass Shift-Tab ein Tab aufhebt; Enter rückt nach den Wörtern ein, die einen Block öffnen, und die Wörter, die ihn schließen, kehren auf die Tiefe seines Anfangs zurück.
- Tippen an mehreren Cursorn lässt sich so rückgängig machen wie Tippen an einem, und ein doppeltes Leerzeichen im Code wird nicht mehr zum Punkt.
- Eine Datei öffnet mit dem Cursor am Anfang; eine Datei, die sich nicht unverändert lesen lässt, etwa eine in Latin-1, sagt, warum sie nur lesbar öffnet, und die Leiste einer außerhalb von Tapa geänderten oder gelöschten Datei behält ihre Tasten am rechten Rand.
- Beim Schließen mit ungesicherten Änderungen in nur einer Datei nennt die Frage diese Datei und bietet „Sichern“ an.

## Dateien

- Das Dateien-Panel meldet „Ordner nicht gefunden“, wenn sein Ordner umbenannt oder gelöscht wird, und zeigt ihn wieder, sobald er zurück ist; ein Ordner ohne Leserecht sagt das.
- Dateien, die Git verfolgt, erscheinen nicht mehr als ignoriert, wenn eine Ignore-Regel sie abdeckt.
- Ein Doppelklick behält eine Datei in einem eigenen Tab, und in Sprachen, die von rechts nach links laufen, zeigen die Pfeile der Ordner in die richtige Richtung.

## Terminal, Tabs und Git

- Ein Klick auf die Zeile mit den ausgeblendeten Zeilen eines zugeklappten Befehlsblocks klappt ihn auf, und die Leiste eines Befehlsblocks verdeckt den Befehl nicht mehr.
- Nach einem Neustart mit wiederhergestellten Arbeitsbereichen treffen Klicks auf die Tableiste den Tab unter dem Zeiger.
- Nach einem verweigerten Branch-Wechsel zeigt das Git-Panel wieder den aktuellen Branch.

## Entfernte Arbeitsbereiche

- Der Verbindungsdialog sagt, dass Git und die anderen Programme des Projekts auf dem Server laufen, sobald du es erlaubst.

## Sicherheit

- JSON wird mit serde_json 1.0.157 gelesen, das zwei veröffentlichte Schwachstellen beim Lesen nicht vertrauenswürdiger Eingaben behebt (RUSTSEC-2026-0649, RUSTSEC-2026-0650).
