## Sigurnost

U radnom prostoru kojem se ne vjeruje Git više ne pokreće program naveden u postavkama podmodula koji `.gitmodules` ne navodi, a postavke repozitorija više ne mogu natjerati Tapu da čita gigabajte podataka. Tapa sada čita datoteke `.git` repozitorija točno onako kako to radi Git.

## Ispravci

Promjena veličine prozora dok je povijest pomaknuta unatrag više ne ruši Tapu. Program koji u međuspremnik pošalje više od 64 KB više tamo ne ostavlja odrezani dio; Tapa zanemaruje cijeli zahtjev. Prijava u Codex, ili na MCP poslužitelj putem Codexa, sada javlja je li uspjela, a otvoreni popis MCP poslužitelja prikazuje novo stanje. Ako nešto pođe po zlu dok Tapa pita za nespremljene datoteke, prozor ostaje otvoren umjesto da se zatvori bez pitanja. Ispravljen je rijedak slučaj u kojem je terminal nakon pomicanja ili promjene veličine nakratko prikazivao stariji zaslon.

## Pouzdanije

Pogreška dok Tapa obrađuje poruku agenta više ne prekida sesiju Codexa ili OpenCodea. Pogreške u pozadini sada umjesto da se izgube idu u zapisnik sustava, gdje ih prikazuje Console.app. Promjena u prozoru postavki primjenjuje se jednom umjesto dvaput.
