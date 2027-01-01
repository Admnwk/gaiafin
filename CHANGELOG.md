# Mudanças

O formato segue a ideia de um registro por versão, do mais novo para o mais antigo.

## 0.1.0-alpha.7

Abrir com a biometria funciona no celular, e o aplicativo tem ícone próprio. Atualize por cima da versão anterior; faça antes
um backup.

### Corrigido

- No Android, abrir com a biometria não funcionava em nenhuma versão anterior: a digital era aceita e o aplicativo voltava a
  pedir o PIN. Quem já tinha ligado a biometria não precisa ligar de novo.
- Quando a biometria do aparelho muda (uma digital nova, por exemplo), ela aparece desligada em Ajustes, e o aviso diz onde
  ligar de novo.

### Mudou

- O aplicativo tem ícone próprio no Windows e no Android, também na forma de uma cor só dos ícones com o tema do Android.
- No Android, a tela que aparece enquanto o aplicativo abre tem a cor de fundo do tema.

## 0.1.0-alpha.6

O programa do Windows: janela protegida da captura de tela, tudo pelo teclado e duas colunas na janela larga. No Android
muda pouco. Atualize por cima da versão anterior; faça antes um backup.

### Novo no Windows

- A foto da tela, a gravação e o acesso remoto veem a janela preta. Vem ligado; quem trabalha por acesso remoto ou precisa
  mostrar a tela desliga em Ajustes > Privacidade.
- A janela abre no lugar e no tamanho em que foi fechada, e a barra de título acompanha o tema do aplicativo.
- O extrato pode ser arrastado do Explorador de Arquivos para a janela.
- Ctrl+K abre a busca de comandos: escreva o que quer fazer, o nome de uma conta ou um gasto, como `mercado 84,90`.
- Atalhos: Ctrl+N lança, Ctrl+F busca, Ctrl+I importa, Ctrl+H esconde os valores, Ctrl+L bloqueia, Ctrl+1 a Ctrl+5 trocam
  de tela e Esc volta.
- Na janela larga, Agenda, Plano, Contas e Ajustes usam duas colunas.

### Mudou

- No tema escuro, as caixas de diálogo e as folhas têm contorno.
- O X da janela e o bloqueio pelo teclado esperam a gravação em curso e perguntam antes de perder a frase de recuperação ainda
  não anotada ou a senha do backup ainda não salva.

### Corrigido

- Um arquivo de extrato que não se deixa ler tira da tela o que foi lido antes dele, e as colunas escolhidas para uma planilha
  não passam para a seguinte.
- A frase de recuperação nova vale assim que é trocada, sem esperar o backup terminar.
- Na Agenda, o valor da linha sem menu fica alinhado com os outros.

## 0.1.0-alpha.5

Correções: escolha de arquivo no Android sem deixar cópia, a conta certa na linha digitada, importação inteira ou nenhuma,
e um registro de falhas que fica só no aparelho. Atualize por cima da versão anterior; faça antes um backup.

### Mudou

- Ajustes > Sobre tem o "Registro de falhas": o que deu errado por dentro do aplicativo, guardado só neste aparelho, sem
  valor, nome nem descrição. Dá para copiar e apagar; nada é enviado.
- Arquivo de extrato com várias contas entra inteiro ou não entra.
- Cartão que fecha e vence no fim do mês: no mês curto, a fatura fecha na véspera do vencimento, e não mais no mesmo dia.
- Compra parcelada vai até 120 vezes, e a descrição de uma linha importada, até 200 letras, como no resto do aplicativo.
- No calendário da Agenda, entrada, saída e transferência têm formas diferentes, além da cor.

### Corrigido

- Escrever o nome inteiro da conta ("cinema 30 conta azul") podia escolher outra conta. Agora escolhe a certa, e o nome
  sai da descrição, com a palavra que o ligava ("com", "na").
- No Android, o extrato ou a imagem escolhidos não deixam mais cópia no aparelho, e arquivo grande demais é recusado com
  aviso em vez de derrubar o aplicativo.
- A fatura por pagar de um cartão arquivado continua na Agenda.
- Os ajustes que não se deixam ler não são mais trocados pelos padrões em silêncio, o que desligava o backup automático.
- Ao alterar ou excluir um lançamento no meio da lista do Início, ela fica onde estava.
- Voltar no "Repita o PIN" volta a escolher o PIN, e não sai da tela.
- Excluir o cartão, ou trocar o tipo da conta, fecha a tela da fatura dele.
- Quem usa senha lê "senha", e não "PIN", nas telas e nos avisos.
- Biometria que não responde libera o PIN depois de um minuto e meio.
- Nome em branco diz que falta preencher.
- Backup feito numa versão mais nova diz que falta atualizar o aplicativo, mesmo que o formato tenha mudado.

## 0.1.0-alpha.4

Correções: telas que travavam ou perdiam o digitado, regras de conta, cartão e conta fixa, e resposta rápida com muitos
lançamentos. Atualize por cima da versão anterior; faça antes um backup.

### Mudou

- Voltar, ou fechar a janela, com algo digitado num formulário pergunta antes de descartar. Durante a gravação, o Voltar
  espera.
- Excluir conta, categoria, meta ou conta fixa, descartar uma linha importada e pular várias contas fixas de uma vez
  oferecem "Desfazer".
- Uma transferência com data futura aparece na Agenda e em "O que vem", e dali se altera ou se exclui.
- No Windows, fechar a janela faz antes o backup do dia, e o aplicativo abre uma vez só em cada pasta de dados.
- Com o celular deitado, o teclado de números fica ao lado do resto, no PIN e em Lançar.
- Mudar a repetição de uma conta fixa (de mensal para semanal, por exemplo) conta de novo a partir de agora. Se houver
  atrasadas, o aplicativo avisa antes que elas saem da agenda.
- Conta com linha importada a confirmar não se exclui: confirme ou descarte as linhas antes.
- Conta que guarda uma meta ou paga um cartão não vira cartão.
- A busca exige todas as palavras digitadas; antes só olhava as seis primeiras.
- Com muitos lançamentos, tudo responde mais depressa: num banco de 50 mil, confirmar 5 mil linhas de extrato caiu de
  quase 4 minutos para cerca de 2 segundos.
- Banco na versão 11 do desenho das tabelas (a atualização é automática ao abrir). A versão anterior do aplicativo não
  abre o banco já atualizado.

### Corrigido

- Voltar enquanto um lançamento era gravado fechava duas telas e deixava o aplicativo vazio.
- Telas que passavam do tamanho da janela: o PIN, a primeira abertura, Lançar e o menu lateral com o celular deitado; os
  avisos do alto com letra grande.
- A frase de recuperação aparece inteira com letra grande, em vez de cortada.
- "Esconder valores" vale também em "A confirmar" e no aviso do lançamento salvo.
- A regra criada a partir de uma descrição comprida era recusada; agora o texto já vem no tamanho que cabe.
- A Agenda aberta na virada do mês passa para o mês novo.
- O computador que dormiu com o aplicativo aberto acorda com ele trancado.
- A pasta do backup que não responde não segura mais o bloqueio, e o aviso do backup diz o que houve.
- No Windows, a falha antes da primeira tela aparece, em vez de o programa ficar rodando sem janela.
- Mudar a repetição de uma conta fixa antiga criava dezenas de atrasadas que nunca existiram.
- A compra feita num cartão que depois virou conta corrente não se editava nem se restaurava.
- Uma linha importada cuja conta foi excluída impedia de confirmar todas as outras.
- Extrato OFX muito grande ou fora do padrão deixava o programa parado por minutos.
- Arquivo de acesso gravado por uma versão mais nova pede para atualizar o programa, em vez de parecer estragado.

## 0.1.0-alpha.3

Correções: backup e restauração sem perda, e o valor certo em cada lançamento, extrato e fatura. Atualize por cima da
versão anterior; faça antes um backup.

### Mudou

- Uma conta que passe do limite do número para com erro também na versão de entrega, em vez de seguir com um valor
  errado.
- OpenSSL 4.0.4 na cifra do banco, no lugar do 3.6.3, que saiu do suporte. O banco e o backup de antes abrem do mesmo
  jeito.
- O nome do backup automático diz de que aparelho ele é, e cada aparelho guarda os 7 dele: dois na mesma pasta não
  apagam mais os backups um do outro. Os backups gravados pelas versões anteriores continuam abrindo e ficam na pasta;
  o aplicativo não os apaga mais.
- Na tela de lançar, um número que pode ser parte do nome ("loja 24 horas", "99 táxi") vira a pergunta "Usar como
  valor", em vez de entrar calado como valor. Ao alterar um lançamento, a descrição não mexe mais no valor.
- Cada conta fixa atrasada fica na agenda até ser lançada ou pulada: resolver a mais nova não tira as de antes.
- Extrato em outra moeda só entra depois de quem usa dizer que os valores valem como reais; o aplicativo não converte.
- A fatura separa o que foi pago do pagamento marcado para depois: a vencida só aparece como paga quando ele acontece.
- O dinheiro que sai do cartão por transferência (um saque) entra na fatura do dia dele, como uma compra; antes, desfazia
  o pagamento de uma fatura já paga.
- Banco na versão 10 do desenho das tabelas (a atualização é automática ao abrir). A versão anterior do aplicativo não
  abre o banco já atualizado.
- A frase de recuperação nova só passa a valer depois de anotada e conferida; até lá, a antiga continua. Com a frase na
  tela, o bloqueio por falta de uso espera 15 minutos.

### Corrigido

- Escolher Receita e depois escrever "freela 500" gravava uma despesa. O tipo e o valor escolhidos na tela agora ficam.
- "0.500" não é mais lido como 500.
- O número que o banco reaproveita em outra compra não faz mais essa compra sumir na importação. A linha que o banco
  manda de novo em outro dia ou com outro valor pede a decisão de quem usa.
- "Já lançado?" é conferido na hora, também para o que foi digitado depois de o extrato chegar, e a confirmação de várias
  linhas de uma vez para se alguma passou a ter dúvida, em vez de duplicar o lançamento.
- O aviso do banco que chega depois do extrato pergunta se é o mesmo gasto. Dois avisos do mesmo valor não casam mais com
  o mesmo lançamento.
- Planilha: aspas no meio da descrição não engolem mais as linhas seguintes; débito e crédito com zero na coluna vazia e
  coluna de valor em moeda estrangeira são lidos certos.
- O crédito que sobra no cartão cobre as contas fixas previstas nele antes de a projeção tirar dinheiro da conta.
- A conta fixa aceita da sugestão começa no mês seguinte ao último pagamento, também quando ele foi feito antes do dia.
- Com duas janelas abertas, alterar um campo numa não desfaz o que a outra gravou nos outros; o mesmo campo mudado nas
  duas é recusado, com aviso.
- Restaurar com o PIN ou a frase errados não grava nem apaga mais nada na pasta do backup. O backup feito antes de uma
  restauração tem nome próprio e nunca é apagado pelo aplicativo.
- Restaurar um backup destes mesmos dados mantém a frase de recuperação e a senha do backup de agora; antes, voltavam as
  da época do backup. No backup de outro aparelho passam a valer as dele, e a tela diz.
- O backup que ficou pela metade porque o programa parou no meio da gravação sai da pasta no próximo backup, em vez de
  contar como um dos 7.
- O backup salvo em outro lugar é relido e comparado antes de aparecer como salvo. No Windows, o arquivo que já existia
  com o mesmo nome só é trocado depois de o novo estar inteiro.
- A primeira abertura interrompida não deixa mais o aplicativo sem conta ou sem categorias, nem a frase de recuperação
  sem aparecer. Voltar com a frase na tela pergunta antes de fechar.
- Voltar enquanto o PIN, a senha ou a frase estão sendo gravados espera a gravação, e a tela diz o que aconteceu.
- Enter com o campo da senha vazio não conta mais como tentativa errada.
- Os dados de exemplo que não abrem levam de volta à tela de bloqueio, com o motivo; antes, a tela continuava aberta sobre
  o banco de exemplo.
- Conta fixa criada com o relógio do aparelho adiantado não deixa mais de aparecer depois de o relógio ser acertado.
- O arquivo dos dados que sumiu do lugar não vira mais um banco vazio calado: o aplicativo avisa, e só começa vazio se
  quem usa escolher. A pasta do backup automático é desligada nessa hora, para os backups bons não saírem dela.
- Restauração de backup recusada na última etapa deixa o banco que havia inteiro, com a gravação mais recente.
- Restauração que falha e deixa o banco fechado leva à tela de bloqueio, com o motivo.
- O aviso do rodapé (com o "Desfazer") não fica mais por cima da tela bloqueada.
- Com o relógio do aparelho que já esteve adiantado, o backup recém-feito não é mais apagado no lugar dos antigos.
- A frase de recuperação nova, ou o PIN trocado, valia sem o aplicativo dizer quando o aparelho recusava só o último
  passo da gravação: agora a troca que valeu é mostrada como feita.
- Caractere invisível que vem no texto colado sai do nome e da descrição, e não atrapalha mais a busca.
- Conta fixa com o fim antes do começo, e cartão que fecha e vence no mesmo dia, são recusados na tela antes de salvar,
  com o motivo.
- Biometria com o dado guardado estragado é desligada e pede o PIN ou a senha, em vez de falhar toda vez.
- Aviso do banco que chega com o leitor fora do ar (aparelho que acabou de reiniciar, ou aplicativo derrubado por falta
  de memória) não se perde mais: ao voltar, o leitor busca os que ainda estão na barra de notificações.
- O backup salvo em outro lugar agora aparece como o último backup e adia o lembrete do Início; antes, a tela seguia
  dizendo que nenhum tinha sido feito. Ao começar vazio, o último backup dos dados que sumiram deixa de contar.
- A câmera do QR Code é desligada sempre que a tela sai ou o aplicativo vai para o fundo, também se isso acontecer
  enquanto ela ainda abre.

## 0.1.0-alpha.2

Captura no aparelho: notificações do banco (Android) e QR Code do Pix e da nota fiscal.

### Novo

- Leitores no núcleo (`fin-importa`): QR Code do Pix (BR Code com a conferência CRC16; a chave Pix de quem recebe
  não sai do leitor) e da nota fiscal (endereço só de Secretaria da Fazenda, dígito da chave, estado da chave igual
  ao do endereço, nota de teste recusada); QR Code numa imagem; aviso de compra do aplicativo do banco (valor,
  sentido, loja e final do cartão).
- Avisos do banco no Android: em **Ajustes > Ler notificações do banco**, os aplicativos escolhidos, cada um numa
  conta; os avisos esperam numa fila cifrada com o aplicativo trancado e viram sugestões na caixa **A confirmar**,
  com uma faixa que conta o que entrou e o que ficou de fora. O extrato que chega depois toma o lugar do aviso
  pendente, sem duplicar.
- QR Code na tela de lançar: câmera no Android, imagem no Android e no Windows. O Pix preenche quem recebe e o valor;
  a nota preenche a loja e o mês, e o dia e o valor quando o QR traz. Sem o dia, a tela só salva depois de
  escolhido; **Ver a nota no site da SEFAZ** abre a consulta no navegador (só endereço de Secretaria da Fazenda).
  A mesma nota lida de novo avisa; a loja lembra o nome e a categoria do último lançamento dela.
- Banco na versão 9 do desenho das tabelas (a atualização é automática ao abrir).

### Permissões

- Android: câmera (pedida só ao ler o QR) e acesso às notificações (ligado por quem usa, no ajuste do sistema). O
  aplicativo continua sem a permissão de internet e sem microfone.

## 0.1.0-alpha.1

Primeira versão para experimentar (alpha), no Android e no Windows.

### Novo

- Núcleo (`fin-core`): banco cifrado por inteiro (SQLCipher) com chave de 256 bits; recusa banco em claro, chave
  errada, programa sem a cifra e arquivo de versão mais nova.
- Valores (`fin-tipos`): dinheiro em centavos inteiros, com soma conferida, fração arredondada para o par mais
  próximo (ABNT NBR 5891) e divisão em parcelas que somam o total; data de calendário; identificador que ordena
  por criação (UUID versão 7, RFC 9562).
- Registros no núcleo: espaço, conta, categoria em dois níveis, lançamento e transferência entre contas. Excluir
  marca o registro e restaurar o traz de volta; nada é apagado.
- Registro de operações: toda escrita é uma operação do aparelho, com ordem e relógio que não anda para trás; as
  operações, recebidas em ordem, refazem o banco em outro aparelho.
- Saldo da conta, até um dia ou no total, e entradas e saídas do período.
- Ponte (`fin-ffi`) entre o aplicativo e o núcleo.
- Aplicativo (`app`) para Android e Windows com a tela de autoteste do núcleo.
- Guarda da chave do banco: PIN de 8 a 12 dígitos ou senha de 8 caracteres ou mais; PIN fraco (dígito repetido ou
  escada) é recusado. A chave fica embrulhada duas vezes, pelo segredo e por uma frase de recuperação de 24
  palavras em português. Depois do quinto erro a tentativa espera 30 segundos, e a espera dobra a cada erro, até
  uma hora. A frase sorteada deixa de fora 12 palavras da lista que constrangem quem a lê em voz alta.
- Aplicativo essencial: primeira abertura (criar o PIN ou a senha, anotar e conferir a frase, biometria opcional
  no Android), bloqueio ao sair da tela por um minuto, recuperação pela frase, troca do segredo e frase nova.
- Início com o saldo de todas as contas, as entradas e saídas do mês e a lista por dia, com busca (sem ligar para
  acento nem maiúscula) em descrição, categoria e conta, e filtro por sentido, conta, categoria e período.
- Lançar despesa, receita e transferência; dá para escrever tudo numa linha (`mercado 84,90 carteira`) e o núcleo
  separa valor, conta e categoria. Desfazer logo depois de salvar.
- Contas e categorias com cor e ícone; categorias iniciais criadas na primeira abertura.
- Aparência verde sobre papel, em claro e escuro, e a opção de esconder os valores.
- Modo com dados de exemplo, num banco descartável: nada do que se faz nele fica gravado.
- No Android o backup do sistema fica desligado para o aplicativo e, fora da versão de depuração, a tela não
  aparece em captura nem na lista de aplicativos recentes.
- Teste de higiene do repositório e CI.
- PIN novo de 8 a 12 dígitos (o de 6 já criado continua abrindo); o aplicativo fecha depois de cinco minutos
  aberto sem toque e quando a hora do aparelho é recuada fora da tela; a meia-noite com o aplicativo aberto troca o
  dia das telas; sair da frase nova sem anotar pede confirmação; a frase da recuperação pode ficar escondida.
- Registro recebido com o relógio mais de um dia adiante é recusado.
- Cartão de crédito: dia do fechamento e do vencimento, conta que paga, fatura de cada mês, compra parcelada em
  parcelas que somam o total, pagamento total ou parcial da fatura.
- Contas fixas (mensal, semanal ou anual) que aparecem como previstas e só viram lançamento quando confirmadas;
  pular um mês; sugestão de conta fixa quando o mesmo gasto se repete. Agenda do mês e saldo previsto.
- Plano do mês: teto global e por categoria, com aviso em 80% e 100%, e "posso gastar hoje". Metas com valor,
  prazo e conta onde o dinheiro fica, com o aporte sugerido do mês.
- Importação de extrato em OFX e CSV, com reconhecimento das colunas da planilha, caixa "A confirmar", sem
  duplicar o que já existe, regras de categoria e casamento com transferência e pagamento de fatura.
- Backup cifrado que abre pela frase de recuperação ou por uma senha do backup (nunca pelo PIN): automático numa
  pasta escolhida, uma vez por dia quando há mudança, guardando os 7 mais novos; backup avulso; restaurar na
  primeira abertura ou por cima dos dados atuais.
- Documentos de instalação e de primeiros passos; fluxo de release com o pacote do Windows, o APK assinado e o
  SHA-256 de cada arquivo.
