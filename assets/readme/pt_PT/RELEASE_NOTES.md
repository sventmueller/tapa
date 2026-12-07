## Agentes

- Num separador do Claude, /mcp abre a vista de MCP e um /config sozinho abre as definições, agora que o próprio Claude Code oferece ambos; os nomes longos nas janelas dos agentes passam para a linha seguinte em vez de serem cortados.
- Uma sessão do Claude retomada mantém a hora de cada entrada, uma sessão do Claude renomeada volta após reiniciar, e uma falha ao iniciar o Claude mostra o seu erro uma única vez.
- Um separador do Codex ou do OpenCode rebobinado volta após reiniciar com o seu próprio agente, e a lista de sessões a retomar mostra cada conversa uma única vez.
- Um erro do OpenCode aparece uma única vez e já não propõe iniciar sessão no Claude.

## Editor

- Shift-Tab reduz em um nível a indentação das linhas abrangidas num único passo de anular, pelo que Shift-Tab anula o Tab; Enter indenta após as palavras que abrem um bloco, e as que o fecham regressam à profundidade do seu início.
- Escrever em vários cursores anula-se como escrever num só, e um espaço duplo no código já não se transforma num ponto final.
- Um ficheiro abre com o cursor no início; um ficheiro que não pode ser lido tal como está, como um em Latin-1, indica porque abre só para leitura, e a barra de um ficheiro alterado ou eliminado fora do Tapa mantém os botões na margem direita.
- Ao fechar com alterações não guardadas num único ficheiro, a pergunta indica esse ficheiro e propõe “Guardar”.

## Ficheiros

- O painel Ficheiros indica “Pasta não encontrada” quando a sua pasta é renomeada ou eliminada e volta a mostrá-la assim que regressa; uma pasta sem permissão de leitura indica-o.
- Os ficheiros que o Git segue já não aparecem como ignorados quando uma regra de exclusão os abrange.
- Um duplo clique mantém um ficheiro no seu próprio separador, e nos idiomas escritos da direita para a esquerda as setas das pastas apontam no sentido certo.

## Terminal, separadores e Git

- Um clique na linha das linhas ocultas de um bloco de comando recolhido expande-o, e a barra de um bloco de comando já não tapa o comando.
- Após reiniciar com espaços de trabalho restaurados, os cliques na barra de separadores chegam ao separador sob o ponteiro.
- Após uma mudança de ramo recusada, o painel Git volta a mostrar o ramo atual.

## Espaços de trabalho remotos

- A janela de ligação indica que o Git e os outros programas do projeto são executados no servidor assim que o permitir.

## Segurança

- O JSON é lido com o serde_json 1.0.157, que corrige duas vulnerabilidades publicadas na leitura de dados não fidedignos (RUSTSEC-2026-0649, RUSTSEC-2026-0650).
