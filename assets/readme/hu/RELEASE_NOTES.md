## Ügynökök

- Egy Claude-lapon a /mcp megnyitja az MCP-áttekintést, az önmagában álló /config pedig a beállításokat, mivel a Claude Code most már maga kínálja mindkettőt; az ügynökök ablakaiban a hosszú nevek tördelődnek, ahelyett hogy levágódnának.
- A folytatott Claude-munkamenet megtartja minden bejegyzés saját idejét, az átnevezett Claude-munkamenet újraindítás után visszatér, a Claude sikertelen indítása pedig csak egyszer mutatja a hibáját.
- A visszatekert Codex- vagy OpenCode-lap újraindítás után a saját ügynökével tér vissza, a folytatható munkamenetek listája pedig minden beszélgetést csak egyszer mutat.
- Az OpenCode hibája csak egyszer jelenik meg, és már nem ajánlja fel a bejelentkezést a Claude-ba.

## Szerkesztő

- A Shift-Tab egy szinttel csökkenti az érintett sorok behúzását egyetlen visszavonási lépésben, így a Shift-Tab visszavonja a Tabot; az Enter behúz a blokkot nyitó szavak után, a blokkot záró szavak pedig visszaállnak a kezdete mélységére.
- A több kurzornál történő gépelés ugyanúgy vonható vissza, mint az egy kurzornál történő, és a kódban a dupla szóköz már nem válik ponttá.
- A fájl a kurzorral az elején nyílik meg; az a fájl, amely nem olvasható be változatlanul, például egy Latin-1 kódolású, megmondja, miért nyílik csak olvashatóan, a Tapán kívül módosított vagy törölt fájl sávja pedig a jobb szélen tartja a gombjait.
- Ha csak egy fájlban vannak mentetlen módosítások, bezáráskor a kérdés megnevezi ezt a fájlt, és a „Mentés” lehetőséget kínálja.

## Fájlok

- A Fájlok panel „A mappa nem található” üzenetet mutat, ha a mappáját átnevezik vagy törlik, és újra megjeleníti, amint visszakerül; az olvasási jog nélküli mappa ezt jelzi.
- A Git által követett fájlok már nem jelennek meg kihagyottként, ha egy kihagyási szabály lefedi őket.
- A dupla kattintás a fájlt a saját lapján tartja, a jobbról balra írt nyelvekben pedig a mappák nyilai a helyes irányba mutatnak.

## Terminál, lapok és Git

- Egy összecsukott parancsblokk rejtett sorainak sorára kattintva a blokk kinyílik, és a parancsblokk sávja már nem takarja el a parancsot.
- Visszaállított munkaterületekkel történő újraindítás után a lapsávon a kattintások a mutató alatti lapot érik el.
- Elutasított ágváltás után a Git panel ismét az aktuális ágat mutatja.

## Távoli munkaterületek

- A kapcsolódási párbeszédablak közli, hogy a Git és a projekt többi programja a kiszolgálón fut, amint engedélyezed.

## Biztonság

- A JSON beolvasása a serde_json 1.0.157-tel történik, amely két közzétett sebezhetőséget javít a nem megbízható bemenet feldolgozásában (RUSTSEC-2026-0649, RUSTSEC-2026-0650).
