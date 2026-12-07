## Agentit

- Claude-välilehdellä /mcp avaa MCP-näkymän ja pelkkä /config asetukset, nyt kun Claude Code tarjoaa molemmat itse; pitkät nimet agenttien ikkunoissa rivittyvät katkeamisen sijaan.
- Jatkettu Claude-istunto säilyttää jokaisen merkinnän oman ajan, uudelleennimetty Claude-istunto palaa uudelleenkäynnistyksen jälkeen, ja epäonnistunut Clauden käynnistys näyttää virheensä vain kerran.
- Taaksepäin kelattu Codex- tai OpenCode-välilehti palaa uudelleenkäynnistyksen jälkeen omalla agentillaan, ja jatkettavien istuntojen luettelo näyttää jokaisen keskustelun vain kerran.
- OpenCoden virhe näkyy vain kerran eikä enää tarjoa kirjautumista Claudeen.

## Editori

- Vaihto-Sarkain vähentää koskemiensa rivien sisennystä yhdellä tasolla yhtenä kumoamisvaiheena, joten Vaihto-Sarkain kumoaa Sarkaimen; Rivinvaihto sisentää lohkon avaavien sanojen jälkeen, ja lohkon sulkevat sanat palaavat sen alun syvyyteen.
- Kirjoittaminen usean kohdistimen kohdalla kumoutuu kuten kirjoittaminen yhden kohdalla, eikä kaksoisvälilyönti koodissa enää muutu pisteeksi.
- Tiedosto avautuu kohdistin alussa; tiedosto, jota ei voi lukea sellaisenaan, kuten Latin-1-tiedosto, kertoo, miksi se avautuu vain luku -tilassa, ja Tapan ulkopuolella muutetun tai poistetun tiedoston palkki pitää painikkeensa oikeassa reunassa.
- Kun suljetaan tallentamattomien muutosten kanssa vain yhdessä tiedostossa, kysymys nimeää tiedoston ja tarjoaa vaihtoehdon ”Tallenna”.

## Tiedostot

- Tiedostot-paneeli kertoo ”Kansiota ei löytynyt”, kun sen kansio nimetään uudelleen tai poistetaan, ja näyttää sen taas heti, kun se on palannut; kansio ilman lukuoikeutta kertoo sen.
- Gitin seuraamat tiedostot eivät enää näy ohitettuina, kun ohitussääntö kattaa ne.
- Kaksoisosoitus pitää tiedoston omalla välilehdellään, ja oikealta vasemmalle kirjoitettavissa kielissä kansioiden nuolet osoittavat oikeaan suuntaan.

## Pääte, välilehdet ja Git

- Osoitus kootun komentolohkon piilotettujen rivien riviin avaa sen, eikä komentolohkon palkki enää peitä komentoa.
- Kun uudelleenkäynnistyksessä palautetaan työtiloja, osoitukset välilehtipalkkiin osuvat osoittimen alla olevaan välilehteen.
- Hylätyn haaranvaihdon jälkeen Git-paneeli näyttää taas nykyisen haaran.

## Etätyötilat

- Yhteysikkuna kertoo, että Git ja projektin muut ohjelmat toimivat palvelimella heti, kun sallit sen.

## Turvallisuus

- JSON luetaan serde_json 1.0.157:llä, joka korjaa kaksi julkaistua haavoittuvuutta epäluotettavan syötteen jäsentämisessä (RUSTSEC-2026-0649, RUSTSEC-2026-0650).
