## Säkerhet

I en arbetsyta som inte är betrodd kör Git inte längre ett program som anges i inställningarna för en undermodul som `.gitmodules` inte listar, och ett repositorys inställningar kan inte längre få Tapa att läsa gigabyte med data. Tapa läser nu ett repositorys `.git`-filer exakt som Git gör.

## Rättningar

Att ändra storlek på ett fönster medan historiken är bakåtrullad får inte längre Tapa att krascha. Ett program som skickar mer än 64 kB till urklipp lämnar inte längre en avkapad del där; Tapa ignorerar hela begäran. Inloggning i Codex, eller på en MCP-server via Codex, talar nu om huruvida den lyckades, och en öppen lista över MCP-servrar visar det nya läget. Om något går fel medan Tapa frågar om osparade filer förblir fönstret öppet i stället för att stängas utan frågan. Ett sällsynt fall där terminalen kort visade en äldre skärm efter rullning eller storleksändring är åtgärdat.

## Pålitligare

Ett fel medan Tapa hanterar ett meddelande från en agent avslutar inte längre en Codex- eller OpenCode-session. Fel i bakgrunden hamnar nu i systemloggen, där Console.app visar dem, i stället för att gå förlorade. En ändring i inställningsfönstret tillämpas en gång i stället för två.
