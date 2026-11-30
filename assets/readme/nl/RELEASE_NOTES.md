## Kleinere updates

Updates downloaden nu alleen wat er is veranderd in plaats van de hele schijfkopie, en de schijfkopie zelf is ongeveer een kwart kleiner.

## Sneller

Typen bij de prompt wacht niet meer op de schijf: aanvullingen, de opdrachtgeschiedenis en opdrachtkleuren worden op de achtergrond voorbereid. Toetsen bereiken een programma ook als het de terminal overspoelt met uitvoer, en uitvoer van platte tekst is weer even snel als vóór 1.0.10. Wisselen tussen tabbladen kost minder werk, en agenttabbladen bouwen een gesprek niet meer opnieuw op bij elk woord van een lang antwoord of elke regel van een lopende opdracht.

## Minder geheugen

Alle terminals delen één glyphcache van een kwart van de vroegere grootte. Verborgen en bedekte vensters geven hun grafische geheugen terug, het Git-paneel wordt pas opgebouwd wanneer het wordt geopend, en de vensters van een werkruimte die 15 minuten niet is getoond, worden vrijgegeven. Agentgesprekken bewaren minder voltooide weergaven.

## Betrouwbaarder

Programma’s kunnen Tapa niet meer laten vastlopen of crashen met afbeeldingen, geregistreerde glyphs of 3D-modellen: bestanden en afbeeldingen laden op de achtergrond met een tijdslimiet, en animaties, glyphs en modellen blijven binnen geheugenlimieten. Werkruimtes worden 30 seconden na een wijziging bewaard, niet pas bij het stoppen van Tapa, en een bewaarde toestand die niet te lezen is, wordt apart gezet in plaats van overschreven. Beschadigde instellingenbestanden van agents worden niet meer teruggezet, en een tweede Tapa-instantie neemt de SSH-wachtwoordvragen van de eerste niet meer over. Als een onderdeel van Tapa op de achtergrond faalt, eindigt het betreffende tabblad netjes en komt de fout in het logboek.
