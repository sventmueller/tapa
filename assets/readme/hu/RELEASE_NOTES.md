## Biztonság

Egy nem megbízható munkaterületen a Git már nem futtat olyan programot, amelyet egy olyan almodul beállításai neveznek meg, amelyet a `.gitmodules` nem sorol fel, és egy tároló beállításai már nem tudják rávenni a Tapát gigabájtnyi adat beolvasására. A Tapa mostantól pontosan úgy olvassa egy tároló `.git` fájljait, mint a Git.

## Javítások

Az ablak átméretezése, miközben az előzmények vissza vannak görgetve, már nem okozza a Tapa összeomlását. Az a program, amely 64 KB-nál többet küld a vágólapra, már nem hagy ott levágott részt; a Tapa a teljes kérést figyelmen kívül hagyja. A Codexbe, illetve a Codexen keresztül egy MCP-kiszolgálóra való bejelentkezés most jelzi, hogy sikerült-e, és az MCP-kiszolgálók megnyitott listája az új állapotot mutatja. Ha valami hiba történik, miközben a Tapa a nem mentett fájlokról kérdez, az ablak nyitva marad ahelyett, hogy kérdés nélkül bezárulna. Javítottunk egy ritka esetet, amikor a terminál görgetés vagy átméretezés után rövid ideig egy korábbi képernyőt mutatott.

## Megbízhatóbb működés

Ha hiba történik, miközben a Tapa egy ügynök üzenetét dolgozza fel, az már nem zárja le a Codex- vagy OpenCode-munkamenetet. A háttérben történt hibák mostantól nem vesznek el, hanem a rendszernaplóba kerülnek, ahol a Console.app megjeleníti őket. A beállítások ablakában végzett módosítás kétszer helyett egyszer lép életbe.
