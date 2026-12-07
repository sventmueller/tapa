## Agenter

- I en Claude-flik öppnar /mcp MCP-översikten och ett ensamt /config inställningarna, nu när Claude Code själv erbjuder båda; långa namn i agenternas fönster radbryts i stället för att kortas av.
- En återupptagen Claude-session behåller varje posts egen tid, en omdöpt Claude-session kommer tillbaka efter en omstart, och en misslyckad start av Claude visar sitt fel bara en gång.
- En tillbakaspolad Codex- eller OpenCode-flik kommer tillbaka efter en omstart med sin egen agent, och listan över sessioner att återuppta visar varje konversation bara en gång.
- Ett fel från OpenCode visas bara en gång och erbjuder inte längre inloggning i Claude.

## Redigerare

- Skift-Tabb minskar indraget för de berörda raderna en nivå i ett enda ångra-steg, så att Skift-Tabb ångrar Tabb; Retur drar in efter orden som öppnar ett block, och orden som stänger det går tillbaka till djupet där det började.
- Skrivande vid flera markörer ångras som skrivande vid en, och ett dubbelt mellanslag i kod blir inte längre en punkt.
- En fil öppnas med markören i början; en fil som inte kan läsas som den är, till exempel en Latin-1-fil, säger varför den öppnas skrivskyddad, och fältet för en fil som ändrats eller raderats utanför Tapa behåller sina knappar vid högerkanten.
- Vid stängning med osparade ändringar i en enda fil nämner frågan den filen och erbjuder ”Spara”.

## Filer

- Panelen Filer säger ”Mappen hittades inte” när dess mapp byter namn eller raderas och visar den igen så snart den är tillbaka; en mapp utan läsbehörighet säger det.
- Filer som Git spårar visas inte längre som ignorerade när en ignoreringsregel täcker dem.
- Ett dubbelklick behåller en fil i en egen flik, och på språk som läses från höger till vänster pekar mapparnas pilar åt rätt håll.

## Terminal, flikar och Git

- Ett klick på raden med ett hopfällt kommandoblocks dolda rader fäller ut det, och fältet för ett kommandoblock täcker inte längre kommandot.
- Efter en omstart med återställda arbetsytor når klick i flikfältet fliken under pekaren.
- Efter ett nekat grenbyte visar Git-panelen den aktuella grenen igen.

## Fjärranslutna arbetsytor

- Anslutningsdialogen säger att Git och projektets andra program körs på servern så snart du tillåter det.

## Säkerhet

- JSON läses med serde_json 1.0.157, som åtgärdar två publicerade sårbarheter vid tolkning av opålitlig indata (RUSTSEC-2026-0649, RUSTSEC-2026-0650).
