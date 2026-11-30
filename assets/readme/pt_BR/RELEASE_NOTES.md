## Atualizações menores

As atualizações agora baixam apenas o que mudou em vez da imagem de disco inteira, e a própria imagem de disco ficou cerca de um quarto menor.

## Mais rápido

Digitar no prompt não espera mais pelo disco: os preenchimentos, o histórico de comandos e as cores dos comandos são preparados em segundo plano. As teclas chegam a um programa mesmo enquanto ele inunda o terminal com saída, e a saída de texto simples voltou a ser tão rápida quanto antes da 1.0.10. Trocar de aba dá menos trabalho, e as abas de agente não reconstroem mais uma conversa a cada palavra de uma resposta longa ou a cada linha de um comando em execução.

## Menos memória

Todos os terminais compartilham um único cache de glifos com um quarto do tamanho anterior. Janelas ocultas e cobertas devolvem sua memória gráfica, o painel do Git só é criado quando é aberto, e as janelas de um espaço de trabalho que não é exibido há 15 minutos são liberadas. As conversas dos agentes mantêm menos visualizações concluídas.

## Mais confiável

Os programas não conseguem mais travar o Tapa nem fazê-lo fechar inesperadamente com imagens, glifos registrados ou modelos 3D: arquivos e imagens carregam em segundo plano com um limite de tempo, e animações, glifos e modelos ficam dentro de limites de memória. Os espaços de trabalho são salvos 30 segundos após uma alteração, não apenas quando o Tapa é encerrado, e um estado salvo que não pode ser lido é posto de lado em vez de ser sobrescrito. Arquivos de ajustes danificados dos agentes não são mais redefinidos, e uma segunda instância do Tapa não assume mais os pedidos de senha SSH da primeira. Quando uma parte do Tapa falha em segundo plano, a aba afetada é encerrada de forma limpa e o erro é gravado no log.
