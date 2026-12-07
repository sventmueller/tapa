## Agents

- In een Claude-tab opent /mcp het MCP-overzicht en een losse /config de instellingen, nu Claude Code beide zelf aanbiedt; lange namen in de vensters van de agents lopen door naar de volgende regel in plaats van te worden afgekapt.
- Een hervatte Claude-sessie behoudt de eigen tijd van elk item, een hernoemde Claude-sessie komt terug na een herstart, en een mislukte start van Claude toont zijn fout maar één keer.
- Een teruggespoeld Codex- of OpenCode-tabblad komt na een herstart terug met zijn eigen agent, en de lijst met te hervatten sessies toont elk gesprek maar één keer.
- Een fout van OpenCode verschijnt maar één keer en biedt niet meer aan om in te loggen bij Claude.

## Editor

- Shift-Tab laat de betrokken regels één niveau minder inspringen in één ongedaan-maakstap, zodat Shift-Tab een Tab ongedaan maakt; Return springt in na de woorden die een blok openen, en de woorden die het sluiten gaan terug naar de diepte van het begin.
- Typen bij meerdere cursors wordt ongedaan gemaakt zoals typen bij één, en een dubbele spatie in code wordt geen punt meer.
- Een bestand opent met de cursor aan het begin; een bestand dat niet ongewijzigd te lezen is, zoals een Latin-1-bestand, zegt waarom het alleen-lezen opent, en de balk van een bestand dat buiten Tapa is gewijzigd of verwijderd houdt zijn knoppen aan de rechterrand.
- Bij sluiten met niet-bewaarde wijzigingen in één bestand noemt de vraag dat bestand en biedt ‘Bewaar’ aan.

## Bestanden

- Het paneel Bestanden meldt ‘Map niet gevonden’ als de map wordt hernoemd of verwijderd en toont haar weer zodra ze terug is; een map zonder leesrechten zegt dat.
- Bestanden die Git volgt, verschijnen niet meer als genegeerd wanneer een negeerregel ze dekt.
- Een dubbelklik houdt een bestand in een eigen tabblad, en in talen die van rechts naar links lopen wijzen de pijlen van mappen de goede kant op.

## Terminal, tabbladen en Git

- Een klik op de regel met de verborgen regels van een ingeklapt opdrachtblok klapt het uit, en de balk van een opdrachtblok bedekt de opdracht niet meer.
- Na een herstart met herstelde werkruimtes bereiken klikken op de tabbalk het tabblad onder de aanwijzer.
- Na een geweigerde branchwissel toont het Git-paneel weer de huidige branch.

## Externe werkruimtes

- Het verbindingsvenster zegt dat Git en de andere programma’s van het project op de server draaien zodra je dat toestaat.

## Beveiliging

- JSON wordt gelezen met serde_json 1.0.157, dat twee gepubliceerde kwetsbaarheden bij het lezen van onbetrouwbare invoer verhelpt (RUSTSEC-2026-0649, RUSTSEC-2026-0650).
