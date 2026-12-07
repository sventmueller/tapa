## Agentes

- Em uma aba do Claude, /mcp abre a visão de MCP e um /config sozinho abre os ajustes, agora que o próprio Claude Code oferece os dois; nomes longos nas janelas dos agentes quebram a linha em vez de serem cortados.
- Uma sessão do Claude retomada mantém o horário de cada entrada, uma sessão do Claude renomeada volta após reiniciar, e uma falha ao iniciar o Claude mostra seu erro uma única vez.
- Uma aba do Codex ou do OpenCode rebobinada volta após reiniciar com seu próprio agente, e a lista de sessões para retomar mostra cada conversa uma única vez.
- Um erro do OpenCode aparece uma única vez e não oferece mais entrar no Claude.

## Editor

- Shift-Tab recua as linhas afetadas em um nível em um único passo de desfazer, de modo que Shift-Tab desfaz o Tab; Enter recua após as palavras que abrem um bloco, e as que o fecham voltam à profundidade do seu início.
- Digitar com vários cursores se desfaz como digitar com um, e um espaço duplo no código não vira mais um ponto final.
- Um arquivo abre com o cursor no início; um arquivo que não pode ser lido como está, como um em Latin-1, diz por que abre somente para leitura, e a barra de um arquivo alterado ou apagado fora do Tapa mantém seus botões na borda direita.
- Ao fechar com alterações não salvas em um único arquivo, a pergunta nomeia esse arquivo e oferece “Salvar”.

## Arquivos

- O painel Arquivos informa “Pasta não encontrada” quando sua pasta é renomeada ou apagada e volta a mostrá-la assim que ela retorna; uma pasta sem permissão de leitura avisa isso.
- Arquivos que o Git rastreia não aparecem mais como ignorados quando uma regra de exclusão os cobre.
- Um clique duplo mantém um arquivo em sua própria aba, e em idiomas escritos da direita para a esquerda as setas das pastas apontam para o lado certo.

## Terminal, abas e Git

- Um clique na linha das linhas ocultas de um bloco de comando recolhido o expande, e a barra de um bloco de comando não cobre mais o comando.
- Após reiniciar com espaços de trabalho restaurados, os cliques na barra de abas chegam à aba sob o ponteiro.
- Após uma troca de branch recusada, o painel Git volta a mostrar o branch atual.

## Espaços de trabalho remotos

- A janela de conexão informa que o Git e os outros programas do projeto rodam no servidor assim que você permitir.

## Segurança

- O JSON é lido com o serde_json 1.0.157, que corrige duas vulnerabilidades publicadas na leitura de entradas não confiáveis (RUSTSEC-2026-0649, RUSTSEC-2026-0650).
