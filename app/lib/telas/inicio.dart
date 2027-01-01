// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

import 'dart:async';
import 'dart:math';

import 'package:material_ui/material_ui.dart';

import '../a_vista.dart';
import '../formatos.dart';
import '../nucleo.dart';
import '../pecas.dart';
import '../sessao.dart';
import '../tema.dart';
import '../textos.dart';
import '../uma_vez.dart';
import 'agenda.dart';
import 'backup.dart';
import 'caixa.dart';
import 'escolhas.dart';
import 'lancar.dart';
import 'plano.dart';

/// Quantos movimentos a lista pede de cada vez.
const int movimentosPorPagina = 40;

/// O maximo que o nucleo devolve num pedido.
const int _maximoPorPedido = 500;

enum _Periodo {
  tudo('Qualquer dia'),
  esteMes('Este mês'),
  mesPassado('Mês passado'),
  seteDias('Últimos 7 dias');

  const _Periodo(this.nome);
  final String nome;
}

/// O pedido de buscar que vem de fora do Inicio (o atalho, a paleta).
class PedidoDeBusca extends ChangeNotifier {
  String? _texto;

  /// O que buscar; `null`: so' por o cursor no campo.
  String? get texto => _texto;

  void pedir([String? texto]) {
    _texto = texto;
    notifyListeners();
  }
}

/// O inicio: quanto ha', o que entrou e saiu no mes e a lista de movimentos, com busca e filtro.
class TelaInicio extends StatefulWidget {
  const TelaInicio({super.key, required this.sessao, this.pedido});

  final Sessao sessao;
  final PedidoDeBusca? pedido;

  @override
  State<TelaInicio> createState() => _EstadoDoInicio();
}

class _EstadoDoInicio extends State<TelaInicio> with UmaDeCadaVez, LeAVista {
  final _busca = TextEditingController();
  final _focoDaBusca = FocusNode();
  final _campoDaBusca = GlobalKey();
  final _rolagem = ScrollController();
  Timer? _pausa;
  List<Movimento> _itens = const [];
  bool _lendo = false;
  bool _fim = false;
  Object? _erro;
  int _pedido = 0;
  int _versao = -1;

  SentidoDoMovimento? _sentido;
  String? _conta;
  String? _categoria;
  _Periodo _periodo = .tudo;

  Sessao get _sessao => widget.sessao;

  bool get _filtrando =>
      _busca.text.trim().isNotEmpty ||
      _sentido != null ||
      _conta != null ||
      _categoria != null ||
      _periodo != .tudo;

  @override
  void initState() {
    super.initState();
    _sessao.addListener(lerSeMudou);
    widget.pedido?.addListener(_atenderABusca);
  }

  @override
  void dispose() {
    _sessao.removeListener(lerSeMudou);
    widget.pedido?.removeListener(_atenderABusca);
    _pausa?.cancel();
    _busca.dispose();
    _focoDaBusca.dispose();
    _rolagem.dispose();
    super.dispose();
  }

  @override
  void lerSeMudou() {
    if (!aVista || _sessao.fase != .aberta || _sessao.versao == _versao) return;
    _versao = _sessao.versao;
    _ler();
  }

  (String?, String?) _dias() {
    final hoje = _sessao.dia;
    // a lista e' o que ja' aconteceu: o que tem data depois de hoje (parcela, conta marcada) mora na Agenda
    return switch (_periodo) {
      _Periodo.tudo => (null, paraIso(hoje)),
      _Periodo.esteMes => (
        paraIso(DateTime(hoje.year, hoje.month)),
        paraIso(hoje),
      ),
      _Periodo.mesPassado => (
        paraIso(DateTime(hoje.year, hoje.month - 1)),
        paraIso(DateTime(hoje.year, hoje.month, 0)),
      ),
      _Periodo.seteDias => (
        paraIso(DateTime(hoje.year, hoje.month, hoje.day - 6)),
        paraIso(hoje),
      ),
    };
  }

  /// Le a pagina seguinte (com [mais]), a primeira (com [doComeco]: o filtro mudou) ou, sem nenhum, de novo tudo o que ja'
  /// estava na lista: so' com a primeira pagina, quem altera um lancamento la' embaixo voltava ao topo. Resposta de um pedido
  /// antigo e' jogada fora.
  Future<void> _ler({bool mais = false, bool doComeco = false}) async {
    if (mais && (_lendo || _fim)) return;
    final pedido = ++_pedido;
    var ultimo = mais ? _itens.lastOrNull : null;
    final quantos = mais || doComeco
        ? movimentosPorPagina
        : max(movimentosPorPagina, _itens.length);
    final (de, ate) = _dias();
    final texto = _busca.text.trim();
    setState(() {
      _lendo = true;
      _erro = null;
    });
    try {
      final lidos = <Movimento>[];
      var acabou = false;
      while (!acabou && lidos.length < quantos) {
        final limite = min(quantos - lidos.length, _maximoPorPedido);
        final pagina = await _sessao.nucleo.movimentos(
          _sessao.espaco,
          FiltroDeMovimentos(
            de: de,
            ate: ate,
            conta: _conta,
            categoria: _categoria,
            sentido: _sentido,
            texto: texto.isEmpty ? null : texto,
            depoisDaData: ultimo?.data,
            depoisDoId: ultimo?.id,
            limite: limite,
          ),
        );
        if (!mounted || pedido != _pedido) return;
        lidos.addAll(pagina);
        ultimo = pagina.lastOrNull;
        acabou = pagina.length < limite;
      }
      setState(() {
        _itens = mais ? [..._itens, ...lidos] : lidos;
        _fim = acabou;
        _lendo = false;
      });
    } on Object catch (erro) {
      if (!mounted || pedido != _pedido) return;
      setState(() {
        _lendo = false;
        _erro = erro;
        _fim = true;
      });
    }
  }

  void _filtrar(VoidCallback mudanca) {
    setState(mudanca);
    if (_rolagem.hasClients) _rolagem.jumpTo(0);
    _ler(doComeco: true);
  }

  /// Poe o cursor no campo da busca, com o texto pedido. Na janela estreita ele fica abaixo dos cartoes, e a lista so' monta
  /// o que esta' perto da vista: desce ate' ele existir.
  Future<void> _atenderABusca() async {
    final texto = widget.pedido?.texto;
    if (texto != null) {
      _busca.value = TextEditingValue(
        text: texto,
        selection: .collapsed(offset: texto.length),
      );
      _filtrar(() {});
    }
    await WidgetsBinding.instance.endOfFrame;
    if (!mounted) return;
    if (_campoDaBusca.currentContext == null && _rolagem.hasClients) {
      _rolagem.jumpTo(0);
      await WidgetsBinding.instance.endOfFrame;
    }
    while (mounted &&
        _campoDaBusca.currentContext == null &&
        _rolagem.hasClients &&
        _rolagem.position.extentAfter > 0) {
      final posicao = _rolagem.position;
      _rolagem.jumpTo(
        min(
          posicao.pixels + posicao.viewportDimension,
          posicao.maxScrollExtent,
        ),
      );
      await WidgetsBinding.instance.endOfFrame;
    }
    final campo = _campoDaBusca.currentContext;
    if (campo == null || !campo.mounted) return;
    await Scrollable.ensureVisible(campo);
    if (mounted) _focoDaBusca.requestFocus();
  }

  void _aoBuscar(String _) {
    _pausa?.cancel();
    _pausa = Timer(const Duration(milliseconds: 250), () => _filtrar(() {}));
    setState(() {});
  }

  Future<void> _excluir(Movimento movimento) async {
    final avisos = ScaffoldMessenger.of(context);
    await umaVezPor(
      movimento.id,
      () async {
        setState(
          () => _itens = _itens.where((m) => m.id != movimento.id).toList(),
        );
        await _sessao.nucleo.excluir(
          movimento.transferencia ? .transferencia : .lancamento,
          movimento.id,
        );
        await _sessao.depoisDeGravar();
        avisarMovimento(avisos, _sessao, .excluido, movimento);
      },
      aoFalhar: (erro) {
        mostrarFalha(context, erro);
        _ler();
      },
    );
  }

  @override
  Widget build(BuildContext context) {
    return LayoutBuilder(
      builder: (context, espaco) {
        final doisPaineis = espaco.maxWidth >= larguraDeDuasColunas;
        if (!doisPaineis) {
          return _lista(context, [
            Padding(
              padding: const .fromLTRB(16, 8, 16, 4),
              child: _Resumo(sessao: _sessao),
            ),
            CartaoDoBackup(
              sessao: _sessao,
              margem: const .fromLTRB(16, 8, 16, 4),
            ),
            CaixaNoInicio(
              sessao: _sessao,
              margem: const .fromLTRB(16, 8, 16, 4),
            ),
            if (!_filtrando)
              Padding(
                padding: const .fromLTRB(16, 8, 16, 4),
                child: PossoGastarHoje(sessao: _sessao),
              ),
            if (!_filtrando)
              Padding(
                padding: const .fromLTRB(16, 8, 16, 4),
                child: OQueVem(sessao: _sessao),
              ),
          ]);
        }
        return Coluna(
          largura: larguraDasColunas,
          child: Row(
            crossAxisAlignment: .start,
            children: [
              SizedBox(
                width: 360,
                child: ListView(
                  padding: const .fromLTRB(24, 16, 8, 24),
                  children: [
                    _Resumo(sessao: _sessao),
                    const SizedBox(height: 16),
                    CartaoDoBackup(
                      sessao: _sessao,
                      margem: const .only(bottom: 16),
                    ),
                    CaixaNoInicio(
                      sessao: _sessao,
                      margem: const .only(bottom: 16),
                    ),
                    PossoGastarHoje(sessao: _sessao),
                    const SizedBox(height: 16),
                    OQueVem(sessao: _sessao),
                    const SizedBox(height: 16),
                    _ContasDoResumo(sessao: _sessao),
                  ],
                ),
              ),
              Expanded(child: _lista(context, const [SizedBox(height: 8)])),
            ],
          ),
        );
      },
    );
  }

  Widget _lista(BuildContext context, List<Widget> antes) {
    final tema = Theme.of(context);
    final hoje = _sessao.dia;
    final linhas = <Widget>[
      ...antes,
      Padding(
        padding: const .fromLTRB(16, 8, 16, 0),
        child: KeyedSubtree(
          key: _campoDaBusca,
          child: TextField(
            key: const Key('busca'),
            controller: _busca,
            focusNode: _focoDaBusca,
            textInputAction: .search,
            decoration: InputDecoration(
              hintText: 'Buscar lançamento',
              prefixIcon: const Icon(Icons.search),
              suffixIcon: _busca.text.isEmpty
                  ? null
                  : IconButton(
                      tooltip: 'Limpar a busca',
                      icon: const Icon(Icons.close),
                      onPressed: () {
                        _busca.clear();
                        _filtrar(() {});
                      },
                    ),
            ),
            onChanged: _aoBuscar,
          ),
        ),
      ),
      _fichas(context),
    ];
    String? dia;
    for (final movimento in _itens) {
      if (movimento.data != dia) {
        dia = movimento.data;
        linhas.add(
          Padding(
            padding: const .fromLTRB(20, 16, 20, 4),
            child: Text(
              diaDaLista(movimento.data, hoje),
              style: tema.textTheme.labelLarge?.copyWith(
                color: tema.colorScheme.onSurfaceVariant,
              ),
            ),
          ),
        );
      }
      linhas.add(
        _Linha(
          key: ValueKey(movimento.id),
          sessao: _sessao,
          movimento: movimento,
          aoTocar: () => abrirLancar(context, _sessao, movimento: movimento),
          aoExcluir: () => _excluir(movimento),
        ),
      );
    }
    if (_erro != null) {
      linhas.add(
        _Recado(icone: Icons.error_outline, texto: textoDaFalha(_erro!)),
      );
    } else if (_itens.isEmpty && !_lendo) {
      linhas.add(
        _filtrando
            ? const _Recado(
                icone: Icons.search_off,
                texto: 'Nada encontrado com essa busca.',
              )
            : const _Recado(
                icone: Icons.receipt_long_outlined,
                texto: 'Nenhum lançamento ainda.\nToque em Lançar para anotar o primeiro.',
              ),
      );
    }
    return NotificationListener<ScrollNotification>(
      onNotification: (aviso) {
        if (aviso.metrics.extentAfter < 400) _ler(mais: true);
        return false;
      },
      child: ListView.builder(
        controller: _rolagem,
        padding: const .only(bottom: 96),
        itemCount: linhas.length + 1,
        itemBuilder: (context, i) {
          if (i < linhas.length) return linhas[i];
          return SizedBox(
            height: 56,
            child: Center(
              child: _lendo
                  ? const SizedBox(
                      width: 22,
                      height: 22,
                      child: CircularProgressIndicator(strokeWidth: 3),
                    )
                  : null,
            ),
          );
        },
      ),
    );
  }

  Widget _fichas(BuildContext context) {
    Widget sentido(String nome, SentidoDoMovimento valor) => Padding(
      padding: const .only(right: 8),
      child: FilterChip(
        key: Key('filtro_${valor.name}'),
        showCheckmark: false,
        label: Text(nome),
        selected: _sentido == valor,
        onSelected: (marcou) =>
            _filtrar(() => _sentido = marcou ? valor : null),
      ),
    );
    Widget escolha({
      required String chave,
      required String nome,
      required String? escolhido,
      required Future<void> Function() aoAbrir,
      required VoidCallback aoLimpar,
    }) => Padding(
      padding: const .only(right: 8),
      child: InputChip(
        key: Key(chave),
        label: Text(escolhido ?? nome),
        selected: escolhido != null,
        showCheckmark: false,
        onPressed: aoAbrir,
        onDeleted: escolhido == null ? null : aoLimpar,
        deleteButtonTooltipMessage: 'Tirar o filtro',
      ),
    );
    return SizedBox(
      height: 56,
      child: ListView(
        scrollDirection: .horizontal,
        padding: const .symmetric(horizontal: 16, vertical: 8),
        children: [
          sentido('Entradas', .entrada),
          sentido('Saídas', .saida),
          sentido('Transferências', .transferencia),
          escolha(
            chave: 'filtro_conta',
            nome: 'Conta',
            escolhido: _sessao.conta(_conta)?.dados.nome,
            aoAbrir: () async {
              final id = await escolherConta(context, _sessao);
              if (id != null && mounted) _filtrar(() => _conta = id);
            },
            aoLimpar: () => _filtrar(() => _conta = null),
          ),
          escolha(
            chave: 'filtro_categoria',
            nome: 'Categoria',
            escolhido: _sessao.categoria(_categoria)?.dados.nome,
            aoAbrir: () async {
              final id = await escolherCategoria(context, _sessao);
              if (id != null && mounted) _filtrar(() => _categoria = id);
            },
            aoLimpar: () => _filtrar(() => _categoria = null),
          ),
          escolha(
            chave: 'filtro_periodo',
            nome: 'Período',
            escolhido: _periodo == .tudo ? null : _periodo.nome,
            aoAbrir: () async {
              final i = await escolherOpcao(context, 'Período', [
                for (final p in _Periodo.values) p.nome,
              ]);
              if (i != null && mounted) {
                _filtrar(() => _periodo = _Periodo.values[i]);
              }
            },
            aoLimpar: () => _filtrar(() => _periodo = .tudo),
          ),
        ],
      ),
    );
  }
}

/// O cartao do alto: o saldo de todas as contas e o que entrou e saiu no mes.
class _Resumo extends StatelessWidget {
  const _Resumo({required this.sessao});

  final Sessao sessao;

  @override
  Widget build(BuildContext context) {
    final tema = Theme.of(context);
    final aparencia = Aparencia.de(context);
    final oculto = sessao.preferencias.ocultarValores;
    final totais = sessao.totaisDoMes;
    final suave = tema.textTheme.bodySmall?.copyWith(
      color: tema.colorScheme.onSurfaceVariant,
    );
    Widget parte(String nome, int? centavos, Color cor, IconData icone) =>
        Expanded(
          child: Row(
            children: [
              Icon(icone, size: 18, color: cor),
              const SizedBox(width: 8),
              Expanded(
                child: Column(
                  crossAxisAlignment: .start,
                  children: [
                    Text(nome, style: suave),
                    FittedBox(
                      fit: .scaleDown,
                      alignment: .centerLeft,
                      child: Valor(
                        centavos,
                        oculto: oculto,
                        estilo: tema.textTheme.titleMedium,
                      ),
                    ),
                  ],
                ),
              ),
            ],
          ),
        );
    return Card(
      child: Padding(
        padding: const .fromLTRB(20, 16, 12, 18),
        child: Column(
          crossAxisAlignment: .start,
          children: [
            Row(
              children: [
                Expanded(child: Text('Saldo de todas as contas', style: suave)),
                IconButton(
                  key: const Key('olho'),
                  tooltip: oculto
                      ? 'Mostrar os valores'
                      : 'Esconder os valores',
                  icon: Icon(
                    oculto
                        ? Icons.visibility_off_outlined
                        : Icons.visibility_outlined,
                  ),
                  onPressed: () => sessao.preferencias.ocultar(!oculto),
                ),
              ],
            ),
            FittedBox(
              fit: .scaleDown,
              alignment: .centerLeft,
              child: Valor(
                sessao.posicao?.total,
                key: const Key('saldo'),
                oculto: oculto,
                estilo: tema.textTheme.displaySmall,
              ),
            ),
            const SizedBox(height: 14),
            Text('Em ${mesPorExtenso(sessao.dia)}', style: suave),
            const SizedBox(height: 8),
            Row(
              children: [
                parte(
                  'Entrou',
                  totais?.entradas,
                  aparencia.entrada,
                  Icons.south_west,
                ),
                const SizedBox(width: 12),
                parte(
                  'Saiu',
                  totais?.saidas.abs(),
                  aparencia.saida,
                  Icons.north_east,
                ),
              ],
            ),
          ],
        ),
      ),
    );
  }
}

/// No desenho de dois paineis: as contas em uso com o saldo de cada uma.
class _ContasDoResumo extends StatelessWidget {
  const _ContasDoResumo({required this.sessao});

  final Sessao sessao;

  @override
  Widget build(BuildContext context) {
    final tema = Theme.of(context);
    final saldos = sessao.posicao?.contas ?? const <SaldoDaConta>[];
    return Card(
      child: Padding(
        padding: const .symmetric(vertical: 12),
        child: Column(
          crossAxisAlignment: .start,
          children: [
            Padding(
              padding: const .fromLTRB(20, 4, 20, 4),
              child: Text('Contas', style: tema.textTheme.titleMedium),
            ),
            for (final saldo in saldos)
              if (!saldo.conta.dados.arquivada)
                ListTile(
                  dense: true,
                  contentPadding: const .symmetric(horizontal: 20),
                  leading: Marca(
                    cor: saldo.conta.dados.cor,
                    icone: saldo.conta.dados.icone,
                    tamanho: 32,
                  ),
                  title: Text(saldo.conta.dados.nome),
                  trailing: Valor(
                    naLinha: true,
                    saldo.saldo,
                    oculto: sessao.preferencias.ocultarValores,
                    estilo: tema.textTheme.bodyLarge,
                  ),
                ),
          ],
        ),
      ),
    );
  }
}

class _Linha extends StatelessWidget {
  const _Linha({
    super.key,
    required this.sessao,
    required this.movimento,
    required this.aoTocar,
    required this.aoExcluir,
  });

  final Sessao sessao;
  final Movimento movimento;
  final VoidCallback aoTocar;
  final VoidCallback aoExcluir;

  @override
  Widget build(BuildContext context) {
    final tema = Theme.of(context);
    final categoria = sessao.categoria(movimento.categoria);
    final conta = sessao.conta(movimento.conta)?.dados.nome ?? '';
    final destino = sessao.conta(movimento.destino)?.dados.nome ?? '';
    final String titulo;
    final String detalhe;
    if (movimento.transferencia) {
      titulo = movimento.descricao.isEmpty
          ? 'Transferência'
          : movimento.descricao;
      detalhe = '$conta → $destino';
    } else {
      final nome = categoria?.dados.nome;
      titulo = movimento.descricao.isNotEmpty
          ? movimento.descricao
          : (nome ?? 'Sem descrição');
      detalhe = [
        if (nome != null && movimento.descricao.isNotEmpty) nome,
        conta,
      ].join(' · ');
    }
    return Dismissible(
      key: ValueKey('arrastar_${movimento.id}'),
      direction: .endToStart,
      background: Container(
        color: tema.colorScheme.errorContainer,
        alignment: .centerRight,
        padding: const .symmetric(horizontal: 24),
        child: Icon(
          Icons.delete_outline,
          color: tema.colorScheme.onErrorContainer,
        ),
      ),
      onDismissed: (_) => aoExcluir(),
      child: ListTile(
        contentPadding: const .symmetric(horizontal: 20),
        leading: movimento.transferencia
            ? const Marca(cor: 'cinza', dado: Icons.swap_horiz)
            : Marca(cor: categoria?.dados.cor, icone: categoria?.dados.icone),
        title: Text(titulo, maxLines: 1, overflow: .ellipsis),
        subtitle: Text(detalhe, maxLines: 1, overflow: .ellipsis),
        trailing: Valor(
          naLinha: true,
          movimento.valor,
          oculto: sessao.preferencias.ocultarValores,
          comCor: !movimento.transferencia,
          comMais: !movimento.transferencia,
          estilo: tema.textTheme.titleMedium,
        ),
        onTap: aoTocar,
      ),
    );
  }
}

class _Recado extends StatelessWidget {
  const _Recado({required this.icone, required this.texto});

  final IconData icone;
  final String texto;

  @override
  Widget build(BuildContext context) {
    final tema = Theme.of(context);
    return Padding(
      padding: const .fromLTRB(32, 48, 32, 16),
      child: Column(
        children: [
          Icon(icone, size: 48, color: tema.colorScheme.outline),
          const SizedBox(height: 12),
          Text(
            texto,
            textAlign: .center,
            style: tema.textTheme.bodyLarge?.copyWith(
              color: tema.colorScheme.onSurfaceVariant,
            ),
          ),
        ],
      ),
    );
  }
}

/// O futuro proximo: o que esta' marcado para os proximos 14 dias (e o que atrasou), com o lancar de um toque.
class OQueVem extends StatefulWidget {
  const OQueVem({super.key, required this.sessao});

  final Sessao sessao;

  /// Quantos dias para a frente.
  static const int dias = 14;

  /// Quantas linhas, no maximo.
  static const int linhas = 5;

  @override
  State<OQueVem> createState() => _EstadoDoQueVem();
}

class _EstadoDoQueVem extends State<OQueVem> with LeAVista {
  List<ItemDaAgenda>? _itens;

  /// A ultima leitura falhou: o cartao diz isso, em vez de sumir como se nada estivesse para vencer.
  Object? _erro;
  int _versao = -1;

  /// So' a resposta do ultimo pedido entra.
  int _pedido = 0;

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
    final hoje = _sessao.dia;
    final ate = DateTime(hoje.year, hoje.month, hoje.day + OQueVem.dias);
    try {
      final itens = await lerAgenda(
        _sessao,
        DateTime(hoje.year, hoje.month),
        ate,
      );
      if (mounted && pedido == _pedido) {
        setState(() {
          _erro = null;
          _itens = itens
              .where((i) => !deIso(i.data).isAfter(ate))
              .where(
                (i) =>
                    i.prevista?.atrasada == true ||
                    i.fatura?.situacao == SituacaoDaFatura.vencida ||
                    !deIso(i.data)
                        .isBefore(DateTime(hoje.year, hoje.month, hoje.day)),
              )
              .toList();
        });
      }
    } on Object catch (erro, pilha) {
      // o futuro e' um extra do inicio: sem ele a tela continua de pe', com o aviso no lugar do cartao
      relatarSeNaoFalha(erro, pilha);
      if (mounted && pedido == _pedido) {
        setState(() {
          _erro = erro;
          _itens = const [];
        });
      }
    }
  }

  @override
  Widget build(BuildContext context) {
    if (_erro case final erro?) {
      return Card(
        key: const Key('o_que_vem_falhou'),
        child: ListTile(
          leading: const Icon(Icons.error_outline),
          title: const Text('O que vem'),
          subtitle: Text(textoDaFalha(erro)),
          trailing: TextButton(
            key: const Key('o_que_vem_de_novo'),
            // uma vez: so' le; o pedido mais novo e' o que entra
            onPressed: _ler,
            child: const Text('Tentar de novo'),
          ),
        ),
      );
    }
    final itens = _itens;
    if (itens == null || itens.isEmpty) return const SizedBox.shrink();
    final tema = Theme.of(context);
    final oculto = _sessao.preferencias.ocultarValores;
    // com o aviso no ar, as atrasadas antigas ficam nele: as linhas mostram o que vem de fato
    final antigas = atrasadasAntigas(itens, _sessao.dia);
    final comAviso = antigas.length >= AvisoDeAtrasadas.minimo;
    final linhas = comAviso
        ? [
            for (final i in itens)
              if (!antigas.contains(i.prevista)) i,
          ]
        : itens;
    final sobra = linhas.length - OQueVem.linhas;
    return Card(
      key: const Key('o_que_vem'),
      clipBehavior: .antiAlias,
      child: Column(
        crossAxisAlignment: .stretch,
        children: [
          Padding(
            padding: const .fromLTRB(20, 14, 20, 4),
            child: Text('O que vem', style: tema.textTheme.titleMedium),
          ),
          // quem passou meses sem abrir o app resolve o acumulado de uma vez, sem a lista tomar a tela
          AvisoDeAtrasadas(sessao: _sessao, atrasadas: antigas),
          for (final item in linhas.take(OQueVem.linhas))
            LinhaDaAgenda(sessao: _sessao, item: item, oculto: oculto),
          if (sobra > 0)
            Padding(
              padding: const .fromLTRB(20, 0, 20, 12),
              child: Text(
                'E mais $sobra na Agenda.',
                style: tema.textTheme.bodySmall?.copyWith(
                  color: tema.colorScheme.onSurfaceVariant,
                ),
              ),
            ),
        ],
      ),
    );
  }
}
