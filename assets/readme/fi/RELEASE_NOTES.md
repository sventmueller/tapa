## Editori
- Git-ristiriidat ratkaistaan editorissa: ristiriitoja sisältävän tiedoston diff tarjoaa toiminnon ”Ratkaise ristiriidat”, jokaisen ristiriidan kohdalla oleva palkki tarjoaa meidän, heidän tai molemmat versiot tai pohjan näyttämisen, jokaisen valinnan voi kumota, ja ”Merkitse ratkaistuksi” tallentaa tiedoston ja merkitsee sen seuraavaan commitiin.
- Paikallinen historia säilyttää aiemmat versiot jokaisesta tallentamastasi tiedostosta salattuina Macillasi samoin kuin tallentamattoman tekstin kopiot; Shell-valikon ”Paikallinen historia…” näyttää ne diffeineen ja palauttaa yhden niistä yhdellä kumottavalla askeleella.
- Tiedoston, joka ei ole UTF-8- eikä UTF-16-muodossa, voi avata merkistökoodauksella Windows-1252, ISO-8859, MacRoman, Shift-JIS, GBK, Big5, EUC-KR, KOI8-R ja muilla, ja se tallennetaan samalla koodauksella; valinta säilyy tiedoston mukana.
- Sulkeet saavat värinsä syvyytensä mukaan, ja pariton sulje muuttuu punaiseksi; sen voi laittaa pois päältä kohdassa Asetukset › Editori.
- Kopioi linkki nykyiselle riville tai commitiin palveluissa GitHub, GitLab, Bitbucket, Gitea, Forgejo, Codeberg, Azure DevOps ja sourcehut.

## Git
- Push, pull ja fetch kysyvät salasanaa tai tunnuslausetta arkissa, kun Git tarvitsee sellaisen, ja voivat säilyttää HTTPS-salasanan Avainnipussa.
- Kun tiedosto muuttuu, Git lukee vain muuttuneiden tiedostojen tilan, mikä pitää suuret repositoriot nopeina.

## Päätteet
- Kun komento epäonnistuu, koska portti on käytössä, Tapa ehdottaa sopivaa komentoa ja nimeää ohjelman, joka varaa portin; ehdotus päätyy vain syötteeseen eikä koskaan suoritu itsestään.

## Työtilat
- Sivupalkissa etätyötila näyttää osoitteensa muodossa `ssh://account:folder` maapallon sijaan, oranssina yhteyden ollessa katki ja punaisena yhteyden epäonnistuttua; Yhdistä uudelleen, Katkaise yhteys ja Muokkaa yhteyttä ovat sen pikavalikossa, ja VoiceOver lukee tilan.

## Luotettavuus
- Kun kaksoisosoitus tiedostoluettelossa on avannut tiedoston, seuraava osoitus ei enää katoa: välilehdet sulkeutuvat taas ensimmäisellä osoituksella sulkemispainikkeeseen.
- Kirjoittaminen koko näytön ikkunassa ei enää laske ikkunan koko näytön kokoja uudelleen jokaisella näppäilyllä.
