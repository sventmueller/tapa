## Éditeur
- Les conflits Git se résolvent dans l’éditeur : le diff d’un fichier en conflit propose « Résoudre les conflits », une barre à chaque conflit propose notre version, la leur, les deux ou l’affichage de la base, chaque choix peut être annulé, et « Marquer comme résolu » enregistre le fichier et le marque pour le prochain commit.
- Un historique local conserve les versions antérieures de chaque fichier que vous enregistrez, chiffrées sur votre Mac comme les copies du texte non enregistré ; « Historique local… » dans le menu Shell les affiche avec leur diff et en restaure une en une seule étape annulable.
- Un fichier qui n’est ni en UTF-8 ni en UTF-16 peut être ouvert en Windows-1252, ISO-8859, MacRoman, Shift-JIS, GBK, Big5, EUC-KR, KOI8-R et d’autres encodages, et il est enregistré dans le même encodage ; le choix reste attaché au fichier.
- Les parenthèses prennent leur couleur selon leur profondeur, et une parenthèse sans partenaire devient rouge ; Réglages › Éditeur permet de le désactiver.
- Copiez un lien vers la ligne actuelle ou vers un commit pour GitHub, GitLab, Bitbucket, Gitea, Forgejo, Codeberg, Azure DevOps et sourcehut.

## Git
- Push, pull et fetch demandent un mot de passe ou une phrase de passe dans une zone de dialogue lorsque Git en a besoin, et peuvent conserver un mot de passe HTTPS dans le trousseau.
- Après la modification d’un fichier, Git ne lit l’état que des fichiers modifiés, ce qui garde les grands dépôts réactifs.

## Terminaux
- Lorsqu’une commande échoue parce qu’un port est occupé, Tapa propose la commande adaptée et nomme le programme qui occupe le port ; la suggestion arrive seulement dans la saisie et ne s’exécute jamais d’elle-même.

## Espaces de travail
- Dans la barre latérale, un espace de travail distant affiche son adresse sous la forme `ssh://account:folder` à la place du globe, en orange tant qu’il est déconnecté et en rouge si la connexion a échoué ; Reconnecter, Se déconnecter et Modifier la connexion se trouvent dans son menu contextuel, et VoiceOver en lit l’état.

## Fiabilité
- Après l’ouverture d’un fichier par un double-clic dans la liste des fichiers, le clic suivant n’est plus perdu : les onglets se ferment de nouveau au premier clic sur leur bouton de fermeture.
- La saisie dans une fenêtre en plein écran ne recalcule plus les tailles plein écran de la fenêtre à chaque frappe.
