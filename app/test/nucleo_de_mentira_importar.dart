// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

part of 'nucleo_de_mentira.dart';

/// Uma conta do arquivo de mentira.
class ContaDeMentira {
  const ContaDeMentira({
    this.numero,
    this.tipo = TipoNoArquivo.corrente,
    this.saldo,
    this.linhas = const [],
  });

  final String? numero;
  final TipoNoArquivo tipo;
  final int? saldo;
  final List<LinhaDoExtrato> linhas;
}

/// O arquivo que o nucleo de mentira sabe ler (ele nao le OFX nem planilha de verdade): as contas e as linhas ja'
/// prontas. Com `campos`, faz as vezes de planilha (uma conta so', sem numero).
Uint8List arquivoDeMentira({
  List<ContaDeMentira> contas = const [],
  List<NaoLida> naoLidas = const [],
  List<String>? campos,
}) => Uint8List.fromList(
  utf8.encode(
    jsonEncode({
      'campos': campos,
      'contas': [
        for (final c in contas)
          {
            'numero': c.numero,
            'tipo': c.tipo.name,
            'saldo': c.saldo,
            'linhas': [
              for (final l in c.linhas)
                {
                  'data': l.data,
                  'valor': l.valor,
                  'descricao': l.descricao,
                  'fitid': l.fitid,
                },
            ],
          },
      ],
      'nao_lidas': [
        for (final n in naoLidas)
          {'onde': n.onde, 'motivo': n.motivo.name, 'texto': n.texto},
      ],
    }),
  ),
);

/// O molde que o nucleo de mentira "adivinha" para toda planilha.
final moldeDePalpite = MoldeDaPlanilha(
  separador: ';',
  decimalVirgula: true,
  dataAnoPrimeiro: false,
  cabecalho: 0,
  colunaData: 0,
  colunasDescricao: Uint32List.fromList([1]),
  colunaValor: 2,
  inverter: false,
);

class _ItemNaCaixa {
  _ItemNaCaixa({
    required this.id,
    required this.espaco,
    required this.conta,
    required this.importacao,
    required this.linha,
    required this.planejada,
  });

  final String id;
  final String espaco;
  final String conta;
  final String importacao;
  final LinhaDoExtrato linha;
  final Planejada planejada;
  String situacao = 'pendente';
}

/// O que a importacao guarda no banco de mentira.
class _Importados {
  /// A identidade do banco dos lancamentos que vieram de extrato: (fitid, chave).
  final identidades = <String, (String?, String)>{};
  final caixa = <_ItemNaCaixa>[];
  final importacoes = <(String, String, ResumoDaImportacao)>[];
  final contasLembradas = <String, String>{};
  final moldes = <String, MoldeDaPlanilha>{};
  final regras = <Regra>[];
  final alteracaoDaRegra = <String, int>{};
  int relogio = 0;
}

const _naoEExtrato = Falha(codigo: 'importar.nao_e_extrato', esperaS: 0);
const _destinoRuim = Falha(codigo: 'importar.destino', esperaS: 0);
const _naoEncontrado = Falha(codigo: 'registro.nao_encontrado', esperaS: 0);
const _moldeRuim = Falha(codigo: 'importar.molde', esperaS: 0);

/// O arquivo de mentira lido.
class _Lido {
  const _Lido(this.formato, this.contas, this.naoLidas, this.planilha);

  final FormatoDoArquivo formato;
  final List<ContaDeMentira> contas;
  final List<NaoLida> naoLidas;
  final PlanilhaLida? planilha;
}

mixin _Importacao {
  _Dados get _dados;
  String _novoId();
  void _gravar();
  Movimento _guardar(Movimento movimento);
  _Ciclo? _cicloDe(String conta);

  _Importados get _imp => _dados.importados;

  /// O codigo da falha que o contador da caixa lanca enquanto estiver preenchido.
  String? falhaAoContarACaixa;

  bool _vivo(String id) => !_dados.excluidos.contains(id);

  _Lido _ler(String espaco, Uint8List bytes, MoldeDaPlanilha? molde) {
    final moldes = _imp.moldes; // sem sessao, para aqui
    final Map<String, dynamic> json;
    try {
      json = jsonDecode(utf8.decode(bytes)) as Map<String, dynamic>;
    } on Object {
      throw _naoEExtrato;
    }
    final contas = [
      for (final c in (json['contas'] as List).cast<Map<String, dynamic>>())
        ContaDeMentira(
          numero: c['numero'] as String?,
          tipo: TipoNoArquivo.values.byName(c['tipo'] as String),
          saldo: c['saldo'] as int?,
          linhas: [
            for (final l in (c['linhas'] as List).cast<Map<String, dynamic>>())
              LinhaDoExtrato(
                data: l['data'] as String,
                valor: l['valor'] as int,
                descricao: l['descricao'] as String,
                fitid: l['fitid'] as String?,
              ),
          ],
        ),
    ];
    final naoLidas = [
      for (final n in (json['nao_lidas'] as List).cast<Map<String, dynamic>>())
        NaoLida(
          onde: n['onde'] as int,
          motivo: MotivoDaNaoLida.values.byName(n['motivo'] as String),
          texto: n['texto'] as String,
        ),
    ];
    final campos = (json['campos'] as List?)?.cast<String>();
    if (campos == null) {
      return _Lido(FormatoDoArquivo.ofx, contas, naoLidas, null);
    }
    if (molde != null && !_moldeServe(molde)) throw _moldeRuim;
    final assinatura = [for (final c in campos) dobrar(c.trim())].join('|');
    final lembrado = moldes['$espaco|$assinatura'];
    final (usado, origem) = molde != null
        ? (molde, OrigemDoMolde.escolhido)
        : lembrado != null
        ? (lembrado, OrigemDoMolde.lembrado)
        : (moldeDePalpite, OrigemDoMolde.palpite);
    return _Lido(
      FormatoDoArquivo.planilha,
      contas,
      naoLidas,
      PlanilhaLida(
        assinatura: assinatura,
        campos: campos,
        amostra: const [],
        molde: usado,
        origem: origem,
      ),
    );
  }

  /// Um caractere de separador, alguma descricao e o valor numa coluna ou em duas (debito e credito).
  static bool _moldeServe(MoldeDaPlanilha m) {
    final uma =
        m.colunaValor != null &&
        m.colunaDebito == null &&
        m.colunaCredito == null;
    final duas =
        m.colunaValor == null &&
        m.colunaDebito != null &&
        m.colunaCredito != null;
    return m.separador.runes.length == 1 &&
        m.colunasDescricao.isNotEmpty &&
        (uma || duas);
  }

  String _arquivo(Uint8List bytes) => base64.encode(bytes);

  Future<ArquivoLido> lerArquivo(
    String espaco,
    Uint8List bytes, {
    MoldeDaPlanilha? molde,
  }) async {
    final lido = _ler(espaco, bytes, molde);
    String? lembrada(String? numero) {
      final conta = numero == null
          ? null
          : _imp.contasLembradas['$espaco|${numero.trim()}'];
      return conta != null && _vivo(conta) ? conta : null;
    }

    final arquivo = _arquivo(bytes);
    return ArquivoLido(
      formato: lido.formato,
      contas: [
        for (final c in lido.contas)
          ContaNoArquivo(
            numero: c.numero,
            tipo: c.tipo,
            saldo: c.saldo,
            linhas: c.linhas.length,
            de: c.linhas
                .map((l) => l.data)
                .fold<String?>(
                  null,
                  (a, d) => a == null || d.compareTo(a) < 0 ? d : a,
                ),
            ate: c.linhas
                .map((l) => l.data)
                .fold<String?>(
                  null,
                  (a, d) => a == null || d.compareTo(a) > 0 ? d : a,
                ),
            contaLembrada: lembrada(c.numero),
          ),
      ],
      naoLidas: lido.naoLidas,
      avisos: const [],
      planilha: lido.planilha,
      jaImportado: [
        for (final (e, a, r) in _imp.importacoes.reversed)
          if (e == espaco && a == arquivo) r,
      ],
    );
  }

  /// As identidades que a conta ja' viu: lancamentos (vivos e excluidos) e itens da caixa.
  List<JaVista> _vistas(String conta) => [
    for (final m in _dados.movimentos)
      if (m.conta == conta)
        if (_imp.identidades[m.id] case (final f, final c))
          JaVista(fitid: f, chave: c),
    for (final i in _imp.caixa)
      if (i.conta == conta)
        JaVista(fitid: i.planejada.fitid, chave: i.planejada.chave),
  ];

  bool _serve(Movimento m, String conta, int valor) =>
      _vivo(m.id) &&
      !m.transferencia &&
      m.conta == conta &&
      m.valor == valor &&
      !_imp.identidades.containsKey(m.id);

  Future<List<ResumoDaImportacao>> importarArquivo(
    String espaco,
    Uint8List bytes,
    MoldeDaPlanilha? molde,
    List<DestinoDaConta> destinos,
  ) async {
    _gravar();
    final lido = _ler(espaco, bytes, molde);
    final indices = destinos.map((d) => d.indice).toList();
    if (indices.isEmpty ||
        indices.toSet().length != indices.length ||
        indices.any((i) => i >= lido.contas.length)) {
      throw _destinoRuim;
    }
    final resumos = <ResumoDaImportacao>[];
    for (final (vez, d) in destinos.indexed) {
      if (!_dados.contas.any((c) => c.id == d.conta && _vivo(c.id))) {
        throw const Falha(codigo: 'registro.referencia', esperaS: 0);
      }
      final linhas = lido.contas[d.indice].linhas;
      final manuais = [
        for (final m in _dados.movimentos)
          if (_serve(m, d.conta, m.valor))
            Manual(id: m.id, data: m.data, valor: m.valor),
      ];
      final plano = planejar(linhas, _vistas(d.conta), manuais);
      final importacao = _novoId();
      for (final (i, p) in plano.indexed) {
        if (p.destino != Destino.nova) continue;
        _imp.caixa.add(
          _ItemNaCaixa(
            id: _novoId(),
            espaco: espaco,
            conta: d.conta,
            importacao: importacao,
            linha: linhas[i],
            planejada: p,
          ),
        );
      }
      int conte(Destino destino) =>
          plano.where((p) => p.destino == destino).length;
      final resumo = ResumoDaImportacao(
        id: importacao,
        conta: d.conta,
        formato: lido.formato,
        quandoMs: DateTime.now().millisecondsSinceEpoch,
        lidas: linhas.length,
        novas: conte(Destino.nova),
        repetidas: conte(Destino.repetida),
        instaveis: conte(Destino.instavel),
        naoLidas: vez == 0 ? lido.naoLidas : const [],
      );
      _imp.importacoes.add((espaco, _arquivo(bytes), resumo));
      resumos.add(resumo);
      final numero = lido.contas[d.indice].numero?.trim();
      if (numero != null && numero.isNotEmpty) {
        _imp.contasLembradas['$espaco|$numero'] = d.conta;
      }
    }
    final planilha = lido.planilha;
    if (planilha != null) {
      _imp.moldes['$espaco|${planilha.assinatura}'] = planilha.molde;
    }
    return resumos;
  }

  _ItemNaCaixa _pendente(String item) =>
      _imp.caixa
          .where((i) => i.id == item && i.situacao == 'pendente')
          .firstOrNull ??
      (throw _naoEncontrado);

  Future<List<ItemDaCaixa>> caixa(String espaco) async {
    final pendentes =
        _imp.caixa
            .where((i) => i.espaco == espaco && i.situacao == 'pendente')
            .toList()
          ..sort((a, b) => b.linha.data.compareTo(a.linha.data));
    final vivas = _regrasVivas(espaco);
    return [
      for (final i in pendentes)
        ItemDaCaixa(
          id: i.id,
          conta: i.conta,
          importacao: i.importacao,
          data: i.linha.data,
          valor: i.linha.valor,
          descricao: i.linha.descricao.trim(),
          categoria: categoriaSugerida(i.linha.descricao, vivas),
          candidatos: [
            for (final c in i.planejada.candidatos)
              for (final m in _dados.movimentos)
                if (m.id == c && _serve(m, i.conta, i.linha.valor)) m,
          ],
        ),
    ];
  }

  Future<int> itensNaCaixa(String espaco) async {
    final falha = falhaAoContarACaixa;
    if (falha != null) throw Falha(codigo: falha, esperaS: 0);
    return _imp.caixa
        .where((i) => i.espaco == espaco && i.situacao == 'pendente')
        .length;
  }

  Movimento _confirmar(_ItemNaCaixa item, AjusteDoItem ajuste) {
    final (fitid, chave) = (item.planejada.fitid, item.planejada.chave);
    final ja = _dados.movimentos.any(
      (m) =>
          _vivo(m.id) &&
          m.conta == item.conta &&
          switch (_imp.identidades[m.id]) {
            (final f, final c) => c == chave || (fitid != null && f == fitid),
            null => false,
          },
    );
    if (ja) throw const Falha(codigo: 'importar.ja_importada', esperaS: 0);
    final data = ajuste.data ?? item.linha.data;
    final movimento = _guardar(
      Movimento(
        id: _novoId(),
        transferencia: false,
        data: data,
        valor: ajuste.valor ?? item.linha.valor,
        descricao: ajuste.descricao ?? item.linha.descricao.trim(),
        conta: item.conta,
        categoria: ajuste.categoria,
        fatura: ajuste.fatura ?? _cicloDe(item.conta)?.faturaDaCompra(data),
      ),
    );
    _imp.identidades[movimento.id] = (fitid, chave);
    item.situacao = 'confirmada';
    return movimento;
  }

  Future<Movimento> confirmarItem(String item, AjusteDoItem ajuste) async {
    _gravar();
    return _confirmar(_pendente(item), ajuste);
  }

  Future<List<Movimento>> confirmarItens(List<String> itens) async {
    _gravar();
    final pendentes = [for (final i in itens) _pendente(i)];
    if (pendentes.toSet().length != pendentes.length) throw _naoEncontrado;
    final antes = (
      List.of(_dados.movimentos),
      Map.of(_imp.identidades),
      [for (final p in pendentes) p.situacao],
    );
    try {
      return [
        for (final p in pendentes)
          _confirmar(
            p,
            AjusteDoItem(
              categoria: categoriaSugerida(
                p.linha.descricao,
                _regrasVivas(p.espaco),
              ),
            ),
          ),
      ];
    } on Object {
      // tudo ou nada, como a transacao do nucleo
      _dados.movimentos
        ..clear()
        ..addAll(antes.$1);
      _imp.identidades
        ..clear()
        ..addAll(antes.$2);
      for (final (i, p) in pendentes.indexed) {
        p.situacao = antes.$3[i];
      }
      rethrow;
    }
  }

  Future<void> descartarItem(String item) async {
    _gravar();
    _pendente(item).situacao = 'descartada';
  }

  Future<Movimento> casarItem(String item, String lancamento) async {
    _gravar();
    final pendente = _pendente(item);
    final digitado =
        _dados.movimentos.where((m) => m.id == lancamento).firstOrNull ??
        (throw _naoEncontrado);
    if (!_serve(digitado, pendente.conta, pendente.linha.valor)) {
      throw const Falha(codigo: 'importar.nao_casa', esperaS: 0);
    }
    _imp.identidades[digitado.id] = (
      pendente.planejada.fitid,
      pendente.planejada.chave,
    );
    pendente.situacao = 'casada';
    return digitado;
  }

  List<RegraDeMentira> _regrasVivas(String espaco) => [
    for (final r in _imp.regras)
      if (_vivo(r.id) && _vivo(r.categoria))
        RegraDeMentira(
          id: r.id,
          contem: r.contem,
          categoria: r.categoria,
          alteradoEm: _imp.alteracaoDaRegra[r.id] ?? 0,
        ),
  ];

  Future<List<Regra>> regras(String espaco) async =>
      _imp.regras.where((r) => _vivo(r.id)).toList()
        ..sort((a, b) => a.contem.compareTo(b.contem));

  Future<Regra> salvarRegra(
    String espaco,
    String? id,
    String contem,
    String categoria,
  ) async {
    _gravar();
    final dobrado = dobrar(contem.trim());
    if (dobrado.runes.length < 2) {
      throw const Falha(codigo: 'texto.invalido', esperaS: 0);
    }
    if (!_dados.categorias.any((c) => c.id == categoria && _vivo(c.id))) {
      throw const Falha(codigo: 'registro.referencia', esperaS: 0);
    }
    final regra = Regra(
      id: id ?? _novoId(),
      contem: dobrado,
      categoria: categoria,
    );
    final i = _imp.regras.indexWhere((r) => r.id == regra.id);
    if (i >= 0 && _imp.regras[i] == regra) return regra;
    i < 0 ? _imp.regras.add(regra) : _imp.regras[i] = regra;
    _imp.alteracaoDaRegra[regra.id] = ++_imp.relogio;
    return regra;
  }
}
