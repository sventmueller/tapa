## Actualizări mai mici

Actualizările descarcă acum doar ce s-a schimbat, nu întreaga imagine de disc, iar imaginea de disc însăși este cu aproximativ un sfert mai mică.

## Mai rapid

Tastarea la prompt nu mai așteaptă după disc: completările, istoricul comenzilor și culorile comenzilor sunt pregătite în fundal. Tastele ajung la un program chiar și atunci când acesta inundă terminalul cu ieșire, iar ieșirea de text simplu este din nou la fel de rapidă ca înainte de 1.0.10. Comutarea între file necesită mai puțină muncă, iar filele de agent nu mai reconstruiesc o discuție la fiecare cuvânt al unui răspuns lung sau la fiecare rând al unei comenzi în execuție.

## Mai puțină memorie

Toate terminalele folosesc în comun un singur cache de glife, redus la un sfert din dimensiunea de dinainte. Ferestrele ascunse și acoperite își restituie memoria grafică, panoul Git este construit doar când este deschis, iar ferestrele unui spațiu de lucru care nu a mai fost afișat de 15 minute sunt eliberate. Discuțiile agenților păstrează mai puține vizualizări finalizate.

## Mai fiabil

Programele nu mai pot bloca Tapa sau provoca închiderea lui neașteptată cu imagini, glife înregistrate sau modele 3D: fișierele și imaginile se încarcă în fundal cu o limită de timp, iar animațiile, glifele și modelele rămân în limite de memorie. Spațiile de lucru sunt salvate la 30 de secunde după o modificare, nu doar la închiderea Tapa, iar o stare salvată care nu poate fi citită este pusă deoparte în loc să fie suprascrisă. Fișierele de configurare deteriorate ale agenților nu mai sunt resetate, iar o a doua instanță Tapa nu mai preia solicitările de parolă SSH ale primei. Când o parte din Tapa eșuează în fundal, fila afectată se încheie curat, iar eroarea este scrisă în jurnal.
