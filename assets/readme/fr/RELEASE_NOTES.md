## Fenêtres
- Quitter le dernier onglet d’une fenêtre en plein écran ne laisse plus d’image figée sur l’espace ; la fenêtre ne se ferme qu’une fois le nouvel onglet au premier plan sélectionné.
- La fenêtre des réglages suit la taille du texte de l’interface, et l’élément des comptes dans la barre d’outils s’affiche sous la forme d’une personne.

## Terminaux et agents
- Pendant que les agents diffusent leur réponse et que les terminaux affichent leur sortie, votre saisie passe en premier : les mises à jour des terminaux sans le focus et des onglets IA attendent votre saisie et continuent d’avancer.
- En cas de manque de mémoire, Tapa libère les chronologies des agents, les dispositions de l’éditeur et les pages du navigateur des onglets restés hors de vue depuis un moment, en plus des fenêtres des espaces de travail hors écran ; l’historique, le défilement des terminaux, les sélections et le texte non enregistré sont conservés.
- Les terminaux et onglets IA fermés libèrent aussitôt leur mémoire, et le mode copie du terminal ne garde plus de seconde copie de l’historique.
- La clé du compte est lue en dehors du thread principal, et les enregistrements du trafic des agents sont supprimés au bout de 7 jours.

## iPhone
- L’iPhone passe d’un compte d’agent à l’autre et affiche la consommation de chaque connexion.
- Les demandes d’autorisation des sessions Claude peuvent recevoir une réponse depuis l’iPhone avec toutes les options de la carte, par exemple autoriser une commande pour toute la session.

## Fiabilité
- Une sortie de Git et des suggestions de commandes tronquée ou dépassant sa limite compte comme une erreur et non comme un résultat partiel.
- Un réglage modifié prend effet dès qu’il est enregistré ; si l’enregistrement échoue, l’ancienne valeur reste, et Tapa attend à la fermeture que les réglages soient écrits.
- Les diagnostics sont écrits dans app.log.
