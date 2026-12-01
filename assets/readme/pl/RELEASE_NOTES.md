## Bezpieczeństwo

W obszarze roboczym, który nie jest zaufany, Git nie uruchamia już programu wskazanego w ustawieniach podmodułu, którego nie wymienia `.gitmodules`, a ustawienia repozytorium nie mogą już sprawić, że Tapa wczyta gigabajty danych. Tapa odczytuje teraz pliki `.git` repozytorium dokładnie tak jak Git.

## Poprawki

Zmiana rozmiaru okna, gdy historia jest przewinięta wstecz, nie powoduje już awarii Tapy. Program, który wysyła do schowka więcej niż 64 KB, nie zostawia już w nim uciętej części; Tapa ignoruje całe żądanie. Logowanie do Codexa lub przez Codexa do serwera MCP informuje teraz, czy się powiodło, a otwarta lista serwerów MCP pokazuje nowy stan. Jeśli coś pójdzie nie tak, gdy Tapa pyta o niezapisane pliki, okno pozostaje otwarte, zamiast zamknąć się bez pytania. Naprawiono rzadki przypadek, w którym terminal po przewinięciu lub zmianie rozmiaru przez chwilę pokazywał starszy ekran.

## Większa niezawodność

Błąd podczas przetwarzania przez Tapę wiadomości od agenta nie kończy już sesji Codexa ani OpenCode. Błędy w tle trafiają teraz do dziennika systemowego, gdzie pokazuje je Console.app, zamiast przepadać. Zmiana w oknie ustawień jest stosowana raz zamiast dwa razy.
