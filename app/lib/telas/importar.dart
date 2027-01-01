// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

import 'dart:async';
import 'dart:typed_data';

import 'package:material_ui/material_ui.dart';

import '../formatos.dart';
import '../janela.dart';
import '../nucleo.dart';
import '../pecas.dart';
import '../sessao.dart';
import '../textos.dart';
import '../uma_vez.dart';
import 'caixa.dart';
import 'escolhas.dart';

/// Abre a importacao de um extrato. [daCaixa]: aberta de dentro da caixa, que esta' embaixo e se rele sozinha. [solto]: o
/// arquivo que soltaram na janela, lido ao abrir.
Future<void> abrirImportar(
  BuildContext context,
  Sessao sessao, {
  bool daCaixa = false,
  String? solto,
}) => Navigator.of(context).push<void>(
  MaterialPageRoute(
    builder: (_) =>
        TelaImportar(sessao: sessao, daCaixa: daCaixa, solto: solto),
  ),
);

/// Importar um extrato do banco: escolher o arquivo, conferir as colunas da planilha, dizer em que conta entra
/// cada conta do arquivo e ver o resumo. Nada e' lancado aqui: as linhas novas vao para a caixa "A confirmar".
class TelaImportar extends StatefulWidget {
  const TelaImportar({
    super.key,
    required this.sessao,
    this.daCaixa = false,
    this.solto,
  });

  final Sessao sessao;

  /// A caixa esta' embaixo: "Ver o que chegou" so' volta para ela, em vez de abrir outra.
  final bool daCaixa;

  /// O caminho do arquivo solto na janela, lido assim que a tela abre.
  final String? solto;

  @override
  State<TelaImportar> createState() => _EstadoDaImportacao();
}

class _EstadoDaImportacao extends State<TelaImportar> with UmaDeCadaVez {
  Uint8List? _bytes;
  ArquivoLido? _lido;

  /// A conta do aplicativo de cada conta do arquivo (pela posicao); `null` = nao importar essa.
  final _destinos = <int, String>{};
  List<ResumoDaImportacao>? _resumo;
  bool _mapeando = false;

  /// Conta os arquivos lidos: as colunas escolhidas para um nao passam para o seguinte.
  int _arquivos = 0;
  String? _erro;

  Sessao get _sessao => widget.sessao;

  @override
  void initState() {
    super.initState();
    _sessao.janela.receber(this, _receber);
    final solto = widget.solto;
    if (solto == null) return;
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (mounted) unawaited(_lerSolto(solto));
    });
  }

  @override
  void dispose() {
    _sessao.janela.largar(this);
    super.dispose();
  }

  /// Outro arquivo solto com a importacao aberta: vale como escolher outro.
  RespostaAoSolto _receber(String caminho) {
    if (ModalRoute.of(context)?.isCurrent != true) return .outraTela;
    if (ocupado) return .ocupada;
    unawaited(_lerSolto(caminho));
    return .aceitou;
  }

  Future<void> _lerSolto(String caminho) =>
      _lerDe(() => _sessao.arquivos.extratoSolto(caminho));

  Future<void> _escolher() => _lerDe(_sessao.arquivos.extrato);

  Future<void> _lerDe(Future<Uint8List?> Function() origem) => umaVez(() async {
    setState(() => _erro = null);
    final bytes = await origem();
    if (bytes == null) return;
    final lido = await _sessao.nucleo.lerArquivo(_sessao.espaco, bytes);
    if (!mounted) return;
    setState(() {
      _bytes = bytes;
      _arquivos++;
      _resumo = null;
      _aplicar(lido);
      _mapeando = lido.planilha?.origem == OrigemDoMolde.palpite;
    });
  }, aoFalhar: _naoLeu);

  /// Le o mesmo arquivo de novo com o [molde] escolhido.
  Future<void> _lerCom(MoldeDaPlanilha molde) => umaVez(() async {
    setState(() => _erro = null);
    final lido = await _sessao.nucleo.lerArquivo(
      _sessao.espaco,
      _bytes!,
      molde: molde,
    );
    if (!mounted) return;
    setState(() {
      _aplicar(lido);
      _mapeando = false;
    });
  }, aoFalhar: _falhou);

  void _aplicar(ArquivoLido lido) {
    _lido = lido;
    _destinos.clear();
    for (final (i, conta) in lido.contas.indexed) {
      final lembrada = conta.contaLembrada;
      // a conta em outra moeda so' entra com a decisao de quem usa
      if (lembrada != null &&
          conta.moeda == null &&
          _compativeis(conta).any((c) => c.id == lembrada)) {
        _destinos[i] = lembrada;
      }
    }
  }

  /// O arquivo novo nao se leu: o de antes sai da tela, senao o "Importar" levaria ele no lugar do que se escolheu.
  void _naoLeu(Object erro) {
    _bytes = null;
    _lido = null;
    _resumo = null;
    _mapeando = false;
    _destinos.clear();
    _falhou(erro);
  }

  void _falhou(Object erro) => setState(() => _erro = textoDaFalha(erro));

  /// As contas do aplicativo que podem receber a [conta] do arquivo: cartao com cartao, o resto com o resto.
  List<Conta> _compativeis(ContaNoArquivo conta) => [
    for (final c in _sessao.contasEmUso)
      if ((c.dados.tipo == TipoDeConta.cartao) ==
          (conta.tipo == TipoNoArquivo.cartao))
        c,
  ];

  Future<void> _escolherDestino(int indice, ContaNoArquivo conta) async {
    final opcoes = _compativeis(conta);
    final escolha = await escolherOpcao(context, 'Entra na conta', [
      for (final c in opcoes) c.dados.nome,
      'Não importar esta',
    ]);
    if (escolha == null || !mounted) return;
    final moeda = conta.moeda;
    if (moeda != null && escolha < opcoes.length) {
      final comoReais = await _entrarComoReais(moeda);
      if (!comoReais || !mounted) return;
    }
    setState(() {
      if (escolha < opcoes.length) {
        _destinos[indice] = opcoes[escolha].id;
      } else {
        _destinos.remove(indice);
      }
    });
  }

  /// Os valores estao em [moeda] e o aplicativo so' guarda reais: quem usa diz se entram assim mesmo.
  Future<bool> _entrarComoReais(String moeda) async {
    final sim = await showDialog<bool>(
      context: context,
      builder: (context) => AlertDialog(
        title: Text('Este extrato está em $moeda'),
        content: const Text(
          'O aplicativo guarda tudo em reais e não converte: uma compra de 100 entraria como R\$ 100,00. '
          'Só continue se os valores do arquivo já forem reais.',
        ),
        actions: [
          TextButton(
            onPressed: () => Navigator.pop(context, false),
            child: const Text('Voltar'),
          ),
          TextButton(
            key: const Key('entrar_como_reais'),
            onPressed: () => Navigator.pop(context, true),
            child: const Text('Entrar como reais'),
          ),
        ],
      ),
    );
    // CALADO-OK: fechar a pergunta tocando fora vale como Voltar; a conta segue em "Nao entra"
    return sim ?? false;
  }

  Future<void> _importar() => umaVez(() async {
    setState(() => _erro = null);
    final resumo = await _sessao.nucleo.importarArquivo(
      _sessao.espaco,
      _bytes!,
      _lido!.planilha?.molde,
      [
        for (final MapEntry(key: indice, value: conta) in _destinos.entries)
          DestinoDaConta(
            indice: indice,
            conta: conta,
            // so' chega aqui escolhida depois da pergunta de [_entrarComoReais]
            comoReais: _lido!.contas[indice].moeda != null,
          ),
      ],
    );
    await _sessao.depoisDeGravar();
    if (mounted) setState(() => _resumo = resumo);
  }, aoFalhar: _falhou);

  @override
  Widget build(BuildContext context) {
    final tema = Theme.of(context);
    final lido = _lido;
    final resumo = _resumo;
    final partes = <Widget>[];
    if (resumo != null) {
      partes.addAll(_partesDoResumo(context, resumo));
    } else if (lido == null) {
      partes.add(
        _Explicacao(
          icone: Icons.upload_file,
          texto:
              'Escolha o arquivo do extrato que o banco deixa baixar (OFX ou planilha CSV). '
              'Nada é lançado sozinho: as linhas novas vão para "A confirmar".',
        ),
      );
    } else {
      partes.addAll(_partesDoArquivo(context, lido));
    }
    final podeImportar =
        resumo == null && lido != null && !_mapeando && _destinos.isNotEmpty;
    return Scaffold(
      appBar: AppBar(title: const Text('Importar extrato')),
      body: SafeArea(
        child: Coluna(
          largura: 720,
          child: ListView(
            key: const Key('tela_importar'),
            padding: const .fromLTRB(20, 8, 20, 24),
            children: partes,
          ),
        ),
      ),
      bottomNavigationBar: SafeArea(
        child: Coluna(
          largura: 720,
          justa: true,
          child: Padding(
            padding: const .fromLTRB(20, 8, 20, 12),
            child: Column(
              mainAxisSize: .min,
              crossAxisAlignment: .stretch,
              children: [
                if (_erro != null)
                  Padding(
                    padding: const .only(bottom: 8),
                    child: Text(
                      _erro!,
                      key: const Key('erro'),
                      style: TextStyle(color: tema.colorScheme.error),
                    ),
                  ),
                if (resumo != null)
                  FilledButton(
                    key: const Key('ver_a_caixa'),
                    onPressed: () => widget.daCaixa
                        ? Navigator.of(context).pop()
                        : Navigator.of(context).pushReplacement(
                            MaterialPageRoute<void>(
                              builder: (_) => TelaCaixa(sessao: _sessao),
                            ),
                          ),
                    child: const Text('Ver o que chegou'),
                  )
                else if (podeImportar)
                  FilledButton(
                    key: const Key('importar'),
                    onPressed: ocupado ? null : _importar,
                    child: const Text('Importar'),
                  )
                else
                  FilledButton.tonalIcon(
                    key: const Key('escolher_arquivo'),
                    onPressed: ocupado ? null : _escolher,
                    icon: const Icon(Icons.folder_open),
                    label: Text(
                      lido == null ? 'Escolher o arquivo' : 'Escolher outro',
                    ),
                  ),
              ],
            ),
          ),
        ),
      ),
    );
  }

  List<Widget> _partesDoArquivo(BuildContext context, ArquivoLido lido) {
    final tema = Theme.of(context);
    final planilha = lido.planilha;
    return [
      if (lido.jaImportado.isNotEmpty)
        _Aviso(
          chave: 'ja_importado',
          icone: Icons.history,
          texto:
              'Este arquivo já foi importado: ${lido.jaImportado.map((r) => '${r.novas} ${r.novas == 1 ? 'nova' : 'novas'}').join(', ')}. '
              'Importar de novo só traz o que ainda não entrou.',
        ),
      if (planilha != null)
        _mapeando
            ? KeyedSubtree(
                key: ValueKey(_arquivos),
                child: _Mapear(
                  key: const Key('mapear'),
                  planilha: planilha,
                  ocupado: ocupado,
                  aoLer: _lerCom,
                ),
              )
            : ListTile(
                key: const Key('colunas'),
                contentPadding: .zero,
                leading: const Icon(Icons.view_column_outlined),
                title: const Text('Colunas da planilha'),
                subtitle: Text(switch (planilha.origem) {
                  OrigemDoMolde.lembrado => 'As mesmas da última vez.',
                  OrigemDoMolde.escolhido => 'As que você escolheu.',
                  OrigemDoMolde.palpite => 'Um palpite: confira.',
                }),
                trailing: TextButton(
                  key: const Key('mudar_colunas'),
                  onPressed: () => setState(() => _mapeando = true),
                  child: const Text('Mudar'),
                ),
              ),
      if (!_mapeando) ...[
        const SizedBox(height: 8),
        Text('Contas no arquivo', style: tema.textTheme.titleMedium),
        const SizedBox(height: 4),
        for (final (i, conta) in lido.contas.indexed)
          ListTile(
            key: Key('conta_no_arquivo_$i'),
            contentPadding: .zero,
            leading: Icon(
              conta.tipo == TipoNoArquivo.cartao
                  ? Icons.credit_card
                  : Icons.account_balance_outlined,
            ),
            title: Text(_nomeNoArquivo(conta)),
            subtitle: Text(
              '${conta.linhas} ${conta.linhas == 1 ? 'linha' : 'linhas'}'
              '${conta.de != null && conta.ate != null ? ' · ${diaEMes(conta.de!)} a ${diaEMes(conta.ate!)}' : ''}'
              '${conta.moeda == null ? '' : ' · em ${conta.moeda}, não em reais'}\n'
              '${_destinos[i] == null ? 'Não entra' : 'Entra em ${_sessao.conta(_destinos[i])?.dados.nome ?? 'conta excluída'}'}',
            ),
            isThreeLine: true,
            trailing: const Icon(Icons.chevron_right),
            onTap: () => _escolherDestino(i, conta),
          ),
        if (lido.avisos.isNotEmpty)
          for (final aviso in lido.avisos)
            _Aviso(
              chave: 'aviso_${aviso.tipo.name}',
              icone: Icons.info_outline,
              texto: _textoDoAviso(aviso),
            ),
        if (lido.naoLidas.isNotEmpty) _NaoLidas(naoLidas: lido.naoLidas),
      ],
    ];
  }

  List<Widget> _partesDoResumo(
    BuildContext context,
    List<ResumoDaImportacao> resumo,
  ) {
    final tema = Theme.of(context);
    final novas = resumo.fold<int>(0, (s, r) => s + r.novas);
    final naoLidas = [for (final r in resumo) ...r.naoLidas];
    return [
      _Explicacao(
        icone: Icons.task_alt,
        texto: novas == 0
            ? 'Nada novo: tudo deste extrato já estava aqui.'
            : '$novas ${novas == 1 ? 'linha nova foi' : 'linhas novas foram'} para "A confirmar". '
                  'Confira e confirme cada uma.',
      ),
      for (final r in resumo)
        ListTile(
          key: Key('resumo_${r.conta}'),
          contentPadding: .zero,
          title: Text(_sessao.conta(r.conta)?.dados.nome ?? 'Conta'),
          subtitle: Text(
            [
              '${r.novas} ${r.novas == 1 ? 'nova' : 'novas'}',
              if (r.repetidas > 0)
                '${r.repetidas} já ${r.repetidas == 1 ? 'estava' : 'estavam'} aqui',
              if (r.instaveis > 0)
                '${r.instaveis} ${r.instaveis == 1 ? 'reconhecida pelo conteúdo (o banco mudou o código dela)' : 'reconhecidas pelo conteúdo (o banco mudou o código delas)'}',
            ].join(' · '),
            style: tema.textTheme.bodyMedium,
          ),
        ),
      if (naoLidas.isNotEmpty) _NaoLidas(naoLidas: naoLidas),
    ];
  }
}

String _nomeNoArquivo(ContaNoArquivo conta) {
  final tipo = switch (conta.tipo) {
    TipoNoArquivo.corrente => 'Conta corrente',
    TipoNoArquivo.poupanca => 'Poupança',
    TipoNoArquivo.cartao => 'Cartão',
    TipoNoArquivo.outra || TipoNoArquivo.desconhecida => 'Conta',
  };
  return conta.numero == null ? tipo : '$tipo ${conta.numero}';
}

String _textoDoAviso(AvisoDaLeitura aviso) => switch (aviso.tipo) {
  TipoDeAviso.semFechamento =>
    aviso.quantas == 1
        ? '1 linha do arquivo estava sem fechamento e foi lida assim mesmo.'
        : '${aviso.quantas} linhas do arquivo estavam sem fechamento e foram lidas assim mesmo.',
  TipoDeAviso.descricaoCortada =>
    aviso.quantas == 1
        ? '1 descrição muito longa foi cortada.'
        : '${aviso.quantas} descrições muito longas foram cortadas.',
  TipoDeAviso.saldoIlegivel =>
    'O saldo de ${aviso.quantas} ${aviso.quantas == 1 ? 'conta' : 'contas'} não pôde ser lido.',
};

String _motivo(MotivoDaNaoLida motivo) => switch (motivo) {
  MotivoDaNaoLida.data => 'data que falta ou não existe',
  MotivoDaNaoLida.valor => 'valor ilegível',
  MotivoDaNaoLida.valorZero => 'valor zero',
  MotivoDaNaoLida.saldo => 'é uma linha de saldo, não um lançamento',
  MotivoDaNaoLida.colunas => 'faltam colunas nesta linha',
  MotivoDaNaoLida.moeda => 'o valor está em outra moeda',
};

/// As linhas que o leitor nao entendeu: nunca somem caladas, aparecem com o texto do arquivo.
class _NaoLidas extends StatelessWidget {
  const _NaoLidas({required this.naoLidas});

  final List<NaoLida> naoLidas;

  @override
  Widget build(BuildContext context) {
    final tema = Theme.of(context);
    return Card(
      key: const Key('nao_lidas'),
      margin: const .only(top: 12),
      child: ExpansionTile(
        leading: Icon(Icons.warning_amber, color: tema.colorScheme.error),
        title: Text(
          '${naoLidas.length} ${naoLidas.length == 1 ? 'linha não foi lida' : 'linhas não foram lidas'}',
        ),
        subtitle: const Text('Não entram. Confira se falta alguma.'),
        children: [
          for (final n in naoLidas)
            ListTile(
              dense: true,
              title: Text(
                n.texto,
                style: const TextStyle(fontFamily: 'monospace'),
              ),
              subtitle: Text('Linha ${n.onde}: ${_motivo(n.motivo)}'),
            ),
        ],
      ),
    );
  }
}

class _Explicacao extends StatelessWidget {
  const _Explicacao({required this.icone, required this.texto});

  final IconData icone;
  final String texto;

  @override
  Widget build(BuildContext context) {
    final tema = Theme.of(context);
    return Padding(
      padding: const .symmetric(vertical: 24),
      child: Column(
        children: [
          Icon(icone, size: 48, color: tema.colorScheme.primary),
          const SizedBox(height: 12),
          Text(
            texto,
            key: const Key('explicacao'),
            textAlign: .center,
            style: tema.textTheme.bodyLarge,
          ),
        ],
      ),
    );
  }
}

class _Aviso extends StatelessWidget {
  const _Aviso({required this.chave, required this.icone, required this.texto});

  final String chave;
  final IconData icone;
  final String texto;

  @override
  Widget build(BuildContext context) {
    final tema = Theme.of(context);
    return Card(
      key: Key(chave),
      color: tema.colorScheme.secondaryContainer,
      margin: const .only(top: 8),
      child: ListTile(
        leading: Icon(icone, color: tema.colorScheme.onSecondaryContainer),
        title: Text(
          texto,
          style: TextStyle(color: tema.colorScheme.onSecondaryContainer),
        ),
      ),
    );
  }
}

/// Escolher as colunas da planilha, com as primeiras linhas a' vista.
class _Mapear extends StatefulWidget {
  const _Mapear({
    super.key,
    required this.planilha,
    required this.ocupado,
    required this.aoLer,
  });

  final PlanilhaLida planilha;
  final bool ocupado;
  final ValueChanged<MoldeDaPlanilha> aoLer;

  @override
  State<_Mapear> createState() => _EstadoDoMapear();
}

class _EstadoDoMapear extends State<_Mapear> {
  late final MoldeDaPlanilha _base = widget.planilha.molde;
  late int _data = _base.colunaData;
  late int? _descricao = _base.colunasDescricao.firstOrNull;
  late bool _separadas = _base.colunaValor == null;
  late int? _valor = _base.colunaValor;
  late int? _debito = _base.colunaDebito;
  late int? _credito = _base.colunaCredito;
  late bool _decimalVirgula = _base.decimalVirgula;
  late bool _anoPrimeiro = _base.dataAnoPrimeiro;
  late bool _inverter = _base.inverter;

  List<String> get _campos => widget.planilha.campos;

  String _nome(int? coluna) => coluna == null || coluna >= _campos.length
      ? 'escolher'
      : (_campos[coluna].trim().isEmpty
            ? 'coluna ${coluna + 1}'
            : _campos[coluna]);

  bool get _completo =>
      _descricao != null &&
      (_separadas ? _debito != null && _credito != null : _valor != null);

  Future<void> _coluna(String titulo, ValueChanged<int> aoEscolher) async {
    final i = await escolherOpcao(context, titulo, [
      for (final (i, _) in _campos.indexed) _nome(i),
    ]);
    if (i != null && mounted) setState(() => aoEscolher(i));
  }

  MoldeDaPlanilha _molde() => MoldeDaPlanilha(
    separador: _base.separador,
    decimalVirgula: _decimalVirgula,
    dataAnoPrimeiro: _anoPrimeiro,
    cabecalho: _base.cabecalho,
    colunaData: _data,
    colunasDescricao: Uint32List.fromList([_descricao!]),
    colunaValor: _separadas ? null : _valor,
    colunaDebito: _separadas ? _debito : null,
    colunaCredito: _separadas ? _credito : null,
    colunaNumero: _base.colunaNumero,
    colunaFitid: _base.colunaFitid,
    inverter: _inverter,
  );

  @override
  Widget build(BuildContext context) {
    final tema = Theme.of(context);
    Widget coluna(
      String chave,
      String titulo,
      int? atual,
      ValueChanged<int> f,
    ) => ListTile(
      key: Key(chave),
      contentPadding: .zero,
      title: Text(titulo),
      trailing: Text(_nome(atual), style: tema.textTheme.titleSmall),
      onTap: () => _coluna(titulo, f),
    );
    return Column(
      crossAxisAlignment: .stretch,
      children: [
        Text('Confira as colunas', style: tema.textTheme.titleMedium),
        const SizedBox(height: 4),
        Text(
          'Na primeira vez com esta planilha, diga onde está cada coisa. Da próxima, o aplicativo lembra.',
          style: tema.textTheme.bodyMedium,
        ),
        const SizedBox(height: 8),
        SingleChildScrollView(
          scrollDirection: .horizontal,
          child: DataTable(
            key: const Key('amostra'),
            headingRowHeight: 36,
            dataRowMinHeight: 32,
            dataRowMaxHeight: 40,
            columns: [
              for (final (i, _) in _campos.indexed)
                DataColumn(label: Text(_nome(i))),
            ],
            rows: [
              for (final linha in widget.planilha.amostra)
                DataRow(
                  cells: [
                    for (final (i, _) in _campos.indexed)
                      DataCell(Text(i < linha.length ? linha[i] : '')),
                  ],
                ),
            ],
          ),
        ),
        coluna('coluna_data', 'Data', _data, (i) => _data = i),
        coluna(
          'coluna_descricao',
          'Descrição',
          _descricao,
          (i) => _descricao = i,
        ),
        SwitchListTile(
          key: const Key('debito_credito'),
          contentPadding: .zero,
          title: const Text('Débito e crédito em colunas separadas'),
          value: _separadas,
          onChanged: (v) => setState(() => _separadas = v),
        ),
        if (_separadas) ...[
          coluna(
            'coluna_debito',
            'Débito (saídas)',
            _debito,
            (i) => _debito = i,
          ),
          coluna(
            'coluna_credito',
            'Crédito (entradas)',
            _credito,
            (i) => _credito = i,
          ),
        ] else
          coluna('coluna_valor', 'Valor', _valor, (i) => _valor = i),
        SwitchListTile(
          key: const Key('decimal_virgula'),
          contentPadding: .zero,
          title: const Text('Centavos depois da vírgula (1.234,56)'),
          value: _decimalVirgula,
          onChanged: (v) => setState(() => _decimalVirgula = v),
        ),
        SwitchListTile(
          key: const Key('ano_primeiro'),
          contentPadding: .zero,
          title: const Text('Data com o ano primeiro (2026-12-31)'),
          value: _anoPrimeiro,
          onChanged: (v) => setState(() => _anoPrimeiro = v),
        ),
        SwitchListTile(
          key: const Key('inverter'),
          contentPadding: .zero,
          title: const Text('Inverter o sinal'),
          subtitle: const Text(
            'Para planilha de cartão que mostra o gasto positivo.',
          ),
          value: _inverter,
          onChanged: (v) => setState(() => _inverter = v),
        ),
        const SizedBox(height: 8),
        FilledButton.tonal(
          key: const Key('ler_com_as_colunas'),
          onPressed: widget.ocupado || !_completo
              ? null
              : () => widget.aoLer(_molde()),
          child: const Text('Ler com estas colunas'),
        ),
      ],
    );
  }
}
