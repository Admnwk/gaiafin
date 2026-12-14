// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

import 'dart:typed_data';

import 'ponte/api.dart' as ponte;
import 'ponte/api.dart';

export 'ponte/api.dart'
    show
        Autoteste,
        Categoria,
        Conta,
        DadosDaCategoria,
        DadosDaConta,
        DadosDaTransferencia,
        DadosDoLancamento,
        Espaco,
        Falha,
        FiltroDeMovimentos,
        Habitos,
        Movimento,
        NaturezaDaCategoria,
        Posicao,
        Rascunho,
        SaldoDaConta,
        SentidoDoMovimento,
        SituacaoDaGuarda,
        TipoDeConta,
        TipoDeEspaco,
        TipoDeRegistro,
        TipoDeSegredo,
        Totais;

/// O que as telas pedem ao nucleo. As telas so' conhecem esta lista: quem responde e' a ponte ([NucleoDaPonte]) ou,
/// nos testes de tela, um nucleo de mentira.
abstract class Nucleo {
  Future<SituacaoDaGuarda?> situacaoDaGuarda();
  bool segredoAceito(String segredo, TipoDeSegredo tipo);
  Future<String> criarGuarda(String segredo, TipoDeSegredo tipo);
  Future<void> abrirComSegredo(String segredo);
  Future<void> recuperarComFrase(
    String frase,
    String segredo,
    TipoDeSegredo tipo,
  );
  Future<void> trocarSegredo(String atual, String novo, TipoDeSegredo tipo);
  Future<String> novaFrase(String segredo);
  List<String> completarPalavra(String inicio, int limite);
  Future<Uint8List> chaveParaOAparelho();
  Future<void> abrirComChave(List<int> chave);
  Future<void> abrirDemonstracao();
  Future<void> fechar();

  Future<List<Espaco>> espacos();
  Future<Espaco> criarEspaco(String nome, TipoDeEspaco tipo);
  Future<List<Conta>> contas(String espaco);
  Future<Conta> salvarConta(String espaco, String? id, DadosDaConta dados);
  Future<List<Categoria>> categorias(String espaco);
  Future<Categoria> salvarCategoria(
    String espaco,
    String? id,
    DadosDaCategoria dados,
  );
  Future<Movimento> salvarLancamento(
    String espaco,
    String? id,
    DadosDoLancamento dados,
  );
  Future<Movimento> salvarTransferencia(
    String espaco,
    String? id,
    DadosDaTransferencia dados,
  );
  Future<void> excluir(TipoDeRegistro tipo, String id);
  Future<void> restaurar(TipoDeRegistro tipo, String id);

  Future<List<Movimento>> movimentos(String espaco, FiltroDeMovimentos filtro);
  Future<Posicao> posicao(String espaco, {String? ate});
  Future<Totais> totais(String espaco, String de, String ate);
  Future<Habitos> habitos(String espaco);
  Future<Rascunho> interpretar(String espaco, String linha);

  Future<Autoteste> autoteste();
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
  Future<String> novaFrase(String segredo) =>
      ponte.novaFrase(pasta: pasta, segredo: segredo);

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
  Future<List<Conta>> contas(String espaco) => ponte.contas(espaco: espaco);

  @override
  Future<Conta> salvarConta(String espaco, String? id, DadosDaConta dados) =>
      ponte.salvarConta(espaco: espaco, id: id, dados: dados);

  @override
  Future<List<Categoria>> categorias(String espaco) =>
      ponte.categorias(espaco: espaco);

  @override
  Future<Categoria> salvarCategoria(
    String espaco,
    String? id,
    DadosDaCategoria dados,
  ) => ponte.salvarCategoria(espaco: espaco, id: id, dados: dados);

  @override
  Future<Movimento> salvarLancamento(
    String espaco,
    String? id,
    DadosDoLancamento dados,
  ) => ponte.salvarLancamento(espaco: espaco, id: id, dados: dados);

  @override
  Future<Movimento> salvarTransferencia(
    String espaco,
    String? id,
    DadosDaTransferencia dados,
  ) => ponte.salvarTransferencia(espaco: espaco, id: id, dados: dados);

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
  Future<Rascunho> interpretar(String espaco, String linha) =>
      ponte.interpretar(espaco: espaco, linha: linha);

  @override
  Future<Autoteste> autoteste() => ponte.autoteste(pasta: pastaTemporaria);
}
