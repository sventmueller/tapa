## Manjše posodobitve

Posodobitve zdaj prenesejo le tisto, kar se je spremenilo, namesto celotne slike diska, sama slika diska pa je približno za četrtino manjša.

## Hitrejše delovanje

Tipkanje v pozivu ne čaka več na disk: dopolnjevanja, zgodovina ukazov in barve ukazov se pripravijo v ozadju. Tipke dosežejo program tudi takrat, ko ta preplavlja terminal z izpisom, izpis navadnega besedila pa je spet tako hiter kot pred različico 1.0.10. Preklapljanje med zavihki zahteva manj dela, zavihki agentov pa pogovora ne gradijo več znova ob vsaki besedi dolgega odgovora ali vsaki vrstici ukaza, ki se izvaja.

## Manjša poraba pomnilnika

Vsi terminali si delijo en sam predpomnilnik glifov s četrtino nekdanje velikosti. Skrita in prekrita okna vrnejo svoj grafični pomnilnik, plošča Git se zgradi šele ob odprtju, okna delovnega prostora, ki ni bil prikazan 15 minut, pa se sprostijo. Pogovori agentov hranijo manj dokončanih pogledov.

## Večja zanesljivost

Programi ne morejo več zamrzniti ali sesuti Tape s slikami, registriranimi glifi ali 3D-modeli: datoteke in slike se nalagajo v ozadju s časovno omejitvijo, animacije, glifi in modeli pa ostanejo znotraj omejitev pomnilnika. Delovni prostori se shranijo 30 sekund po spremembi, ne šele ob zapiranju Tape, shranjeno stanje, ki ga ni mogoče prebrati, pa se odloži na stran, namesto da bi se prepisalo. Poškodovane datoteke z nastavitvami agentov se ne ponastavijo več, drugi primerek Tape pa ne prevzema več pozivov za geslo SSH prvega. Ko v ozadju odpove kak del Tape, se prizadeti zavihek čisto konča, napaka pa se zapiše v dnevnik.
