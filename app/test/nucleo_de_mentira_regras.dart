// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

part of 'nucleo_de_mentira.dart';

/// Uma ocorrencia de conta fixa resolvida: pelo lancamento que a confirmou ou pelo pulo.
class _Resolucao {
  const _Resolucao(this.id, this.fixa, this.competencia, {required this.pulo});

  final String id;
  final String fixa;
  final String competencia;
  final bool pulo;
}

Falha _recusa(String codigo) => Falha(codigo: codigo, esperaS: 0);

/// O maior valor de um registro, em centavos (`Dinheiro::LIMITE`).
const _limiteDoValor = 999999999999;

/// O que o nucleo de verdade confere antes de gravar (`fin-core` `tabelas.rs` e `registros.rs`), na mesma ordem. Quem prova
/// que os dois respondem igual e' o `contrato_test.dart`.
mixin _Regras {
  _Dados get _dados;

  /// A competencia e' de uma das ocorrencias da conta fixa.
  bool _temCompetencia(String fixa, String competencia);

  /// A conta tem linha a confirmar na caixa.
  bool _temLinhaPendente(String conta);

  bool _estaVivo(String id) => !_dados.excluidos.contains(id);

  // ------------------------------------------------------------ campos

  static final _controle = RegExp('[\u0000-\u001F\u007F-\u009F]');

  static String _limpo(String texto, int maximo) {
    final limpo = texto.replaceAll(invisivel, '').trim();
    if (limpo.runes.length > maximo || _controle.hasMatch(limpo)) {
      throw _recusa('texto.invalido');
    }
    return limpo;
  }

  static String _nome(String texto) {
    final limpo = _limpo(texto, 60);
    if (limpo.isEmpty) throw _recusa('registro.incompleto');
    return limpo;
  }

  static String _descricao(String texto) => _limpo(texto, 200);

  static String? _simbolo(String? texto) {
    if (texto != null && !RegExp(r'^[a-z0-9_]{1,24}$').hasMatch(texto)) {
      throw _recusa('texto.invalido');
    }
    return texto;
  }

  /// A senha tem do [minimo] a 128 letras, sem caractere de controle.
  static bool _tamanhoDaSenha(String senha, int minimo) =>
      senha.runes.length >= minimo &&
      senha.runes.length <= 128 &&
      !_controle.hasMatch(senha);

  static String _dia(String iso) {
    final partes = RegExp(r'^(\d{4})-(\d{2})-(\d{2})$').firstMatch(iso);
    if (partes == null || _iso(_data(iso)) != iso) {
      throw _recusa('data.invalida');
    }
    _mesBom(iso.substring(0, 7));
    return iso;
  }

  static String _mesBom(String mes) {
    if (!RegExp(r'^(19|2\d)\d{2}-(0[1-9]|1[0-2])$').hasMatch(mes)) {
      throw _recusa('data.invalida');
    }
    return mes;
  }

  static void _noLimite(int valor) {
    if (valor.abs() > _limiteDoValor) throw _recusa('valor.fora_do_limite');
  }

  /// O campo que fica: o de quem usa se so' ele mudou, o da outra janela se so' ela mudou; os dois, recusa.
  static T _mudou<T>(T novo, T antes, T gravado) {
    if (novo == antes || novo == gravado) return gravado;
    if (antes == gravado) return novo;
    throw _recusa('registro.mudou');
  }

  /// O registro vivo que vai ser alterado.
  T _atual<T>(Iterable<T> todos, String id, String Function(T) idDe) {
    final atual = todos.where((r) => idDe(r) == id).firstOrNull;
    if (atual == null || !_estaVivo(id)) {
      throw _recusa('registro.nao_encontrado');
    }
    return atual;
  }

  // ------------------------------------------------------------ referencias

  void _espacoVivo(String espaco) {
    if (!_dados.espacos.any((e) => e.id == espaco && _estaVivo(e.id))) {
      throw _recusa('registro.referencia');
    }
  }

  Conta _contaViva(String espaco, String id) =>
      _dados.contas
          .where((c) => c.id == id && c.espaco == espaco && _estaVivo(id))
          .firstOrNull ??
      (throw _recusa('registro.referencia'));

  Categoria _categoriaViva(String espaco, String id) =>
      _dados.categorias
          .where((c) => c.id == id && c.espaco == espaco && _estaVivo(id))
          .firstOrNull ??
      (throw _recusa('registro.referencia'));

  /// O espaco do movimento e' o da conta dele; sem a conta (o backup de outro aparelho), o movimento e' de todos.
  bool _eDoEspaco(Movimento m, String espaco) {
    final conta = _dados.contas.where((c) => c.id == m.conta).firstOrNull;
    return conta == null || conta.espaco == espaco;
  }

  Iterable<Movimento> _movimentosDe(String espaco) =>
      _dados.movimentos.where((m) => _eDoEspaco(m, espaco));

  bool _doEspaco(String id, String espaco) => _dados.espacoDe[id] == espaco;

  // ------------------------------------------------------------ o que cada registro exige

  void _confereConta(Conta conta) {
    final d = conta.dados;
    _noLimite(d.saldoInicial);
    final cartao = d.tipo == TipoDeConta.cartao;
    final (fecha, vence) = (d.diaFechamento, d.diaVencimento);
    bool dia(int d) => d >= 1 && d <= 31;
    final semDias = fecha == null && vence == null;
    final comDias =
        cartao &&
        fecha != null &&
        vence != null &&
        dia(fecha) &&
        dia(vence) &&
        fecha != vence;
    if (!semDias && !comDias) throw _recusa('cartao.ciclo');
    if (d.limite case final limite?) {
      if (!cartao || limite <= 0) throw _recusa('cartao.campos');
      _noLimite(limite);
    }
    final paga = d.contaPagamento;
    if (paga != null && (!cartao || paga == conta.id)) {
      throw _recusa('cartao.campos');
    }
    _espacoVivo(conta.espaco);
    if (paga != null &&
        _contaViva(conta.espaco, paga).dados.tipo == TipoDeConta.cartao) {
      throw _recusa('registro.referencia');
    }
  }

  void _confereCategoria(Categoria categoria) {
    _espacoVivo(categoria.espaco);
    final filhas = _dados.categorias.where(
      (c) => c.dados.pai == categoria.id && _estaVivo(c.id),
    );
    final pai = categoria.dados.pai;
    if (pai == null) {
      if (filhas.any((f) => f.dados.natureza != categoria.dados.natureza)) {
        throw _recusa('categoria.natureza');
      }
      return;
    }
    if (pai == categoria.id || filhas.isNotEmpty) {
      throw _recusa('categoria.nivel');
    }
    final mae = _categoriaViva(categoria.espaco, pai);
    if (mae.dados.pai != null) throw _recusa('categoria.nivel');
    if (mae.dados.natureza != categoria.dados.natureza) {
      throw _recusa('categoria.natureza');
    }
  }

  void _confereLancamento(String espaco, Movimento m) {
    final conta = _contaViva(espaco, m.conta);
    if (m.valor == 0) throw _recusa('lancamento.valor_zero');
    _noLimite(m.valor);
    if (m.fatura != null && conta.dados.tipo != TipoDeConta.cartao) {
      throw _recusa('cartao.fatura');
    }
    if (m.categoria case final categoria?) _categoriaViva(espaco, categoria);
  }

  void _confereTransferencia(String espaco, Movimento m) {
    if (m.valor <= 0) throw _recusa('transferencia.valor');
    if (m.conta == m.destino) throw _recusa('transferencia.mesma_conta');
    _noLimite(m.valor);
    _contaViva(espaco, m.conta);
    _contaViva(espaco, m.destino!);
  }

  void _confereFixa(String espaco, DadosDaContaFixa d) {
    if (d.valor == 0) throw _recusa('lancamento.valor_zero');
    _noLimite(d.valor);
    final (dia, fim) = (d.dia, d.fim);
    if (d.intervalo < 1 ||
        d.intervalo > 12 ||
        (dia != null && (dia < 1 || dia > 31)) ||
        (fim != null && fim.compareTo(d.inicio) < 0)) {
      throw _recusa('recorrencia.regra');
    }
    _contaViva(espaco, d.conta);
    if (d.categoria case final categoria?) _categoriaViva(espaco, categoria);
  }

  void _confereTeto(String espaco, Teto teto) {
    if (teto.valor case final valor?) {
      if (valor <= 0) throw _recusa('teto.valor');
      _noLimite(valor);
    }
    _espacoVivo(espaco);
    final id = teto.categoria;
    if (id == null) return;
    final categoria = _categoriaViva(espaco, id);
    if (categoria.dados.pai != null) throw _recusa('categoria.nivel');
    if (categoria.dados.natureza != NaturezaDaCategoria.despesa) {
      throw _recusa('categoria.natureza');
    }
  }

  void _confereMeta(String espaco, Meta meta) {
    final d = meta.dados;
    if (d.alvo <= 0 || d.prazo.compareTo(d.inicio) < 0) {
      throw _recusa('meta.campos');
    }
    _noLimite(d.alvo);
    if (_contaViva(espaco, d.conta).dados.tipo == TipoDeConta.cartao) {
      throw _recusa('registro.referencia');
    }
    final deOutra = _dados.metas.any(
      (m) => _estaVivo(m.id) && m.id != meta.id && m.dados.conta == d.conta,
    );
    if (deOutra) throw _recusa('registro.em_uso');
  }

  /// A ocorrencia ja' tem um lancamento ou um pulo vivo que nao e' o [proprio].
  bool _resolvida(String fixa, String competencia, {String? proprio}) =>
      _dados.resolucoes.any(
        (r) =>
            r.fixa == fixa &&
            r.competencia == competencia &&
            r.id != proprio &&
            _estaVivo(r.id),
      );

  void _confereResolucao(String id) {
    final r = _dados.resolucoes.where((r) => r.id == id).firstOrNull;
    if (r == null) return;
    if (r.pulo && !_dados.fixas.any((f) => f.id == r.fixa && _estaVivo(f.id))) {
      throw _recusa('registro.referencia');
    }
    if (r.pulo && !_temCompetencia(r.fixa, r.competencia)) {
      throw _recusa('recorrencia.competencia');
    }
    if (_resolvida(r.fixa, r.competencia, proprio: id)) {
      throw _recusa('recorrencia.ja_resolvida');
    }
  }

  // ------------------------------------------------------------ excluir e restaurar

  /// O registro do [tipo] existe, vivo ou excluido.
  bool _existe(TipoDeRegistro tipo, String id) => switch (tipo) {
    TipoDeRegistro.conta => _dados.contas.any((r) => r.id == id),
    TipoDeRegistro.categoria => _dados.categorias.any((r) => r.id == id),
    TipoDeRegistro.lancamento => _dados.movimentos.any(
      (r) => r.id == id && !r.transferencia,
    ),
    TipoDeRegistro.transferencia => _dados.movimentos.any(
      (r) => r.id == id && r.transferencia,
    ),
    TipoDeRegistro.contaFixa => _dados.fixas.any((r) => r.id == id),
    TipoDeRegistro.pulo => _dados.resolucoes.any((r) => r.id == id && r.pulo),
    TipoDeRegistro.teto => _dados.tetos.any((r) => r.id == id),
    TipoDeRegistro.meta => _dados.metas.any((r) => r.id == id),
    TipoDeRegistro.regra => _dados.importados.regras.any((r) => r.id == id),
  };

  /// Outro registro vivo depende deste.
  bool _emUso(TipoDeRegistro tipo, String id) {
    final movimentos = _dados.movimentos.where((m) => _estaVivo(m.id));
    final fixas = _dados.fixas.where((f) => _estaVivo(f.id));
    return switch (tipo) {
      TipoDeRegistro.conta =>
        movimentos.any((m) => m.conta == id || m.destino == id) ||
            fixas.any((f) => f.dados.conta == id) ||
            _dados.contas.any(
              (c) => c.dados.contaPagamento == id && _estaVivo(c.id),
            ) ||
            _dados.metas.any((m) => m.dados.conta == id && _estaVivo(m.id)) ||
            _temLinhaPendente(id),
      TipoDeRegistro.categoria =>
        _dados.categorias.any((c) => c.dados.pai == id && _estaVivo(c.id)) ||
            movimentos.any((m) => m.categoria == id) ||
            fixas.any((f) => f.dados.categoria == id),
      _ => false,
    };
  }

  /// A conta guarda uma meta ou paga um cartao: nao vira cartao.
  bool _guardaMetaOuPagaCartao(String conta) =>
      _dados.metas.any((m) => m.dados.conta == conta && _estaVivo(m.id)) ||
      _dados.contas.any(
        (c) => c.dados.contaPagamento == conta && _estaVivo(c.id),
      );

  /// A fatura do lancamento que muda sem sair do lugar: some se a conta dele deixou de ser cartao.
  String? _faturaQueVale(Movimento m) {
    final conta = _dados.contas.where((c) => c.id == m.conta).firstOrNull;
    return conta?.dados.tipo == TipoDeConta.cartao ? m.fatura : null;
  }

  /// O que se confere de novo ao restaurar: o que ele cita ainda esta' vivo, e o lugar dele nao foi tomado.
  void _confereDeNovo(TipoDeRegistro tipo, String id) {
    Movimento movimento() => _dados.movimentos.firstWhere((m) => m.id == id);
    String espaco() => _dados.espacoDe[id]!;
    switch (tipo) {
      case TipoDeRegistro.conta:
        _confereConta(_dados.contas.firstWhere((c) => c.id == id));
      case TipoDeRegistro.categoria:
        _confereCategoria(_dados.categorias.firstWhere((c) => c.id == id));
      case TipoDeRegistro.lancamento:
        final m = movimento();
        final conta = _dados.contas.where((c) => c.id == m.conta).firstOrNull;
        if (conta == null) throw _recusa('registro.referencia');
        _confereLancamento(conta.espaco, m);
        _confereResolucao(id);
      case TipoDeRegistro.transferencia:
        final m = movimento();
        final conta = _dados.contas.where((c) => c.id == m.conta).firstOrNull;
        if (conta == null) throw _recusa('registro.referencia');
        _confereTransferencia(conta.espaco, m);
      case TipoDeRegistro.contaFixa:
        final fixa = _dados.fixas.firstWhere((f) => f.id == id);
        _confereFixa(espaco(), fixa.dados);
      case TipoDeRegistro.pulo:
        _confereResolucao(id);
      case TipoDeRegistro.teto:
        _confereTeto(espaco(), _dados.tetos.firstWhere((t) => t.id == id));
      case TipoDeRegistro.meta:
        _confereMeta(espaco(), _dados.metas.firstWhere((m) => m.id == id));
      case TipoDeRegistro.regra:
        final regra = _dados.importados.regras.firstWhere((r) => r.id == id);
        _categoriaViva(espaco(), regra.categoria);
    }
  }
}
