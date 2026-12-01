## Zabezpečení

V pracovním prostoru, kterému nedůvěřujete, už Git nespouští program uvedený v nastavení submodulu, který `.gitmodules` neuvádí, a nastavení repozitáře už nemůže způsobit, že Tapa načte gigabajty dat. Tapa nyní čte soubory `.git` repozitáře přesně tak jako Git.

## Opravy

Změna velikosti okna při posunutí zpět v historii už nezpůsobí pád aplikace Tapa. Program, který do schránky pošle více než 64 kB, v ní už nezanechá useknutou část; Tapa celý požadavek ignoruje. Přihlášení do Codexu nebo přes Codex k serveru MCP nyní oznámí, zda se podařilo, a otevřený seznam serverů MCP ukáže nový stav. Pokud se něco pokazí, zatímco se Tapa ptá na neuložené soubory, okno zůstane otevřené, místo aby se zavřelo bez otázky. Byl opraven vzácný případ, kdy terminál po posouvání nebo změně velikosti krátce zobrazil starší obrazovku.

## Spolehlivější

Chyba při zpracování zprávy agenta už neukončí relaci Codexu ani OpenCode. Chyby na pozadí se nyní místo ztracení zapisují do systémového protokolu, kde je zobrazí Console.app. Změna v okně nastavení se použije jednou místo dvakrát.
