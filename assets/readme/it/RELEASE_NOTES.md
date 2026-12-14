## Finestre
- Lasciare l’ultimo pannello di una finestra a tutto schermo non lascia più un’immagine ferma sopra lo spazio; la finestra si chiude solo quando il nuovo pannello in primo piano è selezionato.
- La finestra delle impostazioni segue la dimensione del testo dell’interfaccia, e l’elemento degli account nella barra strumenti appare come una persona.

## Terminali e agenti
- Mentre gli agenti trasmettono e i terminali scrivono, la tua digitazione ha la precedenza: gli aggiornamenti dei terminali senza focus e dei pannelli AI aspettano il tuo input e continuano ad avanzare.
- Quando la memoria scarseggia, Tapa libera le cronologie degli agenti, i layout dell’editor e le pagine del browser dei pannelli rimasti fuori vista per un po’, oltre alle finestre degli spazi di lavoro fuori schermo; cronologia, contenuto dei terminali, selezioni e testo non salvato restano.
- I terminali e i pannelli AI chiusi liberano subito la loro memoria, e la modalità copia del terminale non tiene più una seconda copia della cronologia.
- La chiave dell’account viene letta fuori dal thread principale, e le registrazioni del traffico degli agenti vengono eliminate dopo 7 giorni.

## iPhone
- L’iPhone passa da un account degli agenti all’altro e mostra il consumo di ciascun accesso.
- Alle richieste di permesso delle sessioni Claude si può rispondere dall’iPhone con tutte le opzioni della scheda, ad esempio consentire un comando per l’intera sessione.

## Affidabilità
- Un output di Git e dei suggerimenti di comandi troncato o che supera il suo limite conta come errore invece che come risultato parziale.
- Un’impostazione modificata ha effetto non appena viene salvata; se il salvataggio non riesce, resta il valore precedente, e all’uscita Tapa aspetta che le impostazioni siano scritte.
- Le diagnostiche vengono scritte in app.log.
