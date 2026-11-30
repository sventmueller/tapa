## Mindre opdateringer

Opdateringer henter nu kun det, der er ændret, i stedet for hele diskbilledet, og selve diskbilledet er omkring en fjerdedel mindre.

## Hurtigere

Skrivning ved prompten venter ikke længere på disken: fuldførelser, kommandohistorikken og kommandofarver forberedes i baggrunden. Taster når frem til et program, selv mens det oversvømmer terminalen med output, og rent tekstoutput er igen lige så hurtigt som før 1.0.10. Skift mellem faner kræver mindre arbejde, og agentfaner genopbygger ikke længere en samtale ved hvert ord i et langt svar eller hver linje i en kørende kommando.

## Mindre hukommelse

Alle terminaler deler én glyfcache på en fjerdedel af den tidligere størrelse. Skjulte og tildækkede vinduer giver deres grafikhukommelse tilbage, Git-panelet bygges først, når det åbnes, og vinduerne i et arbejdsområde, der ikke har været vist i 15 minutter, frigives. Agentsamtaler beholder færre færdige visninger.

## Mere pålidelig

Programmer kan ikke længere få Tapa til at fryse eller gå ned med billeder, registrerede glyffer eller 3D-modeller: filer og billeder indlæses i baggrunden med en tidsgrænse, og animationer, glyffer og modeller holder sig inden for hukommelsesgrænser. Arbejdsområder gemmes 30 sekunder efter en ændring, ikke først når Tapa afsluttes, og en gemt tilstand, der ikke kan læses, lægges til side i stedet for at blive overskrevet. Beskadigede indstillingsfiler for agenter nulstilles ikke længere, og en anden Tapa-instans overtager ikke længere den førstes SSH-adgangskodeforespørgsler. Når en del af Tapa fejler i baggrunden, afsluttes den berørte fane pænt, og fejlen skrives i loggen.
