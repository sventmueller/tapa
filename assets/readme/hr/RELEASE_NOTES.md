## Agenti

- U kartici Claude /mcp otvara pregled MCP-a, a sam /config postavke, sada kada Claude Code sam nudi oboje; dugi nazivi u prozorima agenata prelamaju se umjesto da se skraćuju.
- Nastavljena sesija Claudea zadržava vlastito vrijeme svakog unosa, preimenovana sesija Claudea vraća se nakon ponovnog pokretanja, a neuspjelo pokretanje Claudea prikazuje svoju pogrešku samo jednom.
- Premotana kartica Codexa ili OpenCodea vraća se nakon ponovnog pokretanja sa svojim agentom, a popis sesija za nastavak prikazuje svaki razgovor samo jednom.
- Pogreška OpenCodea pojavljuje se samo jednom i više ne nudi prijavu u Claude.

## Uređivač

- Shift-Tab smanjuje uvlaku zahvaćenih redaka za jednu razinu u jednom koraku poništavanja, pa Shift-Tab poništava Tab; Enter uvlači nakon riječi koje otvaraju blok, a riječi koje ga zatvaraju vraćaju se na dubinu njegova početka.
- Tipkanje na više pokazivača poništava se kao tipkanje na jednom, a dvostruki razmak u kodu više se ne pretvara u točku.
- Datoteka se otvara s pokazivačem na početku; datoteka koja se ne može pročitati takva kakva jest, primjerice u kodiranju Latin-1, kaže zašto se otvara samo za čitanje, a traka datoteke promijenjene ili izbrisane izvan Tape zadržava gumbe uz desni rub.
- Pri zatvaranju s nespremljenim promjenama u samo jednoj datoteci pitanje imenuje tu datoteku i nudi „Spremi”.

## Datoteke

- Ploča Datoteke javlja „Mapa nije pronađena” kada se njezina mapa preimenuje ili izbriše i ponovno je prikazuje čim se vrati; mapa bez prava čitanja to kaže.
- Datoteke koje Git prati više se ne prikazuju kao zanemarene kada ih pokriva pravilo zanemarivanja.
- Dvostruki klik zadržava datoteku u vlastitoj kartici, a u jezicima koji se pišu zdesna nalijevo strelice mapa pokazuju u pravom smjeru.

## Terminal, kartice i Git

- Klik na redak sa skrivenim redcima sažetog bloka naredbe proširuje ga, a traka bloka naredbe više ne prekriva naredbu.
- Nakon ponovnog pokretanja s vraćenim radnim prostorima klikovi na traku kartica pogađaju karticu ispod pokazivača.
- Nakon odbijene promjene grane ploča Git ponovno prikazuje trenutačnu granu.

## Udaljeni radni prostori

- Dijalog povezivanja kaže da Git i ostali programi projekta rade na poslužitelju čim to dopustite.

## Sigurnost

- JSON se čita pomoću serde_json 1.0.157, koji ispravlja dvije objavljene ranjivosti pri raščlanjivanju nepouzdanog unosa (RUSTSEC-2026-0649, RUSTSEC-2026-0650).
