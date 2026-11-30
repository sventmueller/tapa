## Actualitzacions més petites

Ara les actualitzacions només baixen el que ha canviat en lloc de tota la imatge de disc, i la mateixa imatge de disc és aproximadament una quarta part més petita.

## Més ràpid

Escriure al prompt ja no espera el disc: les complecions, l’historial d’ordres i els colors de les ordres es preparen en segon pla. Les tecles arriben a un programa fins i tot mentre inunda el terminal de sortida, i la sortida de text simple torna a ser tan ràpida com abans de la 1.0.10. Canviar de pestanya requereix menys feina, i les pestanyes d’agent ja no reconstrueixen una conversa a cada paraula d’una resposta llarga ni a cada línia d’una ordre en execució.

## Menys memòria

Tots els terminals comparteixen una sola memòria cau de glifs amb una quarta part de la mida anterior. Les finestres amagades i tapades retornen la seva memòria gràfica, el panell de Git només es crea quan s’obre, i les finestres d’un espai de treball que fa 15 minuts que no es mostra s’alliberen. Les converses dels agents conserven menys vistes acabades.

## Més fiable

Els programes ja no poden congelar Tapa ni provocar-ne el tancament inesperat amb imatges, glifs registrats o models 3D: els fitxers i les imatges es carreguen en segon pla amb un límit de temps, i les animacions, els glifs i els models es mantenen dins de límits de memòria. Els espais de treball es desen 30 segons després d’un canvi, no només en sortir de Tapa, i un estat desat que no es pot llegir s’aparta en lloc de sobreescriure’s. Els fitxers de configuració danyats dels agents ja no es restableixen, i una segona instància de Tapa ja no s’apropia de les sol·licituds de contrasenya SSH de la primera. Quan una part de Tapa falla en segon pla, la pestanya afectada acaba netament i l’error queda anotat al registre.
