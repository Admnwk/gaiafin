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
    this.origem = OrigemDoItem.extrato,
  });

  final String id;
  final String espaco;
  final String conta;

  /// A importacao que trouxe a linha; `null` no item do aviso do banco.
  final String? importacao;
  final OrigemDoItem origem;
  final LinhaDoExtrato linha;
  final Planejada planejada;
  String situacao = 'pendente';
}

/// O que a importacao guarda no banco de mentira.
class _Importados {
  /// A identidade do banco dos lancamentos que vieram de extrato: (fitid, chave).
  final identidades = <String, (String?, String)>{};

  /// A identidade do extrato de cada lado das transferencias que vieram de extrato (ou casaram com ele).
  final ladoDaOrigem = <String, (String?, String)>{};
  final ladoDoDestino = <String, (String?, String)>{};
  final caixa = <_ItemNaCaixa>[];
  final importacoes = <(String, String, ResumoDaImportacao)>[];
  final contasLembradas = <String, String>{};
  final moldes = <String, MoldeDaPlanilha>{};
  final regras = <Regra>[];

  /// Os aplicativos lidos (pacote -> fonte) e a identidade de cada aviso que ja' entrou.
  final fontes = <String, FonteDeCaptura>{};
  final avisos = <String>{};
  final alteracaoDaRegra = <String, int>{};
  int relogio = 0;
}

const _naoEExtrato = Falha(codigo: 'importar.nao_e_extrato', esperaS: 0);
const _destinoRuim = Falha(codigo: 'importar.destino', esperaS: 0);
const _naoEncontrado = Falha(codigo: 'registro.nao_encontrado', esperaS: 0);
const _moldeRuim = Falha(codigo: 'importar.molde', esperaS: 0);
const _jaImportada = Falha(codigo: 'importar.ja_importada', esperaS: 0);
const _naoCasa = Falha(codigo: 'importar.nao_casa', esperaS: 0);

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
      for (final lado in _ladosDe(m))
        if (lado.$1 == conta)
          if (lado.$2 case (final f, final c)) JaVista(fitid: f, chave: c),
    for (final i in _imp.caixa)
      if (i.conta == conta)
        JaVista(fitid: i.planejada.fitid, chave: i.planejada.chave),
  ];

  /// Cada conta do movimento com a identidade do extrato dela: o lancamento tem uma, a transferencia duas.
  List<(String, (String?, String)?)> _ladosDe(Movimento m) => m.transferencia
      ? [
          (m.conta, _imp.ladoDaOrigem[m.id]),
          if (m.destino case final destino?)
            (destino, _imp.ladoDoDestino[m.id]),
        ]
      : [(m.conta, _imp.identidades[m.id])];

  /// A identidade do extrato ja' e' de outro vivo da conta (lancamento ou lado de transferencia).
  bool _identidadeEmUso(String conta, String? fitid, String chave) =>
      _dados.movimentos.any(
        (m) =>
            _vivo(m.id) &&
            _ladosDe(m).any(
              (lado) =>
                  lado.$1 == conta &&
                  switch (lado.$2) {
                    (final f, final c) =>
                      c == chave || (fitid != null && f == fitid),
                    null => false,
                  },
            ),
      );

  /// A transferencia serve para a linha: viva, com a conta no lado da linha, esse lado sem extrato, o valor sem
  /// sinal.
  bool _serveATransferencia(Movimento m, String conta, int valor) =>
      _vivo(m.id) &&
      m.transferencia &&
      m.valor == valor.abs() &&
      (valor < 0
          ? m.conta == conta && !_imp.ladoDaOrigem.containsKey(m.id)
          : m.destino == conta && !_imp.ladoDoDestino.containsKey(m.id));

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
        substituidas: 0,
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
    List<Movimento> transferencias(_ItemNaCaixa i) {
      final ids = maisPerto(i.linha.data, i.linha.valor.abs(), [
        for (final m in _dados.movimentos)
          if (_serveATransferencia(m, i.conta, i.linha.valor))
            Opcao(id: m.id, data: m.data, valor: m.valor),
      ]);
      return [
        for (final id in ids) _dados.movimentos.firstWhere((m) => m.id == id),
      ];
    }

    List<ParNaCaixa> pares(_ItemNaCaixa i) {
      final ids = maisPerto(i.linha.data, -i.linha.valor, [
        for (final o in pendentes)
          if (o.conta != i.conta)
            Opcao(id: o.id, data: o.linha.data, valor: o.linha.valor),
      ]);
      return [
        for (final id in ids)
          if (pendentes.firstWhere((o) => o.id == id) case final o)
            ParNaCaixa(
              id: o.id,
              conta: o.conta,
              data: o.linha.data,
              valor: o.linha.valor,
              descricao: o.linha.descricao.trim(),
            ),
      ];
    }

    return [
      for (final i in pendentes)
        ItemDaCaixa(
          id: i.id,
          conta: i.conta,
          origem: i.origem,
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
          transferencias: transferencias(i),
          pares: pares(i),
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
    if (_identidadeEmUso(item.conta, fitid, chave)) throw _jaImportada;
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
    // o item do aviso nao da' identidade de extrato: o extrato que chegar depois oferece "ja' lancado?"
    if (item.origem == OrigemDoItem.extrato) {
      _imp.identidades[movimento.id] = (fitid, chave);
    }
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
      throw _naoCasa;
    }
    _imp.identidades[digitado.id] = (
      pendente.planejada.fitid,
      pendente.planejada.chave,
    );
    pendente.situacao = 'casada';
    return digitado;
  }

  /// Grava a identidade da linha no lado da conta dela.
  void _darOLado(String transferencia, _ItemNaCaixa item) {
    final identidade = (item.planejada.fitid, item.planejada.chave);
    if (item.linha.valor < 0) {
      _imp.ladoDaOrigem[transferencia] = identidade;
    } else {
      _imp.ladoDoDestino[transferencia] = identidade;
    }
  }

  Future<Movimento> transferirItem(
    String item,
    String outra, {
    String? data,
    String? descricao,
  }) async {
    _gravar();
    final pendente = _pendente(item);
    if (outra == pendente.conta) {
      throw const Falha(codigo: 'transferencia.mesma_conta', esperaS: 0);
    }
    if (!_dados.contas.any((c) => c.id == outra && _vivo(c.id))) {
      throw const Falha(codigo: 'registro.referencia', esperaS: 0);
    }
    if (_identidadeEmUso(
      pendente.conta,
      pendente.planejada.fitid,
      pendente.planejada.chave,
    )) {
      throw _jaImportada;
    }
    final saida = pendente.linha.valor < 0;
    final feita = _guardar(
      Movimento(
        id: _novoId(),
        transferencia: true,
        data: data ?? pendente.linha.data,
        valor: pendente.linha.valor.abs(),
        descricao: descricao ?? pendente.linha.descricao.trim(),
        conta: saida ? pendente.conta : outra,
        destino: saida ? outra : pendente.conta,
      ),
    );
    _darOLado(feita.id, pendente);
    pendente.situacao = 'confirmada';
    return feita;
  }

  Future<Movimento> casarTransferencia(
    String item,
    String transferencia,
  ) async {
    _gravar();
    final pendente = _pendente(item);
    final feita =
        _dados.movimentos.where((m) => m.id == transferencia).firstOrNull ??
        (throw _naoEncontrado);
    if (!_serveATransferencia(feita, pendente.conta, pendente.linha.valor)) {
      throw _naoCasa;
    }
    if (_identidadeEmUso(
      pendente.conta,
      pendente.planejada.fitid,
      pendente.planejada.chave,
    )) {
      throw _jaImportada;
    }
    _darOLado(feita.id, pendente);
    pendente.situacao = 'casada';
    return feita;
  }

  Future<Movimento> parearItens(String item, String outro) async {
    _gravar();
    final um = _pendente(item);
    final dois = _pendente(outro);
    if (um.id == dois.id ||
        um.conta == dois.conta ||
        um.espaco != dois.espaco ||
        um.linha.valor != -dois.linha.valor) {
      throw _naoCasa;
    }
    final (saida, entrada) = um.linha.valor < 0 ? (um, dois) : (dois, um);
    for (final lado in [saida, entrada]) {
      if (_identidadeEmUso(
        lado.conta,
        lado.planejada.fitid,
        lado.planejada.chave,
      )) {
        throw _jaImportada;
      }
    }
    final feita = _guardar(
      Movimento(
        id: _novoId(),
        transferencia: true,
        data: saida.linha.data,
        valor: entrada.linha.valor,
        descricao: saida.linha.descricao.trim(),
        conta: saida.conta,
        destino: entrada.conta,
      ),
    );
    _darOLado(feita.id, saida);
    _darOLado(feita.id, entrada);
    saida.situacao = 'confirmada';
    entrada.situacao = 'confirmada';
    return feita;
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
