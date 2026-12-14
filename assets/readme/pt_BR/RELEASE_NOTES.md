## Janelas
- Sair da última aba de uma janela em tela cheia não deixa mais uma imagem parada sobre o espaço; a janela só se fecha depois que a nova aba da frente é selecionada.
- A janela de ajustes acompanha o tamanho do texto da interface, e o item de contas na barra de ferramentas aparece como uma pessoa.

## Terminais e agentes
- Enquanto os agentes transmitem e os terminais imprimem, sua digitação vem primeiro: as atualizações dos terminais fora de foco e das abas de IA esperam sua entrada e continuam avançando.
- Com pouca memória, o Tapa libera as linhas do tempo dos agentes, os layouts do editor e as páginas do navegador das abas que estão fora de vista há algum tempo, além das janelas dos espaços de trabalho fora da tela; o histórico, o conteúdo dos terminais, as seleções e o texto não salvo permanecem.
- Terminais e abas de IA fechados liberam a memória na hora, e o modo de cópia do terminal não guarda mais uma segunda cópia do histórico.
- A chave da conta é lida fora do thread principal, e as gravações do tráfego dos agentes são apagadas após 7 dias.

## iPhone
- O iPhone alterna entre suas contas de agentes e mostra o consumo de cada início de sessão.
- As solicitações de permissão das sessões do Claude podem ser respondidas no iPhone com todas as opções do cartão, como permitir um comando para a sessão inteira.

## Confiabilidade
- Uma saída do Git e das sugestões de comandos que fica cortada ou é maior que seu limite conta como erro em vez de resultado parcial.
- Um ajuste alterado passa a valer assim que é salvo; se salvar falhar, o valor anterior continua, e o Tapa espera ao encerrar até que os ajustes sejam gravados.
- Os diagnósticos são gravados em app.log.
