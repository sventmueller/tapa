## Agenci

- W karcie Claude polecenie /mcp otwiera widok MCP, a samo /config otwiera ustawienia, odkąd Claude Code sam oferuje oba; długie nazwy w oknach agentów są zawijane zamiast obcinane.
- Wznowiona sesja Claude zachowuje własną godzinę każdego wpisu, sesja Claude o zmienionej nazwie wraca po ponownym uruchomieniu, a nieudane uruchomienie Claude pokazuje swój błąd tylko raz.
- Przewinięta wstecz karta Codex lub OpenCode wraca po ponownym uruchomieniu z własnym agentem, a lista sesji do wznowienia pokazuje każdą rozmowę tylko raz.
- Błąd OpenCode pojawia się tylko raz i nie proponuje już logowania do Claude.

## Edytor

- Shift-Tab zmniejsza wcięcie objętych wierszy o jeden poziom w jednym kroku cofania, więc Shift-Tab cofa Tab; Return dodaje wcięcie po słowach otwierających blok, a słowa, które go zamykają, wracają do głębokości jego początku.
- Pisanie przy kilku kursorach cofa się tak jak pisanie przy jednym, a podwójna spacja w kodzie nie zamienia się już w kropkę.
- Plik otwiera się z kursorem na początku; plik, którego nie da się odczytać w niezmienionej postaci, na przykład w kodowaniu Latin-1, mówi, dlaczego otwiera się tylko do odczytu, a pasek pliku zmienionego lub usuniętego poza Tapą trzyma swoje przyciski przy prawej krawędzi.
- Przy zamykaniu z niezachowanymi zmianami w jednym pliku pytanie wymienia ten plik i proponuje „Zachowaj”.

## Pliki

- Panel Pliki pokazuje „Nie znaleziono folderu”, gdy jego folder zostanie przemianowany lub usunięty, i wyświetla go ponownie, gdy tylko wróci; folder bez prawa odczytu informuje o tym.
- Pliki śledzone przez Git nie są już pokazywane jako ignorowane, gdy obejmuje je reguła ignorowania.
- Podwójne kliknięcie zostawia plik we własnej karcie, a w językach pisanych od prawej do lewej strzałki folderów wskazują właściwy kierunek.

## Terminal, karty i Git

- Kliknięcie wiersza z ukrytymi wierszami zwiniętego bloku poleceń rozwija go, a pasek bloku poleceń nie zasłania już polecenia.
- Po ponownym uruchomieniu z przywróconymi obszarami roboczymi kliknięcia na pasku kart trafiają w kartę pod wskaźnikiem.
- Po odrzuconej zmianie gałęzi panel Git znowu pokazuje bieżącą gałąź.

## Zdalne obszary robocze

- Okno połączenia informuje, że Git i inne programy projektu działają na serwerze, gdy tylko na to pozwolisz.

## Bezpieczeństwo

- JSON jest odczytywany przez serde_json 1.0.157, który usuwa dwie opublikowane luki w analizie niezaufanych danych (RUSTSEC-2026-0649, RUSTSEC-2026-0650).
