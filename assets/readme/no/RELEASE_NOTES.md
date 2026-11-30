## Mindre oppdateringer

Oppdateringer laster nå bare ned det som er endret, i stedet for hele diskbildet, og selve diskbildet er omtrent en firedel mindre.

## Raskere

Skriving ved ledeteksten venter ikke lenger på disken: fullføringer, kommandohistorikken og kommandofarger forberedes i bakgrunnen. Tastetrykk når fram til et program selv mens det oversvømmer terminalen med utdata, og utdata som bare er tekst, kommer igjen like raskt som før 1.0.10. Bytte mellom faner krever mindre arbeid, og agentfaner bygger ikke lenger opp en samtale på nytt for hvert ord i et langt svar eller hver linje i en kommando som kjører.

## Mindre minne

Alle terminaler deler én felles hurtigbuffer for glyfer på en firedel av den tidligere størrelsen. Skjulte og tildekkede vinduer gir tilbake grafikkminnet sitt, Git-panelet bygges først når det åpnes, og vinduene i et arbeidsområde som ikke har vært vist på 15 minutter, frigis. Agentsamtaler beholder færre ferdige visninger.

## Mer pålitelig

Programmer kan ikke lenger få Tapa til å fryse eller krasje med bilder, registrerte glyfer eller 3D-modeller: filer og bilder lastes i bakgrunnen med en tidsgrense, og animasjoner, glyfer og modeller holder seg innenfor minnegrenser. Arbeidsområder lagres 30 sekunder etter en endring, ikke først når Tapa avsluttes, og en lagret tilstand som ikke kan leses, legges til side i stedet for å bli overskrevet. Skadede innstillingsfiler for agenter tilbakestilles ikke lenger, og en andre Tapa-forekomst tar ikke lenger over SSH-passordspørsmålene til den første. Når en del av Tapa svikter i bakgrunnen, avsluttes den berørte fanen ryddig, og feilen skrives til loggen.
