## Agenti

- Na karte Claude otvorí /mcp prehľad MCP a samotné /config nastavenia, keďže Claude Code teraz ponúka oboje sám; dlhé názvy v oknách agentov sa zalamujú namiesto toho, aby sa skracovali.
- Obnovená relácia Claude si zachová vlastný čas každej položky, premenovaná relácia Claude sa po reštarte vráti a neúspešné spustenie Claude zobrazí svoju chybu len raz.
- Pretočená karta Codex alebo OpenCode sa po reštarte vráti s vlastným agentom a zoznam relácií na obnovenie ukazuje každú konverzáciu len raz.
- Chyba OpenCode sa zobrazí len raz a už neponúka prihlásenie do Claude.

## Editor

- Shift-Tab zmenší odsadenie dotknutých riadkov o jednu úroveň v jedinom kroku späť, takže Shift-Tab vráti Tab; Enter odsadí za slovami, ktoré otvárajú blok, a slová, ktoré ho zatvárajú, sa vrátia na hĺbku jeho začiatku.
- Písanie pri viacerých kurzoroch sa vracia rovnako ako písanie pri jednom a dvojitá medzera v kóde sa už nemení na bodku.
- Súbor sa otvorí s kurzorom na začiatku; súbor, ktorý sa nedá prečítať tak, ako je, napríklad v kódovaní Latin-1, povie, prečo sa otvára len na čítanie, a lišta súboru zmeneného alebo vymazaného mimo Tapy drží svoje tlačidlá pri pravom okraji.
- Pri zatváraní s neuloženými zmenami v jedinom súbore otázka tento súbor pomenuje a ponúkne „Uložiť“.

## Súbory

- Panel Súbory hlási „Priečinok sa nenašiel“, keď je jeho priečinok premenovaný alebo vymazaný, a znova ho zobrazí, hneď ako sa vráti; priečinok bez oprávnenia na čítanie to oznámi.
- Súbory, ktoré Git sleduje, sa už nezobrazujú ako ignorované, keď ich pokrýva pravidlo ignorovania.
- Dvojité kliknutie ponechá súbor na vlastnej karte a v jazykoch písaných sprava doľava ukazujú šípky priečinkov správnym smerom.

## Terminál, karty a Git

- Kliknutie na riadok so skrytými riadkami zbaleného bloku príkazu ho rozbalí a lišta bloku príkazu už nezakrýva príkaz.
- Po reštarte s obnovenými pracovnými priestormi trafia kliknutia na lište kariet kartu pod ukazovateľom.
- Po odmietnutom prepnutí vetvy ukazuje panel Git opäť aktuálnu vetvu.

## Vzdialené pracovné priestory

- Dialóg pripojenia hovorí, že Git a ďalšie programy projektu bežia na serveri, hneď ako to povolíte.

## Zabezpečenie

- JSON sa číta pomocou serde_json 1.0.157, ktorý opravuje dve zverejnené zraniteľnosti pri spracovaní nedôveryhodného vstupu (RUSTSEC-2026-0649, RUSTSEC-2026-0650).
