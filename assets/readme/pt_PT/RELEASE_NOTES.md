## Segurança

Num espaço de trabalho não fidedigno, o Git deixou de executar um programa indicado nas definições de um submódulo que o `.gitmodules` não lista, e as definições de um repositório já não conseguem fazer com que o Tapa leia gigabytes de dados. O Tapa lê agora os ficheiros `.git` de um repositório exatamente como o Git.

## Correções

Redimensionar uma janela enquanto o histórico está deslocado para trás já não faz o Tapa falhar. Um programa que envia mais de 64 KB para a área de transferência já não deixa lá uma parte cortada; o Tapa ignora o pedido inteiro. Iniciar sessão no Codex, ou num servidor MCP através do Codex, indica agora se resultou, e uma lista aberta de servidores MCP mostra o novo estado. Se algo correr mal enquanto o Tapa pergunta por ficheiros não guardados, a janela permanece aberta em vez de fechar sem a pergunta. Foi corrigido um caso raro em que o terminal mostrava por instantes um ecrã anterior depois de deslocar ou redimensionar.

## Mais fiável

Um erro enquanto o Tapa processa uma mensagem de um agente já não termina uma sessão do Codex ou do OpenCode. Os erros em segundo plano vão agora para o registo do sistema, onde o Console.app os mostra, em vez de se perderem. Uma alteração na janela de definições é aplicada uma vez em vez de duas.
