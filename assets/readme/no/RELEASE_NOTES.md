## Redigering
- Git-konflikter løses i editoren: diffen for en fil med konflikter tilbyr «Løs konflikter», en linje ved hver konflikt tilbyr vår, deres eller begge versjoner eller å vise basen, hvert valg kan angres, og «Merk som løst» lagrer filen og merker den for neste commit.
- En lokal historikk tar vare på tidligere versjoner av hver fil du lagrer, kryptert på Macen din på samme måte som kopiene av ulagret tekst; «Lokal historikk…» i Skall-menyen viser dem med diffen deres og gjenoppretter én av dem i ett enkelt trinn som kan angres.
- En fil som verken er UTF-8 eller UTF-16, kan åpnes i Windows-1252, ISO-8859, MacRoman, Shift-JIS, GBK, Big5, EUC-KR, KOI8-R og flere tegnkodinger, og lagres i samme tegnkoding; valget følger filen.
- Parenteser får farge etter dybde, og en parentes uten motpart blir rød; dette slås av i Innstillinger › Redigering.
- Kopier en lenke til gjeldende linje eller til en commit for GitHub, GitLab, Bitbucket, Gitea, Forgejo, Codeberg, Azure DevOps og sourcehut.

## Git
- Push, pull og fetch ber om et passord eller en passfrase i et ark når Git trenger det, og kan beholde et HTTPS-passord i nøkkelringen.
- Når en fil er endret, leser Git bare statusen til de endrede filene, noe som holder store repositoryer responsive.

## Terminaler
- Når en kommando mislykkes fordi en port er i bruk, foreslår Tapa den passende kommandoen og nevner programmet som holder porten; forslaget havner bare i inndatafeltet og kjører aldri av seg selv.

## Arbeidsområder
- I sidepanelet viser et eksternt arbeidsområde adressen sin som `ssh://account:folder` i stedet for globusen, oransje mens det er frakoblet og rødt når tilkoblingen mislyktes; Koble til på nytt, Koble fra og Rediger tilkobling ligger i snarveimenyen, og VoiceOver leser opp tilstanden.

## Pålitelighet
- Etter at et dobbeltklikk i fillisten har åpnet en fil, går ikke det neste klikket tapt lenger: faner lukkes igjen med det første klikket på lukkeknappen.
- Skriving i et vindu i fullskjerm beregner ikke lenger vinduets fullskjermstørrelser på nytt ved hvert tastetrykk.
