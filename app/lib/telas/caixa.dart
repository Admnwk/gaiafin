// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../a_vista.dart';
import '../formatos.dart';
import '../janela.dart';
import '../limites.dart';
import '../nucleo.dart';
import '../pecas.dart';
import '../sessao.dart';
import '../tema.dart';
import '../textos.dart';
import '../uma_vez.dart';
import 'desfazer.dart';
import 'escolhas.dart';
import 'importar.dart';

/// Abre a caixa "A confirmar".
Future<void> abrirCaixa(BuildContext context, Sessao sessao) => Navigator.of(
  context,
).push<void>(MaterialPageRoute(builder: (_) => TelaCaixa(sessao: sessao)));

/// A caixa "A confirmar": as linhas importadas esperando quem usa. Deslizar para a direita confirma com a categoria
/// sugerida; para a esquerda, descarta. Tocar abre o ajuste. A linha que parece ja' lancada pede Casar ou Novo; a
/// que parece transferencia (uma ja' feita, ou o outro lado no extrato de outra conta) pede Casar/Juntar ou Novo; o
/// aviso do banco cujo gasto tambem esta' no extrato pede E' o mesmo ou Novo.
class TelaCaixa extends StatefulWidget {
  const TelaCaixa({super.key, required this.sessao});

  final Sessao sessao;

  @override
  State<TelaCaixa> createState() => _EstadoDaCaixa();
}

class _EstadoDaCaixa extends State<TelaCaixa> with UmaDeCadaVez {
  List<ItemDaCaixa>? _itens;
  Object? _erro;
  int _pedido = 0;
  int _versao = -1;

  Sessao get _sessao => widget.sessao;

  @override
  void initState() {
    super.initState();
    _sessao.addListener(_aoMudarASessao);
    _sessao.janela.receber(this, _receber);
    _aoMudarASessao();
  }

  @override
  void dispose() {
    _sessao.removeListener(_aoMudarASessao);
    _sessao.janela.largar(this);
    super.dispose();
  }

  /// O extrato solto na janela com a caixa na frente abre a importacao por cima dela.
  RespostaAoSolto _receber(String caminho) {
    if (ModalRoute.of(context)?.isCurrent != true) return .outraTela;
    if (ocupado) return .ocupada;
    unawaited(abrirImportar(context, _sessao, daCaixa: true, solto: caminho));
    return .aceitou;
  }

  void _aoMudarASessao() {
    if (_sessao.fase != .aberta || _sessao.versao == _versao) return;
    _versao = _sessao.versao;
    _ler();
  }

  Future<void> _ler() async {
    final pedido = ++_pedido;
    try {
      final itens = await _sessao.nucleo.caixa(_sessao.espaco);
      if (!mounted || pedido != _pedido) return;
      setState(() {
        _itens = itens;
        _erro = null;
      });
    } on Object catch (erro) {
      if (!mounted || pedido != _pedido) return;
      setState(() => _erro = erro);
    }
  }

  void _tirar(ItemDaCaixa item) =>
      setState(() => _itens = _itens?.where((i) => i.id != item.id).toList());

  Future<void> _gravar(
    ItemDaCaixa item,
    Future<void> Function() acao,
    String aviso, {
    Future<void> Function()? desfazer,
  }) {
    final avisos = ScaffoldMessenger.of(context);
    return umaVezPor(
      item.id,
      () async {
        _tirar(item);
        await acao();
        await _sessao.depoisDeGravar();
        if (desfazer != null) {
          avisarComDesfazer(avisos, _sessao, aviso, desfazer);
          return;
        }
        avisos
          ..hideCurrentSnackBar()
          ..showSnackBar(SnackBar(content: Text(aviso)));
      },
      aoFalhar: (erro) {
        mostrarFalha(context, erro);
        _ler();
      },
    );
  }

  Future<void> _confirmar(ItemDaCaixa item) => _gravar(
    item,
    () => _sessao.nucleo.confirmarItem(
      item.id,
      AjusteDoItem(categoria: item.categoria),
    ),
    'Lançado.',
  );

  Future<void> _descartar(ItemDaCaixa item) => _gravar(
    item,
    () => _sessao.nucleo.descartarItem(item.id),
    'Descartado. Não volta nas próximas importações.',
    // uma vez: SnackBarAction, um toque so'. A linha sem conta nao tem para onde voltar
    desfazer: _semConta(_sessao, item)
        ? null
        : () => _sessao.nucleo.desfazerDescarte(item.id),
  );

  Future<void> _casar(ItemDaCaixa item) async {
    var candidato = item.candidatos.first;
    if (item.candidatos.length > 1) {
      final hoje = _sessao.dia;
      final i = await escolherOpcao(context, 'Qual já foi lançado?', [
        for (final m in item.candidatos)
          '${m.descricao} · ${diaCurto(m.data, hoje)} · ${_valor(m.valor)}',
      ]);
      if (i == null || !mounted) return;
      candidato = item.candidatos[i];
    }
    await _gravar(
      item,
      () => _sessao.nucleo.casarItem(item.id, candidato.id),
      'Juntado com o que já estava lançado.',
    );
  }

  Future<void> _juntarAoExtrato(ItemDaCaixa item) async {
    var linha = item.noExtrato.first;
    if (item.noExtrato.length > 1) {
      final hoje = _sessao.dia;
      final i = await escolherOpcao(context, 'Qual linha do extrato?', [
        for (final l in item.noExtrato)
          '${l.descricao} · ${diaCurto(l.data, hoje)} · ${_valor(l.valor)}',
      ]);
      if (i == null || !mounted) return;
      linha = item.noExtrato[i];
    }
    await _gravar(
      item,
      () => _sessao.nucleo.juntarAoExtrato(item.id, linha.id),
      'Ficou só a linha do extrato, para você confirmar.',
    );
  }

  /// O nome da conta para a tela.
  String _nomeDa(String? conta) => _nomeNa(_sessao, conta);

  String _valor(int centavos) =>
      textoDoValor(centavos, oculto: _sessao.preferencias.ocultarValores);

  Future<void> _casarTransferencia(ItemDaCaixa item) async {
    var feita = item.transferencias.first;
    if (item.transferencias.length > 1) {
      final hoje = _sessao.dia;
      final i = await escolherOpcao(context, 'Qual transferência?', [
        for (final t in item.transferencias)
          '${_nomeDa(t.conta)} → ${_nomeDa(t.destino)} · '
              '${diaCurto(t.data, hoje)} · ${_valor(t.valor)}',
      ]);
      if (i == null || !mounted) return;
      feita = item.transferencias[i];
    }
    await _gravar(
      item,
      () => _sessao.nucleo.casarTransferencia(item.id, feita.id),
      'Juntado com a transferência que já estava lançada.',
    );
  }

  Future<void> _parear(ItemDaCaixa item) async {
    var par = item.pares.first;
    if (item.pares.length > 1) {
      final hoje = _sessao.dia;
      final i = await escolherOpcao(context, 'Qual é o outro lado?', [
        for (final p in item.pares)
          '${p.descricao} · ${_nomeDa(p.conta)} · ${diaCurto(p.data, hoje)}',
      ]);
      if (i == null || !mounted) return;
      par = item.pares[i];
    }
    final outro = (_itens ?? const <ItemDaCaixa>[])
        .where((i) => i.id == par.id)
        .firstOrNull;
    if (outro != null) _tirar(outro);
    await _gravar(
      item,
      () => _sessao.nucleo.parearItens(item.id, par.id),
      'Virou uma transferência entre ${_nomeDa(item.conta)} e ${_nomeDa(par.conta)}.',
    );
  }

  Future<void> _confirmarSemDuvida(
    List<ItemDaCaixa> itens, {
    required bool ficamComDuvida,
  }) async {
    final sim = await showDialog<bool>(
      context: context,
      builder: (context) => AlertDialog(
        title: Text('Confirmar ${itens.length} lançamentos?'),
        content: Text(
          'Cada um entra com a categoria sugerida (ou sem categoria).'
          '${ficamComDuvida ? ' Os que parecem já lançados ou transferência ficam para você decidir.' : ''}',
        ),
        actions: [
          TextButton(
            onPressed: () => Navigator.pop(context, false),
            child: const Text('Voltar'),
          ),
          FilledButton(
            key: const Key('confirmar_lote_sim'),
            onPressed: () => Navigator.pop(context, true),
            child: const Text('Confirmar'),
          ),
        ],
      ),
    );
    if (sim != true || !mounted) return;
    final avisos = ScaffoldMessenger.of(context);
    await umaVez(
      () async {
        await _sessao.nucleo.confirmarItens([for (final i in itens) i.id]);
        await _sessao.depoisDeGravar();
        avisos.showSnackBar(
          SnackBar(content: Text('${itens.length} lançamentos confirmados.')),
        );
      },
      aoFalhar: (erro) {
        mostrarFalha(context, erro);
        _ler();
      },
    );
  }

  Future<void> _ajustar(ItemDaCaixa item) async {
    await Navigator.of(context).push<void>(
      MaterialPageRoute(
        builder: (_) => TelaAjusteDoItem(sessao: _sessao, item: item),
      ),
    );
  }

  @override
  Widget build(BuildContext context) {
    final itens = _itens;
    final semDuvida = [
      for (final i in itens ?? const <ItemDaCaixa>[])
        if (!_temDuvida(_sessao, i)) i,
    ];
    final linhas = <Widget>[];
    if (_erro != null) {
      linhas.add(_Recado(texto: textoDaFalha(_erro!)));
    } else if (itens == null) {
      linhas.add(
        const Padding(
          padding: .all(32),
          child: Center(child: CircularProgressIndicator()),
        ),
      );
    } else if (itens.isEmpty) {
      linhas.add(
        const _Recado(
          texto: 'Nada a confirmar.\nImporte um extrato do banco e as linhas novas aparecem aqui.',
        ),
      );
    } else {
      if (semDuvida.length > 1) {
        linhas.add(
          Padding(
            padding: const .fromLTRB(16, 8, 16, 8),
            child: FilledButton.tonalIcon(
              key: const Key('confirmar_lote'),
              onPressed: ocupado
                  ? null
                  : () => _confirmarSemDuvida(
                      semDuvida,
                      ficamComDuvida: semDuvida.length < itens.length,
                    ),
              icon: const Icon(Icons.done_all),
              label: Text('Confirmar os ${semDuvida.length} sem dúvida'),
            ),
          ),
        );
      }
      for (final item in itens) {
        linhas.add(
          // com o lote em curso a linha so' se olha (e a lista rola): decidir uma que esta' sendo confirmada falharia
          AbsorbPointer(
            key: ValueKey(item.id),
            absorbing: ocupado,
            child: ExcludeFocus(
              excluding: ocupado,
              child: _LinhaDaCaixa(
                sessao: _sessao,
                item: item,
                aoConfirmar: () => _confirmar(item),
                aoDescartar: () => _descartar(item),
                aoCasar: () => _casar(item),
                aoJuntarAoExtrato: () => _juntarAoExtrato(item),
                aoCasarTransferencia: () => _casarTransferencia(item),
                aoParear: () => _parear(item),
                aoAjustar: () => _ajustar(item),
              ),
            ),
          ),
        );
      }
    }
    return Scaffold(
      appBar: AppBar(
        title: const Text('A confirmar'),
        actions: [
          IconButton(
            key: const Key('importar_da_caixa'),
            tooltip: 'Importar extrato',
            icon: const Icon(Icons.upload_file),
            onPressed: ocupado
                ? null
                : () => abrirImportar(context, _sessao, daCaixa: true),
          ),
        ],
      ),
      body: SafeArea(
        child: Coluna(
          largura: 720,
          child: ListView(
            key: const Key('tela_caixa'),
            padding: const .only(bottom: 24),
            children: linhas,
          ),
        ),
      ),
    );
  }
}

/// O nome da conta para a tela; a que nao esta' mais na sessao aparece como excluida.
String _nomeNa(Sessao sessao, String? conta) {
  final achada = conta == null ? null : sessao.conta(conta);
  return achada?.dados.nome ?? 'Conta excluída';
}

/// A linha ficou sem conta (excluida antes de a linha ser decidida): nao ha' onde lancar, so' descartar.
bool _semConta(Sessao sessao, ItemDaCaixa item) =>
    sessao.conta(item.conta) == null;

/// A linha pede decisao: parece ja' lancada, parece transferencia, veio antes com outro valor ou ficou sem conta. Ela
/// fica fora do lote, que senao seria recusado inteiro.
bool _temDuvida(Sessao sessao, ItemDaCaixa item) =>
    _semConta(sessao, item) ||
    item.candidatos.isNotEmpty ||
    item.noExtrato.isNotEmpty ||
    item.outroValor != null ||
    item.transferencias.isNotEmpty ||
    item.pares.isNotEmpty;

class _Recado extends StatelessWidget {
  const _Recado({required this.texto});

  final String texto;

  @override
  Widget build(BuildContext context) {
    final tema = Theme.of(context);
    return Padding(
      padding: const .symmetric(horizontal: 32, vertical: 48),
      child: Text(
        texto,
        key: const Key('recado_da_caixa'),
        textAlign: .center,
        style: tema.textTheme.bodyLarge?.copyWith(
          color: tema.colorScheme.onSurfaceVariant,
        ),
      ),
    );
  }
}

/// Uma duvida da linha: o texto e, quando ha', o botao que a resolve.
class _Pergunta {
  const _Pergunta({
    required this.chave,
    required this.texto,
    this.acao,
    this.aoResolver,
  });

  final String chave;
  final String texto;
  final String? acao;
  final VoidCallback? aoResolver;
}

class _LinhaDaCaixa extends StatelessWidget {
  const _LinhaDaCaixa({
    required this.sessao,
    required this.item,
    required this.aoConfirmar,
    required this.aoDescartar,
    required this.aoCasar,
    required this.aoJuntarAoExtrato,
    required this.aoCasarTransferencia,
    required this.aoParear,
    required this.aoAjustar,
  });

  final Sessao sessao;
  final ItemDaCaixa item;
  final VoidCallback aoConfirmar;
  final VoidCallback aoDescartar;
  final VoidCallback aoCasar;
  final VoidCallback aoJuntarAoExtrato;
  final VoidCallback aoCasarTransferencia;
  final VoidCallback aoParear;
  final VoidCallback aoAjustar;

  String _nomeDa(String? conta) => _nomeNa(sessao, conta);

  /// Uma pergunta da linha com o botao que resolve; a ultima leva tambem o Novo (lancar como veio).
  Widget _pergunta(ThemeData tema, _Pergunta pergunta, {required bool ultima}) {
    final acao = pergunta.acao;
    return Padding(
      padding: const .fromLTRB(72, 0, 16, 8),
      child: Row(
        children: [
          Expanded(
            child: Text(pergunta.texto, style: tema.textTheme.bodySmall),
          ),
          if (acao != null)
            TextButton(
              key: Key('${pergunta.chave}_${item.id}'),
              onPressed: pergunta.aoResolver,
              child: Text(acao),
            ),
          if (ultima)
            TextButton(
              key: Key('novo_${item.id}'),
              onPressed: aoConfirmar,
              child: const Text('Novo'),
            ),
        ],
      ),
    );
  }

  List<_Pergunta> _perguntas() {
    String dia(String data) => diaCurto(data, sessao.dia);
    String eMais(int quantos) => quantos > 1 ? ' (e mais ${quantos - 1})' : '';
    if (_semConta(sessao, item)) {
      return [
        _Pergunta(
          chave: 'sem_conta',
          texto: 'A conta desta linha foi excluída: não há onde lançar.',
          acao: 'Descartar',
          aoResolver: aoDescartar,
        ),
      ];
    }
    return [
      if (item.outroValor case final antes?)
        _Pergunta(
          chave: 'outro_valor',
          texto:
              'O banco já tinha mandado uma linha com este código, de ${textoDoValor(antes.valor, oculto: sessao.preferencias.ocultarValores)} em ${dia(antes.data)}. '
              'Se for a mesma compra, descarte esta${antes.valor == item.valor ? '' : ' e corrija o valor da outra'}.',
        ),
      if (item.candidatos.firstOrNull case final candidato?)
        _Pergunta(
          chave: 'casar',
          texto:
              'Já lançado? "${candidato.descricao}" em ${dia(candidato.data)}'
              '${eMais(item.candidatos.length)}',
          acao: 'Casar',
          aoResolver: aoCasar,
        ),
      if (item.noExtrato.firstOrNull case final linha?)
        _Pergunta(
          chave: 'juntar_ao_extrato',
          texto:
              'O mesmo gasto que "${linha.descricao}" do extrato, em ${dia(linha.data)}?'
              '${eMais(item.noExtrato.length)}',
          acao: 'É o mesmo',
          aoResolver: aoJuntarAoExtrato,
        ),
      if (item.transferencias.firstOrNull case final transferencia?)
        _Pergunta(
          chave: 'casar_transferencia',
          texto:
              'É a transferência ${_nomeDa(transferencia.conta)} → '
              '${_nomeDa(transferencia.destino)} de ${dia(transferencia.data)}?'
              '${eMais(item.transferencias.length)}',
          acao: 'Casar',
          aoResolver: aoCasarTransferencia,
        ),
      if (item.pares.firstOrNull case final par?)
        _Pergunta(
          chave: 'parear',
          texto:
              'Transferência? "${par.descricao}" em ${_nomeDa(par.conta)}, '
              '${dia(par.data)}${eMais(item.pares.length)}',
          acao: 'Juntar',
          aoResolver: aoParear,
        ),
    ];
  }

  @override
  Widget build(BuildContext context) {
    final tema = Theme.of(context);
    final aparencia = Aparencia.de(context);
    final categoria = sessao.categoria(item.categoria);
    final conta = sessao.conta(item.conta);
    final duvida = _temDuvida(sessao, item);
    final semConta = _semConta(sessao, item);
    final perguntas = _perguntas();
    final linha = ListTile(
      leading: Marca(
        cor: categoria?.dados.cor,
        icone: categoria?.dados.icone ?? 'ponto',
      ),
      title: Text(item.descricao, maxLines: 2, overflow: .ellipsis),
      subtitle: Text(
        '${conta?.dados.nome ?? 'Conta excluída'} · ${diaCurto(item.data, sessao.dia)} · '
        '${categoria?.dados.nome ?? 'Sem categoria'}',
      ),
      trailing: Valor(
        naLinha: true,
        item.valor,
        oculto: sessao.preferencias.ocultarValores,
        comCor: true,
      ),
      onTap: aoAjustar,
    );
    final corpo = Column(
      crossAxisAlignment: .stretch,
      children: [
        linha,
        for (final (i, pergunta) in perguntas.indexed)
          _pergunta(
            tema,
            pergunta,
            // sem conta, lancar como veio seria recusado
            ultima: !semConta && i == perguntas.length - 1,
          ),
      ],
    );
    return Dismissible(
      key: ValueKey('deslizar_${item.id}'),
      // a linha que parece ja' lancada ou transferencia nao confirma no deslize: pede a decisao
      direction: duvida ? .endToStart : .horizontal,
      background: Container(
        color: aparencia.entrada.withValues(alpha: 0.2),
        alignment: .centerLeft,
        padding: const .only(left: 24),
        child: Icon(Icons.check, color: aparencia.entrada),
      ),
      secondaryBackground: Container(
        color: tema.colorScheme.errorContainer,
        alignment: .centerRight,
        padding: const .only(right: 24),
        child: Icon(
          Icons.delete_outline,
          color: tema.colorScheme.onErrorContainer,
        ),
      ),
      onDismissed: (sentido) =>
          sentido == .startToEnd ? aoConfirmar() : aoDescartar(),
      child: corpo,
    );
  }
}

/// Ajustar uma linha da caixa antes de confirmar: categoria, valor, dia, descricao e, no cartao, a fatura. Ou dizer
/// que a linha e' transferencia com outra conta (o pagamento da fatura, a TED para a reserva): ai' o valor e' o da
/// linha e nao ha' categoria.
class TelaAjusteDoItem extends StatefulWidget {
  const TelaAjusteDoItem({super.key, required this.sessao, required this.item});

  final Sessao sessao;
  final ItemDaCaixa item;

  @override
  State<TelaAjusteDoItem> createState() => _EstadoDoAjuste();
}

class _EstadoDoAjuste extends State<TelaAjusteDoItem>
    with UmaDeCadaVez, NaoPerdeODigitado {
  late final _descricao = TextEditingController(text: widget.item.descricao);
  late String? _categoria = widget.item.categoria;
  late int _centavos = widget.item.valor.abs();
  late String _data = widget.item.data;
  String? _fatura;
  String? _outraConta;
  String? _erro;

  Sessao get _sessao => widget.sessao;
  ItemDaCaixa get _item => widget.item;
  bool get _noCartao =>
      _sessao.conta(_item.conta)?.dados.tipo == TipoDeConta.cartao;

  @override
  void dispose() {
    _descricao.dispose();
    super.dispose();
  }

  Future<void> _transferir(String outra) => umaVez(() async {
    setState(() => _erro = null);
    final descricao = _descricao.text.trim();
    await _sessao.nucleo.transferirItem(
      _item.id,
      outra,
      data: _data == _item.data ? null : _data,
      descricao: descricao == _item.descricao ? null : descricao,
    );
    await _sessao.depoisDeGravar();
    sair();
  }, aoFalhar: (erro) => setState(() => _erro = textoDaFalha(erro)));

  Future<void> _gravar() {
    final outra = _outraConta;
    return outra == null ? _confirmar() : _transferir(outra);
  }

  Future<void> _confirmar() => umaVez(() async {
    setState(() => _erro = null);
    final valor = _item.valor < 0 ? -_centavos : _centavos;
    final descricao = _descricao.text.trim();
    await _sessao.nucleo.confirmarItem(
      _item.id,
      AjusteDoItem(
        categoria: _categoria,
        valor: valor == _item.valor ? null : valor,
        data: _data == _item.data ? null : _data,
        descricao: descricao == _item.descricao ? null : descricao,
        fatura: _fatura,
      ),
    );
    _gravado = true;
    await _sessao.depoisDeGravar();
    final categoria = _categoria;
    if (categoria != null && categoria != _item.categoria && mounted) {
      // a oferta e' depois de gravar: recusar ou falhar nao desfaz o lancamento
      await _oferecerRegra(categoria);
    }
    sair();
  }, aoFalhar: (erro) => setState(() => _erro = textoDaFalha(erro)));

  /// O item ja' virou lancamento: com a oferta da regra aberta nao ha' mais o que perder.
  bool _gravado = false;

  @override
  bool get mudou => !_gravado && super.mudou;

  Future<void> _oferecerRegra(String categoria) async {
    final regra = await showDialog<String>(
      context: context,
      builder: (_) => _OfertaDeRegra(
        descricao: _item.descricao,
        categoria: _sessao.categoria(categoria)?.dados.nome ?? 'esta categoria',
      ),
    );
    if (regra == null || !mounted) return;
    try {
      // uma vez: _EstadoDoAjuste._confirmar (a oferta roda dentro dele)
      await _sessao.nucleo.salvarRegra(_sessao.espaco, null, regra, categoria);
    } on Object catch (erro) {
      if (mounted) mostrarFalha(context, erro);
    }
  }

  Future<void> _escolherFatura() async {
    final dia = deIso(_data);
    final meses = [
      for (var i = 0; i < 4; i++) mesIso(DateTime(dia.year, dia.month + i)),
    ];
    final i = await escolherOpcao(context, 'Fatura', [
      'A da data da compra',
      for (final m in meses) mesDaFatura(m),
    ]);
    if (i == null || !mounted) return;
    setState(() => _fatura = i == 0 ? null : meses[i - 1]);
  }

  @override
  Object? get digitado =>
      (_descricao.text, _categoria, _centavos, _data, _fatura, _outraConta);

  @override
  Widget build(BuildContext context) => guardado(_tela(context));

  Widget _tela(BuildContext context) {
    final tema = Theme.of(context);
    final hoje = _sessao.dia;
    final categoria = _sessao.categoria(_categoria);
    final outra = _outraConta;
    final saida = _item.valor < 0;
    return Scaffold(
      appBar: AppBar(title: const Text('Conferir antes de lançar')),
      body: SafeArea(
        child: Coluna(
          child: ListView(
            key: const Key('tela_ajuste'),
            padding: const .fromLTRB(20, 8, 20, 24),
            children: [
              Text(
                outra != null
                    ? 'Transferência'
                    : saida
                    ? 'Saída'
                    : 'Entrada',
                style: tema.textTheme.labelLarge,
              ),
              const SizedBox(height: 12),
              if (outra == null)
                CampoDeValor(
                  key: const Key('valor'),
                  centavos: _centavos,
                  rotulo: 'Valor',
                  aoMudar: (c) => _centavos = c,
                )
              else
                ListTile(
                  key: const Key('valor_da_linha'),
                  contentPadding: .zero,
                  title: Valor(
                    _item.valor.abs(),
                    oculto: _sessao.preferencias.ocultarValores,
                  ),
                  subtitle: const Text('Valor (o do extrato)'),
                ),
              const SizedBox(height: 12),
              TextField(
                key: const Key('descricao'),
                controller: _descricao,
                maxLength: descricaoMaxima,
                decoration: const InputDecoration(
                  labelText: 'Descrição',
                  counterText: '',
                ),
              ),
              ListTile(
                key: const Key('transferencia'),
                contentPadding: .zero,
                leading: const Icon(Icons.swap_horiz),
                title: Text(
                  outra == null
                      ? 'É transferência entre contas?'
                      : saida
                      ? 'Para ${_sessao.conta(outra)?.dados.nome ?? 'Conta excluída'}'
                      : 'De ${_sessao.conta(outra)?.dados.nome ?? 'Conta excluída'}',
                ),
                subtitle: Text(
                  outra == null
                      ? 'Pagamento da fatura, guardar na reserva'
                      : 'Transferência, sem categoria',
                ),
                trailing: outra == null
                    ? null
                    : IconButton(
                        key: const Key('nao_e_transferencia'),
                        tooltip: 'Não é transferência',
                        icon: const Icon(Icons.close),
                        onPressed: () => setState(() => _outraConta = null),
                      ),
                onTap: () async {
                  final id = await escolherConta(
                    context,
                    _sessao,
                    titulo: saida ? 'Para qual conta?' : 'De qual conta?',
                    menos: _item.conta,
                  );
                  if (id != null && mounted) setState(() => _outraConta = id);
                },
              ),
              if (outra == null)
                ListTile(
                  key: const Key('categoria'),
                  contentPadding: .zero,
                  leading: Marca(
                    cor: categoria?.dados.cor,
                    icone: categoria?.dados.icone ?? 'ponto',
                  ),
                  title: Text(categoria?.dados.nome ?? 'Sem categoria'),
                  subtitle: Text(
                    _item.categoria != null && _categoria == _item.categoria
                        ? 'Sugerida pelas suas regras'
                        : 'Categoria',
                  ),
                  trailing: _categoria == null
                      ? null
                      : IconButton(
                          key: const Key('sem_categoria'),
                          tooltip: 'Sem categoria',
                          icon: const Icon(Icons.close),
                          onPressed: () => setState(() => _categoria = null),
                        ),
                  onTap: () async {
                    final id = await escolherCategoria(
                      context,
                      _sessao,
                      natureza: _item.valor < 0
                          ? NaturezaDaCategoria.despesa
                          : NaturezaDaCategoria.receita,
                    );
                    if (id != null && mounted) setState(() => _categoria = id);
                  },
                ),
              ListTile(
                key: const Key('dia'),
                contentPadding: .zero,
                leading: const Icon(Icons.event),
                title: Text(diaDaLista(_data, hoje)),
                subtitle: const Text('Dia'),
                onTap: () async {
                  final dia = await escolherData(
                    context,
                    inicial: deIso(_data),
                    primeiro: DateTime(hoje.year - 5),
                    ultimo: DateTime(hoje.year + 1, 12, 31),
                  );
                  if (dia != null && mounted) {
                    setState(() => _data = paraIso(dia));
                  }
                },
              ),
              if (_noCartao && outra == null)
                ListTile(
                  key: const Key('fatura'),
                  contentPadding: .zero,
                  leading: const Icon(Icons.credit_card),
                  title: Text(
                    _fatura == null
                        ? 'A da data da compra'
                        : mesDaFatura(_fatura!),
                  ),
                  subtitle: const Text('Fatura'),
                  onTap: _escolherFatura,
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
                  key: const Key('confirmar'),
                  onPressed: ocupado ? null : _gravar,
                  child: Text(outra == null ? 'Lançar' : 'Transferir'),
                ),
              ],
            ),
          ),
        ),
      ),
    );
  }
}

/// Quantas letras, no maximo, o nucleo aceita no texto de uma regra.
const int letrasDaRegra = nomeMaximo;

/// O comeco da [descricao] que cabe numa regra, cortado entre palavras: a do extrato costuma passar do limite, e a regra
/// inteira era recusada.
String textoParaARegra(String descricao) {
  final letras = descricao.trim().runes;
  if (letras.length <= letrasDaRegra) return descricao.trim();
  // uma letra a mais: se ela for o espaco, a ultima palavra coube inteira
  final corte = String.fromCharCodes(letras.take(letrasDaRegra + 1));
  final espaco = corte.lastIndexOf(' ');
  return espaco > 0
      ? corte.substring(0, espaco).trimRight()
      : String.fromCharCodes(letras.take(letrasDaRegra));
}

/// "Sempre que a descricao tiver ..." depois de trocar a categoria sugerida. Devolve o texto, ou `null`.
class _OfertaDeRegra extends StatefulWidget {
  const _OfertaDeRegra({required this.descricao, required this.categoria});

  final String descricao;
  final String categoria;

  @override
  State<_OfertaDeRegra> createState() => _EstadoDaOferta();
}

class _EstadoDaOferta extends State<_OfertaDeRegra> {
  late final _texto = TextEditingController(
    text: textoParaARegra(widget.descricao),
  );

  @override
  void dispose() {
    _texto.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    return AlertDialog(
      key: const Key('oferta_de_regra'),
      title: Text('Usar ${widget.categoria} sempre?'),
      content: Column(
        mainAxisSize: .min,
        crossAxisAlignment: .stretch,
        children: [
          const Text(
            'Nas próximas importações, a linha cuja descrição tiver este texto já vem com esta categoria. '
            'Deixe só a parte que se repete.',
          ),
          const SizedBox(height: 12),
          TextField(
            key: const Key('texto_da_regra'),
            controller: _texto,
            autofocus: true,
            maxLength: letrasDaRegra,
            decoration: const InputDecoration(
              labelText: 'Quando tiver',
              counterText: '',
            ),
            onChanged: (_) => setState(() {}),
          ),
        ],
      ),
      actions: [
        TextButton(
          key: const Key('regra_nao'),
          onPressed: () => Navigator.pop(context),
          child: const Text('Agora não'),
        ),
        FilledButton(
          key: const Key('regra_sim'),
          onPressed: _texto.text.trim().isEmpty
              ? null
              : () => Navigator.pop(context, _texto.text),
          child: const Text('Criar a regra'),
        ),
      ],
    );
  }
}

/// O cartao do Inicio que aparece quando ha' linhas importadas esperando: quantas e o caminho para a caixa.
class CaixaNoInicio extends StatefulWidget {
  const CaixaNoInicio({super.key, required this.sessao, this.margem});

  final Sessao sessao;

  /// O espaco em volta, so' quando o cartao aparece.
  final EdgeInsetsGeometry? margem;

  @override
  State<CaixaNoInicio> createState() => _EstadoDaCaixaNoInicio();
}

class _EstadoDaCaixaNoInicio extends State<CaixaNoInicio> with LeAVista {
  int _quantos = 0;

  /// A contagem falhou: o cartao aparece assim mesmo e leva a' caixa, que mostra o erro.
  bool _falhou = false;
  int _pedido = 0;
  int _versao = -1;

  Sessao get _sessao => widget.sessao;

  @override
  void initState() {
    super.initState();
    _sessao.addListener(lerSeMudou);
  }

  @override
  void dispose() {
    _sessao.removeListener(lerSeMudou);
    super.dispose();
  }

  @override
  void lerSeMudou() {
    if (!aVista || _sessao.fase != .aberta || _sessao.versao == _versao) return;
    _versao = _sessao.versao;
    _ler();
  }

  Future<void> _ler() async {
    final pedido = ++_pedido;
    try {
      final quantos = await _sessao.nucleo.itensNaCaixa(_sessao.espaco);
      if (mounted && pedido == _pedido) {
        setState(() {
          _quantos = quantos;
          _falhou = false;
        });
      }
    } on Object catch (erro, pilha) {
      relatarSeNaoFalha(erro, pilha);
      if (mounted && pedido == _pedido) setState(() => _falhou = true);
    }
  }

  @override
  Widget build(BuildContext context) {
    if (_quantos == 0 && !_falhou) return const SizedBox.shrink();
    final tema = Theme.of(context);
    final cartao = Card(
      key: const Key('caixa_no_inicio'),
      color: tema.colorScheme.primaryContainer,
      margin: .zero,
      child: ListTile(
        leading: Icon(
          Icons.inbox_outlined,
          color: tema.colorScheme.onPrimaryContainer,
        ),
        title: Text(
          _falhou
              ? 'Não deu para contar o que espera confirmação'
              : '$_quantos ${_quantos == 1 ? 'linha' : 'linhas'} a confirmar',
          style: TextStyle(color: tema.colorScheme.onPrimaryContainer),
        ),
        subtitle: Text(
          _falhou
              ? 'Toque para abrir "A confirmar".'
              : 'Do extrato e dos avisos do banco. Confira antes de lançar.',
          style: TextStyle(color: tema.colorScheme.onPrimaryContainer),
        ),
        trailing: Icon(
          Icons.chevron_right,
          color: tema.colorScheme.onPrimaryContainer,
        ),
        onTap: () => abrirCaixa(context, _sessao),
      ),
    );
    final margem = widget.margem;
    return margem == null ? cartao : Padding(padding: margem, child: cartao);
  }
}
