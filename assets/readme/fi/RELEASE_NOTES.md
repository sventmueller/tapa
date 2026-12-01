## Tietoturva

Työtilassa, johon ei luoteta, Git ei enää suorita ohjelmaa, joka on mainittu sellaisen alimoduulin asetuksissa, jota `.gitmodules` ei mainitse, eivätkä tietovaraston asetukset voi enää saada Tapaa lukemaan gigatavuja. Tapa lukee nyt tietovaraston `.git`-tiedostot täsmälleen kuten Git.

## Korjaukset

Ikkunan koon muuttaminen, kun historiaa on vieritetty taaksepäin, ei enää kaada Tapaa. Ohjelma, joka lähettää leikepöydälle yli 64 kt, ei enää jätä sinne katkaistua osaa; Tapa ohittaa koko pyynnön. Kirjautuminen Codexiin tai Codexin kautta MCP-palvelimeen kertoo nyt, onnistuiko se, ja avoin MCP-palvelinten luettelo näyttää uuden tilan. Jos jokin menee vikaan, kun Tapa kysyy tallentamattomista tiedostoista, ikkuna pysyy auki sen sijaan, että se sulkeutuisi kysymättä. Harvinainen tilanne, jossa pääte näytti hetken vanhemman näkymän vierityksen tai koon muuttamisen jälkeen, on korjattu.

## Luotettavampi

Virhe, joka sattuu Tapan käsitellessä agentin viestiä, ei enää lopeta Codex- tai OpenCode-istuntoa. Taustalla tapahtuvat virheet menevät nyt järjestelmälokiin, jossa Console.app näyttää ne, sen sijaan että ne katoaisivat. Asetusikkunassa tehty muutos otetaan käyttöön kerran eikä kahdesti.
