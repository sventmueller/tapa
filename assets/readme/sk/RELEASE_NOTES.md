## Menšie aktualizácie

Aktualizácie teraz sťahujú len to, čo sa zmenilo, namiesto celého obrazu disku, a samotný obraz disku je približne o štvrtinu menší.

## Rýchlejšie

Písanie pri výzve už nečaká na disk: dopĺňanie, história príkazov a farby príkazov sa pripravujú na pozadí. Klávesy sa k programu dostanú, aj keď zahlcuje terminál výstupom, a výstup obyčajného textu je opäť taký rýchly ako pred verziou 1.0.10. Prepínanie tabov dá menej práce a taby agentov už nezostavujú konverzáciu nanovo pri každom slove dlhej odpovede alebo každom riadku bežiaceho príkazu.

## Menej pamäte

Všetky terminály zdieľajú jednu vyrovnávaciu pamäť glyfov so štvrtinovou veľkosťou oproti predchádzajúcej. Skryté a zakryté okná vracajú svoju grafickú pamäť, panel Git sa zostaví až pri otvorení a okná pracovného priestoru, ktorý nebol 15 minút zobrazený, sa uvoľnia. Konverzácie agentov si ponechávajú menej hotových zobrazení.

## Spoľahlivejšie

Programy už nemôžu Tapu zmraziť ani zhodiť obrázkami, registrovanými glyfmi alebo 3D modelmi: súbory a obrázky sa načítavajú na pozadí s časovým limitom a animácie, glyfy a modely zostávajú v medziach pamäte. Pracovné priestory sa ukladajú 30 sekúnd po zmene, nie až pri ukončení Tapy, a uložený stav, ktorý sa nedá prečítať, sa odloží nabok namiesto prepísania. Poškodené súbory nastavení agentov sa už neresetujú a druhá inštancia Tapy už nepreberá výzvy na zadanie hesla SSH tej prvej. Keď na pozadí zlyhá niektorá časť Tapy, dotknutý tab sa čisto ukončí a chyba sa zapíše do logu.
