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
- Teste de higiene do repositório e CI.
