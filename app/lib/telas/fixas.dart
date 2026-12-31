// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

import 'package:material_ui/material_ui.dart';

import '../formatos.dart';
import '../nucleo.dart';
import '../pecas.dart';
import '../sessao.dart';
import '../textos.dart';
import '../uma_vez.dart';
import 'agenda.dart' show desdeSempre;
import 'desfazer.dart';
import 'escolhas.dart';

/// A chave de uma sugestao para lembrar que foi dispensada: a conta e a descricao sem acento nem maiuscula.
String chaveDaSugestao(SugestaoDeFixa s) =>
    '${s.conta}|${semAcento(s.descricao.trim())}';

/// O texto em minusculas e sem acento, para comparar como quem usa escreve.
String semAcento(String texto) {
  const de = 'áàâãäéèêëíìîïóòôõöúùûüç';
  const para = 'aaaaaeeeeiiiiooooouuuuc';
  final saida = StringBuffer();
  for (final letra in texto.toLowerCase().split('')) {
    final i = de.indexOf(letra);
    saida.write(i < 0 ? letra : para[i]);
  }
  return saida.toString();
}

/// A primeira data em que a conta fixa do dia [dia] cai: no mes seguinte ao do [ultima] pagamento (o dele ja' foi
/// lancado a mao, mesmo pago antes do dia de sempre), e nunca antes de [hoje].
String inicioDaSugestao(int dia, String ultima, DateTime hoje) {
  final pago = deIso(ultima);
  final hojeSemHora = DateTime(hoje.year, hoje.month, hoje.day);
  for (var mes = 1; ; mes++) {
    final ultimoDia = DateTime(pago.year, pago.month + mes + 1, 0).day;
    final data = DateTime(
      pago.year,
      pago.month + mes,
      dia > ultimoDia ? ultimoDia : dia,
    );
    if (!data.isBefore(hojeSemHora)) return paraIso(data);
  }
}

/// As contas fixas e as que o historico sugere.
class TelaFixas extends StatefulWidget {
  const TelaFixas({super.key, required this.sessao});

  final Sessao sessao;

  @override
  State<TelaFixas> createState() => _EstadoDasFixas();
}

class _EstadoDasFixas extends State<TelaFixas> with UmaDeCadaVez {
  List<ContaFixa>? _fixas;
  List<SugestaoDeFixa> _sugestoes = const [];
  int _versaoLida = -1;

  /// So' a resposta do ultimo pedido entra.
  int _pedido = 0;

  /// A primeira leitura falhou: no lugar da roda que nunca para, o erro e o "Tentar de novo".
  Object? _erro;

  Sessao get _sessao => widget.sessao;

  @override
  void initState() {
    super.initState();
    _sessao.addListener(_aoMudar);
    _sessao.preferencias.addListener(_aoMudar);
    _ler();
  }

  @override
  void dispose() {
    _sessao.removeListener(_aoMudar);
    _sessao.preferencias.removeListener(_aoMudar);
    super.dispose();
  }

  void _aoMudar() {
    if (_sessao.versao != _versaoLida) {
      _ler();
    } else {
      setState(() {});
    }
  }

  Future<void> _ler() async {
    final pedido = ++_pedido;
    _versaoLida = _sessao.versao;
    try {
      final fixas = await _sessao.nucleo.contasFixas(_sessao.espaco);
      final sugestoes = await _sessao.nucleo.sugestoesDeFixas(
        _sessao.espaco,
        _sessao.hoje,
      );
      if (mounted && pedido == _pedido) {
        setState(() {
          _fixas = fixas;
          _sugestoes = sugestoes;
          _erro = null;
        });
      }
    } on Object catch (erro) {
      if (!mounted || pedido != _pedido) return;
      // com a lista na tela a falha vira aviso; sem ela, o corpo mostra o erro
      if (_fixas == null) {
        setState(() => _erro = erro);
      } else {
        mostrarFalha(context, erro);
      }
    }
  }

  Future<void> _abrir([ContaFixa? fixa, DadosDaContaFixa? rascunho]) =>
      Navigator.of(context).push<void>(
        MaterialPageRoute(
          builder: (_) =>
              TelaFixa(sessao: _sessao, fixa: fixa, rascunho: rascunho),
        ),
      );

  Future<void> _aceitar(SugestaoDeFixa s) async {
    final chave = chaveDaSugestao(s);
    final avisos = ScaffoldMessenger.of(context);
    await umaVezPor(chave, () async {
      await _sessao.nucleo.salvarContaFixa(
        _sessao.espaco,
        null,
        DadosDaContaFixa(
          conta: s.conta,
          categoria: s.categoria,
          valor: s.valor,
          descricao: s.descricao,
          frequencia: .mensal,
          intervalo: 1,
          dia: s.dia,
          inicio: inicioDaSugestao(s.dia, s.ultima, _sessao.dia),
        ),
      );
      // aceita, sai da lista ja': um toque antes de a leitura nova chegar criava outra fixa igual
      if (mounted) {
        setState(
          () => _sugestoes = _sugestoes
              .where((x) => chaveDaSugestao(x) != chave)
              .toList(),
        );
      }
      await _sessao.depoisDeGravar();
      avisos
        ..hideCurrentSnackBar()
        ..showSnackBar(
          SnackBar(content: Text('"${s.descricao}" virou conta fixa.')),
        );
    });
  }

  @override
  Widget build(BuildContext context) {
    final tema = Theme.of(context);
    final fixas = _fixas;
    final oculto = _sessao.preferencias.ocultarValores;
    final dispensadas = _sessao.preferencias.dispensadas;
    final sugestoes = _sugestoes
        .where((s) => !dispensadas.contains(chaveDaSugestao(s)))
        .toList();
    return Scaffold(
      appBar: AppBar(title: const Text('Contas fixas')),
      floatingActionButton: FloatingActionButton.extended(
        key: const Key('nova_fixa'),
        onPressed: () => _abrir(),
        icon: const Icon(Icons.add),
        label: const Text('Nova'),
      ),
      body: SafeArea(
        child: Coluna(
          largura: 720,
          child: fixas == null && _erro != null
              ? Center(
                  child: Padding(
                    padding: const .all(24),
                    child: Column(
                      mainAxisSize: .min,
                      children: [
                        Text(
                          textoDaFalha(_erro!),
                          key: const Key('fixas_falhou'),
                          textAlign: .center,
                        ),
                        const SizedBox(height: 8),
                        TextButton(
                          key: const Key('fixas_de_novo'),
                          onPressed: () {
                            setState(() => _erro = null);
                            _ler();
                          },
                          child: const Text('Tentar de novo'),
                        ),
                      ],
                    ),
                  ),
                )
              : fixas == null
              ? const Center(child: CircularProgressIndicator())
              : ListView(
                  padding: const .only(top: 8, bottom: 96),
                  children: [
                    if (sugestoes.isNotEmpty) ...[
                      Padding(
                        padding: const .fromLTRB(20, 8, 20, 8),
                        child: Text(
                          'Parece fixa',
                          style: tema.textTheme.titleMedium,
                        ),
                      ),
                      for (final s in sugestoes)
                        _Sugestao(
                          sugestao: s,
                          conta: _sessao.conta(s.conta),
                          oculto: oculto,
                          aoAceitar: () => _aceitar(s),
                          aoDispensar: () => _sessao.preferencias.dispensar(
                            chaveDaSugestao(s),
                          ),
                        ),
                      const SizedBox(height: 8),
                    ],
                    if (fixas.isEmpty)
                      Padding(
                        padding: const .all(24),
                        child: Text(
                          'Aluguel, salário, assinaturas: o que se repete entra aqui uma vez e aparece no futuro '
                          'para você confirmar com um toque.',
                          key: const Key('fixas_vazio'),
                          textAlign: .center,
                          style: tema.textTheme.bodyMedium?.copyWith(
                            color: tema.colorScheme.onSurfaceVariant,
                          ),
                        ),
                      ),
                    for (final fixa in fixas)
                      ListTile(
                        key: Key('fixa_${fixa.dados.descricao}'),
                        contentPadding: const .symmetric(horizontal: 20),
                        leading: Marca(
                          cor: _sessao
                              .categoria(fixa.dados.categoria)
                              ?.dados
                              .cor,
                          icone:
                              _sessao
                                  .categoria(fixa.dados.categoria)
                                  ?.dados
                                  .icone ??
                              'repetir',
                        ),
                        title: Text(
                          fixa.dados.descricao.isEmpty
                              ? 'Sem descrição'
                              : fixa.dados.descricao,
                        ),
                        subtitle: Text(
                          '${textoDaRepeticao(fixa.dados.frequencia, fixa.dados.intervalo, fixa.dados.dia)}'
                          // CALADO-OK: conta que ainda nao chegou do outro aparelho sai sem nome
                          ' · ${_sessao.conta(fixa.dados.conta)?.dados.nome ?? ''}',
                        ),
                        trailing: Valor(
                          naLinha: true,
                          fixa.dados.valor,
                          oculto: oculto,
                          comCor: true,
                          estilo: tema.textTheme.titleMedium,
                        ),
                        onTap: () => _abrir(fixa),
                      ),
                  ],
                ),
        ),
      ),
    );
  }
}

class _Sugestao extends StatelessWidget {
  const _Sugestao({
    required this.sugestao,
    required this.conta,
    required this.oculto,
    required this.aoAceitar,
    required this.aoDispensar,
  });

  final SugestaoDeFixa sugestao;
  final Conta? conta;
  final bool oculto;
  final VoidCallback aoAceitar;
  final VoidCallback aoDispensar;

  @override
  Widget build(BuildContext context) {
    final tema = Theme.of(context);
    final s = sugestao;
    return Padding(
      padding: const .fromLTRB(20, 0, 20, 8),
      child: Card(
        key: Key('sugestao_${s.descricao}'),
        child: Padding(
          padding: const .fromLTRB(16, 12, 8, 8),
          child: Column(
            crossAxisAlignment: .stretch,
            children: [
              Row(
                children: [
                  Expanded(
                    child: Text(s.descricao, style: tema.textTheme.titleMedium),
                  ),
                  Valor(s.valor, oculto: oculto, comCor: true),
                  const SizedBox(width: 8),
                ],
              ),
              Text(
                'Em ${s.meses} dos últimos 4 meses, perto do dia ${s.dia}'
                '${conta == null ? '' : ', em ${conta!.dados.nome}'}.',
                style: tema.textTheme.bodyMedium?.copyWith(
                  color: tema.colorScheme.onSurfaceVariant,
                ),
              ),
              // OverflowBar: sem espaco para os dois lado a lado, um vai para baixo do outro
              OverflowBar(
                alignment: .end,
                overflowAlignment: .end,
                children: [
                  TextButton(
                    key: Key('dispensar_${s.descricao}'),
                    onPressed: aoDispensar,
                    child: const Text('Não é fixa'),
                  ),
                  FilledButton.tonal(
                    key: Key('aceitar_${s.descricao}'),
                    onPressed: aoAceitar,
                    child: const Text('Virar fixa'),
                  ),
                ],
              ),
            ],
          ),
        ),
      ),
    );
  }
}

/// A repeticao passou a cair em outras semanas, meses ou anos (`Regra::mesma_sequencia` do nucleo): a conta fixa conta de
/// novo a partir de agora, e as atrasadas da repeticao de antes saem da agenda. Mudar o dia do vencimento, o valor ou o
/// fim nao mexe nisso.
bool mudaASequencia(DadosDaContaFixa antes, DadosDaContaFixa depois) {
  if (antes.frequencia != depois.frequencia ||
      antes.intervalo != depois.intervalo) {
    return true;
  }
  final (de, para) = (deIso(antes.inicio), deIso(depois.inicio));
  final (distancia, passo) = switch (antes.frequencia) {
    // em UTC: com horario de verao no meio o dia local teria 23 horas
    Frequencia.semanal => (
      DateTime.utc(
        para.year,
        para.month,
        para.day,
      ).difference(DateTime.utc(de.year, de.month, de.day)).inDays,
      7 * antes.intervalo,
    ),
    Frequencia.mensal => (
      (para.year - de.year) * 12 + para.month - de.month,
      antes.intervalo,
    ),
    Frequencia.anual => (para.year - de.year, antes.intervalo),
  };
  return distancia % passo != 0;
}

/// A atrasada da [competencia] deixa de existir com os dados novos: a repeticao e' outra, ou o dia dela ficou antes do
/// comeco ou depois do fim.
bool saiDaAgenda(
  String competencia,
  DadosDaContaFixa antes,
  DadosDaContaFixa depois,
) {
  if (mudaASequencia(antes, depois)) return true;
  final inicio = deIso(depois.inicio);
  String noMes(int ano, int mes) {
    final dia = depois.dia ?? inicio.day;
    final ultimo = DateTime(ano, mes + 1, 0).day;
    return paraIso(DateTime(ano, mes, dia < ultimo ? dia : ultimo));
  }

  final data = switch (depois.frequencia) {
    Frequencia.semanal => competencia,
    Frequencia.mensal => noMes(
      int.parse(competencia.substring(0, 4)),
      int.parse(competencia.substring(5, 7)),
    ),
    Frequencia.anual => noMes(int.parse(competencia), inicio.month),
  };
  final fim = depois.fim;
  return data.compareTo(depois.inicio) < 0 ||
      (fim != null && data.compareTo(fim) > 0);
}

/// Criar ou alterar uma conta fixa.
class TelaFixa extends StatefulWidget {
  const TelaFixa({super.key, required this.sessao, this.fixa, this.rascunho});

  final Sessao sessao;
  final ContaFixa? fixa;

  /// O que vem preenchido numa fixa nova.
  final DadosDaContaFixa? rascunho;

  @override
  State<TelaFixa> createState() => _EstadoDaFixa();
}

class _EstadoDaFixa extends State<TelaFixa>
    with UmaDeCadaVez, NaoPerdeODigitado {
  late final DadosDaContaFixa? _base = widget.fixa?.dados ?? widget.rascunho;
  late final _descricao = TextEditingController(text: _base?.descricao);
  late bool _entrada = (_base?.valor ?? -1) > 0;
  // CALADO-OK: fixa nova comeca com valor zero
  late int _centavos = (_base?.valor ?? 0).abs();
  late String? _conta =
      _base?.conta ??
      widget.sessao.contasEmUso
          .where((c) => c.dados.tipo != .cartao)
          .firstOrNull
          ?.id;
  late String? _categoria = _base?.categoria;
  late Frequencia _frequencia = _base?.frequencia ?? .mensal;
  late int _intervalo = _base?.intervalo ?? 1;
  late int? _dia = _base?.dia;
  late String _inicio = _base?.inicio ?? widget.sessao.hoje;
  late String? _fim = _base?.fim;
  String? _erro;

  Sessao get _sessao => widget.sessao;

  @override
  void dispose() {
    _descricao.dispose();
    super.dispose();
  }

  Future<String?> _escolherDia(String? atual) async {
    final hoje = _sessao.dia;
    final escolhido = await escolherData(
      context,
      inicial: atual == null ? hoje : deIso(atual),
      primeiro: DateTime(hoje.year - 10),
      ultimo: DateTime(hoje.year + 30, 12, 31),
    );
    return escolhido == null ? atual : paraIso(escolhido);
  }

  /// Roda [acao] e fecha a tela; com [antes], so' se ele disser que sim.
  Future<void> _fazer(
    Future<void> Function() acao, {
    Future<bool> Function()? antes,
  }) => umaVez(() async {
    setState(() => _erro = null);
    if (antes != null && !await antes()) return;
    await acao();
    await widget.sessao.depoisDeGravar();
    sair();
  }, aoFalhar: (erro) => setState(() => _erro = textoDaFalha(erro)));

  Future<void> _excluir() {
    final avisos = ScaffoldMessenger.of(context);
    final fixa = widget.fixa!;
    final nome = fixa.dados.descricao;
    return _fazer(() async {
      await _sessao.nucleo.excluir(.contaFixa, fixa.id);
      avisarExcluido(
        avisos,
        _sessao,
        nome.isEmpty ? 'Conta fixa excluída.' : 'Conta fixa "$nome" excluída.',
        .contaFixa,
        fixa.id,
      );
    });
  }

  Future<void> _salvar() async {
    final conta = _conta;
    final falta = _centavos == 0
        ? 'Digite o valor.'
        : conta == null
        ? 'Escolha a conta.'
        : _fim != null && _fim!.compareTo(_inicio) < 0
        ? 'O fim precisa ser no dia do começo ou depois dele.'
        : null;
    if (falta != null || conta == null) {
      setState(() => _erro = falta);
      return;
    }
    final dados = DadosDaContaFixa(
      conta: conta,
      categoria: _categoria,
      valor: _entrada ? _centavos : -_centavos,
      descricao: _descricao.text,
      frequencia: _frequencia,
      intervalo: _intervalo,
      dia: _frequencia == .semanal ? null : _dia,
      inicio: _inicio,
      fim: _fim,
    );
    await _fazer(
      () => _sessao.nucleo.salvarContaFixa(_sessao.espaco, widget.fixa, dados),
      antes: () => _podeTirarAsAtrasadas(dados),
    );
  }

  /// Mudar a repeticao, o comeco ou o fim tira da agenda atrasadas desta conta fixa: nada some sem quem usa saber.
  Future<bool> _podeTirarAsAtrasadas(DadosDaContaFixa dados) async {
    final fixa = widget.fixa;
    if (fixa == null) return true;
    final hoje = _sessao.hoje;
    final previstas = await _sessao.nucleo.previstas(
      _sessao.espaco,
      desdeSempre,
      hoje,
      hoje,
    );
    final atrasadas = [
      for (final p in previstas)
        if (p.atrasada &&
            p.fixa.id == fixa.id &&
            saiDaAgenda(p.competencia, fixa.dados, dados))
          p,
    ];
    if (atrasadas.isEmpty || !mounted) return mounted;
    final uma = atrasadas.length == 1;
    final sim = await showDialog<bool>(
      context: context,
      builder: (context) => AlertDialog(
        scrollable: true,
        title: const Text('Mudar a conta fixa?'),
        content: Text(
          uma
              ? 'A atrasada de ${diaCurto(atrasadas.first.data, _sessao.dia)} sai da agenda. '
                    'Se ela ainda é devida, volte e lance antes.'
              : '${atrasadas.length} atrasadas desta conta saem da agenda. '
                    'Se alguma ainda é devida, volte e lance antes.',
          key: const Key('atrasadas_que_saem'),
        ),
        actions: [
          TextButton(
            onPressed: () => Navigator.pop(context, false),
            child: const Text('Voltar'),
          ),
          FilledButton(
            key: const Key('mudar_assim_mesmo'),
            onPressed: () => Navigator.pop(context, true),
            child: const Text('Mudar'),
          ),
        ],
      ),
    );
    // CALADO-OK: dialogo fechado sem escolha = nada muda, e o formulario continua na tela
    return sim ?? false;
  }

  @override
  Object? get digitado => (
    _descricao.text,
    _entrada,
    _centavos,
    _conta,
    _categoria,
    _frequencia,
    _intervalo,
    _dia,
    _inicio,
    _fim,
  );

  @override
  Widget build(BuildContext context) => guardado(_tela(context));

  Widget _tela(BuildContext context) {
    final tema = Theme.of(context);
    final nova = widget.fixa == null;
    final hoje = _sessao.dia;
    final conta = _sessao.conta(_conta);
    final categoria = _sessao.categoria(_categoria);
    final natureza = _entrada
        ? NaturezaDaCategoria.receita
        : NaturezaDaCategoria.despesa;
    return Scaffold(
      appBar: AppBar(
        title: Text(nova ? 'Nova conta fixa' : 'Alterar conta fixa'),
        actions: [
          if (!nova)
            IconButton(
              key: const Key('excluir'),
              tooltip: 'Excluir',
              icon: const Icon(Icons.delete_outline),
              onPressed: ocupado ? null : _excluir,
            ),
        ],
      ),
      body: SafeArea(
        child: Coluna(
          child: ListView(
            padding: const .fromLTRB(20, 8, 20, 24),
            children: [
              SegmentedButton<bool>(
                showSelectedIcon: false,
                segments: const [
                  ButtonSegment(value: false, label: Text('Sai')),
                  ButtonSegment(value: true, label: Text('Entra')),
                ],
                selected: {_entrada},
                onSelectionChanged: (e) => setState(() {
                  _entrada = e.first;
                  if (categoria != null &&
                      categoria.dados.natureza !=
                          (_entrada
                              ? NaturezaDaCategoria.receita
                              : NaturezaDaCategoria.despesa)) {
                    _categoria = null;
                  }
                }),
              ),
              const SizedBox(height: 16),
              TextField(
                key: const Key('descricao'),
                controller: _descricao,
                autofocus: nova && widget.rascunho == null,
                textCapitalization: .sentences,
                maxLength: 200,
                decoration: const InputDecoration(
                  counterText: '',
                  labelText: 'O que é (aluguel, salário, academia)',
                ),
              ),
              const SizedBox(height: 16),
              CampoDeValor(
                key: const Key('valor'),
                centavos: _centavos,
                rotulo: 'Valor de cada vez',
                aoMudar: (centavos) => _centavos = centavos,
              ),
              const SizedBox(height: 8),
              ListTile(
                key: const Key('conta_da_fixa'),
                contentPadding: .zero,
                leading: Marca(
                  cor: conta?.dados.cor,
                  icone: conta?.dados.icone,
                ),
                title: Text(conta?.dados.nome ?? 'Escolha a conta'),
                subtitle: const Text('Conta'),
                onTap: () async {
                  final id = await escolherConta(context, _sessao);
                  if (id != null && mounted) setState(() => _conta = id);
                },
              ),
              ListTile(
                key: const Key('categoria_da_fixa'),
                contentPadding: .zero,
                leading: Marca(
                  cor: categoria?.dados.cor,
                  icone: categoria?.dados.icone,
                ),
                title: Text(categoria?.dados.nome ?? 'Sem categoria'),
                subtitle: const Text('Categoria'),
                onTap: () async {
                  final id = await escolherCategoria(
                    context,
                    _sessao,
                    natureza: natureza,
                  );
                  if (id != null && mounted) setState(() => _categoria = id);
                },
              ),
              const SizedBox(height: 16),
              Text('Repete', style: tema.textTheme.titleSmall),
              const SizedBox(height: 8),
              Wrap(
                spacing: 8,
                children: [
                  for (final (f, nome) in const [
                    (Frequencia.semanal, 'Toda semana'),
                    (Frequencia.mensal, 'Todo mês'),
                    (Frequencia.anual, 'Todo ano'),
                  ])
                    ChoiceChip(
                      key: Key('frequencia_${f.name}'),
                      showCheckmark: false,
                      label: Text(nome),
                      selected: _frequencia == f,
                      onSelected: (_) => setState(() => _frequencia = f),
                    ),
                ],
              ),
              const SizedBox(height: 8),
              Row(
                children: [
                  const Expanded(child: Text('A cada')),
                  IconButton.outlined(
                    key: const Key('intervalo_menos'),
                    tooltip: 'Menos',
                    onPressed: _intervalo > 1
                        ? () => setState(() => _intervalo--)
                        : null,
                    icon: const Icon(Icons.remove),
                  ),
                  SizedBox(
                    width: 40,
                    child: Text(
                      '$_intervalo',
                      key: const Key('intervalo'),
                      textAlign: .center,
                      style: tema.textTheme.titleMedium,
                    ),
                  ),
                  IconButton.outlined(
                    key: const Key('intervalo_mais'),
                    tooltip: 'Mais',
                    onPressed: _intervalo < 12
                        ? () => setState(() => _intervalo++)
                        : null,
                    icon: const Icon(Icons.add),
                  ),
                ],
              ),
              if (_frequencia != .semanal) ...[
                const SizedBox(height: 8),
                DropdownButtonFormField<int?>(
                  key: const Key('dia_da_fixa'),
                  isExpanded: true,
                  initialValue: _dia,
                  decoration: const InputDecoration(labelText: 'No dia'),
                  items: [
                    const DropdownMenuItem(
                      value: null,
                      child: Text('O dia do começo'),
                    ),
                    for (var d = 1; d <= 31; d++)
                      DropdownMenuItem(
                        value: d,
                        child: Text(d > 28 ? 'Dia $d (ou o último)' : 'Dia $d'),
                      ),
                  ],
                  onChanged: (d) => setState(() => _dia = d),
                ),
              ],
              const SizedBox(height: 8),
              ListTile(
                key: const Key('inicio_da_fixa'),
                contentPadding: .zero,
                leading: const Icon(Icons.event_outlined),
                title: Text(diaCurto(_inicio, hoje)),
                subtitle: const Text('Começa em'),
                onTap: () async {
                  final dia = await _escolherDia(_inicio);
                  if (dia != null) setState(() => _inicio = dia);
                },
              ),
              ListTile(
                key: const Key('fim_da_fixa'),
                contentPadding: .zero,
                leading: const Icon(Icons.event_busy_outlined),
                title: Text(_fim == null ? 'Sem fim' : diaCurto(_fim!, hoje)),
                subtitle: const Text('Termina em'),
                trailing: _fim == null
                    ? null
                    : IconButton(
                        tooltip: 'Sem fim',
                        icon: const Icon(Icons.clear),
                        onPressed: () => setState(() => _fim = null),
                      ),
                onTap: () async {
                  final dia = await _escolherDia(_fim);
                  if (dia != null) setState(() => _fim = dia);
                },
              ),
            ],
          ),
        ),
      ),
      bottomNavigationBar: SafeArea(
        child: Coluna(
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
                FilledButton(
                  key: const Key('salvar'),
                  onPressed: ocupado ? null : _salvar,
                  child: const Text('Salvar'),
                ),
              ],
            ),
          ),
        ),
      ),
    );
  }
}
