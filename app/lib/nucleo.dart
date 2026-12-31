// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

import 'dart:typed_data';

import 'ponte/api.dart' as ponte;
import 'ponte/api.dart';
import 'ponte/api/captura.dart' as captura;
import 'ponte/api/captura.dart';
import 'ponte/api/copia.dart' as copia;
import 'ponte/api/copia.dart';
import 'ponte/api/importacao.dart' as importacao;
import 'ponte/api/importacao.dart';
import 'ponte/api/qr.dart' as qr;
import 'ponte/api/qr.dart';

export 'ponte/api.dart'
    show
        AjusteDaPrevista,
        Autoteste,
        Cartao,
        Categoria,
        CategoriaDeComeco,
        CategoriaNoPlano,
        Conta,
        ContaFixa,
        DadosDaCategoria,
        DadosDaConta,
        DadosDaContaFixa,
        DadosDaMeta,
        DadosDaTransferencia,
        DadosDoLancamento,
        DiaProjetado,
        Espaco,
        Falha,
        Fatura,
        FiltroDeMovimentos,
        Frequencia,
        Habitos,
        Meta,
        MetaNoPlano,
        Movimento,
        NaturezaDaCategoria,
        Origem,
        PlanoDoMes,
        Posicao,
        Prevista,
        Rascunho,
        SaldoDaConta,
        SentidoDoMovimento,
        SituacaoDaCategoria,
        SituacaoDaFatura,
        SituacaoDaGuarda,
        SituacaoDaMeta,
        SugestaoDeFixa,
        Teto,
        TipoDeConta,
        TipoDeEspaco,
        TipoDeRegistro,
        TipoDeSegredo,
        Totais,
        ValorEmDuvida;
export 'ponte/api/captura.dart'
    show AvisoDoAparelho, FonteDeCaptura, ResumoDosAvisos;
export 'ponte/api/copia.dart' show AberturaDoBackup, ResumoDoBackup;
export 'ponte/api/qr.dart'
    show NotaConhecida, NotaLida, PixLido, QrLido, QrsDaImagem;
export 'ponte/api/importacao.dart'
    show
        AjusteDoItem,
        ArquivoLido,
        AvisoDaLeitura,
        ContaNoArquivo,
        DestinoDaConta,
        FormatoDoArquivo,
        ItemDaCaixa,
        MoldeDaPlanilha,
        MotivoDaNaoLida,
        NaoLida,
        OrigemDoItem,
        OrigemDoMolde,
        ParNaCaixa,
        PlanilhaLida,
        Regra,
        ResumoDaImportacao,
        TipoDeAviso,
        TipoNoArquivo,
        ValorDeAntes;

/// O que as telas pedem ao nucleo. As telas so' conhecem esta lista: quem responde e' a ponte ([NucleoDaPonte]) ou,
/// nos testes de tela, um nucleo de mentira.
abstract class Nucleo {
  Future<SituacaoDaGuarda?> situacaoDaGuarda();
  bool segredoAceito(String segredo, TipoDeSegredo tipo);
  Future<String> criarGuarda(String segredo, TipoDeSegredo tipo);
  Future<void> abrirComSegredo(String segredo);

  /// Depois de `banco.sumiu`, por escolha de quem usa: um banco vazio com a mesma guarda.
  Future<void> comecarVazio(String segredo);
  Future<void> recuperarComFrase(
    String frase,
    String segredo,
    TipoDeSegredo tipo,
  );
  Future<void> trocarSegredo(String atual, String novo, TipoDeSegredo tipo);

  /// Sorteia uma frase de recuperacao para anotar; a de antes vale ate' [trocarFrase].
  Future<String> sortearFrase(String segredo);

  /// A frase anotada passa a valer, e a de antes deixa de abrir.
  Future<void> trocarFrase(String segredo, String frase);
  List<String> completarPalavra(String inicio, int limite);
  Future<Uint8List> chaveParaOAparelho();
  Future<void> abrirComChave(List<int> chave);
  Future<void> abrirDemonstracao();
  Future<void> fechar();

  Future<List<Espaco>> espacos();
  Future<Espaco> criarEspaco(String nome, TipoDeEspaco tipo);

  /// Os espacos; o banco sem nenhum ganha o primeiro, com a conta e as categorias, numa gravacao so'.
  Future<List<Espaco>> garantirComeco(
    String nome,
    DadosDaConta conta,
    List<CategoriaDeComeco> categorias,
  );
  Future<List<Conta>> contas(String espaco);

  /// Os `salvar...`: sem [antes] cria; com [antes] (o registro como a tela o leu) grava so' o que mudou em relacao a
  /// ele. O mesmo campo mudado em outra janela depois de lido volta `registro.mudou`.
  Future<Conta> salvarConta(String espaco, Conta? antes, DadosDaConta dados);
  Future<List<Categoria>> categorias(String espaco);
  Future<Categoria> salvarCategoria(
    String espaco,
    Categoria? antes,
    DadosDaCategoria dados,
  );
  Future<Movimento> salvarLancamento(
    String espaco,
    Movimento? antes,
    DadosDoLancamento dados,
  );
  Future<Movimento> salvarTransferencia(
    String espaco,
    Movimento? antes,
    DadosDaTransferencia dados,
  );
  Future<void> excluir(TipoDeRegistro tipo, String id);
  Future<void> restaurar(TipoDeRegistro tipo, String id);

  Future<List<Movimento>> movimentos(String espaco, FiltroDeMovimentos filtro);
  Future<Posicao> posicao(String espaco, {String? ate});
  Future<Totais> totais(String espaco, String de, String ate);
  Future<Habitos> habitos(String espaco);

  /// Le a linha digitada. Com [comValor] ou [comConta] (ja' escolhidos fora dela), o valor ou a conta nao se procuram.
  Future<Rascunho> interpretar(
    String espaco,
    String linha, {
    bool comValor = false,
    bool comConta = false,
  });

  Future<Cartao> cartao(String conta, String hoje);
  Future<List<Movimento>> lancamentosDaFatura(String conta, String mes);
  Future<List<Movimento>> parcelar(
    String espaco,
    DadosDoLancamento dados,
    int parcelas,
  );
  Future<List<String>> excluirCompra(String grupo);

  /// Desfaz [excluirCompra]: todas as parcelas voltam, ou nenhuma.
  Future<void> restaurarCompra(List<String> parcelas);

  Future<List<ContaFixa>> contasFixas(String espaco);
  Future<ContaFixa> salvarContaFixa(
    String espaco,
    ContaFixa? antes,
    DadosDaContaFixa dados,
  );
  Future<List<Prevista>> previstas(
    String espaco,
    String de,
    String ate,
    String hoje,
  );
  Future<Movimento> confirmar(
    String fixa,
    String competencia,
    AjusteDaPrevista ajuste,
  );
  Future<String> pular(String fixa, String competencia);
  Future<List<SugestaoDeFixa>> sugestoesDeFixas(String espaco, String hoje);
  Future<List<DiaProjetado>> projecao(String espaco, String hoje, String ate);

  Future<PlanoDoMes> plano(String espaco, String hoje);
  Future<List<Teto>> tetos(String espaco);
  Future<Teto> definirTeto(
    String espaco,
    String? categoria,
    int? valor,
    String desde,
  );
  Future<List<Meta>> metas(String espaco);
  Future<Meta> salvarMeta(String espaco, Meta? antes, DadosDaMeta dados);

  /// Le o arquivo do banco sem gravar: as contas, o que nao leu, o molde da planilha e se ja' entrou.
  Future<ArquivoLido> lerArquivo(
    String espaco,
    Uint8List bytes, {
    MoldeDaPlanilha? molde,
  });

  /// Leva as linhas novas das contas escolhidas do arquivo para a caixa "A confirmar".
  Future<List<ResumoDaImportacao>> importarArquivo(
    String espaco,
    Uint8List bytes,
    MoldeDaPlanilha? molde,
    List<DestinoDaConta> destinos,
  );
  Future<List<ItemDaCaixa>> caixa(String espaco);
  Future<int> itensNaCaixa(String espaco);
  Future<Movimento> confirmarItem(String item, AjusteDoItem ajuste);
  Future<List<Movimento>> confirmarItens(List<String> itens);
  Future<void> descartarItem(String item);

  /// Desfaz [descartarItem]: o item volta para a caixa como estava.
  Future<void> desfazerDescarte(String item);
  Future<Movimento> casarItem(String item, String lancamento);

  /// O [aviso] e a linha [doExtrato], os dois na caixa, sao o mesmo gasto: o aviso sai e a linha fica.
  Future<void> juntarAoExtrato(String aviso, String doExtrato);

  /// A linha vira transferencia com [outra] conta (saida: esta conta e' a origem; entrada: o destino).
  Future<Movimento> transferirItem(
    String item,
    String outra, {
    String? data,
    String? descricao,
  });

  /// O lado da conta do item, na transferencia ja' feita, ganha a identidade da linha.
  Future<Movimento> casarTransferencia(String item, String transferencia);

  /// Os itens das duas contas (valores opostos) viram uma transferencia so'.
  Future<Movimento> parearItens(String item, String outro);
  Future<List<Regra>> regras(String espaco);
  Future<Regra> salvarRegra(
    String espaco,
    Regra? antes,
    String contem,
    String categoria,
  );

  Future<Autoteste> autoteste();

  // ---------------------------------------------------------------- avisos do banco

  /// Os aplicativos que ja' tiveram a conta escolhida, ligados ou nao.
  Future<List<FonteDeCaptura>> fontesDeCaptura();

  /// Liga (ou desliga) um aplicativo, na conta escolhida.
  Future<FonteDeCaptura> guardarFonte(
    String pacote,
    String conta,
    String rotulo, {
    required bool ligada,
  });

  /// Entrega o lote da fila do aparelho: tudo entra numa transacao, ou nada.
  Future<ResumoDosAvisos> receberAvisos(List<AvisoDoAparelho> avisos);

  // ---------------------------------------------------------------- QR Code (nao usa o banco)

  /// Os QR Codes de uma imagem em luminancia (um byte por pixel, `passo` bytes por linha).
  Future<QrsDaImagem> qrNaImagem(
    Uint8List luminancia,
    int largura,
    int altura,
    int passo,
  );

  /// O que o texto de um QR Code diz: um Pix ou uma nota fiscal; senao, `Falha` `qr.<motivo>`.
  Future<QrLido> lerQr(String texto);

  /// O que se sabe da nota (pela chave) e da loja (pelo CNPJ do emitente) no espaco.
  Future<NotaConhecida> notaConhecida(String espaco, String chave, String cnpj);

  /// Lembra que a nota foi lancada no lancamento (a loja aprende a descricao e a categoria dele).
  Future<void> lembrarNota(
    String espaco,
    String chave,
    String cnpj,
    String lancamento,
  );

  // ---------------------------------------------------------------- backup

  /// A marca do banco aberto: muda a cada escrita aceita.
  Future<int> marca();

  /// O backup do banco aberto: os bytes do arquivo.
  Future<Uint8List> fazerBackup();

  /// Confere o backup relido do lugar onde foi gravado, com a chave do banco aberto.
  Future<ResumoDoBackup> conferirBackup(Uint8List bytes);

  /// O que o cabecalho do backup diz, sem abrir.
  Future<ResumoDoBackup> resumoDoBackup(Uint8List bytes);

  /// Primeira abertura: restaura o backup e grava o PIN ou a senha novos; a sessao fica aberta.
  Future<void> restaurarNaPrimeiraVez(
    Uint8List bytes,
    AberturaDoBackup abertura,
    String texto,
    String segredo,
    TipoDeSegredo tipo,
  );

  /// Confere, sem mudar nada, se a restauracao por cima pode comecar. Devolve se a frase e a senha do backup passam a ser
  /// as do backup (ele e' de outro banco).
  Future<bool> conferirRestauracao(
    Uint8List bytes,
    AberturaDoBackup abertura,
    String texto,
    String segredo,
  );

  /// Restaura o backup no lugar do banco aberto; o PIN ou a senha atuais confirmam e continuam abrindo.
  Future<void> restaurarPorCima(
    Uint8List bytes,
    AberturaDoBackup abertura,
    String texto,
    String segredo,
  );

  Future<bool> temSenhaDoBackup();

  /// Define, troca ou (com `null`) tira a senha do backup. Pede o PIN ou a senha atuais.
  Future<void> definirSenhaDoBackup(String segredo, String? senha);

  /// A senha do backup pode ser usada (12 caracteres ou mais).
  bool senhaDoBackupAceita(String senha);
}

/// O nucleo de verdade, pela ponte. [pasta] e' onde o banco mora; [pastaTemporaria], onde o autoteste grava.
class NucleoDaPonte implements Nucleo {
  const NucleoDaPonte({required this.pasta, required this.pastaTemporaria});

  final String pasta;
  final String pastaTemporaria;

  @override
  Future<SituacaoDaGuarda?> situacaoDaGuarda() =>
      ponte.situacaoDaGuarda(pasta: pasta);

  @override
  bool segredoAceito(String segredo, TipoDeSegredo tipo) =>
      ponte.segredoAceito(segredo: segredo, tipo: tipo);

  @override
  Future<String> criarGuarda(String segredo, TipoDeSegredo tipo) =>
      ponte.criarGuarda(pasta: pasta, segredo: segredo, tipo: tipo);

  @override
  Future<void> abrirComSegredo(String segredo) =>
      ponte.abrirComSegredo(pasta: pasta, segredo: segredo);

  @override
  Future<void> comecarVazio(String segredo) =>
      ponte.comecarVazio(pasta: pasta, segredo: segredo);

  @override
  Future<void> recuperarComFrase(
    String frase,
    String segredo,
    TipoDeSegredo tipo,
  ) => ponte.recuperarComFrase(
    pasta: pasta,
    frase: frase,
    segredo: segredo,
    tipo: tipo,
  );

  @override
  Future<void> trocarSegredo(String atual, String novo, TipoDeSegredo tipo) =>
      ponte.trocarSegredo(pasta: pasta, atual: atual, novo: novo, tipo: tipo);

  @override
  Future<String> sortearFrase(String segredo) =>
      ponte.sortearFrase(pasta: pasta, segredo: segredo);

  @override
  Future<void> trocarFrase(String segredo, String frase) =>
      ponte.trocarFrase(pasta: pasta, segredo: segredo, frase: frase);

  @override
  List<String> completarPalavra(String inicio, int limite) =>
      ponte.completarPalavra(inicio: inicio, limite: limite);

  @override
  Future<Uint8List> chaveParaOAparelho() => ponte.chaveParaOAparelho();

  @override
  Future<void> abrirComChave(List<int> chave) =>
      ponte.abrirComChave(pasta: pasta, chave: chave);

  @override
  Future<void> abrirDemonstracao() => ponte.abrirDemonstracao(pasta: pasta);

  @override
  Future<void> fechar() => ponte.fechar();

  @override
  Future<List<Espaco>> espacos() => ponte.espacos();

  @override
  Future<Espaco> criarEspaco(String nome, TipoDeEspaco tipo) =>
      ponte.criarEspaco(nome: nome, tipo: tipo);

  @override
  Future<List<Espaco>> garantirComeco(
    String nome,
    DadosDaConta conta,
    List<CategoriaDeComeco> categorias,
  ) => ponte.garantirComeco(nome: nome, conta: conta, categorias: categorias);

  @override
  Future<List<Conta>> contas(String espaco) => ponte.contas(espaco: espaco);

  @override
  Future<Conta> salvarConta(String espaco, Conta? antes, DadosDaConta dados) =>
      ponte.salvarConta(espaco: espaco, antes: antes, dados: dados);

  @override
  Future<List<Categoria>> categorias(String espaco) =>
      ponte.categorias(espaco: espaco);

  @override
  Future<Categoria> salvarCategoria(
    String espaco,
    Categoria? antes,
    DadosDaCategoria dados,
  ) => ponte.salvarCategoria(espaco: espaco, antes: antes, dados: dados);

  @override
  Future<Movimento> salvarLancamento(
    String espaco,
    Movimento? antes,
    DadosDoLancamento dados,
  ) => ponte.salvarLancamento(espaco: espaco, antes: antes, dados: dados);

  @override
  Future<Movimento> salvarTransferencia(
    String espaco,
    Movimento? antes,
    DadosDaTransferencia dados,
  ) => ponte.salvarTransferencia(espaco: espaco, antes: antes, dados: dados);

  @override
  Future<void> excluir(TipoDeRegistro tipo, String id) =>
      ponte.excluir(tipo: tipo, id: id);

  @override
  Future<void> restaurar(TipoDeRegistro tipo, String id) =>
      ponte.restaurar(tipo: tipo, id: id);

  @override
  Future<List<Movimento>> movimentos(
    String espaco,
    FiltroDeMovimentos filtro,
  ) => ponte.movimentos(espaco: espaco, filtro: filtro);

  @override
  Future<Posicao> posicao(String espaco, {String? ate}) =>
      ponte.posicao(espaco: espaco, ate: ate);

  @override
  Future<Totais> totais(String espaco, String de, String ate) =>
      ponte.totais(espaco: espaco, de: de, ate: ate);

  @override
  Future<Habitos> habitos(String espaco) => ponte.habitos(espaco: espaco);

  @override
  Future<Rascunho> interpretar(
    String espaco,
    String linha, {
    bool comValor = false,
    bool comConta = false,
  }) => ponte.interpretar(
    espaco: espaco,
    linha: linha,
    comValor: comValor,
    comConta: comConta,
  );

  @override
  Future<Cartao> cartao(String conta, String hoje) =>
      ponte.cartao(conta: conta, hoje: hoje);

  @override
  Future<List<Movimento>> lancamentosDaFatura(String conta, String mes) =>
      ponte.lancamentosDaFatura(conta: conta, mes: mes);

  @override
  Future<List<Movimento>> parcelar(
    String espaco,
    DadosDoLancamento dados,
    int parcelas,
  ) => ponte.parcelar(espaco: espaco, dados: dados, parcelas: parcelas);

  @override
  Future<List<String>> excluirCompra(String grupo) =>
      ponte.excluirCompra(grupo: grupo);

  @override
  Future<void> restaurarCompra(List<String> parcelas) =>
      ponte.restaurarCompra(parcelas: parcelas);

  @override
  Future<List<ContaFixa>> contasFixas(String espaco) =>
      ponte.contasFixas(espaco: espaco);

  @override
  Future<ContaFixa> salvarContaFixa(
    String espaco,
    ContaFixa? antes,
    DadosDaContaFixa dados,
  ) => ponte.salvarContaFixa(espaco: espaco, antes: antes, dados: dados);

  @override
  Future<List<Prevista>> previstas(
    String espaco,
    String de,
    String ate,
    String hoje,
  ) => ponte.previstas(espaco: espaco, de: de, ate: ate, hoje: hoje);

  @override
  Future<Movimento> confirmar(
    String fixa,
    String competencia,
    AjusteDaPrevista ajuste,
  ) => ponte.confirmar(fixa: fixa, competencia: competencia, ajuste: ajuste);

  @override
  Future<String> pular(String fixa, String competencia) =>
      ponte.pular(fixa: fixa, competencia: competencia);

  @override
  Future<List<SugestaoDeFixa>> sugestoesDeFixas(String espaco, String hoje) =>
      ponte.sugestoesDeFixas(espaco: espaco, hoje: hoje);

  @override
  Future<List<DiaProjetado>> projecao(String espaco, String hoje, String ate) =>
      ponte.projecao(espaco: espaco, hoje: hoje, ate: ate);

  @override
  Future<PlanoDoMes> plano(String espaco, String hoje) =>
      ponte.plano(espaco: espaco, hoje: hoje);

  @override
  Future<List<Teto>> tetos(String espaco) => ponte.tetos(espaco: espaco);

  @override
  Future<Teto> definirTeto(
    String espaco,
    String? categoria,
    int? valor,
    String desde,
  ) => ponte.definirTeto(
    espaco: espaco,
    categoria: categoria,
    valor: valor,
    desde: desde,
  );

  @override
  Future<List<Meta>> metas(String espaco) => ponte.metas(espaco: espaco);

  @override
  Future<Meta> salvarMeta(String espaco, Meta? antes, DadosDaMeta dados) =>
      ponte.salvarMeta(espaco: espaco, antes: antes, dados: dados);

  @override
  Future<ArquivoLido> lerArquivo(
    String espaco,
    Uint8List bytes, {
    MoldeDaPlanilha? molde,
  }) => importacao.lerArquivo(espaco: espaco, bytes: bytes, molde: molde);

  @override
  Future<List<ResumoDaImportacao>> importarArquivo(
    String espaco,
    Uint8List bytes,
    MoldeDaPlanilha? molde,
    List<DestinoDaConta> destinos,
  ) => importacao.importarArquivo(
    espaco: espaco,
    bytes: bytes,
    molde: molde,
    destinos: destinos,
  );

  @override
  Future<List<ItemDaCaixa>> caixa(String espaco) =>
      importacao.caixa(espaco: espaco);

  @override
  Future<int> itensNaCaixa(String espaco) =>
      importacao.itensNaCaixa(espaco: espaco);

  @override
  Future<Movimento> confirmarItem(String item, AjusteDoItem ajuste) =>
      importacao.confirmarItem(item: item, ajuste: ajuste);

  @override
  Future<List<Movimento>> confirmarItens(List<String> itens) =>
      importacao.confirmarItens(itens: itens);

  @override
  Future<void> descartarItem(String item) =>
      importacao.descartarItem(item: item);

  @override
  Future<void> desfazerDescarte(String item) =>
      importacao.desfazerDescarte(item: item);

  @override
  Future<Movimento> casarItem(String item, String lancamento) =>
      importacao.casarItem(item: item, lancamento: lancamento);

  @override
  Future<void> juntarAoExtrato(String aviso, String doExtrato) =>
      importacao.juntarAoExtrato(aviso: aviso, doExtrato: doExtrato);

  @override
  Future<Movimento> transferirItem(
    String item,
    String outra, {
    String? data,
    String? descricao,
  }) => importacao.transferirItem(
    item: item,
    outra: outra,
    data: data,
    descricao: descricao,
  );

  @override
  Future<Movimento> casarTransferencia(String item, String transferencia) =>
      importacao.casarTransferencia(item: item, transferencia: transferencia);

  @override
  Future<Movimento> parearItens(String item, String outro) =>
      importacao.parearItens(item: item, outro: outro);

  @override
  Future<List<Regra>> regras(String espaco) =>
      importacao.regras(espaco: espaco);

  @override
  Future<Regra> salvarRegra(
    String espaco,
    Regra? antes,
    String contem,
    String categoria,
  ) => importacao.salvarRegra(
    espaco: espaco,
    antes: antes,
    contem: contem,
    categoria: categoria,
  );

  @override
  Future<Autoteste> autoteste() => ponte.autoteste(pasta: pastaTemporaria);

  @override
  Future<List<FonteDeCaptura>> fontesDeCaptura() => captura.fontesDeCaptura();

  @override
  Future<FonteDeCaptura> guardarFonte(
    String pacote,
    String conta,
    String rotulo, {
    required bool ligada,
  }) => captura.guardarFonte(
    pacote: pacote,
    conta: conta,
    rotulo: rotulo,
    ligada: ligada,
  );

  @override
  Future<ResumoDosAvisos> receberAvisos(List<AvisoDoAparelho> avisos) =>
      captura.receberAvisos(avisos: avisos);

  @override
  Future<QrsDaImagem> qrNaImagem(
    Uint8List luminancia,
    int largura,
    int altura,
    int passo,
  ) => qr.qrNaImagem(
    luminancia: luminancia,
    largura: largura,
    altura: altura,
    passo: passo,
  );

  @override
  Future<QrLido> lerQr(String texto) => qr.lerQr(texto: texto);

  @override
  Future<NotaConhecida> notaConhecida(
    String espaco,
    String chave,
    String cnpj,
  ) => qr.notaConhecida(espaco: espaco, chave: chave, cnpj: cnpj);

  @override
  Future<void> lembrarNota(
    String espaco,
    String chave,
    String cnpj,
    String lancamento,
  ) => qr.lembrarNota(
    espaco: espaco,
    chave: chave,
    cnpj: cnpj,
    lancamento: lancamento,
  );

  @override
  Future<int> marca() => copia.marcaDoBanco();

  @override
  Future<Uint8List> fazerBackup() => copia.fazerBackup(pasta: pasta);

  @override
  Future<ResumoDoBackup> conferirBackup(Uint8List bytes) =>
      copia.conferirBackup(rascunho: pastaTemporaria, bytes: bytes);

  @override
  Future<ResumoDoBackup> resumoDoBackup(Uint8List bytes) =>
      copia.resumoDoBackup(bytes: bytes);

  @override
  Future<void> restaurarNaPrimeiraVez(
    Uint8List bytes,
    AberturaDoBackup abertura,
    String texto,
    String segredo,
    TipoDeSegredo tipo,
  ) => copia.restaurarBackupNaPrimeiraVez(
    pasta: pasta,
    bytes: bytes,
    abertura: abertura,
    texto: texto,
    segredo: segredo,
    tipo: tipo,
  );

  @override
  Future<bool> conferirRestauracao(
    Uint8List bytes,
    AberturaDoBackup abertura,
    String texto,
    String segredo,
  ) => copia.conferirRestauracao(
    pasta: pasta,
    bytes: bytes,
    abertura: abertura,
    texto: texto,
    segredo: segredo,
  );

  @override
  Future<void> restaurarPorCima(
    Uint8List bytes,
    AberturaDoBackup abertura,
    String texto,
    String segredo,
  ) => copia.restaurarBackupPorCima(
    pasta: pasta,
    bytes: bytes,
    abertura: abertura,
    texto: texto,
    segredo: segredo,
  );

  @override
  Future<bool> temSenhaDoBackup() => copia.temSenhaDoBackup(pasta: pasta);

  @override
  Future<void> definirSenhaDoBackup(String segredo, String? senha) =>
      copia.definirSenhaDoBackup(pasta: pasta, segredo: segredo, senha: senha);

  @override
  bool senhaDoBackupAceita(String senha) =>
      copia.senhaDoBackupAceita(senha: senha);
}
