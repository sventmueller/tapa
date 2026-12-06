## Flikar och fönster

- ”Visa nästa flik” och ”Visa föregående flik” (⇧⌘] och ⇧⌘[) fungerar nu också när inställningsfönstret ligger främst.
- Ett menykommando som väljs medan Tapa ligger bakom en annan app går inte längre till ett fönster som inte syns på skärmen.

## Inställningar

- Panelen ”Agenter” håller registerraden och sina agenter uppdaterade när inställningsfönstret öppnas en andra gång.
- En felstavad inställning rapporteras med sitt fullständiga namn, till exempel `window.sidbar`, och ett felaktigt värde återställer bara den inställningen i stället för hela avsnittet.
- Tal utanför sitt intervall, till exempel noll kolumner eller en negativ teckenstorlek, förs in i intervallet med en varning.
- En misslyckad skrivning kan inte längre lämna inställningsfilen tom.

## Återställda fönster

- En skadad nyckel i nyckelringen hindrar inte längre för gott att fönstren återställs; Tapa skapar en ny nyckel, och bara det tillstånd som sparats under den skadade går förlorat.

## Notiser

- Knappar och svar i skrivbordsnotiser som program skickar går inte längre förlorade när fler än 256 har visats.
