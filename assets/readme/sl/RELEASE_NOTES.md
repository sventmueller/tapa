## Varnost

V delovnem prostoru, ki mu ne zaupate, Git ne zažene več programa, navedenega v nastavitvah podmodula, ki ga `.gitmodules` ne navaja, nastavitve repozitorija pa ne morejo več povzročiti, da bi Tapa prebrala gigabajte podatkov. Tapa zdaj bere datoteke `.git` repozitorija natanko tako kot Git.

## Popravki

Spreminjanje velikosti okna, ko je zgodovina pomaknjena nazaj, ne povzroči več sesutja aplikacije Tapa. Program, ki v odložišče pošlje več kot 64 KB, tam ne pusti več odrezanega dela; Tapa prezre celotno zahtevo. Prijava v Codex ali prek Codexa na strežnik MCP zdaj sporoči, ali je uspela, odprt seznam strežnikov MCP pa pokaže novo stanje. Če gre kaj narobe, medtem ko Tapa sprašuje o neshranjenih datotekah, okno ostane odprto, namesto da bi se zaprlo brez vprašanja. Odpravljen je redek primer, ko je terminal po pomikanju ali spremembi velikosti za trenutek prikazal starejši zaslon.

## Večja zanesljivost

Napaka med obdelavo sporočila agenta ne konča več seje Codex ali OpenCode. Napake v ozadju se zdaj ne izgubijo, ampak se zapišejo v sistemski dnevnik, kjer jih prikaže Console.app. Sprememba v oknu nastavitev se uporabi enkrat namesto dvakrat.
