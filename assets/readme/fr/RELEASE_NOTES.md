## Sécurité

Dans un espace de travail auquel vous ne faites pas confiance, Git n’exécute plus de programme nommé dans les réglages d’un sous-module que `.gitmodules` ne mentionne pas, et les réglages d’un dépôt ne peuvent plus faire lire des gigaoctets à Tapa. Tapa lit désormais les fichiers `.git` d’un dépôt exactement comme Git.

## Corrections

Redimensionner une fenêtre pendant que l’historique est défilé vers le haut ne fait plus planter Tapa. Un programme qui envoie plus de 64 Ko au presse-papiers n’y laisse plus une partie tronquée ; Tapa ignore toute la demande. La connexion à Codex, ou à un serveur MCP via Codex, indique désormais si elle a réussi, et une liste ouverte des serveurs MCP affiche le nouvel état. Si un problème survient pendant que Tapa demande quoi faire des fichiers non enregistrés, la fenêtre reste ouverte au lieu de se fermer sans poser la question. Un cas rare où le terminal affichait brièvement un écran plus ancien après un défilement ou un redimensionnement est corrigé.

## Plus fiable

Une erreur pendant que Tapa traite un message d’un agent ne met plus fin à une session Codex ou OpenCode. Les erreurs en arrière-plan sont désormais consignées dans le journal du système, où Console.app les affiche, au lieu d’être perdues. Une modification dans la fenêtre des réglages est appliquée une fois au lieu de deux.
