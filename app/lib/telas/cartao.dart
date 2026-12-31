// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

import 'package:material_ui/material_ui.dart';

import '../formatos.dart';
import '../nucleo.dart';
import '../pecas.dart';
import '../sessao.dart';
import '../tema.dart';
import '../textos.dart';
import '../uma_vez.dart';
import 'contas.dart';

/// O cartao: a regua do ciclo (fechamento, vencimento e melhor dia), as faturas por mes, o que cada uma tem e o
/// pagamento. Responde a pergunta "quanto vou pagar e quando".
class TelaCartao extends StatefulWidget {
  const TelaCartao({super.key, required this.sessao, required this.conta});

  final Sessao sessao;
  final Conta conta;

  @override
  State<TelaCartao> createState() => _EstadoDoCartao();
}

class _EstadoDoCartao extends State<TelaCartao> with UmaDeCadaVez {
  Cartao? _cartao;
  String? _mes;
  List<Movimento> _lancamentos = const [];
  Object? _erro;
  int _versaoLida = -1;

  /// So' a resposta do ultimo pedido entra: a leitura antiga voltava a fatura escolhida no meio para a anterior.
  int _pedido = 0;

  /// A fatura dos lancamentos na tela: se a leitura de outra falha, a escolha volta para ela.
  String? _mesDosLancamentos;

  Sessao get _sessao => widget.sessao;

  @override
  void initState() {
    super.initState();
    _sessao.addListener(_aoMudar);
    _ler();
  }

  @override
  void dispose() {
    _sessao.removeListener(_aoMudar);
    super.dispose();
  }

  void _aoMudar() {
    if (_sessao.versao != _versaoLida) _ler();
  }

  /// A fatura que abre primeiro: a mais velha com valor a pagar e ja' fechada; senao, a aberta de hoje.
  static String _mesInicial(Cartao cartao) {
    for (final f in cartao.faturas) {
      if (f.situacao == .vencida || f.situacao == .fechada) return f.mes;
    }
    for (final f in cartao.faturas) {
      if (f.situacao == .aberta) return f.mes;
    }
    return cartao.faturas.last.mes;
  }

  Future<void> _ler() async {
    final pedido = ++_pedido;
    _versaoLida = _sessao.versao;
    try {
      final cartao = await _sessao.nucleo.cartao(widget.conta.id, _sessao.hoje);
      final mes = cartao.faturas.any((f) => f.mes == _mes)
          ? _mes!
          : _mesInicial(cartao);
      final lancamentos = await _sessao.nucleo.lancamentosDaFatura(
        widget.conta.id,
        mes,
      );
      if (!mounted || pedido != _pedido) return;
      setState(() {
        _cartao = cartao;
        _mes = mes;
        _mesDosLancamentos = mes;
        _lancamentos = lancamentos;
        _erro = null;
      });
    } on Object catch (erro) {
      if (!mounted || pedido != _pedido) return;
      // com o cartao na tela a falha vira aviso; sem ele, o corpo mostra o erro
      if (_cartao == null) {
        setState(() => _erro = erro);
      } else {
        // a fatura escolhida nao leu: o cabecalho volta para a dos lancamentos que continuam na tela
        setState(() => _mes = _mesDosLancamentos);
        mostrarFalha(context, erro);
      }
    }
  }

  /// Outra fatura: rele o cartao junto, para a resposta de uma leitura antiga nao passar por cima desta.
  Future<void> _escolher(String mes) {
    setState(() => _mes = mes);
    return _ler();
  }

  Future<void> _alterar() => Navigator.of(context).push<void>(
    MaterialPageRoute(
      builder: (_) =>
          TelaConta(sessao: _sessao, conta: _cartao?.conta ?? widget.conta),
    ),
  );

  Future<void> _pagar(Fatura fatura) async {
    final pago = await showModalBottomSheet<bool>(
      context: context,
      isScrollControlled: true,
      showDragHandle: true,
      builder: (_) =>
          _Pagar(sessao: _sessao, cartao: _cartao!.conta, fatura: fatura),
    );
    if (pago == true && mounted) {
      ScaffoldMessenger.of(context)
        ..hideCurrentSnackBar()
        ..showSnackBar(const SnackBar(content: Text('Pagamento lançado.')));
    }
  }

  Future<void> _excluirCompra(Movimento parcela) async {
    final grupo = parcela.grupo;
    if (grupo == null) return;
    final avisos = ScaffoldMessenger.of(context);
    await umaVezPor(grupo, () async {
      final excluidas = await _sessao.nucleo.excluirCompra(grupo);
      await _sessao.depoisDeGravar();
      avisos
        ..hideCurrentSnackBar()
        ..showSnackBar(
          SnackBar(
            persist: false,
            content: Text(
              '${excluidas.length} parcelas de "${parcela.descricao}" excluídas.',
            ),
            action: SnackBarAction(
              label: 'Desfazer',
              onPressed: () async {
                // todas numa transacao: uma que nao pode voltar (a conta saiu) nao deixa a compra pela metade
                try {
                  // uma vez: SnackBarAction, um toque so' (material_ui snack_bar.dart:148)
                  await _sessao.nucleo.restaurarCompra(excluidas);
                  await _sessao.depoisDeGravar();
                } on Object catch (erro, pilha) {
                  // o aviso vai pelo mensageiro guardado: quem saiu da tela do cartao tambem ve a falha
                  relatarSeNaoFalha(erro, pilha);
                  avisos
                    ..hideCurrentSnackBar()
                    ..showSnackBar(SnackBar(content: Text(textoDaFalha(erro))));
                }
              },
            ),
          ),
        );
    });
  }

  @override
  Widget build(BuildContext context) {
    final tema = Theme.of(context);
    final cartao = _cartao;
    final oculto = _sessao.preferencias.ocultarValores;
    final hoje = _sessao.dia;
    Widget corpo;
    if (cartao == null) {
      corpo = Center(
        child: _erro == null
            ? const CircularProgressIndicator()
            : Padding(
                padding: const .all(24),
                child: Text(textoDaFalha(_erro!), textAlign: .center),
              ),
      );
    } else {
      final fatura = cartao.faturas.firstWhere(
        (f) => f.mes == _mes,
        orElse: () => cartao.faturas.last,
      );
      corpo = ListView(
        padding: const .fromLTRB(0, 8, 0, 32),
        children: [
          Padding(
            padding: const .symmetric(horizontal: 20),
            child: _Regua(
              cartao: cartao,
              fatura: fatura,
              hoje: _sessao.hoje,
              oculto: oculto,
            ),
          ),
          const SizedBox(height: 16),
          SizedBox(
            height: 48,
            child: ListView(
              key: const Key('meses_da_fatura'),
              scrollDirection: .horizontal,
              padding: const .symmetric(horizontal: 20),
              children: [
                for (final f in cartao.faturas)
                  Padding(
                    padding: const .only(right: 8),
                    child: ChoiceChip(
                      key: Key('fatura_${f.mes}'),
                      showCheckmark: false,
                      label: Text(mesCurto(f.mes, hoje)),
                      avatar: f.situacao == .vencida
                          ? Icon(
                              Icons.error_outline,
                              size: 18,
                              color: tema.colorScheme.error,
                            )
                          : null,
                      selected: f.mes == fatura.mes,
                      onSelected: (_) => _escolher(f.mes),
                    ),
                  ),
              ],
            ),
          ),
          Padding(
            padding: const .fromLTRB(20, 8, 20, 8),
            child: _ResumoDaFatura(
              fatura: fatura,
              oculto: oculto,
              aoPagar: fatura.restante > 0 ? () => _pagar(fatura) : null,
            ),
          ),
          if (fatura.transferido != 0)
            ListTile(
              key: const Key('transferido_do_cartao'),
              leading: const Marca(dado: Icons.swap_horiz),
              title: const Text('Saído do cartão por transferência'),
              trailing: Valor(
                naLinha: true,
                -fatura.transferido,
                comCor: true,
                oculto: oculto,
              ),
            )
          else if (_lancamentos.isEmpty)
            Padding(
              padding: const .all(24),
              child: Text(
                'Nenhum lançamento nesta fatura.',
                textAlign: .center,
                style: tema.textTheme.bodyMedium?.copyWith(
                  color: tema.colorScheme.onSurfaceVariant,
                ),
              ),
            ),
          for (final m in _lancamentos)
            _LinhaDaFatura(
              movimento: m,
              categoria: _sessao.categoria(m.categoria),
              oculto: oculto,
              hoje: hoje,
              aoExcluirCompra: m.grupo == null ? null : () => _excluirCompra(m),
            ),
        ],
      );
    }
    return Scaffold(
      appBar: AppBar(
        title: Text(_cartao?.conta.dados.nome ?? widget.conta.dados.nome),
        actions: [
          IconButton(
            key: const Key('alterar_cartao'),
            tooltip: 'Alterar o cartão',
            icon: const Icon(Icons.edit_outlined),
            onPressed: _alterar,
          ),
        ],
      ),
      body: SafeArea(child: Coluna(largura: 720, child: corpo)),
    );
  }
}

/// A regua do ciclo: do fechamento da fatura anterior ao vencimento desta, com o dia de hoje marcado.
class _Regua extends StatelessWidget {
  const _Regua({
    required this.cartao,
    required this.fatura,
    required this.hoje,
    required this.oculto,
  });

  final Cartao cartao;
  final Fatura fatura;
  final String hoje;
  final bool oculto;

  @override
  Widget build(BuildContext context) {
    final tema = Theme.of(context);
    final aparencia = Aparencia.de(context);
    // pelo calendario: 30 x 24 h atravessando o horario de verao cai no dia anterior
    final fechamento = deIso(fatura.fechamento);
    final inicio = DateTime(
      fechamento.year,
      fechamento.month,
      fechamento.day - 30,
    );
    final fecha = deIso(fatura.fechamento);
    final vence = deIso(fatura.vencimento);
    final dia = deIso(hoje);
    final total = vence.difference(inicio).inDays.clamp(1, 400);
    double posicao(DateTime d) =>
        (d.difference(inicio).inDays / total).clamp(0.0, 1.0);
    final limite = cartao.conta.dados.limite;
    final disponivel = cartao.disponivel;
    return Card(
      key: const Key('regua'),
      child: Padding(
        padding: const .all(16),
        child: Column(
          crossAxisAlignment: .stretch,
          children: [
            Row(
              children: [
                Expanded(
                  child: Text(
                    'Fatura de ${mesDaFatura(fatura.mes)}',
                    style: tema.textTheme.titleMedium,
                  ),
                ),
                _Situacao(situacao: fatura.situacao),
              ],
            ),
            const SizedBox(height: 16),
            LayoutBuilder(
              builder: (context, espaco) {
                final largura = espaco.maxWidth;
                Widget marco(DateTime d, Color cor, double altura) =>
                    Positioned(
                      left: (posicao(d) * largura - 1).clamp(0, largura - 2),
                      top: 14 - altura / 2,
                      child: Container(width: 3, height: altura, color: cor),
                    );
                return SizedBox(
                  height: 28,
                  child: Stack(
                    children: [
                      Positioned(
                        left: 0,
                        right: 0,
                        top: 12,
                        child: Container(
                          height: 4,
                          decoration: BoxDecoration(
                            color: tema.colorScheme.outlineVariant,
                            borderRadius: .circular(2),
                          ),
                        ),
                      ),
                      Positioned(
                        left: posicao(fecha) * largura,
                        width: (posicao(vence) - posicao(fecha)) * largura,
                        top: 12,
                        child: Container(
                          height: 4,
                          color: aparencia.saida.withValues(alpha: 0.6),
                        ),
                      ),
                      marco(fecha, tema.colorScheme.primary, 20),
                      marco(vence, aparencia.saida, 20),
                      if (!dia.isBefore(inicio) && !dia.isAfter(vence))
                        Positioned(
                          left: (posicao(dia) * largura - 6).clamp(
                            0,
                            largura - 12,
                          ),
                          top: 8,
                          child: Container(
                            key: const Key('hoje_na_regua'),
                            width: 12,
                            height: 12,
                            decoration: BoxDecoration(
                              color: tema.colorScheme.secondary,
                              shape: .circle,
                              border: Border.all(
                                color: tema.colorScheme.surface,
                                width: 2,
                              ),
                            ),
                          ),
                        ),
                    ],
                  ),
                );
              },
            ),
            const SizedBox(height: 8),
            Row(
              children: [
                Expanded(
                  child: Text(
                    'Fecha ${diaEMes(fatura.fechamento)}',
                    style: tema.textTheme.bodyMedium?.copyWith(
                      color: tema.colorScheme.primary,
                    ),
                  ),
                ),
                Text(
                  'Vence ${diaEMes(fatura.vencimento)}',
                  style: tema.textTheme.bodyMedium?.copyWith(
                    color: aparencia.saida,
                  ),
                ),
              ],
            ),
            const SizedBox(height: 12),
            Text(
              'Melhor dia de compra: dia ${cartao.diaFechamento}',
              key: const Key('melhor_dia'),
              style: tema.textTheme.bodyMedium,
            ),
            if (limite != null && disponivel != null) ...[
              const SizedBox(height: 12),
              ClipRRect(
                borderRadius: .circular(4),
                child: LinearProgressIndicator(
                  minHeight: 8,
                  value: limite <= 0
                      ? 0
                      : (1 - disponivel / limite).clamp(0.0, 1.0),
                  backgroundColor: tema.colorScheme.outlineVariant,
                ),
              ),
              const SizedBox(height: 6),
              // Wrap: com fonte grande, o "de" e o limite descem para a linha de baixo em vez de estourar
              Wrap(
                crossAxisAlignment: .center,
                children: [
                  const Text('Disponível '),
                  Valor(disponivel, oculto: oculto),
                  Text(
                    ' de ',
                    style: TextStyle(color: tema.colorScheme.onSurfaceVariant),
                  ),
                  Valor(
                    limite,
                    oculto: oculto,
                    estilo: TextStyle(color: tema.colorScheme.onSurfaceVariant),
                  ),
                ],
              ),
            ],
          ],
        ),
      ),
    );
  }
}

class _Situacao extends StatelessWidget {
  const _Situacao({required this.situacao});

  final SituacaoDaFatura situacao;

  @override
  Widget build(BuildContext context) {
    final tema = Theme.of(context);
    final (fundo, frente) = switch (situacao) {
      SituacaoDaFatura.vencida => (
        tema.colorScheme.errorContainer,
        tema.colorScheme.onErrorContainer,
      ),
      SituacaoDaFatura.paga => (
        tema.colorScheme.primaryContainer,
        tema.colorScheme.onPrimaryContainer,
      ),
      _ => (tema.colorScheme.surfaceContainerHigh, tema.colorScheme.onSurface),
    };
    return Container(
      padding: const .symmetric(horizontal: 10, vertical: 4),
      decoration: BoxDecoration(color: fundo, borderRadius: .circular(12)),
      child: Text(
        nomeDaSituacao(situacao),
        key: const Key('situacao_da_fatura'),
        style: tema.textTheme.labelMedium?.copyWith(color: frente),
      ),
    );
  }
}

/// O total da fatura, o que ja' foi pago e o que falta, com o botao de pagar.
class _ResumoDaFatura extends StatelessWidget {
  const _ResumoDaFatura({
    required this.fatura,
    required this.oculto,
    required this.aoPagar,
  });

  final Fatura fatura;
  final bool oculto;
  final VoidCallback? aoPagar;

  @override
  Widget build(BuildContext context) {
    final tema = Theme.of(context);
    final suave = tema.textTheme.bodyMedium?.copyWith(
      color: tema.colorScheme.onSurfaceVariant,
    );
    return Row(
      crossAxisAlignment: .end,
      children: [
        Expanded(
          child: Column(
            crossAxisAlignment: .start,
            children: [
              Text('Falta pagar', style: suave),
              // o pagamento marcado ainda nao saiu: ate' la' o valor continua devido
              Valor(
                fatura.restante + fatura.agendado,
                key: const Key('restante'),
                oculto: oculto,
                estilo: tema.textTheme.headlineSmall,
              ),
              if (fatura.pago > 0)
                Wrap(
                  crossAxisAlignment: .center,
                  children: [
                    Text('Pago ', style: suave),
                    Valor(fatura.pago, oculto: oculto, estilo: suave),
                    Text(' de ', style: suave),
                    Valor(fatura.valor, oculto: oculto, estilo: suave),
                  ],
                ),
              if (fatura.agendado > 0)
                Wrap(
                  key: const Key('agendado'),
                  crossAxisAlignment: .center,
                  children: [
                    Text('Com pagamento marcado: ', style: suave),
                    Valor(fatura.agendado, oculto: oculto, estilo: suave),
                  ],
                ),
            ],
          ),
        ),
        if (aoPagar != null)
          FilledButton.icon(
            key: const Key('pagar_fatura'),
            onPressed: aoPagar,
            icon: const Icon(Icons.check),
            label: const Text('Pagar'),
          ),
      ],
    );
  }
}

class _LinhaDaFatura extends StatelessWidget {
  const _LinhaDaFatura({
    required this.movimento,
    required this.categoria,
    required this.oculto,
    required this.hoje,
    required this.aoExcluirCompra,
  });

  final Movimento movimento;
  final Categoria? categoria;
  final bool oculto;
  final DateTime hoje;
  final VoidCallback? aoExcluirCompra;

  @override
  Widget build(BuildContext context) {
    final m = movimento;
    final titulo = m.descricao.isNotEmpty
        ? m.descricao
        : (categoria?.dados.nome ?? 'Sem categoria');
    final parcela = m.parcela != null && m.parcelas != null
        ? ' · parcela ${m.parcela}/${m.parcelas}'
        : '';
    return ListTile(
      key: Key('na_fatura_${m.id}'),
      contentPadding: const .symmetric(horizontal: 20),
      leading: Marca(cor: categoria?.dados.cor, icone: categoria?.dados.icone),
      title: Text(titulo, maxLines: 1, overflow: .ellipsis),
      subtitle: Text('${diaCurto(m.data, hoje)}$parcela'),
      trailing: Valor(
        naLinha: true,
        m.valor,
        oculto: oculto,
        comCor: m.valor > 0,
      ),
      onLongPress: aoExcluirCompra,
      onTap: aoExcluirCompra == null
          ? null
          : () => showModalBottomSheet<void>(
              context: context,
              showDragHandle: true,
              builder: (contexto) => SafeArea(
                child: Column(
                  mainAxisSize: .min,
                  children: [
                    ListTile(
                      title: Text(titulo),
                      subtitle: Text(
                        'Compra em ${m.parcelas} parcelas. Excluir tira todas, inclusive as que ainda vão cair.',
                      ),
                    ),
                    ListTile(
                      key: const Key('excluir_compra'),
                      leading: const Icon(Icons.delete_outline),
                      title: const Text('Excluir a compra inteira'),
                      onTap: () {
                        Navigator.pop(contexto);
                        aoExcluirCompra!();
                      },
                    ),
                  ],
                ),
              ),
            ),
    );
  }
}

/// Pagar a fatura: de qual conta, quanto (o que falta, ou parte) e em que dia. Vira transferencia para o cartao.
class _Pagar extends StatefulWidget {
  const _Pagar({
    required this.sessao,
    required this.cartao,
    required this.fatura,
  });

  final Sessao sessao;
  final Conta cartao;
  final Fatura fatura;

  @override
  State<_Pagar> createState() => _EstadoDePagar();
}

class _EstadoDePagar extends State<_Pagar>
    with UmaDeCadaVez, NaoPerdeODigitado {
  late int _valor = widget.fatura.restante;
  late String? _de = _pagadoraInicial();
  String? _erro;

  String? _pagadoraInicial() {
    final contas = _pagadoras;
    final preferida = widget.cartao.dados.contaPagamento;
    if (contas.any((c) => c.id == preferida)) return preferida;
    return contas.isEmpty ? null : contas.first.id;
  }

  List<Conta> get _pagadoras =>
      widget.sessao.contasEmUso.where((c) => c.dados.tipo != .cartao).toList();

  Future<void> _confirmar() async {
    final de = _de;
    if (de == null || _valor <= 0) return;
    await umaVez(() async {
      setState(() => _erro = null);
      await widget.sessao.nucleo.salvarTransferencia(
        widget.sessao.espaco,
        null,
        DadosDaTransferencia(
          origem: de,
          destino: widget.cartao.id,
          valor: _valor,
          data: widget.sessao.hoje,
          descricao: 'Fatura de ${mesDaFatura(widget.fatura.mes)}',
        ),
      );
      await widget.sessao.depoisDeGravar();
      sair(true);
    }, aoFalhar: (erro) => setState(() => _erro = textoDaFalha(erro)));
  }

  @override
  Object? get digitado => (_valor, _de);

  @override
  Widget build(BuildContext context) => guardado(_tela(context));

  Widget _tela(BuildContext context) {
    final tema = Theme.of(context);
    final pagadoras = _pagadoras;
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
            'Pagar a fatura de ${mesDaFatura(widget.fatura.mes)}',
            style: tema.textTheme.titleLarge,
          ),
          const SizedBox(height: 16),
          if (pagadoras.isEmpty)
            const Text('Crie uma conta que não seja cartão para pagar.')
          else
            DropdownButtonFormField<String>(
              key: const Key('pagar_de'),
              isExpanded: true,
              initialValue: _de,
              decoration: const InputDecoration(labelText: 'Pagar com'),
              items: [
                for (final c in pagadoras)
                  DropdownMenuItem(value: c.id, child: Text(c.dados.nome)),
              ],
              onChanged: (id) => setState(() => _de = id),
            ),
          const SizedBox(height: 16),
          CampoDeValor(
            key: const Key('valor_do_pagamento'),
            centavos: _valor,
            rotulo: 'Valor',
            aoMudar: (centavos) => setState(() => _valor = centavos),
          ),
          // pagar a mais e' permitido (o banco aceita), mas um zero a mais no valor tambem cai aqui: fica dito
          if (_valor > widget.fatura.restante)
            Padding(
              key: const Key('pagamento_a_mais'),
              padding: const .only(top: 8),
              child: Text(
                '${dinheiro(_valor - widget.fatura.restante)} a mais que o que '
                'falta: fica de crédito para as próximas faturas.',
                style: TextStyle(color: tema.colorScheme.tertiary),
              ),
            ),
          if (_erro != null)
            Padding(
              padding: const .only(top: 8),
              child: Text(
                _erro!,
                style: TextStyle(color: tema.colorScheme.error),
              ),
            ),
          const SizedBox(height: 16),
          FilledButton(
            key: const Key('confirmar_pagamento'),
            onPressed: ocupado || _de == null || _valor <= 0
                ? null
                : _confirmar,
            child: const Text('Lançar o pagamento'),
          ),
        ],
      ),
    );
  }
}
