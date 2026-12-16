## Edytor
- Konflikty Gita rozwiązuje się w edytorze: diff pliku z konfliktami oferuje „Rozwiąż konflikty”, pasek przy każdym konflikcie oferuje naszą wersję, ich wersję, obie lub pokazanie bazy, każdy wybór można cofnąć, a „Oznacz jako rozwiązane” zachowuje plik i oznacza go do następnego commitu.
- Historia lokalna przechowuje wcześniejsze wersje każdego zachowanego pliku, zaszyfrowane na Macu tak jak kopie niezachowanego tekstu; „Historia lokalna…” w menu Powłoka pokazuje je wraz z ich diffem i przywraca jedną z nich w jednym kroku, który można cofnąć.
- Plik, który nie jest ani w UTF-8, ani w UTF-16, można otworzyć w Windows-1252, ISO-8859, MacRoman, Shift-JIS, GBK, Big5, EUC-KR, KOI8-R i innych kodowaniach, a zachowuje się go w tym samym kodowaniu; wybór pozostaje przy pliku.
- Nawiasy dostają kolor według głębokości, a nawias bez pary zmienia kolor na czerwony; można to wyłączyć w Ustawienia › Edytor.
- Kopiuj łącze do bieżącego wiersza lub do commitu dla GitHub, GitLab, Bitbucket, Gitea, Forgejo, Codeberg, Azure DevOps i sourcehut.

## Git
- Push, pull i fetch proszą o hasło lub frazę hasła w arkuszu, gdy Git ich potrzebuje, i mogą przechować hasło HTTPS w pęku kluczy.
- Po zmianie pliku Git odczytuje stan tylko zmienionych plików, dzięki czemu duże repozytoria pozostają responsywne.

## Terminale
- Gdy polecenie się nie powiedzie, bo port jest zajęty, Tapa proponuje odpowiednie polecenie i podaje program, który zajmuje port; propozycja trafia tylko do pola wprowadzania i nigdy nie uruchamia się sama.

## Obszary robocze
- Na pasku bocznym zdalny obszar roboczy zamiast globusa pokazuje swój adres jako `ssh://account:folder`, na pomarańczowo, gdy jest rozłączony, i na czerwono, gdy połączenie się nie powiodło; Połącz ponownie, Rozłącz i Edytuj połączenie są w jego menu kontekstowym, a VoiceOver odczytuje stan.

## Niezawodność
- Po tym, jak podwójne kliknięcie na liście plików otworzy plik, następne kliknięcie już nie ginie: karty znów zamykają się pierwszym kliknięciem przycisku zamykania.
- Pisanie w oknie pełnoekranowym nie przelicza już przy każdym naciśnięciu klawisza pełnoekranowych rozmiarów okna.
