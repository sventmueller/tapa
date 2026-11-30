## Aggiornamenti più leggeri

Gli aggiornamenti ora scaricano solo ciò che è cambiato invece dell’intera immagine disco, e l’immagine disco stessa è più piccola di circa un quarto.

## Più veloce

La digitazione al prompt non attende più il disco: completamenti, cronologia dei comandi e colori dei comandi vengono preparati in secondo piano. I tasti raggiungono un programma anche mentre inonda il terminale di output, e l’output di solo testo è di nuovo veloce come prima della 1.0.10. Il passaggio da un pannello all’altro richiede meno lavoro, e i pannelli degli agenti non ricostruiscono più una conversazione a ogni parola di una lunga risposta o a ogni riga di un comando in esecuzione.

## Meno memoria

Tutti i terminali condividono un’unica cache dei glifi, ridotta a un quarto della dimensione precedente. Le finestre nascoste e coperte restituiscono la loro memoria grafica, il pannello Git viene creato solo quando lo si apre, e le finestre di uno spazio di lavoro che non è stato mostrato per 15 minuti vengono rilasciate. Le conversazioni degli agenti conservano meno viste completate.

## Più affidabile

I programmi non possono più bloccare Tapa o farlo andare in crash con immagini, glifi registrati o modelli 3D: file e immagini si caricano in secondo piano con un limite di tempo, e animazioni, glifi e modelli restano entro limiti di memoria. Gli spazi di lavoro vengono salvati 30 secondi dopo una modifica, non solo quando si esce da Tapa, e uno stato salvato che non si riesce a leggere viene messo da parte invece di essere sovrascritto. I file di impostazioni danneggiati degli agenti non vengono più reimpostati, e una seconda istanza di Tapa non si appropria più delle richieste di password SSH della prima. Quando una parte di Tapa va in errore in secondo piano, il pannello interessato si chiude in modo pulito e l’errore viene scritto nel log.
