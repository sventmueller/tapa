## Agenti

- V zavihku Claude /mcp odpre pregled MCP, sam /config pa nastavitve, saj Claude Code zdaj oboje ponuja sam; dolga imena v oknih agentov se prelomijo, namesto da bi se odrezala.
- Nadaljevana seja Claude ohrani lastni čas vsakega vnosa, preimenovana seja Claude se po ponovnem zagonu vrne, neuspel zagon Claude pa svojo napako pokaže le enkrat.
- Previt zavihek Codex ali OpenCode se po ponovnem zagonu vrne s svojim agentom, seznam sej za nadaljevanje pa vsak pogovor pokaže le enkrat.
- Napaka OpenCode se pokaže le enkrat in ne ponuja več prijave v Claude.

## Urejevalnik

- Shift-Tab zmanjša zamik prizadetih vrstic za eno raven v enem samem koraku razveljavitve, tako da Shift-Tab razveljavi Tab; Enter zamakne za besedami, ki odprejo blok, besede, ki ga zaprejo, pa se vrnejo na globino njegovega začetka.
- Tipkanje pri več kazalkah se razveljavi tako kot tipkanje pri eni, dvojni presledek v kodi pa se ne spremeni več v piko.
- Datoteka se odpre s kazalko na začetku; datoteka, ki je ni mogoče prebrati takšne, kot je, na primer datoteka v Latin-1, pove, zakaj se odpre samo za branje, vrstica datoteke, ki je bila spremenjena ali izbrisana zunaj Tape, pa obdrži gumbe ob desnem robu.
- Pri zapiranju z neshranjenimi spremembami v eni sami datoteki vprašanje navede to datoteko in ponudi »Shrani«.

## Datoteke

- Podokno Datoteke sporoči »Mape ni bilo mogoče najti«, ko je njegova mapa preimenovana ali izbrisana, in jo znova pokaže, takoj ko se vrne; mapa brez pravice branja to pove.
- Datoteke, ki jim Git sledi, niso več prikazane kot prezrte, ko jih pokriva pravilo za prezrtje.
- Dvoklik ohrani datoteko v lastnem zavihku, v jezikih, ki se pišejo od desne proti levi, pa puščice map kažejo v pravo smer.

## Terminal, zavihki in Git

- Klik na vrstico s skritimi vrsticami strnjenega bloka ukaza ga razpre, vrstica bloka ukaza pa ne prekriva več ukaza.
- Po ponovnem zagonu z obnovljenimi delovnimi prostori kliki na vrstico zavihkov zadenejo zavihek pod kazalcem.
- Po zavrnjeni zamenjavi veje podokno Git spet pokaže trenutno vejo.

## Oddaljeni delovni prostori

- Pogovorno okno povezave pove, da Git in drugi programi projekta tečejo na strežniku, takoj ko to dovolite.

## Varnost

- JSON se bere s serde_json 1.0.157, ki odpravlja dve objavljeni ranljivosti pri razčlenjevanju nezaupanja vrednih vhodnih podatkov (RUSTSEC-2026-0649, RUSTSEC-2026-0650).
