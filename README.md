<img src="docs/imagens/icone.svg" width="96" alt="Ícone do gaiafin">

# gaiafin

Gerenciador de finanças pessoais para o celular e para o Windows, com os dados no próprio aparelho.

<p>
  <img src="docs/imagens/inicio-claro.png" width="230" alt="Início: saldo, posso gastar hoje e o que vem">
  <img src="docs/imagens/cartao-claro.png" width="230" alt="Cartão: fatura, fechamento, vencimento e parcelas">
  <img src="docs/imagens/plano-claro.png" width="230" alt="Plano do mês: teto e gasto por categoria">
</p>
<p>
  <img src="docs/imagens/inicio-escuro.png" width="230" alt="Início no tema escuro">
  <img src="docs/imagens/cartao-escuro.png" width="230" alt="Cartão no tema escuro">
  <img src="docs/imagens/contas-escuro.png" width="230" alt="Contas no tema escuro">
</p>

No Windows, a janela larga ganha o trilho de navegação ao lado:

<img src="docs/imagens/janela-larga.png" width="700" alt="Início numa janela larga do Windows">

As telas mostram os dados de exemplo do próprio aplicativo (**Ver com dados de exemplo**): nenhum valor é de uma
pessoa real.

## Estado

**Versão alpha: para experimentar, com backup.** Funciona no Android e no Windows:

* banco cifrado por inteiro no aparelho, aberto por PIN ou senha, com frase de recuperação de 24 palavras e, no
  Android, biometria;
* contas, categorias, lançamentos e transferências, com busca e filtro; lançar escrevendo tudo numa linha, como
  `mercado 84,90 carteira`;
* cartão de crédito com fatura, fechamento, vencimento e parcelas;
* contas fixas que aparecem como previstas e só viram lançamento quando confirmadas; agenda do mês;
* teto do mês e por categoria, "posso gastar hoje" e metas com prazo;
* importação de extrato (OFX ou CSV) para uma caixa de confirmação, sem duplicar;
* backup cifrado, automático numa pasta escolhida, e levar os dados de um aparelho para o outro;
* no Android, as notificações do aplicativo do banco viram sugestões na caixa de confirmação;
* QR Code do Pix e da nota fiscal pela câmera (Android) ou por uma imagem, preenchendo o lançamento.

Ainda não há sincronização entre aparelhos.

Para instalar: [docs/INSTALACAO.md](docs/INSTALACAO.md). Para começar: [docs/PRIMEIROS_PASSOS.md](docs/PRIMEIROS_PASSOS.md).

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
| `crates/fin-importa` | os leitores do que vem de fora: extrato (OFX e CSV), QR do Pix e da nota fiscal, aviso do banco. Só leem |
| `crates/fin-ffi` | a ponte que o aplicativo chama. Só traduz; nenhuma regra mora nela |
| `app` | o aplicativo em Flutter, para Android e Windows |

## Como rodar

É preciso ter o Rust (versão do `rust-version` do `Cargo.toml`) e o Flutter estável.

Os testes do núcleo e da ponte:

```
cargo test -p fin-tipos
cargo test -p fin-core --test banco --test registros --test operacoes --test consultas --test guarda --test movimentos --test rascunho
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

O `--release` precisa do JDK 21 (o lint do Android Gradle Plugin usa a API dele). Sem as variáveis
`GAIAFIN_ANDROID_KEYSTORE` e `GAIAFIN_ANDROID_KEYSTORE_SENHA`, o APK sai assinado com a chave de depuração: serve
para testar, não para atualizar o aplicativo instalado de uma release.

Os testes das telas:

```
cd app
flutter test test/base_test.dart test/jornada_test.dart test/tela_autoteste_test.dart
```

Mudou uma função de `crates/fin-ffi/src/api.rs`: gere a ponte de novo com
`flutter_rust_bridge_codegen generate` (a mesma versão do crate `flutter_rust_bridge`) e envie os arquivos gerados
junto.

## Contribuir e relatar problema

Veja [CONTRIBUTING.md](CONTRIBUTING.md). Problema de segurança: [SECURITY.md](SECURITY.md).

## Licença

[Mozilla Public License 2.0](LICENSE).
