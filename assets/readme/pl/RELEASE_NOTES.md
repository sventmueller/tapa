## Mniejsze aktualizacje

Aktualizacje pobierają teraz tylko to, co się zmieniło, zamiast całego obrazu dysku, a sam obraz dysku jest mniej więcej o jedną czwartą mniejszy.

## Większa szybkość

Pisanie przy znaku zachęty nie czeka już na dysk: uzupełnienia, historia poleceń i kolory poleceń są przygotowywane w tle. Klawisze docierają do programu nawet wtedy, gdy zalewa on terminal danymi wyjściowymi, a zwykły tekst na wyjściu znów pojawia się tak szybko jak przed wersją 1.0.10. Przełączanie kart wymaga mniej pracy, a karty agentów nie odbudowują już rozmowy przy każdym słowie długiej odpowiedzi ani przy każdym wierszu działającego polecenia.

## Mniejsze zużycie pamięci

Wszystkie terminale współdzielą jedną pamięć podręczną glifów o jednej czwartej dawnego rozmiaru. Ukryte i zasłonięte okna oddają swoją pamięć graficzną, panel Git powstaje dopiero przy otwarciu, a okna obszaru roboczego, który nie był wyświetlany od 15 minut, są zwalniane. Rozmowy agentów przechowują mniej gotowych widoków.

## Większa niezawodność

Programy nie mogą już zamrozić Tapy ani doprowadzić do jej awarii obrazami, zarejestrowanymi glifami lub modelami 3D: pliki i obrazy wczytują się w tle z limitem czasu, a animacje, glify i modele mieszczą się w limitach pamięci. Obszary robocze są zapisywane 30 sekund po zmianie, a nie dopiero przy zamykaniu Tapy, zaś zapisany stan, którego nie da się odczytać, zostaje odłożony na bok, a nie nadpisany. Uszkodzone pliki ustawień agentów nie są już resetowane, a druga instancja Tapy nie przejmuje już monitów o hasło SSH pierwszej. Gdy jakaś część Tapy zawiedzie w tle, dana karta kończy działanie w uporządkowany sposób, a błąd trafia do dziennika.
