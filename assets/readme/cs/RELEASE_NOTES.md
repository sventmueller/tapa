## Panely a okna

- „Zobrazit další panel“ a „Zobrazit předchozí panel“ (⇧⌘] a ⇧⌘[) nyní fungují i tehdy, když je vpředu okno Nastavení.
- Příkaz z nabídky zvolený ve chvíli, kdy je Tapa za jinou aplikací, už nemíří do okna, které není na obrazovce.

## Nastavení

- Sekce „Agenti“ udržuje řádek registru i své agenty aktuální, i když se okno Nastavení otevře podruhé.
- Chybně napsané nastavení se hlásí celým názvem, například `window.sidbar`, a chybná hodnota vrátí jen toto nastavení, ne celou jeho sekci.
- Čísla mimo svůj rozsah, například nula sloupců nebo záporná velikost písma, se s varováním vrátí do rozsahu.
- Neúspěšný zápis už nemůže zanechat soubor nastavení prázdný.

## Obnovená okna

- Poškozený klíč v klíčence už natrvalo nebrání obnovení oken; Tapa vytvoří nový klíč a ztratí se jen stav uložený pod tím poškozeným.

## Oznámení

- Tlačítka a odpovědi oznámení na ploše, která posílají programy, se už neztrácejí, jakmile jich bylo zobrazeno víc než 256.
