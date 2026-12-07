## Agents

- Dans un onglet Claude, /mcp ouvre la vue MCP et un simple /config ouvre les réglages, maintenant que Claude Code propose lui-même les deux ; les noms longs dans les fenêtres des agents passent à la ligne au lieu d’être coupés.
- Une session Claude reprise garde l’heure propre à chaque entrée, une session Claude renommée revient après un redémarrage, et un échec du démarrage de Claude n’affiche son erreur qu’une fois.
- Un onglet Codex ou OpenCode rembobiné revient après un redémarrage avec son propre agent, et la liste des sessions à reprendre n’affiche chaque conversation qu’une fois.
- Une erreur d’OpenCode ne s’affiche qu’une fois et ne propose plus de se connecter à Claude.

## Éditeur

- Maj-Tab désindente d’un niveau les lignes concernées en une seule étape d’annulation, de sorte que Maj-Tab annule Tab ; Entrée indente après les mots qui ouvrent un bloc, et les mots qui le ferment reviennent à la profondeur de son début.
- La saisie à plusieurs curseurs s’annule comme la saisie à un seul, et un double espace dans le code ne devient plus un point.
- Un fichier s’ouvre avec le curseur au début ; un fichier qui ne peut pas être lu tel quel, comme un fichier Latin-1, indique pourquoi il s’ouvre en lecture seule, et la barre d’un fichier modifié ou supprimé hors de Tapa garde ses boutons au bord droit.
- À la fermeture avec des modifications non enregistrées dans un seul fichier, la question nomme ce fichier et propose « Enregistrer ».

## Fichiers

- Le panneau Fichiers indique « Dossier introuvable » quand son dossier est renommé ou supprimé et l’affiche de nouveau dès qu’il revient ; un dossier sans droit de lecture le signale.
- Les fichiers suivis par Git n’apparaissent plus comme ignorés quand une règle d’exclusion les couvre.
- Un double-clic garde un fichier dans son propre onglet, et dans les langues qui s’écrivent de droite à gauche, les flèches des dossiers pointent dans le bon sens.

## Terminal, onglets et Git

- Un clic sur la ligne des lignes masquées d’un bloc de commande replié le déplie, et la barre d’un bloc de commande ne cache plus la commande.
- Après un redémarrage avec des espaces de travail restaurés, les clics sur la barre d’onglets atteignent l’onglet sous le pointeur.
- Après un changement de branche refusé, le panneau Git affiche de nouveau la branche actuelle.

## Espaces de travail distants

- La fenêtre de connexion indique que Git et les autres programmes du projet s’exécutent sur le serveur dès que vous l’autorisez.

## Sécurité

- Le JSON est lu avec serde_json 1.0.157, qui corrige deux vulnérabilités publiées dans l’analyse d’entrées non fiables (RUSTSEC-2026-0649, RUSTSEC-2026-0650).
