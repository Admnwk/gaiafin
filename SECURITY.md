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

As proteções de cada parte estão descritas abaixo, com o limite de cada uma.

### Cifra do banco

* O arquivo do banco é cifrado por inteiro pelo SQLCipher, com uma chave de 256 bits entregue pronta (sem derivação
  dentro do banco).
* Abrir o banco confere três coisas antes de ler ou gravar: que a cifra está compilada no programa (sem ela o
  comando da chave seria ignorado em silêncio e o arquivo sairia legível), que o arquivo não é um banco em claro (um
  banco em claro é recusado e fica intacto) e que a chave abre.
* A chave fica na memória só enquanto está em uso e é apagada ao sair; não aparece em registro nem em mensagem.
* A tela de autoteste usa um banco descartável e uma chave sorteada na hora, apagados no fim: ela não toca nos dados
  de quem usa.

### Guarda da chave

* A chave do banco é sorteada no aparelho e nunca é derivada do PIN nem da senha. Ela fica num arquivo ao lado do
  banco, embrulhada duas vezes com AES-256-GCM: uma pela chave que sai do segredo (PIN ou senha) e outra pela que
  sai da frase de recuperação. A derivação é Argon2id com 64 MiB de memória e 3 voltas, com sal sorteado para cada
  embrulho.
* O PIN novo tem de 8 a 12 dígitos e não pode ser um dígito repetido nem uma escada; a senha tem 8 caracteres ou
  mais. O PIN de 6 dígitos criado antes desse mínimo continua abrindo até ser trocado.
* A frase de recuperação tem 24 palavras da lista em português do BIP-39 (256 bits sorteados). Ela aparece uma vez,
  na criação, e de novo só quando quem usa pede uma frase nova, que invalida a anterior depois de anotada e
  conferida. O aplicativo não a guarda em claro em lugar nenhum.
* A frase sorteada não usa 12 das 2048 palavras da lista, as que constrangem quem a lê em voz alta ou a anota num
  papel: frase que traga alguma é descartada e sorteada de novo. O custo é de cerca de 0,2 bit dos 256. A frase
  continua no formato da lista, e a recuperação aceita qualquer frase válida.
* Os cinco primeiros erros não esperam. Depois do quinto, a tentativa seguinte espera 30 segundos, e a espera dobra
  a cada erro, até uma hora. O erro é anotado antes de a conferência começar: fechar o programa no meio não devolve
  a tentativa. Atrasar o relógio do aparelho não encurta a espera: ela recomeça.
* Biometria (só no Android): a chave do banco é cifrada por uma chave do cofre do sistema (AndroidKeyStore) que só
  funciona depois de a biometria ser aceita, e que o sistema invalida quando uma digital nova é cadastrada. Sem
  biometria forte no aparelho a opção não aparece. O PIN continua valendo.
* O aplicativo se fecha sozinho depois de um minuto fora da tela, ou de cinco minutos aberto sem um toque nem uma
  tecla (fora dos dados de exemplo). O tempo fora da tela também é medido por um relógio que não volta: recuar a
  hora do aparelho para voltar sem o PIN fecha o aplicativo.
* No Android, o backup do sistema e a transferência entre aparelhos ficam desligados para o aplicativo: o banco e a
  guarda não saem do aparelho por esse caminho. Fora da versão de depuração, a tela não aparece em captura, em
  gravação nem na lista de aplicativos recentes.
* O modo com dados de exemplo usa um banco descartável com chave sorteada na hora; nada do que se faz nele toca nos
  dados de quem usa.

Limites de hoje:

* **Quem consegue copiar os dois arquivos do aparelho (o banco e a guarda) pode tentar o segredo fora do
  aplicativo, sem a espera.** A espera é imposta pelo programa, não pelo arquivo. Um PIN de 8 dígitos tem cem
  milhões de combinações, cada uma pela derivação cara; o de 6, de antes do mínimo de 8, só um milhão e não resiste
  a esse ataque; uma senha longa resiste. Quem guarda o
  aparelho sem bloqueio de tela, ou em lugar onde outros o alcançam, deve preferir a senha. Amarrar o embrulho a
  uma chave do hardware do aparelho ainda não foi feito.
* Adiantar o relógio do aparelho passa pela espera: o programa não tem outra fonte de tempo.
* O PIN e a senha passam pelo aplicativo como texto do Dart, que não pode ser apagado à força: fica na memória até
  o coletor de lixo reaproveitar o lugar. No núcleo a chave e o texto dela são apagados depois do uso, mas o comando
  que entrega a chave ao SQLCipher é montado pela biblioteca do banco num texto que ela não apaga. Quem lê a memória
  do processo aberto alcança a chave de qualquer jeito: o banco está aberto com ela.
* Um registro recebido de outro aparelho com o relógio mais de um dia adiante deste é recusado: aceito, ele
  prenderia no futuro o relógio das operações daqui. Um aparelho com a hora zerada (1970) recusa tudo até a hora
  ser acertada.
* No Windows ainda não há biometria. A janela sai preta em captura de tela, gravação e acesso remoto, mas isso é um
  pedido ao sistema, que quem usa pode desligar em Ajustes > Privacidade: não segura um programa malicioso que já roda
  no computador. Se o sistema recusar o pedido, os Ajustes avisam.
* A biometria foi conferida num só aparelho de verdade (Android 16), pela digital: ligar, abrir, dedo errado, cancelar
  e digital nova, que desliga a biometria até ela ser ligada de novo. Pelo rosto, ainda não.
* Na recuperação, uma frase errada só é recusada depois de o segredo novo ser escolhido.

## Material de teste

O arquivo `.gitignore` bloqueia `*.pfx`, `*.p12`, `*.pem`, `*.key`, `*.jks`, `*.keystore` e `.env` para que material
real não entre por engano. Para varrer segredo no repositório, use o `gitleaks` com a configuração da raiz
(`.gitleaks.toml`), que usa as regras padrão.

## Dependências

O CI roda `cargo deny check`. Os avisos conhecidos e aceitos ficam em `deny.toml`, cada um com o motivo; mudar essa
lista exige justificativa no pedido de mudança.
