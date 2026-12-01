## Segurança

Em um espaço de trabalho não confiável, o Git não executa mais um programa indicado nos ajustes de um submódulo que o `.gitmodules` não lista, e os ajustes de um repositório não conseguem mais fazer o Tapa ler gigabytes de dados. O Tapa agora lê os arquivos `.git` de um repositório exatamente como o Git.

## Correções

Redimensionar uma janela enquanto o histórico está rolado para trás não faz mais o Tapa travar. Um programa que envia mais de 64 KB para a área de transferência não deixa mais uma parte cortada ali; o Tapa ignora a solicitação inteira. Entrar no Codex, ou em um servidor MCP pelo Codex, agora informa se deu certo, e uma lista aberta de servidores MCP mostra o novo estado. Se algo der errado enquanto o Tapa pergunta sobre arquivos não salvos, a janela continua aberta em vez de fechar sem a pergunta. Foi corrigido um caso raro em que o terminal mostrava por um instante uma tela anterior depois de rolar ou redimensionar.

## Mais confiável

Um erro enquanto o Tapa processa uma mensagem de um agente não encerra mais uma sessão do Codex ou do OpenCode. Erros em segundo plano agora vão para o registro do sistema, onde o Console.app os mostra, em vez de se perderem. Uma alteração na janela de ajustes é aplicada uma vez em vez de duas.
