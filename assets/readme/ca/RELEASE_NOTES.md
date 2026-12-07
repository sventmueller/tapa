## Agents

- En una pestanya de Claude, /mcp obre la vista de MCP i un /config sol obre la configuració, ara que el mateix Claude Code ofereix tots dos; els noms llargs a les finestres dels agents salten de línia en lloc de tallar-se.
- Una sessió de Claude represa conserva l’hora pròpia de cada entrada, una sessió de Claude reanomenada torna després de reiniciar, i un inici fallit de Claude mostra el seu error una sola vegada.
- Una pestanya de Codex o OpenCode rebobinada torna després de reiniciar amb el seu propi agent, i la llista de sessions per reprendre mostra cada conversa una sola vegada.
- Un error d’OpenCode es mostra una sola vegada i ja no ofereix iniciar la sessió a Claude.

## Editor

- Maj-Tab redueix un nivell el sagnat de les línies afectades en un sol pas de desfer, de manera que Maj-Tab desfà Tab; Retorn sagna després de les paraules que obren un bloc, i les que el tanquen tornen a la profunditat del seu inici.
- Escriure amb diversos cursors es desfà com escriure amb un, i un doble espai al codi ja no es converteix en un punt.
- Un fitxer s’obre amb el cursor al principi; un fitxer que no es pot llegir tal com és, com un en Latin-1, diu per què s’obre només de lectura, i la barra d’un fitxer modificat o eliminat fora de Tapa manté els botons a la vora dreta.
- En tancar amb canvis sense desar en un sol fitxer, la pregunta anomena aquest fitxer i ofereix «Desa».

## Fitxers

- El tauler Fitxers indica «No s’ha trobat la carpeta» quan la seva carpeta es reanomena o s’elimina, i la torna a mostrar tan bon punt torna; una carpeta sense permís de lectura ho indica.
- Els fitxers que Git segueix ja no apareixen com a ignorats quan una regla d’exclusió els cobreix.
- Un doble clic manté un fitxer en la seva pròpia pestanya, i en les llengües que s’escriuen de dreta a esquerra les fletxes de les carpetes apunten en la direcció correcta.

## Terminal, pestanyes i Git

- Un clic a la línia de les línies amagades d’un bloc d’ordres plegat el desplega, i la barra d’un bloc d’ordres ja no tapa l’ordre.
- Després de reiniciar amb espais de treball restaurats, els clics a la barra de pestanyes arriben a la pestanya de sota el punter.
- Després d’un canvi de branca refusat, el tauler Git torna a mostrar la branca actual.

## Espais de treball remots

- El diàleg de connexió indica que Git i els altres programes del projecte s’executen al servidor tan bon punt ho permetis.

## Seguretat

- El JSON es llegeix amb serde_json 1.0.157, que corregeix dues vulnerabilitats publicades en l’anàlisi d’entrades no fiables (RUSTSEC-2026-0649, RUSTSEC-2026-0650).
