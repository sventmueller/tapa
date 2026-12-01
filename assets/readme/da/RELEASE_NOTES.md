## Sikkerhed

I et arbejdsområde, som ikke er betroet, kører Git ikke længere et program, der er nævnt i indstillingerne for et undermodul, som `.gitmodules` ikke nævner, og et repositorys indstillinger kan ikke længere få Tapa til at læse gigabytes. Tapa læser nu et repositorys `.git`-filer præcis som Git.

## Rettelser

Hvis man ændrer størrelsen på et vindue, mens historikken er rullet tilbage, går Tapa ikke længere ned. Et program, der sender mere end 64 KB til udklipsholderen, efterlader ikke længere en afskåret del af det der; Tapa ignorerer hele anmodningen. Login til Codex, eller til en MCP-server via Codex, fortæller nu, om det lykkedes, og en åben liste over MCP-servere viser den nye tilstand. Hvis noget går galt, mens Tapa spørger om ikke-gemte filer, forbliver vinduet åbent i stedet for at lukke uden spørgsmålet. Et sjældent tilfælde, hvor terminalen kortvarigt viste en ældre skærm efter rulning eller ændring af størrelse, er rettet.

## Mere pålidelig

En fejl, mens Tapa behandler en besked fra en agent, afslutter ikke længere en Codex- eller OpenCode-session. Fejl i baggrunden havner nu i systemloggen, hvor Console.app viser dem, i stedet for at gå tabt. En ændring i indstillingsvinduet anvendes én gang i stedet for to.
