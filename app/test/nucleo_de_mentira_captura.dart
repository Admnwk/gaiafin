// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

part of 'nucleo_de_mentira.dart';

/// Os avisos do banco no nucleo de mentira: as mesmas contas que as telas enxergam no de verdade (`captura.rs`),
/// com um leitor de aviso de brinquedo: o primeiro `R$ 1.234,56` do texto; "recebeu"/"recebido" entra, o resto sai;
/// a loja depois de " em ".
mixin _Captura {
  _Dados get _dados;
  String _novoId();
  void _gravar();
  _Importados get _imp;
  bool _vivo(String id);

  /// O codigo da falha que o proximo [receberAvisos] lanca (o lote inteiro fica de fora).
  String? falhaAoReceberAvisos;

  /// Quantas vezes o nucleo recebeu um lote.
  int lotesRecebidos = 0;

  Future<List<FonteDeCaptura>> fontesDeCaptura() async {
    final fontes = _imp.fontes.values.toList()
      ..sort((a, b) => a.rotulo.compareTo(b.rotulo));
    return fontes;
  }

  Future<FonteDeCaptura> guardarFonte(
    String pacote,
    String conta,
    String rotulo, {
    required bool ligada,
  }) async {
    _gravar();
    if (!RegExp(r'^[A-Za-z][\w]*(\.[A-Za-z][\w]*)+$').hasMatch(pacote) ||
        rotulo.trim().isEmpty) {
      throw const Falha(codigo: 'texto.invalido', esperaS: 0);
    }
    if (!_dados.contas.any((c) => c.id == conta)) {
      throw const Falha(codigo: 'registro.referencia', esperaS: 0);
    }
    return _imp.fontes[pacote] = FonteDeCaptura(
      pacote: pacote,
      conta: conta,
      rotulo: rotulo.trim(),
      ligada: ligada,
    );
  }

  Future<ResumoDosAvisos> receberAvisos(List<AvisoDoAparelho> avisos) async {
    _gravar();
    final falha = falhaAoReceberAvisos;
    if (falha != null) {
      falhaAoReceberAvisos = null;
      throw Falha(codigo: falha, esperaS: 0);
    }
    lotesRecebidos++;
    var novos = 0, repetidos = 0, semFonte = 0, naoLidos = 0;
    final ilegiveis = <String>[];
    for (final a in avisos) {
      if (!RegExp(r'^\d{4}-\d{2}-\d{2}$').hasMatch(a.data)) {
        ilegiveis.add(a.chave);
        continue;
      }
      final fonte = _imp.fontes[a.pacote];
      final conta = _dados.contas
          .where((c) => c.id == fonte?.conta && _vivo(c.id))
          .firstOrNull;
      if (fonte == null || !fonte.ligada || conta == null) {
        semFonte++;
        continue;
      }
      final identidade = '${a.pacote}|${a.chave}|${a.titulo}|${a.texto}';
      if (!_imp.avisos.add(identidade)) {
        repetidos++;
        continue;
      }
      final achado = RegExp(r'R\$\s?(\d{1,3}(?:\.\d{3})*),(\d{2})')
          .firstMatch(a.texto);
      if (achado == null) {
        naoLidos++;
        continue;
      }
      final centavos =
          int.parse(achado.group(1)!.replaceAll('.', '')) * 100 +
          int.parse(achado.group(2)!);
      final entra = RegExp('recebeu|recebido').hasMatch(a.texto.toLowerCase());
      final loja = a.texto.split(' em ').skip(1).firstOrNull?.trim();
      _imp.caixa.add(
        _ItemNaCaixa(
          id: _novoId(),
          espaco: conta.espaco,
          conta: conta.id,
          importacao: null,
          origem: OrigemDoItem.aviso,
          linha: LinhaDoExtrato(
            data: a.data,
            valor: entra ? centavos : -centavos,
            descricao: (loja == null || loja.isEmpty) ? 'Aviso do banco' : loja,
          ),
          planejada: Planejada(
            fitid: null,
            chave: 'aviso|$identidade',
            destino: Destino.nova,
            candidatos: const [],
          ),
        ),
      );
      novos++;
    }
    return ResumoDosAvisos(
      novos: novos,
      repetidos: repetidos,
      semFonte: semFonte,
      naoLidos: naoLidos,
      comDiaIlegivel: ilegiveis,
    );
  }
}
