## Sicurezza

In uno spazio di lavoro non considerato attendibile, Git non esegue più un programma indicato nelle impostazioni di un sottomodulo che `.gitmodules` non elenca, e le impostazioni di un repository non possono più far leggere a Tapa gigabyte di dati. Ora Tapa legge i file `.git` di un repository esattamente come Git.

## Correzioni

Ridimensionare una finestra mentre la cronologia è scorsa all’indietro non provoca più l’arresto anomalo di Tapa. Un programma che invia più di 64 KB agli appunti non vi lascia più una parte troncata; Tapa ignora l’intera richiesta. L’accesso a Codex, o a un server MCP tramite Codex, ora indica se è riuscito, e un elenco aperto dei server MCP mostra il nuovo stato. Se qualcosa va storto mentre Tapa chiede dei file non salvati, la finestra resta aperta invece di chiudersi senza la domanda. È stato corretto un caso raro in cui il terminale mostrava per un attimo una schermata precedente dopo uno scorrimento o un ridimensionamento.

## Più affidabile

Un errore mentre Tapa elabora un messaggio di un agente non termina più una sessione di Codex o OpenCode. Gli errori in background ora finiscono nel registro di sistema, dove Console.app li mostra, invece di andare persi. Una modifica nella finestra delle impostazioni viene applicata una volta sola invece di due.
