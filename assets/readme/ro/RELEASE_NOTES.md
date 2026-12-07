## Agenți

- Într-o filă Claude, /mcp deschide vederea MCP, iar un /config simplu deschide configurările, acum că însuși Claude Code le oferă pe amândouă; numele lungi din ferestrele agenților trec pe rândul următor în loc să fie tăiate.
- O sesiune Claude reluată păstrează ora proprie a fiecărei intrări, o sesiune Claude redenumită revine după o repornire, iar o pornire eșuată a lui Claude își afișează eroarea o singură dată.
- O filă Codex sau OpenCode derulată înapoi revine după o repornire cu propriul agent, iar lista sesiunilor de reluat afișează fiecare conversație o singură dată.
- O eroare OpenCode apare o singură dată și nu mai propune autentificarea în Claude.

## Editor

- Shift-Tab reduce cu un nivel indentarea rândurilor atinse într-un singur pas de anulare, astfel încât Shift-Tab anulează Tab; Enter indentează după cuvintele care deschid un bloc, iar cuvintele care îl închid revin la adâncimea începutului său.
- Tastarea la mai multe cursoare se anulează la fel ca tastarea la unul, iar un spațiu dublu în cod nu mai devine punct.
- Un fișier se deschide cu cursorul la început; un fișier care nu poate fi citit așa cum este, de exemplu unul în Latin-1, spune de ce se deschide doar pentru citire, iar bara unui fișier modificat sau șters în afara Tapa își păstrează butoanele la marginea dreaptă.
- La închidere cu modificări nesalvate într-un singur fișier, întrebarea numește acel fișier și oferă „Salvați”.

## Fișiere

- Panoul Fișiere afișează „Dosarul nu a fost găsit” când dosarul său este redenumit sau șters și îl afișează din nou imediat ce revine; un dosar fără drept de citire spune acest lucru.
- Fișierele urmărite de Git nu mai apar ca ignorate atunci când le acoperă o regulă de ignorare.
- Un dublu clic păstrează un fișier în propria filă, iar în limbile scrise de la dreapta la stânga săgețile dosarelor indică direcția corectă.

## Terminal, file și Git

- Un clic pe rândul cu rândurile ascunse ale unui bloc de comandă restrâns îl extinde, iar bara unui bloc de comandă nu mai acoperă comanda.
- După o repornire cu spații de lucru restaurate, clicurile pe bara de file ajung la fila de sub cursor.
- După o schimbare de ramură refuzată, panoul Git afișează din nou ramura curentă.

## Spații de lucru la distanță

- Dialogul de conectare spune că Git și celelalte programe ale proiectului rulează pe server imediat ce permiteți acest lucru.

## Securitate

- JSON este citit cu serde_json 1.0.157, care remediază două vulnerabilități publicate la analiza datelor de intrare nesigure (RUSTSEC-2026-0649, RUSTSEC-2026-0650).
