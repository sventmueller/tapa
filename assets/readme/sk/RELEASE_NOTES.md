## Zabezpečenie

V pracovnom priestore, ktorému sa nedôveruje, už Git nespúšťa program uvedený v nastaveniach submodulu, ktorý `.gitmodules` neuvádza, a nastavenia repozitára už nemôžu spôsobiť, že Tapa načíta gigabajty údajov. Tapa teraz číta súbory `.git` repozitára presne tak ako Git.

## Opravy

Zmena veľkosti okna pri posunutí späť v histórii už nespôsobí pád aplikácie Tapa. Program, ktorý do schránky pošle viac ako 64 kB, v nej už nenechá odrezanú časť; Tapa celú požiadavku ignoruje. Prihlásenie do Codexu alebo cez Codex na server MCP teraz oznámi, či sa podarilo, a otvorený zoznam serverov MCP ukáže nový stav. Ak sa niečo pokazí, kým sa Tapa pýta na neuložené súbory, okno zostane otvorené namiesto toho, aby sa zavrelo bez otázky. Opravili sme zriedkavý prípad, keď terminál po posúvaní alebo zmene veľkosti nakrátko zobrazil staršiu obrazovku.

## Spoľahlivejšie

Chyba pri spracovaní správy agenta už neukončí reláciu Codexu ani OpenCode. Chyby na pozadí sa teraz namiesto stratenia zapisujú do systémového protokolu, kde ich zobrazí Console.app. Zmena v okne nastavení sa použije raz namiesto dvakrát.
