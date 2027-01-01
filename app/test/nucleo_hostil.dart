// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

/// O nucleo que nao responde na hora: cada chamada espera de 0 a 3 voltas antes e depois de chegar ao nucleo de
/// mentira, numa ordem fixa (o teste se repete igual). Duas leituras que se cruzam voltam fora de ordem, como pela
/// ponte, que responde de outra thread; a tela que deixa a resposta velha passar por cima da nova aparece em qualquer
/// teste, nao so' no que foi escrito para isso. Gerado de `lib/nucleo.dart`: metodo novo no Nucleo entra aqui.
library;

import 'dart:typed_data';

import 'package:gaiafin/nucleo.dart';

class NucleoHostil implements Nucleo {
  NucleoHostil(this._n);

  final Nucleo _n;
  int _chamadas = 0;

  /// Enquanto nao completa, nenhuma chamada nova chega ao nucleo.
  Future<void>? segurar;

  Future<T> _vez<T>(Future<T> Function() chamada) async {
    final voltas = _chamadas++ % 4;
    await segurar;
    for (var i = 0; i < voltas; i++) {
      await Future<void>.value();
    }
    final resposta = await chamada();
    for (var i = 0; i < voltas; i++) {
      await Future<void>.value();
    }
    return resposta;
  }

  @override
  Future<SituacaoDaGuarda?> situacaoDaGuarda() =>
      _vez(() => _n.situacaoDaGuarda());

  @override
  bool segredoAceito(String segredo, TipoDeSegredo tipo) =>
      _n.segredoAceito(segredo, tipo);

  @override
  Future<String> criarGuarda(String segredo, TipoDeSegredo tipo) =>
      _vez(() => _n.criarGuarda(segredo, tipo));

  @override
  Future<void> abrirComSegredo(String segredo) =>
      _vez(() => _n.abrirComSegredo(segredo));

  @override
  Future<void> comecarVazio(String segredo) =>
      _vez(() => _n.comecarVazio(segredo));

  @override
  Future<void> recuperarComFrase(
    String frase,
    String segredo,
    TipoDeSegredo tipo,
  ) => _vez(() => _n.recuperarComFrase(frase, segredo, tipo));

  @override
  Future<void> trocarSegredo(String atual, String novo, TipoDeSegredo tipo) =>
      _vez(() => _n.trocarSegredo(atual, novo, tipo));

  @override
  Future<String> sortearFrase(String segredo) =>
      _vez(() => _n.sortearFrase(segredo));

  @override
  Future<void> trocarFrase(String segredo, String frase) =>
      _vez(() => _n.trocarFrase(segredo, frase));

  @override
  List<String> completarPalavra(String inicio, int limite) =>
      _n.completarPalavra(inicio, limite);

  @override
  Future<Uint8List> chaveParaOAparelho() => _vez(() => _n.chaveParaOAparelho());

  @override
  Future<void> abrirComChave(List<int> chave) =>
      _vez(() => _n.abrirComChave(chave));

  @override
  Future<void> abrirDemonstracao() => _vez(() => _n.abrirDemonstracao());

  @override
  Future<void> fechar() => _vez(() => _n.fechar());

  @override
  Future<List<Espaco>> espacos() => _vez(() => _n.espacos());

  @override
  Future<Espaco> criarEspaco(String nome, TipoDeEspaco tipo) =>
      _vez(() => _n.criarEspaco(nome, tipo));

  @override
  Future<List<Espaco>> garantirComeco(
    String nome,
    DadosDaConta conta,
    List<CategoriaDeComeco> categorias,
  ) => _vez(() => _n.garantirComeco(nome, conta, categorias));

  @override
  Future<List<Conta>> contas(String espaco) => _vez(() => _n.contas(espaco));

  @override
  Future<Conta> salvarConta(String espaco, Conta? antes, DadosDaConta dados) =>
      _vez(() => _n.salvarConta(espaco, antes, dados));

  @override
  Future<List<Categoria>> categorias(String espaco) =>
      _vez(() => _n.categorias(espaco));

  @override
  Future<Categoria> salvarCategoria(
    String espaco,
    Categoria? antes,
    DadosDaCategoria dados,
  ) => _vez(() => _n.salvarCategoria(espaco, antes, dados));

  @override
  Future<Movimento> salvarLancamento(
    String espaco,
    Movimento? antes,
    DadosDoLancamento dados,
  ) => _vez(() => _n.salvarLancamento(espaco, antes, dados));

  @override
  Future<Movimento> salvarTransferencia(
    String espaco,
    Movimento? antes,
    DadosDaTransferencia dados,
  ) => _vez(() => _n.salvarTransferencia(espaco, antes, dados));

  @override
  Future<void> excluir(TipoDeRegistro tipo, String id) =>
      _vez(() => _n.excluir(tipo, id));

  @override
  Future<void> restaurar(TipoDeRegistro tipo, String id) =>
      _vez(() => _n.restaurar(tipo, id));

  @override
  Future<List<Movimento>> movimentos(
    String espaco,
    FiltroDeMovimentos filtro,
  ) => _vez(() => _n.movimentos(espaco, filtro));

  @override
  Future<Posicao> posicao(String espaco, {String? ate}) =>
      _vez(() => _n.posicao(espaco, ate: ate));

  @override
  Future<Totais> totais(String espaco, String de, String ate) =>
      _vez(() => _n.totais(espaco, de, ate));

  @override
  Future<Habitos> habitos(String espaco) => _vez(() => _n.habitos(espaco));

  @override
  Future<Rascunho> interpretar(
    String espaco,
    String linha, {
    bool comValor = false,
    bool comConta = false,
  }) => _vez(
    () => _n.interpretar(espaco, linha, comValor: comValor, comConta: comConta),
  );

  @override
  Future<Cartao> cartao(String conta, String hoje) =>
      _vez(() => _n.cartao(conta, hoje));

  @override
  Future<List<Movimento>> lancamentosDaFatura(String conta, String mes) =>
      _vez(() => _n.lancamentosDaFatura(conta, mes));

  @override
  Future<List<Movimento>> parcelar(
    String espaco,
    DadosDoLancamento dados,
    int parcelas,
  ) => _vez(() => _n.parcelar(espaco, dados, parcelas));

  @override
  Future<List<String>> excluirCompra(String grupo) =>
      _vez(() => _n.excluirCompra(grupo));

  @override
  Future<void> restaurarCompra(List<String> parcelas) =>
      _vez(() => _n.restaurarCompra(parcelas));

  @override
  Future<List<ContaFixa>> contasFixas(String espaco) =>
      _vez(() => _n.contasFixas(espaco));

  @override
  Future<ContaFixa> salvarContaFixa(
    String espaco,
    ContaFixa? antes,
    DadosDaContaFixa dados,
  ) => _vez(() => _n.salvarContaFixa(espaco, antes, dados));

  @override
  Future<List<Prevista>> previstas(
    String espaco,
    String de,
    String ate,
    String hoje,
  ) => _vez(() => _n.previstas(espaco, de, ate, hoje));

  @override
  Future<Movimento> confirmar(
    String fixa,
    String competencia,
    AjusteDaPrevista ajuste,
  ) => _vez(() => _n.confirmar(fixa, competencia, ajuste));

  @override
  Future<String> pular(String fixa, String competencia) =>
      _vez(() => _n.pular(fixa, competencia));

  @override
  Future<List<SugestaoDeFixa>> sugestoesDeFixas(String espaco, String hoje) =>
      _vez(() => _n.sugestoesDeFixas(espaco, hoje));

  @override
  Future<List<DiaProjetado>> projecao(String espaco, String hoje, String ate) =>
      _vez(() => _n.projecao(espaco, hoje, ate));

  @override
  Future<PlanoDoMes> plano(String espaco, String hoje) =>
      _vez(() => _n.plano(espaco, hoje));

  @override
  Future<List<Teto>> tetos(String espaco) => _vez(() => _n.tetos(espaco));

  @override
  Future<Teto> definirTeto(
    String espaco,
    String? categoria,
    int? valor,
    String desde,
  ) => _vez(() => _n.definirTeto(espaco, categoria, valor, desde));

  @override
  Future<List<Meta>> metas(String espaco) => _vez(() => _n.metas(espaco));

  @override
  Future<Meta> salvarMeta(String espaco, Meta? antes, DadosDaMeta dados) =>
      _vez(() => _n.salvarMeta(espaco, antes, dados));

  @override
  Future<ArquivoLido> lerArquivo(
    String espaco,
    Uint8List bytes, {
    MoldeDaPlanilha? molde,
  }) => _vez(() => _n.lerArquivo(espaco, bytes, molde: molde));

  @override
  Future<List<ResumoDaImportacao>> importarArquivo(
    String espaco,
    Uint8List bytes,
    MoldeDaPlanilha? molde,
    List<DestinoDaConta> destinos,
  ) => _vez(() => _n.importarArquivo(espaco, bytes, molde, destinos));

  @override
  Future<List<ItemDaCaixa>> caixa(String espaco) =>
      _vez(() => _n.caixa(espaco));

  @override
  Future<int> itensNaCaixa(String espaco) =>
      _vez(() => _n.itensNaCaixa(espaco));

  @override
  Future<Movimento> confirmarItem(String item, AjusteDoItem ajuste) =>
      _vez(() => _n.confirmarItem(item, ajuste));

  @override
  Future<List<Movimento>> confirmarItens(List<String> itens) =>
      _vez(() => _n.confirmarItens(itens));

  @override
  Future<void> descartarItem(String item) => _vez(() => _n.descartarItem(item));

  @override
  Future<void> desfazerDescarte(String item) =>
      _vez(() => _n.desfazerDescarte(item));

  @override
  Future<Movimento> casarItem(String item, String lancamento) =>
      _vez(() => _n.casarItem(item, lancamento));

  @override
  Future<Movimento> transferirItem(
    String item,
    String outra, {
    String? data,
    String? descricao,
  }) => _vez(
    () => _n.transferirItem(item, outra, data: data, descricao: descricao),
  );

  @override
  Future<Movimento> casarTransferencia(String item, String transferencia) =>
      _vez(() => _n.casarTransferencia(item, transferencia));

  @override
  Future<Movimento> parearItens(String item, String outro) =>
      _vez(() => _n.parearItens(item, outro));

  @override
  Future<void> juntarAoExtrato(String aviso, String doExtrato) =>
      _vez(() => _n.juntarAoExtrato(aviso, doExtrato));

  @override
  Future<List<Regra>> regras(String espaco) => _vez(() => _n.regras(espaco));

  @override
  Future<Regra> salvarRegra(
    String espaco,
    Regra? antes,
    String contem,
    String categoria,
  ) => _vez(() => _n.salvarRegra(espaco, antes, contem, categoria));

  @override
  Future<Autoteste> autoteste() => _vez(() => _n.autoteste());

  @override
  Future<List<FonteDeCaptura>> fontesDeCaptura() =>
      _vez(() => _n.fontesDeCaptura());

  @override
  Future<FonteDeCaptura> guardarFonte(
    String pacote,
    String conta,
    String rotulo, {
    required bool ligada,
  }) => _vez(() => _n.guardarFonte(pacote, conta, rotulo, ligada: ligada));

  @override
  Future<ResumoDosAvisos> receberAvisos(List<AvisoDoAparelho> avisos) =>
      _vez(() => _n.receberAvisos(avisos));

  @override
  Future<QrsDaImagem> qrNaImagem(
    Uint8List luminancia,
    int largura,
    int altura,
    int passo,
  ) => _vez(() => _n.qrNaImagem(luminancia, largura, altura, passo));

  @override
  Future<QrLido> lerQr(String texto) => _vez(() => _n.lerQr(texto));

  @override
  Future<NotaConhecida> notaConhecida(
    String espaco,
    String chave,
    String cnpj,
  ) => _vez(() => _n.notaConhecida(espaco, chave, cnpj));

  @override
  Future<void> lembrarNota(
    String espaco,
    String chave,
    String cnpj,
    String lancamento,
  ) => _vez(() => _n.lembrarNota(espaco, chave, cnpj, lancamento));

  @override
  Future<int> marca() => _vez(() => _n.marca());

  @override
  Future<Uint8List> fazerBackup() => _vez(() => _n.fazerBackup());

  @override
  Future<ResumoDoBackup> conferirBackup(Uint8List bytes) =>
      _vez(() => _n.conferirBackup(bytes));

  @override
  Future<ResumoDoBackup> resumoDoBackup(Uint8List bytes) =>
      _vez(() => _n.resumoDoBackup(bytes));

  @override
  Future<void> restaurarNaPrimeiraVez(
    Uint8List bytes,
    AberturaDoBackup abertura,
    String texto,
    String segredo,
    TipoDeSegredo tipo,
  ) => _vez(
    () => _n.restaurarNaPrimeiraVez(bytes, abertura, texto, segredo, tipo),
  );

  @override
  Future<bool> conferirRestauracao(
    Uint8List bytes,
    AberturaDoBackup abertura,
    String texto,
    String segredo,
  ) => _vez(() => _n.conferirRestauracao(bytes, abertura, texto, segredo));

  @override
  Future<void> restaurarPorCima(
    Uint8List bytes,
    AberturaDoBackup abertura,
    String texto,
    String segredo,
  ) => _vez(() => _n.restaurarPorCima(bytes, abertura, texto, segredo));

  @override
  Future<bool> temSenhaDoBackup() => _vez(() => _n.temSenhaDoBackup());

  @override
  Future<void> definirSenhaDoBackup(String segredo, String? senha) =>
      _vez(() => _n.definirSenhaDoBackup(segredo, senha));

  @override
  bool senhaDoBackupAceita(String senha) => _n.senhaDoBackupAceita(senha);
}
