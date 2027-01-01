# Como contribuir

Obrigado pelo interesse. Este documento diz como rodar os testes, o que uma mudança precisa trazer e o que o teste de
higiene barra.

## Antes de começar

1. Faça uma cópia do repositório na sua conta e crie um ramo para a mudança.
2. Rode os testes (abaixo) antes de mexer, para saber que o ponto de partida está verde.
3. Mudanças grandes (entidade nova, tela nova): abra uma issue antes e descreva o que pretende.

## Como rodar os testes

Os testes não dependem de rede. Rode só o que a mudança toca:

```
cargo test -p fin-tipos                    # dinheiro, data, identificador, relogio e as regras de cada registro
cargo test -p fin-core --test banco        # o banco cifrado: o que abre, o que e' recusado, o que fica no disco
cargo test -p fin-core --test registros    # criar, alterar, excluir e restaurar
cargo test -p fin-core --test operacoes    # o registro de operacoes e o banco refeito em outro aparelho
cargo test -p fin-core --test consultas    # listas, saldo e totais
cargo test -p fin-core --test guarda       # PIN, senha, frase de recuperacao e a espera depois dos erros
cargo test -p fin-core --test movimentos   # a lista do inicio: busca, filtro e pagina
cargo test -p fin-core --test rascunho     # o lancamento escrito numa linha
cargo test -p fin-core --test higiene      # o que nao pode entrar no repositorio
cargo test -p fin-ffi --test ffi_smoke     # a ponte chamada como o aplicativo chama
cd app && flutter test test/base_test.dart test/jornada_test.dart test/tela_autoteste_test.dart
```

Os testes das telas usam um núcleo de mentira (`app/test/nucleo_de_mentira*.dart`). Mudou uma regra do núcleo ou o de
mentira? Rode o contrato, que faz as mesmas perguntas aos dois e compara as respostas. Sem a biblioteca compilada, os
casos do núcleo de verdade ficam de fora:

```
cargo build --release -p fin-ffi
cd app && flutter test test/contrato_test.dart
```

Antes de pedir a integração, o CI roda também:

```
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo deny check
cd app && flutter analyze
```

Rode `cargo` com poucos núcleos se a máquina for compartilhada (`CARGO_BUILD_JOBS=2` e `RUST_TEST_THREADS=2`).

## Estilo do código

* Rust sem `unsafe` escrito à mão (a ponte gerada é a única exceção); sem `unwrap`, `expect` nem `panic!` fora de
  teste; erro tipado (enum com `Display` e `std::error::Error`, `#[non_exhaustive]` no que é público), nunca
  `Result<_, String>`.
* Todo arquivo `.rs`, e todo `.dart` de `app/lib` e `app/test`, começa pelas três linhas do aviso da MPL 2.0 (copie de
  outro arquivo).
* Texto, comentários e mensagens em português do Brasil; identificadores sem acento.
* Dinheiro em centavos, em número inteiro; nada de ponto flutuante nas contas de valor.
* O núcleo (`crates/fin-core`) não conhece tela. A ponte (`crates/fin-ffi`) e o aplicativo (`app`) só leem a entrada,
  chamam o núcleo e mostram a saída: regra de negócio não mora neles.
* O núcleo devolve um código de erro (`banco.chave_errada`); o texto de tela fica no aplicativo (`app/lib/textos.dart`).
* Mensagem de erro e registro não levam caminho de arquivo, chave, senha nem dado de quem usa.

## Palavras com mais de um sentido

O código usa a palavra da tela, e algumas têm dois sentidos. Em nome novo, escolha o que não deixa dúvida.

| Palavra | Sentido | Não confundir com |
|---|---|---|
| Caixa | a lista "A confirmar": linhas de extrato e avisos esperando decisão (`caixa`, `ItemDaCaixa`) | dinheiro vivo, que é conta do tipo `dinheiro` |
| Regra (de categoria) | o texto que sugere a categoria de uma linha importada (`Regra`, `RegraDeCategoria`) | a repetição de uma conta fixa (`recorrencia::Regra`) |
| Aviso (do banco) | a notificação do aplicativo do banco, no Android (`AvisoDoAparelho`) | a mensagem no pé da tela e a observação da leitura do arquivo (`AvisoDaLeitura`) |
| Meta | o nome na tela e na ponte (`Meta`) do que o núcleo e a tabela chamam de `Objetivo` | o teto de gasto do mês (`Teto`) |

## Contrato para mudar uma regra

Regra que vem de norma (formato de arquivo de banco, código do Pix, dígito verificador) não se muda por opinião nem
por "funciona assim na prática". A mudança precisa trazer, no mesmo pedido:

1. **A fonte oficial**, citada no código (comentário): a norma ou a página do órgão, com o item.
2. **O teste que falha sem a mudança** e passa com ela, com o resultado esperado escrito a partir da fonte (não
   copiado da saída do próprio código).
3. **Uma linha no `CHANGELOG.md`**.

## O teste de higiene

`cargo test -p fin-core --test higiene` varre os arquivos do repositório (rastreados e ainda não rastreados) e as
mensagens de commit. Ele reprova:

* **dado real**: CPF ou CNPJ com dígito verificador válido que não esteja na lista de documentos fictícios
  (`crates/fin-core/tests/higiene_documentos.txt`). Extrato, fatura e aviso de banco usados em teste são sempre
  inventados: nunca envie um arquivo seu;
* **endereço (URL) fora de fonte oficial**: só passam os endereços listados no teste (portais do governo, W3C, RFC,
  a licença, os índices de pacotes, a documentação das plataformas, este repositório) e os de teste (`127.0.0.1`,
  `localhost`, `exemplo.com.br`);
* **dependência fora do índice público**: no Rust, `git`, `registry` alternativo ou `path` para fora do repositório;
  no aplicativo, pacote que não venha do pub.dev;
* **arquivo de código sem o aviso da licença** nas três primeiras linhas;
* **termos proibidos** (`crates/fin-core/tests/higiene_termos.txt`): caminho de máquina (letra de unidade de disco) e
  rodapé de ferramenta em mensagem de commit. A lista vale para arquivos e para mensagens de commit; mensagem de
  commit descreve o que o código faz, em português neutro. O único rodapé aceito é o de coautoria do projeto,
  exatamente como o teste o define (`rodape_de_autoria`). Quem mantém o projeto roda o mesmo teste com uma lista
  adicional de termos, guardada fora do repositório.

Não altere a lista de termos nem a de endereços para fazer o teste passar: mude o texto que ele acusou. Se um endereço
oficial novo for necessário, explique no pedido de mudança.

## Licença da contribuição

O projeto é distribuído sob a [Mozilla Public License 2.0](LICENSE). Ao enviar uma contribuição, você concorda em
licenciá-la sob a MPL 2.0, e declara que tem o direito de fazê-lo. Não envie código copiado de projeto com licença
incompatível, nem dado de pessoa ou empresa real.

## Relato de vulnerabilidade

Não use issue nem pedido de mudança: veja o [SECURITY.md](SECURITY.md).
