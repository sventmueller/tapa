## Agenti

- In una scheda di Claude, /mcp apre la vista MCP e un semplice /config apre le impostazioni, ora che Claude Code li offre entrambi da sé; i nomi lunghi nelle finestre degli agenti vanno a capo invece di essere troncati.
- Una sessione di Claude ripresa conserva l’ora propria di ogni voce, una sessione di Claude rinominata ritorna dopo un riavvio e un avvio di Claude non riuscito mostra il suo errore una sola volta.
- Una scheda di Codex o OpenCode riavvolta ritorna dopo un riavvio con il proprio agente, e l’elenco delle sessioni da riprendere mostra ogni conversazione una sola volta.
- Un errore di OpenCode compare una sola volta e non propone più di accedere a Claude.

## Editor

- Maiuscole-Tab riduce di un livello il rientro delle righe interessate in un unico passo di annullamento, così Maiuscole-Tab annulla Tab; Invio rientra dopo le parole che aprono un blocco, e quelle che lo chiudono tornano alla profondità del suo inizio.
- La digitazione con più cursori si annulla come quella con uno solo, e un doppio spazio nel codice non diventa più un punto.
- Un file si apre con il cursore all’inizio; un file che non si può leggere così com’è, come uno in Latin-1, spiega perché si apre in sola lettura, e la barra di un file modificato o eliminato fuori da Tapa tiene i suoi pulsanti sul bordo destro.
- Chiudendo con modifiche non salvate in un solo file, la domanda nomina quel file e offre «Salva».

## File

- Il pannello File indica «Impossibile trovare la cartella» quando la sua cartella viene rinominata o eliminata, e la mostra di nuovo appena ritorna; una cartella senza permesso di lettura lo segnala.
- I file che Git traccia non appaiono più come ignorati quando una regola di esclusione li copre.
- Un doppio clic tiene un file nella propria scheda, e nelle lingue che si scrivono da destra a sinistra le frecce delle cartelle puntano nella direzione giusta.

## Terminale, schede e Git

- Un clic sulla riga delle righe nascoste di un blocco di comandi compresso lo espande, e la barra di un blocco di comandi non copre più il comando.
- Dopo un riavvio con spazi di lavoro ripristinati, i clic sulla barra delle schede raggiungono la scheda sotto il puntatore.
- Dopo un cambio di ramo rifiutato, il pannello Git mostra di nuovo il ramo attuale.

## Spazi di lavoro remoti

- La finestra di connessione indica che Git e gli altri programmi del progetto vengono eseguiti sul server non appena lo consenti.

## Sicurezza

- Il JSON viene letto con serde_json 1.0.157, che corregge due vulnerabilità pubblicate nell’analisi di input non attendibili (RUSTSEC-2026-0649, RUSTSEC-2026-0650).
