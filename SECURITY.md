# Segurança

## Como relatar uma vulnerabilidade

Use o relato privado de vulnerabilidade do GitHub: na página do repositório, aba **Security**, botão
**Report a vulnerability** (em português, "Relatar uma vulnerabilidade"). Só quem mantém o repositório lê o relato.
Não abra uma issue pública nem um pedido de mudança para um problema de segurança, e não mande o relato por e-mail:
este projeto não usa e-mail para isso.

Descreva o que acontece, como reproduzir e qual o efeito. Nunca anexe senha, chave, extrato nem dado financeiro de
verdade: se o problema só aparece com dado real, descreva-o sem enviar o dado.

Vale o que está no código da versão mais recente do ramo principal; não há versões antigas mantidas.

## O que o projeto trata como segredo e como dado sensível

Um gerenciador de finanças guarda a vida financeira de quem usa. O projeto trata como segredo a chave do banco e a
senha, e como dado sensível tudo o que é lançado: valor, data, descrição, conta e categoria. As regras valem para todo
o código, desde já:

* mensagem de erro e registro não levam chave, senha, caminho de arquivo nem dado lançado: o núcleo devolve só um
  código de erro;
* nada sai do aparelho: o programa não chama a rede;
* exemplo, teste e relato usam só dado inventado.

As proteções de cada parte serão descritas aqui à medida que entrarem no código.

### Cifra do banco

* O arquivo do banco é cifrado por inteiro pelo SQLCipher, com uma chave de 256 bits entregue pronta (sem derivação
  dentro do banco).
* Abrir o banco confere três coisas antes de ler ou gravar: que a cifra está compilada no programa (sem ela o
  comando da chave seria ignorado em silêncio e o arquivo sairia legível), que o arquivo não é um banco em claro (um
  banco em claro é recusado e fica intacto) e que a chave abre.
* A chave fica na memória só enquanto está em uso e é apagada ao sair; não aparece em registro nem em mensagem.
* A tela de autoteste usa um banco descartável e uma chave sorteada na hora, apagados no fim: ela não toca nos dados
  de quem usa.
* Limite de hoje: a guarda da chave do banco de verdade (senha, biometria e frase de recuperação) ainda não existe.

## Material de teste

O arquivo `.gitignore` bloqueia `*.pfx`, `*.p12`, `*.pem`, `*.key`, `*.jks`, `*.keystore` e `.env` para que material
real não entre por engano. Para varrer segredo no repositório, use o `gitleaks` com a configuração da raiz
(`.gitleaks.toml`), que usa as regras padrão.

## Dependências

O CI roda `cargo deny check`. Os avisos conhecidos e aceitos ficam em `deny.toml`, cada um com o motivo; mudar essa
lista exige justificativa no pedido de mudança.
