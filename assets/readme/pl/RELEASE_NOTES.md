## Okna
- Przejście w trybie pełnoekranowym z ostatniej karty okna gdzie indziej nie zostawia już nieruchomego obrazu nad ekranem; okno zamyka się dopiero wtedy, gdy nowa karta z przodu jest zaznaczona.
- Okno ustawień dopasowuje się do rozmiaru tekstu interfejsu, a element kont na pasku narzędzi wyświetla się jako postać.

## Terminale i agenci
- Gdy agenci przesyłają strumieniowo odpowiedzi, a terminale wypisują dane, pisanie ma pierwszeństwo: aktualizacje terminali bez fokusu i kart AI czekają na wprowadzane dane i nadal posuwają się naprzód.
- Przy braku pamięci Tapa zwalnia osie czasu agentów, układy edytora i strony przeglądarki w kartach, których od pewnego czasu nie było widać, oprócz okien obszarów roboczych poza ekranem; historia, zawartość terminali, zaznaczenia i niezachowany tekst pozostają.
- Zamknięte terminale i karty AI od razu zwalniają pamięć, a tryb kopiowania terminala nie przechowuje już drugiej kopii historii.
- Klucz konta jest odczytywany poza wątkiem głównym, a nagrania ruchu agentów są usuwane po 7 dniach.

## iPhone
- iPhone przełącza się między kontami agentów i pokazuje zużycie każdego logowania.
- Na prośby o uprawnienia z sesji Claude można odpowiadać na iPhonie każdą opcją, którą oferuje karta, na przykład pozwolić na polecenie przez całą sesję.

## Niezawodność
- Wyjście Gita i sugestii poleceń, które zostało ucięte lub jest większe niż jego limit, liczy się jako błąd, a nie częściowy wynik.
- Zmienione ustawienie obowiązuje, gdy tylko zostanie zachowane; jeśli zachowanie się nie powiedzie, pozostaje poprzednia wartość, a Tapa przy zamykaniu czeka, aż ustawienia zostaną zapisane.
- Dane diagnostyczne są zapisywane w app.log.
