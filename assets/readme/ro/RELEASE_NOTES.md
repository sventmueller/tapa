## Securitate

Într-un spațiu de lucru care nu este de încredere, Git nu mai rulează un program indicat în configurarea unui submodul pe care `.gitmodules` nu îl menționează, iar configurarea unui depozit nu mai poate face Tapa să citească gigaocteți de date. Tapa citește acum fișierele `.git` ale unui depozit exact ca Git.

## Remedieri

Redimensionarea unei ferestre în timp ce istoricul este derulat înapoi nu mai face ca Tapa să se închidă neașteptat. Un program care trimite mai mult de 64 KB în clipboard nu mai lasă acolo o parte trunchiată; Tapa ignoră întreaga cerere. Autentificarea în Codex, sau la un server MCP prin Codex, arată acum dacă a reușit, iar o listă deschisă de servere MCP arată noua stare. Dacă ceva nu merge bine în timp ce Tapa întreabă despre fișierele nesalvate, fereastra rămâne deschisă în loc să se închidă fără întrebare. A fost remediat un caz rar în care terminalul afișa pentru scurt timp un ecran mai vechi după derulare sau redimensionare.

## Mai fiabil

O eroare apărută în timp ce Tapa procesează un mesaj al unui agent nu mai încheie o sesiune Codex sau OpenCode. Erorile din fundal ajung acum în jurnalul sistemului, unde Console.app le afișează, în loc să se piardă. O modificare în fereastra de configurări se aplică o singură dată în loc de două ori.
