## Sikkerhet

I et arbeidsområde som ikke er klarert, kjører Git ikke lenger et program som er nevnt i innstillingene til en undermodul som `.gitmodules` ikke nevner, og innstillingene til et repository kan ikke lenger få Tapa til å lese gigabyte med data. Tapa leser nå `.git`-filene i et repository nøyaktig slik Git gjør.

## Rettelser

Å endre størrelsen på et vindu mens historikken er rullet tilbake, får ikke lenger Tapa til å krasje. Et program som sender mer enn 64 KB til utklippstavlen, etterlater ikke lenger en avkuttet del der; Tapa ignorerer hele forespørselen. Pålogging til Codex, eller til en MCP-server via Codex, forteller nå om den lyktes, og en åpen liste over MCP-servere viser den nye tilstanden. Hvis noe går galt mens Tapa spør om filer som ikke er lagret, forblir vinduet åpent i stedet for å lukkes uten spørsmålet. Et sjeldent tilfelle der terminalen kort viste en eldre skjerm etter rulling eller endring av størrelse, er rettet.

## Mer pålitelig

En feil mens Tapa behandler en melding fra en agent, avslutter ikke lenger en Codex- eller OpenCode-økt. Feil i bakgrunnen havner nå i systemloggen, der Console.app viser dem, i stedet for å gå tapt. En endring i innstillingsvinduet tas i bruk én gang i stedet for to.
