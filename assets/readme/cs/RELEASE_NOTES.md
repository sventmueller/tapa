## Agenti
- Karta Claude, která není vidět, už nezastaví příkazy a agenty, kteří ještě běží na pozadí; dosud je Tapa mohl po třech minutách ukončit.
- Co napíšete, zatímco Codex pracuje, jde rovnou do probíhajícího tahu a nečeká na jeho konec, stejně jako u Claude Code.
- Zprávy, které ještě neodešly, i koncept ve vstupním poli přečkají ukončení Tapa a po dalším spuštění jsou zase k dispozici.
- Než se relace spustí znovu, třeba při přepnutí sandboxu nebo přetočení zpět, Tapa se zeptá, pokud na jejím pozadí ještě běží příkazy nebo agenti.
- Tlačítko odeslání funguje také během diktování: ukončí ho a odešle text, jakmile je k dispozici.
- Ověřeno s Claude Code 2.1.352, Codex 0.179.0 a OpenCode 2.6.4.
