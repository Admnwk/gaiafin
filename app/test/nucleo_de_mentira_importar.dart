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
    this.moeda,
    this.linhas = const [],
  });

  final String? numero;
  final TipoNoArquivo tipo;
  final int? saldo;

  /// A moeda, quando nao e' o real.
  final String? moeda;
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
            'moeda': c.moeda,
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
    this.pacote,
  });

  final String id;
  final String espaco;
  final String conta;

  /// A importacao que trouxe a linha; `null` no item do aviso do banco.
  final String? importacao;
  final OrigemDoItem origem;

  /// O aplicativo do aviso; `null` na linha do extrato.
  final String? pacote;
  final LinhaDoExtrato linha;
  final Planejada planejada;
  String situacao = 'pendente';

  _ItemNaCaixa copia() => _ItemNaCaixa(
    id: id,
    espaco: espaco,
    conta: conta,
    importacao: importacao,
    linha: linha,
    planejada: planejada,
    origem: origem,
    pacote: pacote,
  )..situacao = situacao;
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
  final avisos = <(String, int)>{};

  /// (aplicativo, movimento): o movimento que ja' tem um aviso desse aplicativo.
  final avisados = <(String, String, String)>{};
  final alteracaoDaRegra = <String, int>{};
  int relogio = 0;

  /// Copia tudo de [outro] (o backup leva a caixa, as regras e o que ja' foi importado).
  void tomar(_Importados outro) {
    identidades.addAll(outro.identidades);
    ladoDaOrigem.addAll(outro.ladoDaOrigem);
    ladoDoDestino.addAll(outro.ladoDoDestino);
    caixa.addAll([for (final i in outro.caixa) i.copia()]);
    importacoes.addAll(outro.importacoes);
    contasLembradas.addAll(outro.contasLembradas);
    moldes.addAll(outro.moldes);
    regras.addAll(outro.regras);
    fontes.addAll(outro.fontes);
    avisos.addAll(outro.avisos);
    avisados.addAll(outro.avisados);
    alteracaoDaRegra.addAll(outro.alteracaoDaRegra);
    relogio = outro.relogio;
  }
}

const _naoEExtrato = Falha(codigo: 'importar.nao_e_extrato', esperaS: 0);
const _destinoRuim = Falha(codigo: 'importar.destino', esperaS: 0);
const _naoEncontrado = Falha(codigo: 'registro.nao_encontrado', esperaS: 0);
const _moldeRuim = Falha(codigo: 'importar.molde', esperaS: 0);
const _jaImportada = Falha(codigo: 'importar.ja_importada', esperaS: 0);
const _temDuvida = Falha(codigo: 'importar.tem_duvida', esperaS: 0);
const _naoCasa = Falha(codigo: 'importar.nao_casa', esperaS: 0);

/// O arquivo de mentira lido.
class _Lido {
  const _Lido(this.formato, this.contas, this.naoLidas, this.planilha);

  final FormatoDoArquivo formato;
  final List<ContaDeMentira> contas;
  final List<NaoLida> naoLidas;
  final PlanilhaLida? planilha;
}

mixin _Importacao on _Regras {
  String _novoId();
  void _gravar();
  Movimento _guardar(Movimento movimento);
  Movimento _lancarNovo(
    String espaco, {
    required String conta,
    required int valor,
    required String data,
    required String descricao,
    String? categoria,
    String? fatura,
  });

  _Importados get _imp => _dados.importados;

  @override
  bool _temLinhaPendente(String conta) =>
      _imp.caixa.any((i) => i.conta == conta && i.situacao == 'pendente');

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
          moeda: c['moeda'] as String?,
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
            moeda: c.moeda,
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
  bool _identidadeEmUso(
    String conta,
    String? fitid,
    String chave, {
    String? fora,
  }) => _dados.movimentos.any(
    (m) =>
        m.id != fora &&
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

  /// A identidade do extrato que o movimento ja' tem continua sendo de um vivo so' em cada conta dele.
  void _confereIdentidade(Movimento m) {
    for (final (conta, identidade) in _ladosDe(m)) {
      if (identidade == null) continue;
      final (fitid, chave) = identidade;
      if (_identidadeEmUso(conta, fitid, chave, fora: m.id)) throw _jaImportada;
    }
  }

  /// O movimento ainda pode receber o item: sem extrato no lado dele, ou sem outro aviso do mesmo aplicativo.
  bool _livrePara(
    Movimento m,
    _ItemNaCaixa item,
    Map<String, (String?, String)> doExtrato,
  ) => switch (item.pacote) {
    final pacote? => !_imp.avisados.contains((pacote, item.conta, m.id)),
    null => !doExtrato.containsKey(m.id),
  };

  /// A transferencia serve para a linha: viva, com a conta no lado da linha, esse lado livre, o valor sem sinal.
  bool _serveATransferencia(Movimento m, _ItemNaCaixa item) {
    final saida = item.linha.valor < 0;
    return _vivo(m.id) &&
        m.transferencia &&
        m.valor == item.linha.valor.abs() &&
        (saida ? m.conta : m.destino) == item.conta &&
        _livrePara(m, item, saida ? _imp.ladoDaOrigem : _imp.ladoDoDestino);
  }

  bool _serve(Movimento m, _ItemNaCaixa item) =>
      _vivo(m.id) &&
      !m.transferencia &&
      m.conta == item.conta &&
      m.valor == item.linha.valor &&
      _livrePara(m, item, _imp.identidades);

  /// O dia e o valor com que o banco ja' tinha mandado o que pode ser a linha: o mesmo numero a ate' 3 dias, com o
  /// mesmo texto ou o mesmo valor.
  ValorDeAntes? _outroValor(_ItemNaCaixa item) {
    final fitid = item.planejada.fitid;
    if (fitid == null || semAOrdem(fitid) == fitid) return null;
    final base = semAOrdem(fitid);
    // a ja' lancada sempre pergunta; de duas pendentes, so' a que chegou depois
    final desta = _imp.caixa.indexOf(item);
    for (final outra in _imp.caixa.reversed) {
      // o que veio no mesmo arquivo e' outra linha, e nao a mesma mandada de novo; a descartada nao conta
      if (outra.conta != item.conta ||
          outra.importacao == null ||
          outra.importacao == item.importacao ||
          outra.situacao == 'descartada' ||
          (outra.situacao == 'pendente' && _imp.caixa.indexOf(outra) > desta)) {
        continue;
      }
      final numero = outra.planejada.fitid;
      final partes = partesDaChave(outra.planejada.chave);
      if (numero == null || partes == null) continue;
      final (data, valor, descricao) = partes;
      if (mesmaBase(numero, base) &&
          (valor == item.linha.valor ||
              mesmaBase(descricao, dobrar(item.linha.descricao))) &&
          diasEntre(data, item.linha.data) <= janelaDoJaLancado) {
        return ValorDeAntes(data: data, valor: valor);
      }
    }
    return null;
  }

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
    if (destinos.any(
      (d) => lido.contas[d.indice].moeda != null && !d.comoReais,
    )) {
      throw const Falha(codigo: 'importar.moeda', esperaS: 0);
    }
    // o arquivo entra inteiro ou nao entra
    for (final d in destinos) {
      _contaViva(espaco, d.conta);
    }
    for (final (vez, d) in destinos.indexed) {
      final linhas = lido.contas[d.indice].linhas;
      final plano = planejar(linhas, _vistas(d.conta));
      final importacao = _novoId();
      final chegaram = [
        for (final (i, p) in plano.indexed)
          if (p.destino == Destino.nova)
            _ItemNaCaixa(
              id: _novoId(),
              espaco: espaco,
              conta: d.conta,
              importacao: importacao,
              linha: linhas[i],
              planejada: p,
            ),
      ];
      _imp.caixa.addAll(chegaram);
      final substituidas = _substituirAvisos(chegaram);
      int conte(Destino destino) =>
          plano.where((p) => p.destino == destino).length;
      final resumo = ResumoDaImportacao(
        id: importacao,
        substituidas: substituidas,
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
        // a conta lembra so' o ultimo numero
        _imp.contasLembradas
          ..removeWhere((_, conta) => conta == d.conta)
          ..['$espaco|$numero'] = d.conta;
      }
    }
    final planilha = lido.planilha;
    if (planilha != null) {
      _imp.moldes['$espaco|${planilha.assinatura}'] = planilha.molde;
    }
    return resumos;
  }

  /// O aviso pendente do mesmo gasto sai da caixa: a linha do extrato fica no lugar dele. A que pergunta se e' a mesma de
  /// antes nao tira nenhum.
  int _substituirAvisos(List<_ItemNaCaixa> chegaram) {
    var sairam = 0;
    for (final nova in chegaram) {
      if (_outroValor(nova) != null) continue;
      final dia = nova.linha.data;
      final avisos = _imp.caixa.where(
        (a) =>
            a.pacote != null &&
            a.situacao == 'pendente' &&
            a.conta == nova.conta &&
            a.linha.valor == nova.linha.valor &&
            diasEntre(a.linha.data, dia) <= janelaDoJaLancado,
      );
      if (avisos.isEmpty) continue;
      avisos
              .reduce(
                (a, b) =>
                    diasEntre(b.linha.data, dia) < diasEntre(a.linha.data, dia)
                    ? b
                    : a,
              )
              .situacao =
          'substituida';
      sairam++;
    }
    return sairam;
  }

  _ItemNaCaixa _pendente(String item) =>
      _imp.caixa
          .where((i) => i.id == item && i.situacao == 'pendente')
          .firstOrNull ??
      (throw _naoEncontrado);

  Future<List<ItemDaCaixa>> caixa(String espaco) async => _itens(espaco);

  List<ItemDaCaixa> _itens(String espaco) {
    final pendentes =
        _imp.caixa
            .where((i) => i.espaco == espaco && i.situacao == 'pendente')
            .toList()
          ..sort((a, b) => b.linha.data.compareTo(a.linha.data));
    final vivas = _regrasVivas(espaco);
    ParNaCaixa naCaixa(_ItemNaCaixa o) => ParNaCaixa(
      id: o.id,
      conta: o.conta,
      data: o.linha.data,
      valor: o.linha.valor,
      descricao: o.linha.descricao.trim(),
    );
    // cada registro e' oferecido a uma linha so'; o aviso concorre tambem as linhas do extrato ainda na caixa
    final ofertas = <String, List<String>>{};
    for (final grupo in {for (final i in pendentes) (i.conta, i.pacote)}) {
      final itens = [
        for (final i in pendentes)
          if ((i.conta, i.pacote) == grupo) i,
      ];
      // o aviso que o extrato ja' substituiu ocupa a linha dele: ela nao e' oferecida ao aviso da compra seguinte
      // (os itens vem do dia mais novo para o mais antigo)
      const folga = Duration(days: janelaDoJaLancado);
      final de = _iso(_data(itens.last.linha.data).subtract(folga));
      final ate = _iso(_data(itens.first.linha.data).add(folga));
      final substituidos = [
        for (final a in _imp.caixa)
          if (a.pacote != null &&
              (a.conta, a.pacote) == grupo &&
              a.situacao == 'substituida' &&
              a.linha.data.compareTo(de) >= 0 &&
              a.linha.data.compareTo(ate) <= 0)
            (a.linha.data, a.linha.valor),
      ]..sort((a, b) => a.$1.compareTo(b.$1));
      final achados = jaLancados(
        [...substituidos, for (final i in itens) (i.linha.data, i.linha.valor)],
        [
          for (final m in _dados.movimentos)
            if (_vivo(m.id) &&
                !m.transferencia &&
                m.conta == grupo.$1 &&
                _livrePara(m, itens.first, _imp.identidades))
              Opcao(id: m.id, data: m.data, valor: m.valor),
          if (grupo.$2 != null)
            for (final o in pendentes)
              if (o.conta == grupo.$1 && o.pacote == null)
                Opcao(id: o.id, data: o.linha.data, valor: o.linha.valor),
        ],
      );
      for (final (n, i) in itens.indexed) {
        ofertas[i.id] = achados[substituidos.length + n];
      }
    }
    List<Movimento> transferencias(_ItemNaCaixa i) {
      final ids = maisPerto(i.linha.data, i.linha.valor.abs(), [
        for (final m in _dados.movimentos)
          if (_serveATransferencia(m, i))
            Opcao(id: m.id, data: m.data, valor: m.valor),
      ]);
      return [
        for (final id in ids) _dados.movimentos.firstWhere((m) => m.id == id),
      ];
    }

    List<ParNaCaixa> pares(_ItemNaCaixa i) {
      final ids = maisPerto(i.linha.data, -i.linha.valor, [
        for (final o in pendentes)
          if (o.conta != i.conta && _estaVivo(o.conta) && _estaVivo(i.conta))
            Opcao(id: o.id, data: o.linha.data, valor: o.linha.valor),
      ]);
      return [
        for (final id in ids) naCaixa(pendentes.firstWhere((o) => o.id == id)),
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
            for (final c in ofertas[i.id]!)
              for (final m in _dados.movimentos)
                if (m.id == c) m,
          ],
          noExtrato: [
            for (final c in ofertas[i.id]!)
              for (final o in pendentes)
                if (o.id == c) naCaixa(o),
          ],
          outroValor: _outroValor(i),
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
    final movimento = _lancarNovo(
      item.espaco,
      conta: item.conta,
      categoria: ajuste.categoria,
      valor: ajuste.valor ?? item.linha.valor,
      data: ajuste.data ?? item.linha.data,
      descricao: ajuste.descricao ?? item.linha.descricao,
      fatura: ajuste.fatura,
    );
    // o item do aviso nao da' identidade de extrato: o extrato que chegar depois oferece "ja' lancado?"
    final pacote = item.pacote;
    if (pacote == null) {
      _imp.identidades[movimento.id] = (fitid, chave);
    } else {
      _imp.avisados.add((pacote, item.conta, movimento.id));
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
    for (final espaco in {for (final p in pendentes) p.espaco}) {
      final comDuvida = _itens(espaco).where(
        (i) =>
            i.candidatos.isNotEmpty ||
            i.noExtrato.isNotEmpty ||
            i.transferencias.isNotEmpty ||
            i.pares.isNotEmpty ||
            i.outroValor != null,
      );
      if (comDuvida.any((i) => itens.contains(i.id))) throw _temDuvida;
    }
    final antes = (
      List.of(_dados.movimentos),
      Map.of(_imp.identidades),
      [for (final p in pendentes) p.situacao],
    );
    try {
      return [
        // lido de novo: o mesmo item duas vezes no pedido ja' estaria resolvido
        for (final p in itens.map(_pendente))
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

  /// O desfazer do descarte espera ate' completar.
  Completer<void>? seguraDesfazerDescarte;

  Future<void> desfazerDescarte(String item) async {
    await seguraDesfazerDescarte?.future;
    _gravar();
    final descartado =
        _imp.caixa
            .where((i) => i.id == item && i.situacao == 'descartada')
            .firstOrNull ??
        (throw _naoEncontrado);
    if (!_dados.contas.any(
      (c) => c.id == descartado.conta && _estaVivo(c.id),
    )) {
      throw _recusa('registro.referencia');
    }
    descartado.situacao = 'pendente';
  }

  Future<Movimento> casarItem(String item, String lancamento) async {
    _gravar();
    final pendente = _pendente(item);
    final digitado =
        _dados.movimentos
            .where((m) => m.id == lancamento && !m.transferencia)
            .firstOrNull ??
        (throw _naoEncontrado);
    if (!_serve(digitado, pendente)) throw _naoCasa;
    final pacote = pendente.pacote;
    if (pacote == null) {
      _imp.identidades[digitado.id] = (
        pendente.planejada.fitid,
        pendente.planejada.chave,
      );
    } else {
      _imp.avisados.add((pacote, pendente.conta, digitado.id));
    }
    pendente.situacao = 'casada';
    return digitado;
  }

  Future<void> juntarAoExtrato(String aviso, String doExtrato) async {
    _gravar();
    final doAviso = _pendente(aviso);
    final linha = _pendente(doExtrato);
    if (doAviso.pacote == null ||
        linha.pacote != null ||
        doAviso.conta != linha.conta ||
        doAviso.linha.valor != linha.linha.valor) {
      throw _naoCasa;
    }
    doAviso.situacao = 'substituida';
  }

  /// Grava a identidade da linha no lado da conta dela.
  void _darOLado(String transferencia, _ItemNaCaixa item) {
    if (item.pacote case final pacote?) {
      _imp.avisados.add((pacote, item.conta, transferencia));
      return;
    }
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
    if (data != null) _Regras._dia(data);
    final pendente = _pendente(item);
    if (_identidadeEmUso(
      pendente.conta,
      pendente.planejada.fitid,
      pendente.planejada.chave,
    )) {
      throw _jaImportada;
    }
    if (outra == pendente.conta) {
      throw const Falha(codigo: 'transferencia.mesma_conta', esperaS: 0);
    }
    _contaViva(pendente.espaco, outra);
    _contaViva(pendente.espaco, pendente.conta);
    final saida = pendente.linha.valor < 0;
    final feita = _guardar(
      Movimento(
        id: _novoId(),
        transferencia: true,
        data: _Regras._dia(data ?? pendente.linha.data),
        valor: pendente.linha.valor.abs(),
        descricao: _Regras._descricao(descricao ?? pendente.linha.descricao),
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
        _dados.movimentos
            .where((m) => m.id == transferencia && m.transferencia)
            .firstOrNull ??
        (throw _naoEncontrado);
    if (!_serveATransferencia(feita, pendente)) throw _naoCasa;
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
    for (final lado in [saida, entrada]) {
      _contaViva(lado.espaco, lado.conta);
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
      if (_vivo(r.id) && _vivo(r.categoria) && _doEspaco(r.id, espaco))
        RegraDeMentira(
          id: r.id,
          contem: r.contem,
          categoria: r.categoria,
          alteradoEm: _imp.alteracaoDaRegra[r.id] ?? 0,
        ),
  ];

  Future<List<Regra>> regras(String espaco) async =>
      _imp.regras.where((r) => _vivo(r.id) && _doEspaco(r.id, espaco)).toList()
        ..sort((a, b) => a.contem.compareTo(b.contem));

  Future<Regra> salvarRegra(
    String espaco,
    Regra? antes,
    String contem,
    String categoria,
  ) async {
    _gravar();
    final dobrado = dobrar(_Regras._nome(contem));
    if (dobrado.runes.length < 2) {
      throw const Falha(codigo: 'texto.invalido', esperaS: 0);
    }
    final atual = antes == null
        ? null
        : _atual(_imp.regras, antes.id, (r) => r.id);
    final regra = Regra(
      id: atual?.id ?? _novoId(),
      contem: atual == null
          ? dobrado
          : _Regras._mudou(dobrado, antes!.contem, atual.contem),
      categoria: atual == null
          ? categoria
          : _Regras._mudou(categoria, antes!.categoria, atual.categoria),
    );
    if (regra == atual) return regra;
    _categoriaViva(_dados.espacoDe[regra.id] ?? espaco, regra.categoria);
    _dados.espacoDe[regra.id] ??= espaco;
    atual == null
        ? _imp.regras.add(regra)
        : _imp.regras[_imp.regras.indexOf(atual)] = regra;
    _imp.alteracaoDaRegra[regra.id] = ++_imp.relogio;
    return regra;
  }
}
