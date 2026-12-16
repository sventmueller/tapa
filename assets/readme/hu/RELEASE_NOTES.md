## Szerkesztő
- A Git-ütközések a szerkesztőben oldhatók fel: egy ütközéseket tartalmazó fájl diffje felkínálja az „Ütközések feloldása” lehetőséget, minden ütközésnél egy sáv kínálja a mienk, az övék vagy mindkettő megtartását, illetve az alap megjelenítését, minden választás visszavonható, a „Megjelölés feloldottként” pedig menti a fájlt, és megjelöli a következő commithoz.
- A helyi előzmények minden mentett fájl korábbi verzióit megőrzik, titkosítva a Maceden, akárcsak a mentetlen szöveg másolatait; a Shell menü „Helyi előzmények…” parancsa megmutatja őket a diffjükkel együtt, és egyetlen visszavonható lépésben visszaállítja valamelyiket.
- Egy olyan fájl, amely sem UTF-8, sem UTF-16 kódolású, megnyitható Windows-1252, ISO-8859, MacRoman, Shift-JIS, GBK, Big5, EUC-KR, KOI8-R és további kódolásokkal, és ugyanabban a kódolásban kerül mentésre; a választás a fájlnál marad.
- A zárójelek a mélységük szerint kapnak színt, a pár nélküli zárójel pedig pirosra vált; ez a Beállítások › Szerkesztő alatt kapcsolható ki.
- Hivatkozás másolása az aktuális sorra vagy egy commitra a következőkhöz: GitHub, GitLab, Bitbucket, Gitea, Forgejo, Codeberg, Azure DevOps és sourcehut.

## Git
- A push, a pull és a fetch egy párbeszédpanelen kér jelszót vagy jelmondatot, ha a Gitnek szüksége van rá, és egy HTTPS-jelszót a kulcskarikában is megőrizhet.
- Egy fájl módosulása után a Git csak a módosult fájlok állapotát olvassa be, így a nagy tárolók is gyorsan reagálnak.

## Terminálok
- Ha egy parancs azért hiúsul meg, mert egy port foglalt, a Tapa javasolja a megfelelő parancsot, és megnevezi a portot foglaló programot; a javaslat csak a beviteli sorba kerül, és soha nem fut le magától.

## Munkaterületek
- Az oldalsávban egy távoli munkaterület a földgömb helyett `ssh://account:folder` formában mutatja a címét, narancssárgán, amíg nincs kapcsolat, és pirosan, ha a kapcsolódás sikertelen volt; az Újracsatlakozás, a Kapcsolat bontása és a Kapcsolat szerkesztése a helyi menüjében található, a VoiceOver pedig felolvassa az állapotot.

## Megbízhatóság
- Miután egy dupla kattintás a fájllistában megnyitott egy fájlt, a következő kattintás már nem vész el: a lapok ismét az első kattintásra bezáródnak a bezárás gombbal.
- A teljes képernyős ablakban való gépelés már nem számítja újra minden billentyűleütésnél az ablak teljes képernyős méreteit.
