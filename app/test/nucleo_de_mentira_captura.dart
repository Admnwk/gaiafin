// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

part of 'nucleo_de_mentira.dart';

/// Os avisos do banco no nucleo de mentira: as mesmas contas que as telas enxergam no de verdade (`captura.rs`),
/// com um leitor de aviso de brinquedo: o primeiro `R$ 1.234,56` do texto; "recebeu"/"recebido" entra, o resto sai;
/// a loja depois de " em ".
mixin _Captura on _Regras {
  String _novoId();
  void _gravar();
  _Importados get _imp;
  bool _vivo(String id);

  /// O codigo da falha que o proximo [receberAvisos] lanca (o lote inteiro fica de fora).
  String? falhaAoReceberAvisos;

  /// Quantas vezes o nucleo recebeu um lote.
  int lotesRecebidos = 0;

  /// O que o proximo [qrNaImagem] acha (e esquece); sem ele, a imagem nao tem QR.
  QrsDaImagem? proximosQrs;

  /// As imagens entregues ao [qrNaImagem]: (largura, altura, passo, bytes).
  final imagensLidas = <(int, int, int, int)>[];

  /// O que cada texto de QR diz; texto fora daqui = `qr.desconhecido`.
  final qrs = <String, QrLido>{};

  Future<QrsDaImagem> qrNaImagem(
    Uint8List luminancia,
    int largura,
    int altura,
    int passo,
  ) async {
    if (largura <= 0 ||
        altura <= 0 ||
        passo < largura ||
        luminancia.length < passo * (altura - 1) + largura) {
      throw const Falha(codigo: 'qr.imagem_tamanho', esperaS: 0);
    }
    imagensLidas.add((largura, altura, passo, luminancia.length));
    final achado = proximosQrs;
    proximosQrs = null;
    return achado ?? const QrsDaImagem(textos: [], ilegiveis: 0);
  }

  /// O codigo da falha que o proximo [notaConhecida] lanca.
  String? falhaAoConferirNota;

  /// O codigo da falha que o proximo [lembrarNota] lanca.
  String? falhaAoLembrarNota;

  /// As notas lembradas: chave -> (espaco, cnpj, lancamento, ordem).
  Map<String, (String, String, String, int)> get notasLidas =>
      _dados.notasLidas;

  /// Chave de 44 e CNPJ de 14, so' digitos e letras maiusculas.
  static void _confereNota(String chave, String cnpj) {
    if (!RegExp(r'^[0-9A-Z]{44}$').hasMatch(chave) ||
        !RegExp(r'^[0-9A-Z]{14}$').hasMatch(cnpj)) {
      throw _recusa('texto.invalido');
    }
  }

  Movimento? _lancamentoVivo(String id) => _vivo(id)
      ? _dados.movimentos
            .where((m) => m.id == id && !m.transferencia)
            .firstOrNull
      : null;

  Future<NotaConhecida> notaConhecida(
    String espaco,
    String chave,
    String cnpj,
  ) async {
    final falha = falhaAoConferirNota;
    if (falha != null) {
      falhaAoConferirNota = null;
      throw Falha(codigo: falha, esperaS: 0);
    }
    _confereNota(chave, cnpj);
    final daNota = notasLidas[chave];
    final lancada = daNota != null && daNota.$1 == espaco
        ? _lancamentoVivo(daNota.$3)
        : null;
    final daLoja =
        (notasLidas.values
                .where((n) => n.$1 == espaco && n.$2 == cnpj)
                .where((n) => _lancamentoVivo(n.$3) != null)
                .toList()
              ..sort((a, b) => b.$4.compareTo(a.$4)))
            .firstOrNull;
    final loja = daLoja == null ? null : _lancamentoVivo(daLoja.$3);
    return NotaConhecida(
      lancamento: lancada?.id,
      lancadaEm: lancada?.data,
      descricaoDaLoja: loja?.descricao,
      categoriaDaLoja: loja?.categoria,
    );
  }

  Future<void> lembrarNota(
    String espaco,
    String chave,
    String cnpj,
    String lancamento,
  ) async {
    _gravar();
    final falha = falhaAoLembrarNota;
    if (falha != null) {
      falhaAoLembrarNota = null;
      throw Falha(codigo: falha, esperaS: 0);
    }
    _confereNota(chave, cnpj);
    final lancado = _lancamentoVivo(lancamento);
    if (lancado == null || !_eDoEspaco(lancado, espaco)) {
      throw const Falha(codigo: 'registro.referencia', esperaS: 0);
    }
    notasLidas[chave] = (espaco, cnpj, lancamento, ++_imp.relogio);
  }

  Future<QrLido> lerQr(String texto) async {
    final lido = qrs[texto];
    if (lido == null) throw const Falha(codigo: 'qr.desconhecido', esperaS: 0);
    return lido;
  }

  Future<List<FonteDeCaptura>> fontesDeCaptura() async {
    final fontes = _imp.fontes.values.toList()
      ..sort((a, b) {
        final c = a.rotulo.compareTo(b.rotulo);
        return c != 0 ? c : a.pacote.compareTo(b.pacote);
      });
    return fontes;
  }

  Future<FonteDeCaptura> guardarFonte(
    String pacote,
    String conta,
    String rotulo, {
    required bool ligada,
  }) async {
    _gravar();
    if (!RegExp(r'^[A-Za-z0-9._]{1,255}$').hasMatch(pacote)) {
      throw const Falha(codigo: 'texto.invalido', esperaS: 0);
    }
    final nome = _Regras._nome(rotulo);
    if (!_dados.contas.any((c) => c.id == conta && _vivo(c.id))) {
      throw const Falha(codigo: 'registro.referencia', esperaS: 0);
    }
    return _imp.fontes[pacote] = FonteDeCaptura(
      pacote: pacote,
      conta: conta,
      rotulo: nome,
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
      try {
        _Regras._dia(a.data);
      } on Falha {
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
      // o mesmo aviso em ate' um minuto e' a fila reenviada ou a notificacao atualizada; depois disso, outra compra
      if (_imp.avisos.any(
        (v) => v.$1 == identidade && (v.$2 - a.quandoMs).abs() <= 60000,
      )) {
        repetidos++;
        continue;
      }
      final grande = [
        a.titulo,
        a.texto,
      ].any((t) => utf8.encode(t).length > 4096);
      final achado = grande
          ? null
          : RegExp(r'R\$\s?(\d{1,3}(?:\.\d{3})*),(\d{2})').firstMatch(a.texto);
      if (achado == null) {
        naoLidos++;
        continue;
      }
      _imp.avisos.add((identidade, a.quandoMs));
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
          pacote: a.pacote,
          linha: LinhaDoExtrato(
            data: a.data,
            valor: entra ? centavos : -centavos,
            descricao: (loja == null || loja.isEmpty) ? 'Aviso do banco' : loja,
          ),
          planejada: Planejada(
            fitid: null,
            chave: 'aviso|$identidade@${a.quandoMs}',
            destino: Destino.nova,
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
