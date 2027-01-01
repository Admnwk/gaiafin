// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

import 'package:material_ui/material_ui.dart';

import '../a_vista.dart';
import '../formatos.dart';
import '../nucleo.dart';
import '../pecas.dart';
import '../sessao.dart';
import '../tema.dart';
import '../textos.dart';
import '../uma_vez.dart';
import 'cartao.dart';
import 'desfazer.dart';
import 'fixas.dart';
import 'lancar.dart';

/// O que esta' marcado para um dia: uma conta fixa prevista, uma fatura que vence ou um lancamento ja' feito com
/// data depois de hoje (parcela fora do cartao, conta marcada).
class ItemDaAgenda {
  const ItemDaAgenda.prevista(Prevista this.prevista)
    : fatura = null,
      cartao = null,
      lancamento = null;

  const ItemDaAgenda.fatura(Fatura this.fatura, Conta this.cartao)
    : prevista = null,
      lancamento = null;

  const ItemDaAgenda.lancamento(Movimento this.lancamento)
    : prevista = null,
      fatura = null,
      cartao = null;

  final Prevista? prevista;
  final Fatura? fatura;
  final Conta? cartao;
  final Movimento? lancamento;

  /// O dinheiro muda de conta: nao e' entrada nem saida.
  // CALADO-OK: a prevista e a fatura nao sao lancamento, e aparecem como entrada ou saida
  bool get transferencia => lancamento?.transferencia ?? false;

  String get data => prevista?.data ?? lancamento?.data ?? fatura!.vencimento;

  /// Em centavos, com sinal: a fatura e' sempre saida.
  int get valor =>
      prevista?.fixa.dados.valor ?? lancamento?.valor ?? -fatura!.restante;

  String get titulo {
    final p = prevista;
    if (p != null) {
      return p.fixa.dados.descricao.isEmpty
          ? 'Conta fixa'
          : p.fixa.dados.descricao;
    }
    final l = lancamento;
    if (l != null) {
      final parcela = l.parcela != null && l.parcelas != null
          ? ' (${l.parcela}/${l.parcelas})'
          : '';
      final semDescricao = l.transferencia ? 'Transferência' : 'Lançamento';
      return '${l.descricao.isEmpty ? semDescricao : l.descricao}$parcela';
    }
    return 'Fatura ${cartao!.dados.nome}';
  }
}

/// O primeiro dia que o nucleo aceita: pedir as previstas desde ele traz todas as atrasadas.
const desdeSempre = '1900-01-01';

/// Le, para o mes, as previstas (com as atrasadas, quando o mes e' o de hoje) e as faturas que vencem nele.
/// Os lancamentos futuros vem do nucleo `porPagina` de cada vez, ate' o fim.
Future<List<ItemDaAgenda>> lerAgenda(
  Sessao sessao,
  DateTime primeiroDia,
  DateTime ultimoDia, {
  int porPagina = 200,
}) async {
  final hoje = sessao.dia;
  // o espaco se le antes do primeiro await: o bloqueio no meio da leitura zera o da sessao, e a chamada seguinte
  // recebe `sessao.fechada` do nucleo (Falha), em vez de um erro de nulo
  final espaco = sessao.espaco;
  final mesDeHoje = DateTime(hoje.year, hoje.month);
  // no mes de hoje, todas as atrasadas aparecem, de qualquer mes: ficam ate' serem lancadas ou puladas
  // (o nucleo nao devolve o que caiu antes do cadastro; resolver a mais nova nao tira as de antes)
  final de = primeiroDia == mesDeHoje ? desdeSempre : paraIso(primeiroDia);
  final previstas = await sessao.nucleo.previstas(
    espaco,
    de,
    paraIso(ultimoDia),
    sessao.hoje,
  );
  final itens = [for (final p in previstas) ItemDaAgenda.prevista(p)];
  // o que ja' foi lancado com data depois de hoje; no cartao isso ja' esta' dentro da fatura
  final amanha = DateTime(hoje.year, hoje.month, hoje.day + 1);
  if (!ultimoDia.isBefore(amanha)) {
    // pagina a pagina ate' o fim: as do cartao (que a agenda pula) nao podem esconder as outras
    Movimento? ultimo;
    while (true) {
      final pagina = await sessao.nucleo.movimentos(
        espaco,
        FiltroDeMovimentos(
          de: paraIso(primeiroDia.isAfter(amanha) ? primeiroDia : amanha),
          ate: paraIso(ultimoDia),
          depoisDaData: ultimo?.data,
          depoisDoId: ultimo?.id,
          limite: porPagina,
        ),
      );
      for (final m in pagina) {
        // a compra no cartao ja' esta' na fatura dele; a transferencia nao esta' em lista nenhuma ate' o dia
        if (!m.transferencia && sessao.conta(m.conta)?.dados.tipo == .cartao) {
          continue;
        }
        itens.add(ItemDaAgenda.lancamento(m));
      }
      if (pagina.length < porPagina) break;
      ultimo = pagina.last;
    }
  }
  // o arquivado tambem: a fatura que ficou por pagar vence do mesmo jeito (e a projecao conta com ela)
  for (final conta in sessao.contas) {
    if (conta.dados.tipo != .cartao ||
        conta.dados.diaFechamento == null ||
        conta.dados.diaVencimento == null) {
      continue;
    }
    final cartao = await sessao.nucleo.cartao(conta.id, sessao.hoje);
    for (final f in cartao.faturas) {
      final vence = deIso(f.vencimento);
      final noMes = !vence.isBefore(primeiroDia) && !vence.isAfter(ultimoDia);
      final vencidaNoMesDeHoje =
          primeiroDia == mesDeHoje && f.situacao == .vencida;
      if (f.restante > 0 && (noMes || vencidaNoMesDeHoje)) {
        itens.add(ItemDaAgenda.fatura(f, conta));
      }
    }
  }
  itens.sort((a, b) => a.data.compareTo(b.data));
  return itens;
}

/// Confirma a prevista: o valor e o dia de verdade, com o valor da conta fixa ja' preenchido.
Future<void> confirmarPrevista(
  BuildContext context,
  Sessao sessao,
  Prevista prevista,
) async {
  final lancou = await showModalBottomSheet<bool>(
    context: context,
    isScrollControlled: true,
    showDragHandle: true,
    builder: (_) => _Confirmar(sessao: sessao, prevista: prevista),
  );
  if (lancou == true && context.mounted) {
    ScaffoldMessenger.of(context)
      ..hideCurrentSnackBar()
      ..showSnackBar(
        SnackBar(
          content: Text(
            '"${prevista.fixa.dados.descricao.isEmpty ? 'Conta fixa' : prevista.fixa.dados.descricao}" lançada.',
          ),
        ),
      );
  }
}

/// Os pulos em curso, por fixa e competencia: o segundo toque no "Pular" nao pula de novo.
final _pulos = Trava();

/// Pula a prevista, com desfazer.
Future<void> pularPrevista(
  BuildContext context,
  Sessao sessao,
  Prevista prevista,
) async {
  final avisos = ScaffoldMessenger.of(context);
  try {
    await _pulos.umaVez(
      '${prevista.fixa.id}/${prevista.competencia}',
      () async {
        final pulo = await sessao.nucleo.pular(
          prevista.fixa.id,
          prevista.competencia,
        );
        await sessao.depoisDeGravar();
        avisarComDesfazer(
          avisos,
          sessao,
          'Pulada desta vez.',
          // uma vez: SnackBarAction, um toque so'
          () => sessao.nucleo.excluir(.pulo, pulo),
        );
      },
    );
  } on Object catch (erro, pilha) {
    relatarSeNaoFalha(erro, pilha);
    if (context.mounted) mostrarFalha(context, erro);
  }
}

/// O futuro do mes: o calendario com o que esta' marcado, o saldo previsto e o que falta confirmar.
class TelaAgenda extends StatefulWidget {
  const TelaAgenda({super.key, required this.sessao});

  final Sessao sessao;

  @override
  State<TelaAgenda> createState() => _EstadoDaAgenda();
}

class _EstadoDaAgenda extends State<TelaAgenda> with LeAVista {
  late DateTime _mes = _mesDeHoje;

  /// O mes de hoje na ultima vez que a sessao avisou: quem estava nele acompanha a virada.
  late DateTime _mesVisto;
  DateTime? _dia;
  List<ItemDaAgenda>? _itens;
  List<DiaProjetado> _projecao = const [];
  int _versaoLida = -1;
  DateTime? _mesLido;

  /// So' a resposta do ultimo pedido entra: duas leituras do mesmo mes voltavam fora de ordem.
  int _pedido = 0;

  /// A leitura do mes falhou: no lugar da roda que nunca para, o erro e o "Tentar de novo".
  Object? _erro;

  Sessao get _sessao => widget.sessao;

  DateTime get _mesDeHoje {
    final hoje = _sessao.dia;
    return DateTime(hoje.year, hoje.month);
  }

  @override
  void initState() {
    super.initState();
    _mesVisto = _mesDeHoje;
    _sessao.addListener(_aoMudar);
  }

  @override
  void dispose() {
    _sessao.removeListener(_aoMudar);
    super.dispose();
  }

  void _aoMudar() {
    final mesDeHoje = _mesDeHoje;
    if (_sessao.fase == .aberta && mesDeHoje != _mesVisto) {
      final acompanha = _mes == _mesVisto;
      _mesVisto = mesDeHoje;
      if (acompanha) {
        setState(() {
          _mes = mesDeHoje;
          _dia = null;
          _itens = null;
          _erro = null;
        });
      }
    }
    if (aVista && _sessao.versao != _versaoLida) {
      _ler();
    } else if (mounted) {
      setState(() {});
    }
  }

  @override
  void lerSeMudou() {
    if (_sessao.versao != _versaoLida) _ler();
  }

  Future<void> _ler() async {
    final pedido = ++_pedido;
    _versaoLida = _sessao.versao;
    final mes = _mes;
    // o ultimo dia sai do mes pedido: depois do primeiro await o _mes ja' pode ser outro
    final ultimoDia = DateTime(mes.year, mes.month + 1, 0);
    try {
      final itens = await lerAgenda(_sessao, mes, ultimoDia);
      final hoje = _sessao.dia;
      final projecao =
          ultimoDia.isBefore(DateTime(hoje.year, hoje.month, hoje.day))
          ? const <DiaProjetado>[]
          : await _sessao.nucleo.projecao(
              _sessao.espaco,
              _sessao.hoje,
              paraIso(ultimoDia),
            );
      if (!mounted || pedido != _pedido) return;
      setState(() {
        _itens = itens;
        _projecao = projecao;
        _mesLido = mes;
        _erro = null;
      });
    } on Object catch (erro) {
      if (!mounted || pedido != _pedido) return;
      setState(() => _erro = erro);
      // com o mes ja' na tela, a falha de reler vira aviso; sem ele, o corpo mostra o erro
      if (_mesLido == mes) mostrarFalha(context, erro);
    }
  }

  void _irPara(int meses) {
    setState(() {
      _mes = DateTime(_mes.year, _mes.month + meses);
      _dia = null;
      _itens = null;
      _erro = null;
    });
    _ler();
  }

  void _deNovo() {
    setState(() => _erro = null);
    _ler();
  }

  Future<void> _abrirFixas() => Navigator.of(
    context,
  ).push<void>(MaterialPageRoute(builder: (_) => TelaFixas(sessao: _sessao)));

  @override
  Widget build(BuildContext context) {
    final tema = Theme.of(context);
    final itens = _mesLido == _mes ? _itens : null;
    final oculto = _sessao.preferencias.ocultarValores;
    final hoje = _sessao.dia;
    final doDia = _dia == null
        ? itens
        : itens?.where((i) => deIso(i.data) == _dia).toList();
    return Coluna(
      largura: 720,
      child: ListView(
        padding: const .only(top: 8, bottom: 96),
        children: [
          Padding(
            padding: const .fromLTRB(8, 0, 12, 0),
            child: Row(
              children: [
                IconButton(
                  key: const Key('mes_anterior'),
                  tooltip: 'Mês anterior',
                  onPressed: () => _irPara(-1),
                  icon: const Icon(Icons.chevron_left),
                ),
                Expanded(
                  child: Text(
                    mesPorExtenso(_mes),
                    key: const Key('mes_da_agenda'),
                    textAlign: .center,
                    style: tema.textTheme.titleLarge,
                  ),
                ),
                IconButton(
                  key: const Key('mes_seguinte'),
                  tooltip: 'Mês seguinte',
                  onPressed: () => _irPara(1),
                  icon: const Icon(Icons.chevron_right),
                ),
              ],
            ),
          ),
          // a projecao e' do mes lido: na troca de mes, a do anterior nao fica sob o titulo do novo
          if (_mesLido == _mes && _projecao.isNotEmpty)
            Padding(
              padding: const .fromLTRB(20, 8, 20, 4),
              child: _SaldoPrevisto(dias: _projecao, oculto: oculto),
            ),
          Padding(
            padding: const .fromLTRB(12, 8, 12, 0),
            child: _Calendario(
              mes: _mes,
              hoje: DateTime(hoje.year, hoje.month, hoje.day),
              escolhido: _dia,
              itens: itens ?? const [],
              aoEscolher: (dia) =>
                  setState(() => _dia = _dia == dia ? null : dia),
            ),
          ),
          Padding(
            padding: const .fromLTRB(20, 16, 12, 4),
            child: Row(
              children: [
                Expanded(
                  child: Text(
                    _dia == null
                        ? 'O que vem no mês'
                        : diaDaLista(paraIso(_dia!), hoje),
                    style: tema.textTheme.titleMedium,
                  ),
                ),
                TextButton.icon(
                  key: const Key('abrir_fixas'),
                  onPressed: _abrirFixas,
                  icon: const Icon(Icons.autorenew),
                  label: const Text('Contas fixas'),
                ),
              ],
            ),
          ),
          if (itens != null && _dia == null && _mes == _mesDeHoje)
            AvisoDeAtrasadas(
              sessao: _sessao,
              atrasadas: atrasadasAntigas(itens, hoje),
            ),
          if (doDia == null && _erro != null)
            Padding(
              padding: const .all(24),
              child: Column(
                children: [
                  Text(
                    textoDaFalha(_erro!),
                    key: const Key('agenda_falhou'),
                    textAlign: .center,
                  ),
                  const SizedBox(height: 8),
                  TextButton(
                    key: const Key('agenda_de_novo'),
                    onPressed: _deNovo,
                    child: const Text('Tentar de novo'),
                  ),
                ],
              ),
            )
          else if (doDia == null)
            const Padding(
              padding: .all(24),
              child: Center(child: CircularProgressIndicator()),
            )
          else if (doDia.isEmpty)
            Padding(
              padding: const .fromLTRB(20, 12, 20, 12),
              child: Text(
                _dia == null
                    ? 'Nada marcado. Contas fixas e faturas de cartão aparecem aqui antes de vencer.'
                    : 'Nada marcado neste dia.',
                key: const Key('agenda_vazia'),
                style: tema.textTheme.bodyMedium?.copyWith(
                  color: tema.colorScheme.onSurfaceVariant,
                ),
              ),
            )
          else
            for (final item in doDia)
              LinhaDaAgenda(sessao: _sessao, item: item, oculto: oculto),
        ],
      ),
    );
  }
}

/// Uma linha do que vem: a prevista com Lancar e Pular, a fatura que abre o cartao, o lancamento que abre para
/// alterar.
class LinhaDaAgenda extends StatelessWidget {
  const LinhaDaAgenda({
    super.key,
    required this.sessao,
    required this.item,
    required this.oculto,
  });

  final Sessao sessao;
  final ItemDaAgenda item;
  final bool oculto;

  @override
  Widget build(BuildContext context) {
    final tema = Theme.of(context);
    final hoje = sessao.dia;
    final prevista = item.prevista;
    final lancamento = item.lancamento;
    final atrasada =
        prevista?.atrasada ??
        (item.fatura?.situacao == SituacaoDaFatura.vencida);
    final categoria = sessao.categoria(
      prevista?.fixa.dados.categoria ?? lancamento?.categoria,
    );
    final entre = item.transferencia
        ? ' · ${sessao.conta(lancamento?.conta)?.dados.nome ?? 'Conta excluída'} → '
              '${sessao.conta(lancamento?.destino)?.dados.nome ?? 'Conta excluída'}'
        : '';
    final quando = '${diaDaLista(item.data, hoje)}$entre';
    // a entrada atrasada nao e' divida: falta so' dizer se caiu (e ela fica fora do saldo previsto ate' la')
    final naoConfirmada = atrasada && prevista != null && item.valor > 0;
    return ListTile(
      key: Key('agenda_${item.titulo}_${item.data}'),
      contentPadding: const .only(left: 20, right: 8),
      leading: item.cartao != null
          ? Marca(
              cor: item.cartao!.dados.cor,
              icone: item.cartao!.dados.icone ?? 'cartao',
            )
          : item.transferencia
          ? const Marca(cor: 'cinza', dado: Icons.swap_horiz)
          : Marca(
              cor: categoria?.dados.cor,
              icone: categoria?.dados.icone ?? 'repetir',
            ),
      title: Text(item.titulo, maxLines: 1, overflow: .ellipsis),
      subtitle: Text(
        naoConfirmada
            ? '$quando · não confirmada'
            : atrasada
            ? '$quando · atrasada'
            : quando,
        style: naoConfirmada
            ? TextStyle(color: tema.colorScheme.onSurfaceVariant)
            : atrasada
            ? TextStyle(color: tema.colorScheme.error)
            : null,
      ),
      trailing: Row(
        mainAxisSize: .min,
        children: [
          Valor(
            item.valor,
            naLinha: true,
            oculto: oculto,
            comCor: !item.transferencia,
          ),
          if (prevista != null)
            PopupMenuButton<int>(
              key: Key('acoes_${item.titulo}_${item.data}'),
              tooltip: 'Mais',
              onSelected: (escolha) => escolha == 0
                  ? confirmarPrevista(context, sessao, prevista)
                  : pularPrevista(context, sessao, prevista),
              itemBuilder: (_) => const [
                PopupMenuItem(value: 0, child: Text('Lançar')),
                PopupMenuItem(value: 1, child: Text('Pular desta vez')),
              ],
            ),
        ],
      ),
      onTap: prevista != null
          ? () => confirmarPrevista(context, sessao, prevista)
          : lancamento != null
          ? () => abrirLancar(context, sessao, movimento: lancamento)
          : () => Navigator.of(context).push<void>(
              MaterialPageRoute(
                builder: (_) => TelaCartao(sessao: sessao, conta: item.cartao!),
              ),
            ),
    );
  }
}

/// O mes em grade de semanas, de domingo a sabado. Cada dia mostra, embaixo do numero, uma seta para baixo no que sai,
/// uma para cima no que entra e um traco na transferencia (a forma diz o que a cor sozinha nao diria a todos); hoje tem
/// contorno e o dia escolhido, fundo.
class _Calendario extends StatelessWidget {
  const _Calendario({
    required this.mes,
    required this.hoje,
    required this.escolhido,
    required this.itens,
    required this.aoEscolher,
  });

  final DateTime mes;
  final DateTime hoje;
  final DateTime? escolhido;
  final List<ItemDaAgenda> itens;
  final ValueChanged<DateTime> aoEscolher;

  @override
  Widget build(BuildContext context) {
    final tema = Theme.of(context);
    final aparencia = Aparencia.de(context);
    final dias = DateTime(mes.year, mes.month + 1, 0).day;
    // DateTime.weekday: segunda = 1 ... domingo = 7; a grade comeca no domingo
    final vazios = DateTime(mes.year, mes.month).weekday % 7;
    final marcas = <int, (bool, bool, bool)>{};
    for (final item in itens) {
      final d = deIso(item.data);
      if (d.year != mes.year || d.month != mes.month) continue;
      final (sai, entra, muda) = marcas[d.day] ?? (false, false, false);
      final transferencia = item.transferencia;
      marcas[d.day] = (
        sai || (!transferencia && item.valor < 0),
        entra || (!transferencia && item.valor > 0),
        muda || transferencia,
      );
    }
    final celulas = <Widget>[
      for (final letra in const ['D', 'S', 'T', 'Q', 'Q', 'S', 'S'])
        Center(
          child: Text(
            letra,
            style: tema.textTheme.labelMedium?.copyWith(
              color: tema.colorScheme.onSurfaceVariant,
            ),
          ),
        ),
      for (var i = 0; i < vazios; i++) const SizedBox.shrink(),
      for (var d = 1; d <= dias; d++)
        _Dia(
          dia: DateTime(mes.year, mes.month, d),
          hoje: hoje,
          escolhido: escolhido,
          // CALADO-OK: dia sem lancamento fica sem ponto de saida
          sai: marcas[d]?.$1 ?? false,
          // CALADO-OK: dia sem lancamento fica sem ponto de entrada
          entra: marcas[d]?.$2 ?? false,
          // CALADO-OK: dia sem transferencia fica sem o ponto dela
          transfere: marcas[d]?.$3 ?? false,
          corDeSaida: aparencia.saida,
          corDeEntrada: aparencia.entrada,
          aoEscolher: aoEscolher,
        ),
    ];
    return GridView.count(
      key: const Key('calendario'),
      crossAxisCount: 7,
      shrinkWrap: true,
      physics: const NeverScrollableScrollPhysics(),
      childAspectRatio: 1,
      children: celulas,
    );
  }
}

class _Dia extends StatelessWidget {
  const _Dia({
    required this.dia,
    required this.hoje,
    required this.escolhido,
    required this.sai,
    required this.entra,
    required this.transfere,
    required this.corDeSaida,
    required this.corDeEntrada,
    required this.aoEscolher,
  });

  final DateTime dia;
  final DateTime hoje;
  final DateTime? escolhido;
  final bool sai;
  final bool entra;
  final bool transfere;
  final Color corDeSaida;
  final Color corDeEntrada;
  final ValueChanged<DateTime> aoEscolher;

  @override
  Widget build(BuildContext context) {
    final tema = Theme.of(context);
    final ehHoje = dia == hoje;
    final ehEscolhido = dia == escolhido;
    Widget marca(String nome, IconData forma, Color cor) => SizedBox(
      width: 10,
      height: 8,
      // a caixa do icone e' maior que o desenho: passa da altura sem empurrar o numero
      child: OverflowBox(
        maxWidth: 16,
        maxHeight: 16,
        child: Icon(
          forma,
          key: Key('${nome}_${dia.day}'),
          size: 16,
          color: cor,
        ),
      ),
    );
    return Semantics(
      button: true,
      selected: ehEscolhido,
      label:
          '${dia.day}${ehHoje ? ', hoje' : ''}${sai ? ', tem saída' : ''}${entra ? ', tem entrada' : ''}${transfere ? ', tem transferência' : ''}',
      child: InkWell(
        key: Key('dia_${dia.day}'),
        customBorder: const CircleBorder(),
        onTap: () => aoEscolher(dia),
        child: Container(
          margin: const .all(3),
          decoration: BoxDecoration(
            shape: .circle,
            color: ehEscolhido ? tema.colorScheme.primaryContainer : null,
            border: ehHoje
                ? Border.all(color: tema.colorScheme.primary, width: 2)
                : null,
          ),
          child: Column(
            mainAxisAlignment: .center,
            children: [
              Text(
                '${dia.day}',
                style: tema.textTheme.bodyMedium?.copyWith(
                  fontWeight: ehHoje ? .w700 : null,
                  color: dia.isBefore(hoje)
                      ? tema.colorScheme.onSurfaceVariant
                      : null,
                ),
              ),
              SizedBox(
                height: 8,
                child: Row(
                  mainAxisAlignment: .center,
                  children: [
                    if (sai) marca('sai', Icons.arrow_drop_down, corDeSaida),
                    if (entra)
                      marca('entra', Icons.arrow_drop_up, corDeEntrada),
                    if (transfere)
                      marca('muda', Icons.remove, tema.colorScheme.outline),
                  ],
                ),
              ),
            ],
          ),
        ),
      ),
    );
  }
}

/// O saldo previsto ate' o fim do mes: o valor no ultimo dia, o menor ponto e a linha dia a dia.
class _SaldoPrevisto extends StatelessWidget {
  const _SaldoPrevisto({required this.dias, required this.oculto});

  final List<DiaProjetado> dias;
  final bool oculto;

  @override
  Widget build(BuildContext context) {
    final tema = Theme.of(context);
    final aparencia = Aparencia.de(context);
    final fim = dias.last;
    final menor = dias.reduce((a, b) => b.saldo < a.saldo ? b : a);
    final suave = tema.textTheme.bodySmall?.copyWith(
      color: tema.colorScheme.onSurfaceVariant,
    );
    return Card(
      key: const Key('saldo_previsto'),
      child: Padding(
        padding: const .fromLTRB(16, 12, 16, 12),
        child: Column(
          crossAxisAlignment: .stretch,
          children: [
            Row(
              crossAxisAlignment: .end,
              children: [
                Expanded(
                  child: Column(
                    crossAxisAlignment: .start,
                    children: [
                      Text('Previsto em ${diaEMes(fim.data)}', style: suave),
                      Valor(
                        fim.saldo,
                        key: const Key('saldo_no_fim'),
                        oculto: oculto,
                        estilo: tema.textTheme.titleLarge,
                      ),
                    ],
                  ),
                ),
                if (menor.saldo < fim.saldo)
                  Column(
                    crossAxisAlignment: .end,
                    children: [
                      Text('Menor, em ${diaEMes(menor.data)}', style: suave),
                      Valor(
                        menor.saldo,
                        key: const Key('saldo_menor'),
                        oculto: oculto,
                        estilo: tema.textTheme.titleMedium?.copyWith(
                          color: menor.saldo < 0 ? aparencia.saida : null,
                        ),
                      ),
                    ],
                  ),
              ],
            ),
            const SizedBox(height: 8),
            if (dias.length > 1)
              SizedBox(
                height: 48,
                child: CustomPaint(
                  painter: _Linha(
                    dias: [for (final d in dias) d.saldo],
                    cor: tema.colorScheme.primary,
                    corDoZero: aparencia.saida,
                  ),
                ),
              ),
          ],
        ),
      ),
    );
  }
}

class _Linha extends CustomPainter {
  _Linha({required this.dias, required this.cor, required this.corDoZero});

  final List<int> dias;
  final Color cor;
  final Color corDoZero;

  @override
  void paint(Canvas canvas, Size size) {
    var maior = dias.reduce((a, b) => a > b ? a : b);
    var menor = dias.reduce((a, b) => a < b ? a : b);
    if (menor > 0) menor = 0;
    if (maior == menor) maior = menor + 1;
    double y(int v) =>
        size.height - (v - menor) / (maior - menor) * size.height;
    double x(int i) => i / (dias.length - 1) * size.width;
    if (menor < 0) {
      canvas.drawLine(
        Offset(0, y(0)),
        Offset(size.width, y(0)),
        Paint()
          ..color = corDoZero.withValues(alpha: 0.5)
          ..strokeWidth = 1,
      );
    }
    final caminho = Path()..moveTo(0, y(dias.first));
    for (var i = 1; i < dias.length; i++) {
      // degrau: o saldo muda no dia, nao entre os dias
      caminho
        ..lineTo(x(i), y(dias[i - 1]))
        ..lineTo(x(i), y(dias[i]));
    }
    canvas.drawPath(
      caminho,
      Paint()
        ..color = cor
        ..style = PaintingStyle.stroke
        ..strokeWidth = 2,
    );
  }

  @override
  bool shouldRepaint(_Linha antiga) => antiga.dias != dias || antiga.cor != cor;
}

/// Lancar a prevista: o valor (ja' com o da conta fixa) e o dia.
class _Confirmar extends StatefulWidget {
  const _Confirmar({required this.sessao, required this.prevista});

  final Sessao sessao;
  final Prevista prevista;

  @override
  State<_Confirmar> createState() => _EstadoDeConfirmar();
}

class _EstadoDeConfirmar extends State<_Confirmar>
    with UmaDeCadaVez, NaoPerdeODigitado {
  late int _valor = widget.prevista.fixa.dados.valor.abs();
  late String _data = widget.prevista.atrasada
      ? widget.sessao.hoje
      : widget.prevista.data;
  String? _erro;

  Future<void> _lancar() {
    final fixa = widget.prevista.fixa.dados;
    final valor = fixa.valor < 0 ? -_valor : _valor;
    return umaVez(() async {
      setState(() => _erro = null);
      await widget.sessao.nucleo.confirmar(
        widget.prevista.fixa.id,
        widget.prevista.competencia,
        AjusteDaPrevista(
          valor: valor == fixa.valor ? null : valor,
          data: _data == widget.prevista.data ? null : _data,
        ),
      );
      await widget.sessao.depoisDeGravar();
      sair(true);
    }, aoFalhar: (erro) => setState(() => _erro = textoDaFalha(erro)));
  }

  @override
  Object? get digitado => (_valor, _data);

  @override
  Widget build(BuildContext context) => guardado(_tela(context));

  Widget _tela(BuildContext context) {
    final tema = Theme.of(context);
    final hoje = widget.sessao.dia;
    final fixa = widget.prevista.fixa.dados;
    return Padding(
      padding: .fromLTRB(
        20,
        0,
        20,
        20 + MediaQuery.viewInsetsOf(context).bottom,
      ),
      child: Column(
        mainAxisSize: .min,
        crossAxisAlignment: .stretch,
        children: [
          Text(
            fixa.descricao.isEmpty ? 'Conta fixa' : fixa.descricao,
            style: tema.textTheme.titleLarge,
          ),
          Text(
            textoDaRepeticao(fixa.frequencia, fixa.intervalo, fixa.dia),
            style: tema.textTheme.bodyMedium?.copyWith(
              color: tema.colorScheme.onSurfaceVariant,
            ),
          ),
          const SizedBox(height: 16),
          CampoDeValor(
            key: const Key('valor_da_prevista'),
            centavos: _valor,
            rotulo: fixa.valor < 0 ? 'Quanto saiu' : 'Quanto entrou',
            aoMudar: (centavos) => setState(() => _valor = centavos),
          ),
          const SizedBox(height: 8),
          ListTile(
            key: const Key('dia_da_prevista'),
            contentPadding: .zero,
            leading: const Icon(Icons.event_outlined),
            title: Text(diaDaLista(_data, hoje)),
            onTap: () async {
              final escolhido = await escolherData(
                context,
                inicial: deIso(_data),
                primeiro: DateTime(hoje.year - 2),
                ultimo: DateTime(hoje.year + 2, 12, 31),
              );
              if (escolhido != null) {
                setState(() => _data = paraIso(escolhido));
              }
            },
          ),
          if (_erro != null)
            Padding(
              padding: const .only(top: 4),
              child: Text(
                _erro!,
                style: TextStyle(color: tema.colorScheme.error),
              ),
            ),
          const SizedBox(height: 12),
          FilledButton(
            key: const Key('confirmar_prevista'),
            onPressed: ocupado || _valor == 0 ? null : _lancar,
            child: const Text('Lançar'),
          ),
        ],
      ),
    );
  }
}

/// As atrasadas de antes do mes de hoje: o que se acumulou enquanto ninguem abriu o app.
List<Prevista> atrasadasAntigas(List<ItemDaAgenda> itens, DateTime hoje) {
  final mes = paraIso(DateTime(hoje.year, hoje.month));
  return [
    for (final i in itens)
      if (i.prevista case final p? when p.atrasada && p.data.compareTo(mes) < 0)
        p,
  ];
}

/// O aviso das atrasadas de meses anteriores, com o "Resolver" que lanca ou pula varias de uma vez. Uma so' nao
/// precisa dele: a linha dela ja' tem Lancar e Pular.
class AvisoDeAtrasadas extends StatelessWidget {
  const AvisoDeAtrasadas({
    super.key,
    required this.sessao,
    required this.atrasadas,
  });

  final Sessao sessao;
  final List<Prevista> atrasadas;

  /// A partir de quantas o aviso aparece.
  static const minimo = 2;

  @override
  Widget build(BuildContext context) {
    if (atrasadas.length < minimo) return const SizedBox.shrink();
    final tema = Theme.of(context);
    return ListTile(
      key: const Key('aviso_atrasadas'),
      contentPadding: const .only(left: 20, right: 8),
      leading: Icon(Icons.history, color: tema.colorScheme.error),
      title: Text(
        '${atrasadas.length} contas fixas de meses anteriores sem resposta',
      ),
      subtitle: const Text('Lance o que foi pago ou recebido e pule o resto.'),
      trailing: TextButton(
        key: const Key('resolver_atrasadas'),
        onPressed: () => resolverAtrasadas(context, sessao, atrasadas),
        child: const Text('Resolver'),
      ),
    );
  }
}

/// Abre a lista das [atrasadas], todas marcadas, para lancar ou pular as marcadas de uma vez.
Future<void> resolverAtrasadas(
  BuildContext context,
  Sessao sessao,
  List<Prevista> atrasadas,
) async {
  final avisos = ScaffoldMessenger.of(context);
  final feito = await showModalBottomSheet<(int, List<String>)>(
    context: context,
    isScrollControlled: true,
    showDragHandle: true,
    builder: (_) => _ResolverAtrasadas(sessao: sessao, atrasadas: atrasadas),
  );
  if (feito == null) return;
  final (feitas, pulos) = feito;
  if (feitas == 0) return;
  final texto = feitas == 1
      ? '1 conta fixa resolvida.'
      : '$feitas contas fixas resolvidas.';
  if (pulos.isEmpty) {
    avisos
      ..hideCurrentSnackBar()
      ..showSnackBar(SnackBar(content: Text(texto)));
    return;
  }
  avisarComDesfazer(
    avisos,
    sessao,
    texto,
    () => _desfazerPulos(avisos, sessao, pulos),
    // as que foram lancadas antes ficam (sao lancamentos, cada um com o seu excluir)
    rotulo: pulos.length < feitas ? 'Desfazer as puladas' : 'Desfazer',
  );
}

/// Desfaz os [pulos]; a que falha nao impede as outras, e as que sobraram podem ser tentadas de novo.
Future<void> _desfazerPulos(
  ScaffoldMessengerState avisos,
  Sessao sessao,
  List<String> pulos,
) async {
  final sobraram = <String>[];
  Object? falha;
  for (final pulo in pulos) {
    try {
      // uma vez: SnackBarAction, um toque so'
      await sessao.nucleo.excluir(.pulo, pulo);
    } on Object catch (erro, pilha) {
      relatarSeNaoFalha(erro, pilha);
      falha = erro;
      sobraram.add(pulo);
    }
  }
  if (falha == null) return;
  avisarComDesfazer(
    avisos,
    sessao,
    '${sobraram.length == 1 ? '1 conta fixa segue pulada' : '${sobraram.length} contas fixas seguem puladas'}. '
    '${textoDaFalha(falha)}',
    () => _desfazerPulos(avisos, sessao, sobraram),
    rotulo: 'Tentar de novo',
  );
}

class _ResolverAtrasadas extends StatefulWidget {
  const _ResolverAtrasadas({required this.sessao, required this.atrasadas});

  final Sessao sessao;
  final List<Prevista> atrasadas;

  @override
  State<_ResolverAtrasadas> createState() => _EstadoDeResolver();
}

class _EstadoDeResolver extends State<_ResolverAtrasadas>
    with UmaDeCadaVez, NaoPerdeODigitado {
  /// As que ainda faltam: a que deu certo sai da lista, para a 2a tentativa nao repetir a 1a.
  late final List<Prevista> _restantes = [...widget.atrasadas];
  late final Set<Prevista> _marcadas = {...widget.atrasadas};
  var _feitas = 0;

  /// Os pulos gravados, para o Desfazer.
  final _pulados = <String>[];
  String? _erro;

  Future<void> _aplicar({required bool lancar}) {
    final nucleo = widget.sessao.nucleo;
    return umaVez(() async {
      setState(() => _erro = null);
      try {
        for (final p in _restantes.where(_marcadas.contains).toList()) {
          if (lancar) {
            // no dia em que caiu e com o valor da conta fixa: e' o que foi pago, so' faltou anotar
            await nucleo.confirmar(
              p.fixa.id,
              p.competencia,
              const AjusteDaPrevista(),
            );
          } else {
            _pulados.add(await nucleo.pular(p.fixa.id, p.competencia));
          }
          _restantes.remove(p);
          _marcadas.remove(p);
          _feitas++;
        }
      } finally {
        // o que ja' foi gravado aparece nas outras telas mesmo se uma do meio falhar
        if (_feitas > 0) await widget.sessao.depoisDeGravar();
      }
      sair(aoDesistir);
    }, aoFalhar: (erro) => setState(() => _erro = textoDaFalha(erro)));
  }

  @override
  Object? get digitado => null;

  @override
  Object? get aoDesistir => (_feitas, _pulados);

  @override
  Widget build(BuildContext context) => guardado(_tela(context));

  Widget _tela(BuildContext context) {
    final tema = Theme.of(context);
    final hoje = widget.sessao.dia;
    final oculto = widget.sessao.preferencias.ocultarValores;
    final nenhuma = !_restantes.any(_marcadas.contains);
    return Padding(
      padding: .fromLTRB(
        20,
        0,
        20,
        20 + MediaQuery.viewInsetsOf(context).bottom,
      ),
      child: Column(
        mainAxisSize: .min,
        crossAxisAlignment: .stretch,
        children: [
          Text('Contas fixas sem resposta', style: tema.textTheme.titleLarge),
          Text(
            'Lançar registra cada uma no dia em que caiu, com o valor da conta fixa.',
            style: tema.textTheme.bodyMedium?.copyWith(
              color: tema.colorScheme.onSurfaceVariant,
            ),
          ),
          const SizedBox(height: 8),
          Flexible(
            child: ListView(
              shrinkWrap: true,
              children: [
                for (final p in _restantes)
                  CheckboxListTile(
                    key: Key('atrasada_${p.fixa.id}_${p.competencia}'),
                    contentPadding: .zero,
                    value: _marcadas.contains(p),
                    onChanged: ocupado
                        ? null
                        : (marcar) => setState(
                            () => marcar == true
                                ? _marcadas.add(p)
                                : _marcadas.remove(p),
                          ),
                    title: Text(
                      p.fixa.dados.descricao.isEmpty
                          ? 'Conta fixa'
                          : p.fixa.dados.descricao,
                      maxLines: 1,
                      overflow: .ellipsis,
                    ),
                    subtitle: Text(diaDaLista(p.data, hoje)),
                    secondary: Valor(
                      naLinha: true,
                      p.fixa.dados.valor,
                      oculto: oculto,
                      comCor: true,
                    ),
                  ),
              ],
            ),
          ),
          if (_erro != null)
            Padding(
              padding: const .only(top: 4),
              child: Text(
                _erro!,
                key: const Key('resolver_falhou'),
                style: TextStyle(color: tema.colorScheme.error),
              ),
            ),
          const SizedBox(height: 12),
          OverflowBar(
            alignment: .end,
            spacing: 8,
            overflowSpacing: 8,
            children: [
              OutlinedButton(
                key: const Key('pular_marcadas'),
                onPressed: ocupado || nenhuma
                    ? null
                    : () => _aplicar(lancar: false),
                child: const Text('Pular marcadas'),
              ),
              FilledButton(
                key: const Key('lancar_marcadas'),
                onPressed: ocupado || nenhuma
                    ? null
                    : () => _aplicar(lancar: true),
                child: const Text('Lançar marcadas'),
              ),
            ],
          ),
        ],
      ),
    );
  }
}
