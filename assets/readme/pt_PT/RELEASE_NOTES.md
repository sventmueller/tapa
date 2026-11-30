## Atualizações mais pequenas

As atualizações descarregam agora apenas o que mudou em vez da imagem de disco inteira, e a própria imagem de disco é cerca de um quarto mais pequena.

## Mais rápido

Escrever no prompt já não espera pelo disco: as conclusões, o histórico de comandos e as cores dos comandos são preparados em segundo plano. As teclas chegam a um programa mesmo enquanto este inunda o terminal com saída, e a saída de texto simples voltou a ser tão rápida como antes da 1.0.10. Mudar de separador dá menos trabalho, e os separadores de agente já não reconstroem uma conversa a cada palavra de uma resposta longa ou a cada linha de um comando em execução.

## Menos memória

Todos os terminais partilham uma única cache de glifos com um quarto do tamanho anterior. As janelas ocultas e tapadas devolvem a sua memória gráfica, o painel do Git só é criado quando é aberto, e as janelas de um espaço de trabalho que não é mostrado há 15 minutos são libertadas. As conversas dos agentes mantêm menos vistas concluídas.

## Mais fiável

Os programas já não conseguem bloquear o Tapa nem fazê-lo falhar com imagens, glifos registados ou modelos 3D: os ficheiros e as imagens carregam em segundo plano com um limite de tempo, e as animações, os glifos e os modelos ficam dentro de limites de memória. Os espaços de trabalho são guardados 30 segundos após uma alteração, não só ao sair do Tapa, e um estado guardado que não pode ser lido é posto de parte em vez de ser substituído. Os ficheiros de definições danificados dos agentes já não são repostos, e uma segunda instância do Tapa já não assume os pedidos de palavra-passe SSH da primeira. Quando uma parte do Tapa falha em segundo plano, o separador afetado termina de forma limpa e o erro é escrito no registo.
