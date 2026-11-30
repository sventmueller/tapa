## Menší aktualizace

Aktualizace nyní stahují jen to, co se změnilo, místo celého obrazu disku, a samotný obraz disku je zhruba o čtvrtinu menší.

## Rychlejší

Psaní u výzvy už nečeká na disk: doplňování, historie příkazů a barvy příkazů se připravují na pozadí. Klávesy se k programu dostanou, i když zahlcuje terminál výstupem, a výstup prostého textu je opět stejně rychlý jako před verzí 1.0.10. Přepínání panelů dá méně práce a panely agentů už nesestavují konverzaci znovu při každém slově dlouhé odpovědi nebo každém řádku běžícího příkazu.

## Méně paměti

Všechny terminály sdílejí jednu mezipaměť glyfů o čtvrtinové velikosti oproti dřívějšku. Skrytá a zakrytá okna vracejí svou grafickou paměť, panel Git se sestaví až při otevření a okna pracovního prostoru, který nebyl 15 minut zobrazen, se uvolní. Konverzace agentů si ponechávají méně hotových zobrazení.

## Spolehlivější

Programy už nemohou Tapu zmrazit ani shodit obrázky, registrovanými glyfy nebo 3D modely: soubory a obrázky se načítají na pozadí s časovým limitem a animace, glyfy a modely zůstávají v mezích paměti. Pracovní prostory se ukládají 30 sekund po změně, ne až při ukončení Tapy, a uložený stav, který nelze přečíst, se odloží stranou, místo aby se přepsal. Poškozené soubory nastavení agentů se už neresetují a druhá instance Tapy už nepřebírá výzvy k zadání hesla SSH té první. Když na pozadí selže některá část Tapy, dotčený panel se čistě ukončí a chyba se zapíše do logu.
