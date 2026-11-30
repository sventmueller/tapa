## Manja ažuriranja

Ažuriranja sada preuzimaju samo ono što se promijenilo umjesto cijele slike diska, a sama slika diska manja je za otprilike četvrtinu.

## Brže

Tipkanje u odzivniku više ne čeka disk: dovršavanja, povijest naredbi i boje naredbi pripremaju se u pozadini. Tipke stižu do programa čak i dok on preplavljuje terminal izlazom, a izlaz čistog teksta ponovno je brz kao prije verzije 1.0.10. Prebacivanje između kartica traži manje posla, a kartice agenata više ne grade razgovor iznova pri svakoj riječi dugog odgovora ili svakom retku naredbe koja se izvodi.

## Manje memorije

Svi terminali dijele jednu predmemoriju glifova, smanjenu na četvrtinu dosadašnje veličine. Skriveni i prekriveni prozori vraćaju svoju grafičku memoriju, panel Git gradi se tek kad se otvori, a prozori radnog prostora koji nije bio prikazan 15 minuta oslobađaju se. Razgovori agenata čuvaju manje dovršenih prikaza.

## Pouzdanije

Programi više ne mogu zamrznuti ili srušiti Tapu slikama, registriranim glifovima ili 3D modelima: datoteke i slike učitavaju se u pozadini s vremenskim ograničenjem, a animacije, glifovi i modeli ostaju unutar ograničenja memorije. Radni prostori spremaju se 30 sekundi nakon promjene, ne tek pri zatvaranju Tape, a spremljeno stanje koje se ne može pročitati odlaže se na stranu umjesto da se prepiše. Oštećene datoteke postavki agenata više se ne vraćaju na zadano, a druga instanca Tape više ne preuzima upite za SSH lozinku prve. Kada neki dio Tape zakaže u pozadini, zahvaćena kartica uredno se zatvara, a pogreška se zapisuje u zapisnik.
