## Agenti

- Na kartě Claude otevře /mcp přehled MCP a samotné /config nastavení, když teď Claude Code obojí nabízí sám; dlouhé názvy v oknech agentů se zalamují, místo aby se zkracovaly.
- Obnovená relace Claude si ponechá vlastní čas každé položky, přejmenovaná relace Claude se po restartu vrátí a neúspěšné spuštění Claude zobrazí svou chybu jen jednou.
- Přetočená karta Codex nebo OpenCode se po restartu vrátí s vlastním agentem a seznam relací k obnovení ukazuje každou konverzaci jen jednou.
- Chyba OpenCode se zobrazí jen jednou a už nenabízí přihlášení ke Claude.

## Editor

- Shift-Tab zmenší odsazení dotčených řádků o jednu úroveň v jediném kroku zpět, takže Shift-Tab vrátí Tab; Enter odsadí za slovy, která otevírají blok, a slova, která ho uzavírají, se vrátí na hloubku jeho začátku.
- Psaní u více kurzorů se vrací stejně jako psaní u jednoho a dvojitá mezera v kódu se už nemění v tečku.
- Soubor se otevře s kurzorem na začátku; soubor, který nelze přečíst tak, jak je, například v kódování Latin-1, řekne, proč se otevírá jen pro čtení, a lišta souboru změněného nebo smazaného mimo Tapu drží svá tlačítka u pravého okraje.
- Při zavírání s neuloženými změnami v jediném souboru otázka tento soubor jmenuje a nabídne „Uložit“.

## Soubory

- Panel Soubory hlásí „Složka nebyla nalezena“, když je jeho složka přejmenována nebo smazána, a znovu ji zobrazí, jakmile se vrátí; složka bez oprávnění ke čtení to oznámí.
- Soubory, které Git sleduje, se už nezobrazují jako ignorované, když je pokrývá pravidlo ignorování.
- Dvojité kliknutí ponechá soubor na vlastní kartě a v jazycích psaných zprava doleva ukazují šipky složek správným směrem.

## Terminál, karty a Git

- Kliknutí na řádek se skrytými řádky sbaleného bloku příkazu ho rozbalí a lišta bloku příkazu už nezakrývá příkaz.
- Po restartu s obnovenými pracovními prostory trefí kliknutí na liště karet kartu pod ukazatelem.
- Po odmítnutém přepnutí větve ukazuje panel Git opět aktuální větev.

## Vzdálené pracovní prostory

- Dialog připojení říká, že Git a další programy projektu běží na serveru, jakmile to povolíte.

## Zabezpečení

- JSON se čte pomocí serde_json 1.0.157, který opravuje dvě zveřejněné zranitelnosti při zpracování nedůvěryhodného vstupu (RUSTSEC-2026-0649, RUSTSEC-2026-0650).
