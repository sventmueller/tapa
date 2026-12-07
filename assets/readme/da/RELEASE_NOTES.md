## Agenter

- I en Claude-fane åbner /mcp MCP-oversigten og en bar /config indstillingerne, nu hvor Claude Code selv tilbyder begge; lange navne i agenternes vinduer ombrydes i stedet for at blive afkortet.
- En genoptaget Claude-session beholder hvert punkts eget klokkeslæt, en omdøbt Claude-session kommer tilbage efter en genstart, og en mislykket start af Claude viser sin fejl kun én gang.
- En tilbagespolet Codex- eller OpenCode-fane kommer tilbage efter en genstart med sin egen agent, og listen over sessioner, der kan genoptages, viser hver samtale kun én gang.
- En fejl fra OpenCode vises kun én gang og tilbyder ikke længere at logge ind på Claude.

## Editor

- Skift-Tab rykker de berørte linjer ét niveau ud i ét fortryd-trin, så Skift-Tab fortryder Tab; Retur rykker ind efter de ord, der åbner en blok, og de ord, der lukker den, går tilbage til dybden af dens start.
- Skrivning ved flere markører fortrydes som skrivning ved én, og et dobbelt mellemrum i kode bliver ikke længere til et punktum.
- En fil åbner med markøren i starten; en fil, der ikke kan læses, som den er, fx en Latin-1-fil, siger, hvorfor den åbner skrivebeskyttet, og bjælken for en fil, der er ændret eller slettet uden for Tapa, beholder sine knapper i højre kant.
- Ved lukning med ikke-gemte ændringer i én fil nævner spørgsmålet den fil og tilbyder “Gem”.

## Filer

- Panelet Filer siger “Mappen blev ikke fundet”, når dets mappe omdøbes eller slettes, og viser den igen, så snart den er tilbage; en mappe uden læseadgang siger det.
- Filer, som Git følger, vises ikke længere som ignorerede, når en ignoreringsregel dækker dem.
- Et dobbeltklik beholder en fil i sin egen fane, og i sprog, der læses fra højre mod venstre, peger mappernes pile den rigtige vej.

## Terminal, faner og Git

- Et klik på linjen med en sammenfoldet kommandoblok skjulte linjer folder den ud, og bjælken på en kommandoblok dækker ikke længere kommandoen.
- Efter en genstart med gendannede arbejdsområder rammer klik på fanelinjen fanen under markøren.
- Efter et afvist skift af gren viser Git-panelet igen den aktuelle gren.

## Fjerne arbejdsområder

- Forbindelsesdialogen siger, at Git og projektets andre programmer kører på serveren, så snart du tillader det.

## Sikkerhed

- JSON læses med serde_json 1.0.157, som retter to offentliggjorte sårbarheder ved læsning af upålidelige data (RUSTSEC-2026-0649, RUSTSEC-2026-0650).
