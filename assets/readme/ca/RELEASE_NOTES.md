## Seguretat

En un espai de treball que no és de confiança, Git ja no executa cap programa indicat a la configuració d’un submòdul que `.gitmodules` no esmenta, i la configuració d’un repositori ja no pot fer que Tapa llegeixi gigabytes. Ara Tapa llegeix els fitxers `.git` d’un repositori exactament com ho fa Git.

## Correccions

Canviar la mida d’una finestra mentre l’historial està desplaçat enrere ja no fa que Tapa es tanqui inesperadament. Un programa que envia més de 64 kB al porta-retalls ja no hi deixa una part tallada; Tapa ignora tota la petició. L’inici de sessió a Codex, o a un servidor MCP a través de Codex, ara indica si ha funcionat, i una llista oberta de servidors MCP mostra el nou estat. Si alguna cosa falla mentre Tapa pregunta pels fitxers sense desar, la finestra es manté oberta en lloc de tancar-se sense la pregunta. S’ha corregit un cas poc freqüent en què el terminal mostrava breument una pantalla anterior després de desplaçar-se o canviar la mida.

## Més fiable

Un error mentre Tapa processa un missatge d’un agent ja no posa fi a una sessió de Codex o OpenCode. Els errors en segon pla ara van al registre del sistema, on Console.app els mostra, en lloc de perdre’s. Un canvi a la finestra de configuració s’aplica una sola vegada en lloc de dues.
