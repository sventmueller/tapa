## Agenter

- I en Claude-fane åpner /mcp MCP-oversikten og en enkelt /config innstillingene, nå som Claude Code selv tilbyr begge; lange navn i agentenes vinduer brytes i stedet for å kuttes.
- En gjenopptatt Claude-økt beholder hver oppførings eget klokkeslett, en omdøpt Claude-økt kommer tilbake etter en omstart, og en mislykket start av Claude viser feilen sin bare én gang.
- En tilbakespolt Codex- eller OpenCode-fane kommer tilbake etter en omstart med sin egen agent, og listen over økter som kan gjenopptas, viser hver samtale bare én gang.
- En feil fra OpenCode vises bare én gang og tilbyr ikke lenger å logge på Claude.

## Redigeringsprogram

- Skift-Tab flytter de berørte linjene ett nivå ut i ett enkelt angre-trinn, slik at Skift-Tab angrer Tab; Retur rykker inn etter ordene som åpner en blokk, og ordene som lukker den, går tilbake til dybden der den begynte.
- Skriving ved flere markører angres som skriving ved én, og et dobbelt mellomrom i kode blir ikke lenger til et punktum.
- En fil åpnes med markøren i starten; en fil som ikke kan leses slik den er, for eksempel en Latin-1-fil, sier hvorfor den åpnes skrivebeskyttet, og feltet for en fil som er endret eller slettet utenfor Tapa, beholder knappene sine i høyre kant.
- Ved lukking med ulagrede endringer i én fil nevner spørsmålet den filen og tilbyr «Lagre».

## Filer

- Panelet Filer sier «Fant ikke mappen» når mappen får nytt navn eller slettes, og viser den igjen så snart den er tilbake; en mappe uten lesetilgang sier fra om det.
- Filer som Git sporer, vises ikke lenger som ignorert når en ignoreringsregel dekker dem.
- Et dobbeltklikk beholder en fil i en egen fane, og i språk som leses fra høyre mot venstre, peker mappenes piler riktig vei.

## Terminal, faner og Git

- Et klikk på linjen med de skjulte linjene i en sammenslått kommandoblokk folder den ut, og feltet til en kommandoblokk dekker ikke lenger kommandoen.
- Etter en omstart med gjenopprettede arbeidsområder treffer klikk på fanelinjen fanen under pekeren.
- Etter et avvist grenbytte viser Git-panelet den gjeldende grenen igjen.

## Eksterne arbeidsområder

- Tilkoblingsdialogen sier at Git og prosjektets andre programmer kjører på serveren så snart du tillater det.

## Sikkerhet

- JSON leses med serde_json 1.0.157, som retter to publiserte sårbarheter ved lesing av upålitelige data (RUSTSEC-2026-0649, RUSTSEC-2026-0650).
