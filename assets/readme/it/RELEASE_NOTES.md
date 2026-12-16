## Editor
- I conflitti Git si risolvono nell’editor: il diff di un file con conflitti offre “Risolvi conflitti”, una barra su ogni conflitto offre la nostra versione, la loro, entrambe o la visualizzazione della base, ogni scelta si può annullare, e “Segna come risolto” salva il file e lo segna per il prossimo commit.
- Una cronologia locale conserva le versioni precedenti di ogni file che salvi, cifrate sul tuo Mac come le copie del testo non salvato; “Cronologia locale…” nel menu Shell le mostra con il loro diff e ne ripristina una in un unico passaggio annullabile.
- Un file che non è né UTF-8 né UTF-16 si può aprire in Windows-1252, ISO-8859, MacRoman, Shift-JIS, GBK, Big5, EUC-KR, KOI8-R e altre codifiche, e viene salvato nella stessa codifica; la scelta resta associata al file.
- Le parentesi prendono il colore in base alla profondità, e una parentesi senza corrispondente diventa rossa; si disattiva in Impostazioni › Editor.
- Copia un link alla riga corrente o a un commit per GitHub, GitLab, Bitbucket, Gitea, Forgejo, Codeberg, Azure DevOps e sourcehut.

## Git
- Push, pull e fetch chiedono una password o una passphrase in un foglio quando Git ne ha bisogno, e possono conservare una password HTTPS nel Portachiavi.
- Dopo la modifica di un file, Git legge lo stato solo dei file modificati, il che mantiene reattivi i repository grandi.

## Terminali
- Quando un comando non riesce perché una porta è in uso, Tapa suggerisce il comando adatto e indica il programma che occupa la porta; il suggerimento arriva solo nel campo di input e non viene mai eseguito da solo.

## Spazi di lavoro
- Nella barra laterale, uno spazio di lavoro remoto mostra il suo indirizzo come `ssh://account:folder` al posto del globo, in arancione quando è disconnesso e in rosso quando la connessione non è riuscita; Riconnetti, Disconnetti e Modifica connessione si trovano nel suo menu contestuale, e VoiceOver ne legge lo stato.

## Affidabilità
- Dopo che un doppio clic nell’elenco dei file ha aperto un file, il clic successivo non va più perso: i pannelli si chiudono di nuovo al primo clic sul pulsante di chiusura.
- Digitare in una finestra a tutto schermo non ricalcola più le dimensioni a tutto schermo della finestra a ogni tasto premuto.
