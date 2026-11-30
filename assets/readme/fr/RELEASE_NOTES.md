## Mises à jour plus légères

Les mises à jour ne téléchargent plus que ce qui a changé au lieu de l’image disque entière, et l’image disque elle-même est environ un quart plus petite.

## Plus rapide

La saisie à l’invite n’attend plus le disque : les complétions, l’historique des commandes et les couleurs des commandes sont préparés en arrière-plan. Les touches parviennent à un programme même lorsqu’il inonde le terminal de sortie, et la sortie de texte brut est de nouveau aussi rapide qu’avant la 1.0.10. Passer d’un onglet à l’autre demande moins de travail, et les onglets d’agent ne reconstruisent plus une conversation à chaque mot d’une longue réponse ou à chaque ligne d’une commande en cours.

## Moins de mémoire

Tous les terminaux partagent un seul cache de glyphes, ramené au quart de sa taille précédente. Les fenêtres masquées et recouvertes rendent leur mémoire graphique, le panneau Git n’est construit qu’à son ouverture, et les fenêtres d’un espace de travail qui n’a pas été affiché depuis 15 minutes sont libérées. Les conversations des agents conservent moins de vues terminées.

## Plus fiable

Les programmes ne peuvent plus figer Tapa ni le faire planter avec des images, des glyphes enregistrés ou des modèles 3D : les fichiers et les images se chargent en arrière-plan avec un délai maximal, et les animations, les glyphes et les modèles restent dans des limites de mémoire. Les espaces de travail sont enregistrés 30 secondes après une modification, et pas seulement à la fermeture de Tapa, et un état enregistré illisible est mis de côté au lieu d’être écrasé. Les fichiers de réglages endommagés des agents ne sont plus réinitialisés, et une seconde instance de Tapa ne s’approprie plus les demandes de mot de passe SSH de la première. Lorsqu’une partie de Tapa échoue en arrière-plan, l’onglet concerné se termine proprement et l’erreur est consignée dans le journal.
