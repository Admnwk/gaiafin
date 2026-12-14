# gaiafin

Gerenciador de finanças pessoais para o celular e para o Windows, com os dados no próprio aparelho.

## Estado

**Em construção: ainda não há versão para usar.** O que existe hoje é o núcleo em Rust, sem telas: espaços, contas,
categorias, lançamentos e transferências gravados num banco cifrado, com o dinheiro em centavos inteiros, o saldo
de cada conta e os totais do período. Toda escrita fica num registro de operações, que refaz o banco em outro
aparelho. No aplicativo há a ponte com o núcleo e uma tela de autoteste que prova, no aparelho, que o banco
cifrado funciona de ponta a ponta.

## O que o projeto pretende ser

* **Lançar um gasto em segundos**, pelo celular, e saber quanto ainda dá para gastar no mês.
* **Cartão de crédito tratado como cartão**: fatura, fechamento, vencimento e parcelas que ainda vão cair.
* **Contas fixas e parcelas** no calendário do mês; metas com prazo.
* **Entrada sem digitar tudo**: extrato do banco por arquivo, aviso de compra do aplicativo do banco e leitura do
  código do Pix pela câmera. Nada é lançado sozinho: tudo passa por uma confirmação.
* **Os dados são seus**: ficam no aparelho, num banco cifrado por inteiro, sem conta e sem servidor. O programa
  funciona sem internet.
* **Para uma pessoa e para a casa**: o que é só seu e o que é dividido ficam em espaços separados.
* **Feito para o Brasil**: real, Pix, boleto, fatura e parcelas.

## Como o código se organiza

| Pasta | O que é |
|---|---|
| `crates/fin-tipos` | os valores e os registros: dinheiro em centavos, data, identificador. Não conhece banco |
| `crates/fin-core` | o núcleo: as regras e o banco cifrado (SQLCipher). Não conhece tela |
| `crates/fin-ffi` | a ponte que o aplicativo chama. Só traduz; nenhuma regra mora nela |
| `app` | o aplicativo em Flutter, para Android e Windows |

## Como rodar

É preciso ter o Rust (versão do `rust-version` do `Cargo.toml`) e o Flutter estável.

Os testes do núcleo e da ponte:

```
cargo test -p fin-tipos
cargo test -p fin-core --test banco --test registros --test operacoes --test consultas
cargo test -p fin-ffi --test ffi_smoke
```

O aplicativo no Windows (a biblioteca do núcleo é compilada antes e vai junto do executável):

```
cargo build -p fin-ffi --release
cd app
flutter run -d windows
```

O aplicativo no Android, com o `cargo-ndk` e o NDK instalados (a biblioteca do núcleo vai para dentro do pacote):

```
cargo ndk -t arm64-v8a -o app/android/app/src/main/jniLibs build -p fin-ffi --release
cd app
flutter build apk
```

Os testes das telas:

```
cd app
flutter test test/tela_autoteste_test.dart
```

Mudou uma função de `crates/fin-ffi/src/api.rs`: gere a ponte de novo com
`flutter_rust_bridge_codegen generate` (a mesma versão do crate `flutter_rust_bridge`) e envie os arquivos gerados
junto.

## Contribuir e relatar problema

Veja [CONTRIBUTING.md](CONTRIBUTING.md). Problema de segurança: [SECURITY.md](SECURITY.md).

## Licença

[Mozilla Public License 2.0](LICENSE).
