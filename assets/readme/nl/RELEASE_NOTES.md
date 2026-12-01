## Beveiliging

In een werkruimte die niet vertrouwd is, voert Git geen programma meer uit dat genoemd wordt in de instellingen van een submodule die `.gitmodules` niet vermeldt, en kunnen de instellingen van een repository Tapa niet langer gigabytes laten inlezen. Tapa leest de `.git`-bestanden van een repository nu precies zoals Git.

## Oplossingen

Het formaat van een venster wijzigen terwijl de geschiedenis is teruggescrold, laat Tapa niet meer crashen. Een programma dat meer dan 64 KB naar het klembord stuurt, laat daar geen afgekapt deel meer achter; Tapa negeert het hele verzoek. Inloggen bij Codex, of via Codex bij een MCP-server, meldt nu of het gelukt is, en een geopende lijst van MCP-servers toont de nieuwe status. Als er iets misgaat terwijl Tapa vraagt naar niet-bewaarde bestanden, blijft het venster open in plaats van te sluiten zonder de vraag. Een zeldzaam geval waarin de terminal na scrollen of een formaatwijziging kort een ouder scherm toonde, is opgelost.

## Betrouwbaarder

Een fout terwijl Tapa een bericht van een agent verwerkt, beëindigt niet langer een Codex- of OpenCode-sessie. Fouten op de achtergrond gaan nu naar het systeemlogboek, waar Console.app ze toont, in plaats van verloren te gaan. Een wijziging in het instellingenvenster wordt één keer toegepast in plaats van twee keer.
