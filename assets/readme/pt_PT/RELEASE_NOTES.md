## Janelas
- Sair do último separador de uma janela em ecrã completo já não deixa uma imagem parada sobre o espaço; a janela só fecha depois de o novo separador da frente estar selecionado.
- A janela das definições acompanha o tamanho do texto da interface, e o item das contas na barra de ferramentas aparece como uma pessoa.

## Terminais e agentes
- Enquanto os agentes transmitem e os terminais escrevem, o que escreve tem prioridade: as atualizações dos terminais sem foco e dos separadores de IA esperam pela sua entrada e continuam a avançar.
- Com pouca memória, o Tapa liberta as cronologias dos agentes, as disposições do editor e as páginas do navegador dos separadores que estão fora de vista há algum tempo, além das janelas dos espaços de trabalho fora do ecrã; o histórico, o conteúdo dos terminais, as seleções e o texto não guardado mantêm-se.
- Terminais e separadores de IA fechados libertam a memória de imediato, e o modo de cópia do terminal já não guarda uma segunda cópia do histórico.
- A chave da conta é lida fora do thread principal, e as gravações do tráfego dos agentes são eliminadas ao fim de 7 dias.

## iPhone
- O iPhone alterna entre as suas contas de agentes e mostra o consumo de cada início de sessão.
- Os pedidos de permissão das sessões do Claude podem ser respondidos no iPhone com todas as opções do cartão, como permitir um comando para toda a sessão.

## Fiabilidade
- Uma saída do Git e das sugestões de comandos que fica cortada ou é maior do que o seu limite conta como erro em vez de resultado parcial.
- Uma definição alterada tem efeito assim que é guardada; se guardar falhar, o valor anterior mantém-se, e o Tapa espera ao sair até que as definições estejam escritas.
- Os diagnósticos são escritos em app.log.
