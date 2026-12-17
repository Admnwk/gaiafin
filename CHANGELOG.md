# Mudanças

O formato segue a ideia de um registro por versão, do mais novo para o mais antigo.

## Ainda sem versão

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
