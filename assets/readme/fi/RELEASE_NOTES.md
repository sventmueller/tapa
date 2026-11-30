## Pienemmät päivitykset

Päivitykset lataavat nyt vain muuttuneet osat koko levykuvan sijaan, ja itse levykuva on noin neljänneksen pienempi.

## Nopeampi

Kirjoittaminen kehotteeseen ei enää odota levyä: täydennykset, komentohistoria ja komentojen värit valmistellaan taustalla. Näppäimet tavoittavat ohjelman silloinkin, kun se tulvii päätteeseen tulostetta, ja pelkkä tekstituloste on taas yhtä nopea kuin ennen versiota 1.0.10. Välilehtien vaihtaminen vaatii vähemmän työtä, eivätkä agenttivälilehdet enää rakenna keskustelua uudelleen pitkän vastauksen jokaisen sanan tai käynnissä olevan komennon jokaisen rivin kohdalla.

## Vähemmän muistia

Kaikki päätteet jakavat yhden glyfivälimuistin, joka on neljännes aiemmasta koostaan. Piilotetut ja peitetyt ikkunat palauttavat grafiikkamuistinsa, Git-paneeli rakennetaan vasta, kun se avataan, ja sellaisen työtilan ikkunat vapautetaan, jota ei ole näytetty 15 minuuttiin. Agenttien keskustelut säilyttävät vähemmän valmiita näkymiä.

## Luotettavampi

Ohjelmat eivät voi enää jäädyttää tai kaataa Tapaa kuvilla, rekisteröidyillä glyfeillä tai 3D-malleilla: tiedostot ja kuvat ladataan taustalla aikarajan kanssa, ja animaatiot, glyfit ja mallit pysyvät muistirajoissa. Työtilat tallennetaan 30 sekuntia muutoksen jälkeen eikä vasta Tapan sulkeutuessa, ja tallennettu tila, jota ei voi lukea, siirretään sivuun sen sijaan, että se korvattaisiin. Agenttien vioittuneita asetustiedostoja ei enää nollata, eikä toinen Tapa-instanssi enää ota haltuunsa ensimmäisen SSH-salasanakyselyjä. Kun jokin Tapan osa epäonnistuu taustalla, kyseinen välilehti päättyy hallitusti ja virhe kirjataan lokiin.
