# Primeiros passos

Um passeio pelo gaiafin, na ordem em que as coisas aparecem. Para só olhar antes, escolha **Ver com dados de
exemplo** na primeira tela: é um banco descartável, e nada do que se faz nele fica gravado.

## 1. PIN ou senha, e a frase de recuperação

Na primeira abertura, escolha um PIN (8 a 12 dígitos, sem sequência nem dígito repetido) ou uma senha (8
caracteres ou mais). Os dados ficam num banco cifrado, e o PIN ou a senha abrem a chave dele.

Em seguida aparece a **frase de recuperação**: 24 palavras. Anote em papel, na ordem, e guarde longe do aparelho.
O aplicativo pede algumas palavras para conferir a anotação. A frase é o único jeito de entrar se o PIN for
esquecido (**Esqueci o PIN** na tela de bloqueio) e abre os backups. Não há servidor nem "esqueci a senha" por
e-mail: sem o PIN e sem a frase, os dados não abrem.

No Android, dá para ligar a biometria (digital ou rosto). O PIN continua valendo. Se uma digital nova for cadastrada no
aparelho, a biometria se desliga: entre com o PIN e ligue de novo em Ajustes.

Errar o PIN cinco vezes faz o aplicativo esperar 30 segundos antes da próxima tentativa, e a espera dobra a cada
erro, até uma hora.

## 2. Contas e lançamentos

Em **Contas**, cadastre onde o dinheiro está: carteira, conta corrente, poupança e cartão de crédito. Cada conta
começa com o saldo que tem hoje; dívida (conta no vermelho, fatura em aberto) entra marcada como tal.

O botão **Lançar** registra despesa, receita ou transferência. Dá para escrever tudo numa linha só, como
`mercado 84,90 carteira`: o aplicativo separa o valor, a conta e a categoria. Um número que pode ser do nome, como em
`loja 24 horas`, não entra calado: aparece **Usar R$ 24,00 como valor**, para tocar só se for mesmo. Logo depois de
salvar aparece **Desfazer**.

O **Início** mostra o saldo de todas as contas, as entradas e saídas do mês e os lançamentos por dia, com busca e
filtro. O botão de olho troca os valores por bolinhas, para mostrar a tela a alguém.

## 3. Cartão de crédito

Na conta do cartão, informe o dia do fechamento, o dia do vencimento e de qual conta sai o pagamento. A compra
cai na fatura certa: a feita no dia do fechamento ou depois vai para a fatura seguinte.

Compra parcelada: no Lançar, escolha em quantas vezes. Cada parcela aparece no mês da fatura em que será cobrada,
e as parcelas somam exatamente o total.

Para pagar a fatura, toque em **Pagar** na tela do cartão: é uma transferência da conta de pagamento para o
cartão. Pagamento parcial deixa o resto em aberto.

## 4. Contas fixas e a Agenda

Aluguel, assinatura, salário: cadastre em **Agenda > Contas fixas**, com a repetição (mensal, semanal ou anual) e o
começo. A cada vez, a conta aparece como prevista; vira lançamento quando você confirma, com o valor que de fato
pagou. Nada é lançado sozinho. **Pular desta vez** deixa aquele mês de fora.

Quando o mesmo gasto se repete nos últimos meses, o aplicativo sugere transformá-lo em conta fixa. Você aceita ou
dispensa a sugestão.

A **Agenda** mostra o mês com as fixas, as faturas a vencer e o que já está marcado para datas futuras.

## 5. Plano e metas

Em **Plano**, ponha um teto para o mês e, se quiser, para cada categoria. A barra fica amarela em 80% e vermelha
em 100%; nada é bloqueado.

O cartão **Posso gastar hoje**, no Início, divide pelo número de dias que faltam o que sobra do teto (ou da renda
prevista, sem teto), já descontadas as fixas a pagar e o aporte das metas. Toque nele para ver a conta inteira.

Uma **meta** tem um valor, um prazo e uma conta onde o dinheiro dela fica guardado. O aplicativo sugere quanto
guardar por mês e diz se a meta está em dia.

## 6. Importar o extrato do banco

Em **Contas**, escolha **Importar extrato** e o arquivo que o site ou o aplicativo do banco deixa baixar (OFX ou
planilha CSV). Na planilha, o aplicativo tenta reconhecer as colunas e pede para você conferir.

O que chega vai para a caixa **A confirmar**: nada entra no saldo antes de você olhar. Lançamentos que já existem
não são duplicados. Uma linha do extrato pode virar lançamento, transferência entre suas contas ou pagamento de
fatura. Em **Ajustes > Regras de categoria**, uma regra como "tem 'padaria' → Alimentação" faz as próximas importações já
chegarem com a categoria escolhida.

No Windows também dá para arrastar o arquivo do Explorador de Arquivos para a janela.

## 7. Backup

Em **Ajustes > Backup dos dados**:

* **Pasta do backup automático**: escolha uma pasta (no Android, pelo seletor do sistema; vale um cartão de
  memória ou uma pasta sincronizada com a nuvem). O aplicativo grava ali um backup por dia, quando houve mudança,
  e guarda os 7 mais novos deste aparelho. Dois aparelhos podem usar a mesma pasta: cada um só apaga os seus.
* **Fazer um backup agora** e **Salvar um backup em outro lugar**, para um backup avulso.
* **Senha do backup** (opcional, 12 caracteres ou mais): uma segunda forma de abrir os backups, além da frase de
  recuperação. O PIN nunca abre um backup.
* **Restaurar um backup** troca todos os dados pelos do backup. Antes disso, o aplicativo salva um backup do que
  havia, que ele nunca apaga. Se o backup é de outro aparelho, a frase de recuperação e a senha do backup passam a ser
  as dele.

O backup sai cifrado. Quem pegar o arquivo sem a frase ou a senha do backup não lê nada.

## 8. Avisos do banco (Android)

Em **Ajustes > Ler notificações do banco**, o gaiafin pode ler as notificações dos aplicativos do banco que você
escolher: cada compra ou Pix vira uma sugestão na caixa **A confirmar**. Nada é lançado sozinho, e nada sai do
aparelho (o aplicativo continua sem a permissão de internet).

1. Toque em **Abrir o ajuste** e ligue o gaiafin em **Acesso às notificações**. Se o Android não deixar ligar
   (Android 13 ou mais novo, aplicativo instalado fora da loja): **Configurações > Apps > gaiafin**, menu de três
   pontos, **Permitir configurações restritas**, e volte ao ajuste.
2. Os aplicativos que mostrarem notificação depois disso aparecem na lista. Ligue o do seu banco e escolha em que
   conta os avisos dele caem (o cartão de crédito também é uma conta).

Com o gaiafin trancado, os avisos esperam numa fila cifrada no aparelho e entram na caixa quando você abre. Uma
faixa conta o que entrou e o que ficou de fora (aviso repetido, propaganda sem valor, aplicativo desligado). Quando
o extrato do mesmo gasto chegar depois, a linha dele toma o lugar do aviso que ainda está na caixa; se você já
confirmou o aviso, a linha oferece **Já lançado?** com ele. Nada duplica.

Recusar o acesso não muda nada no resto do aplicativo. No Windows esse ajuste não existe.

## 9. QR Code do Pix e da nota fiscal

Na tela de lançar, o botão de QR Code lê o QR de um Pix ou do cupom fiscal e preenche a tela; você confere e salva.
No Android ele abre a câmera (o aplicativo pede a permissão na primeira vez); **Escolher uma imagem** lê uma foto
ou um print da galeria. No Windows o botão escolhe uma imagem. A leitura é feita no aparelho, sem internet.

- **Pix:** o nome de quem recebe e o valor, quando o QR traz. A chave Pix de quem recebe não é guardada.
- **Nota fiscal:** o QR da nota comum só traz a loja (o CNPJ) e o mês; o valor e o dia estão no site da Secretaria
  da Fazenda, que o aplicativo não consulta. Digite o valor do cupom e toque no dia da compra (a tela só salva
  depois disso: o dia decide a fatura do cartão). **Ver a nota no site da SEFAZ** abre a consulta no navegador do
  aparelho, para ver o valor. A nota emitida sem a Secretaria no ar (contingência) já traz o
  dia e o valor.
- Na primeira nota de uma loja a descrição é o CNPJ. Troque pelo nome que quiser e escolha a categoria: a próxima
  nota da mesma loja já vem com esse nome e essa categoria.
- A mesma nota lida de novo avisa que já foi lançada.

QR de endereço que não é de uma Secretaria da Fazenda, nota de teste e Pix danificado são recusados com o motivo.

## 10. O teclado (Windows)

**Ctrl+K** abre a busca de comandos: escreva o que quer fazer, o nome de uma conta ou um gasto, como `mercado 84,90`,
e tecle Enter.

| Tecla | O que faz |
|---|---|
| Ctrl+N | Lançar |
| Ctrl+F | Buscar lançamento |
| Ctrl+I | Importar extrato |
| Ctrl+H | Esconder ou mostrar os valores |
| Ctrl+L | Bloquear |
| Ctrl+1 a Ctrl+5 | Início, Agenda, Plano, Contas e Ajustes |
| Esc | Voltar |
