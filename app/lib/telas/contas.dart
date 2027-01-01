// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

import 'package:material_ui/material_ui.dart';

import '../limites.dart';
import '../nucleo.dart';
import '../pecas.dart';
import '../sessao.dart';
import '../textos.dart';
import '../uma_vez.dart';
import 'cartao.dart';
import 'desfazer.dart';
import 'escolhas.dart';
import 'importar.dart';

/// Abre a [conta] (o cartao com os dias abre a fatura; dali se chega a' edicao) ou, sem ela, a criacao de uma.
Future<void> abrirConta(BuildContext context, Sessao sessao, [Conta? conta]) {
  final comFatura =
      conta != null &&
      conta.dados.tipo == .cartao &&
      conta.dados.diaFechamento != null &&
      conta.dados.diaVencimento != null;
  return Navigator.of(context).push<void>(
    MaterialPageRoute(
      builder: (_) => comFatura
          ? TelaCartao(sessao: sessao, conta: conta)
          : TelaConta(sessao: sessao, conta: conta),
    ),
  );
}

/// As contas do espaco, cada uma com o saldo, e o caminho para criar e alterar.
class TelaContas extends StatelessWidget {
  const TelaContas({super.key, required this.sessao});

  final Sessao sessao;

  Future<void> _abrir(BuildContext context, [Conta? conta]) =>
      abrirConta(context, sessao, conta);

  @override
  Widget build(BuildContext context) {
    final tema = Theme.of(context);
    final oculto = sessao.preferencias.ocultarValores;
    final saldos = {
      for (final s in sessao.posicao?.contas ?? const <SaldoDaConta>[])
        s.conta.id: s.saldo,
    };
    final emUso = sessao.contasEmUso;
    final arquivadas = sessao.contas.where((c) => c.dados.arquivada).toList();
    Widget linha(Conta conta) => ListTile(
      key: Key('conta_${conta.dados.nome}'),
      contentPadding: const .symmetric(horizontal: 20),
      leading: Marca(cor: conta.dados.cor, icone: conta.dados.icone),
      title: Text(conta.dados.nome),
      subtitle: Text(subtituloDaConta(conta.dados)),
      trailing: Valor(
        naLinha: true,
        // fora da posicao lida (a conta chegou depois da leitura): R$ --, nunca o saldo inicial como se fosse o atual
        saldos[conta.id],
        oculto: oculto,
        estilo: tema.textTheme.titleMedium,
      ),
      onTap: () => _abrir(context, conta),
    );
    return Coluna(
      largura: 720,
      child: ListView(
        padding: const .only(top: 8, bottom: 96),
        children: [
          Padding(
            padding: const .fromLTRB(20, 8, 20, 8),
            child: Row(
              children: [
                Expanded(
                  child: Text('Contas', style: tema.textTheme.headlineSmall),
                ),
                FilledButton.tonalIcon(
                  key: const Key('nova_conta'),
                  onPressed: () => _abrir(context),
                  icon: const Icon(Icons.add),
                  label: const Text('Nova conta'),
                ),
              ],
            ),
          ),
          for (final conta in emUso) linha(conta),
          const Divider(indent: 20, endIndent: 20),
          ListTile(
            contentPadding: const .symmetric(horizontal: 20),
            title: const Text('Total'),
            trailing: Valor(
              naLinha: true,
              sessao.posicao?.total,
              oculto: oculto,
              estilo: tema.textTheme.titleLarge,
            ),
          ),
          ListTile(
            key: const Key('importar_extrato'),
            contentPadding: const .symmetric(horizontal: 20),
            leading: const Icon(Icons.upload_file),
            title: const Text('Importar extrato'),
            subtitle: const Text(
              'O arquivo OFX ou CSV que o banco deixa baixar.',
            ),
            onTap: () => abrirImportar(context, sessao),
          ),
          if (arquivadas.isNotEmpty) ...[
            Padding(
              padding: const .fromLTRB(20, 24, 20, 4),
              child: Text(
                'Arquivadas',
                style: tema.textTheme.labelLarge?.copyWith(
                  color: tema.colorScheme.onSurfaceVariant,
                ),
              ),
            ),
            for (final conta in arquivadas) linha(conta),
          ],
        ],
      ),
    );
  }
}

/// Criar ou alterar uma conta.
class TelaConta extends StatefulWidget {
  const TelaConta({super.key, required this.sessao, this.conta});

  final Sessao sessao;
  final Conta? conta;

  @override
  State<TelaConta> createState() => _EstadoDaConta();
}

class _EstadoDaConta extends State<TelaConta>
    with UmaDeCadaVez, NaoPerdeODigitado {
  late final _nome = TextEditingController(text: widget.conta?.dados.nome);
  late TipoDeConta _tipo = widget.conta?.dados.tipo ?? .corrente;
  late int _saldo = widget.conta?.dados.saldoInicial ?? 0;
  late bool _negativo = _saldo < 0;
  late bool _arquivada = widget.conta?.dados.arquivada ?? false;
  late String? _cor = widget.conta?.dados.cor ?? 'azul';
  late String? _icone = widget.conta?.dados.icone ?? 'banco';
  late int? _fechamento = widget.conta?.dados.diaFechamento;
  late int? _vencimento = widget.conta?.dados.diaVencimento;
  // CALADO-OK: conta nova comeca com limite zero
  late int _limite = widget.conta?.dados.limite ?? 0;
  late String? _pagaCom = widget.conta?.dados.contaPagamento;
  String? _erro;

  /// As contas que podem pagar a fatura, e a que ja' paga mesmo que tenha sido arquivada ou virado cartao: o
  /// valor escolhido precisa estar na lista, e quem usa ve qual e' para poder trocar.
  List<Conta> _quemPodePagar() {
    final contas = [
      for (final c in widget.sessao.contasEmUso)
        if (c.dados.tipo != .cartao) c,
    ];
    final atual = widget.sessao.conta(_pagaCom);
    if (atual != null && !contas.any((c) => c.id == atual.id)) {
      contas.add(atual);
    }
    return contas;
  }

  @override
  void dispose() {
    _nome.dispose();
    super.dispose();
  }

  Future<void> _fazer(Future<void> Function() acao) => umaVez(() async {
    setState(() => _erro = null);
    await acao();
    await widget.sessao.depoisDeGravar();
    sair();
  }, aoFalhar: (erro) => setState(() => _erro = textoDaFalha(erro)));

  bool get _cartao => _tipo == .cartao;

  Future<void> _salvar() async {
    if (_cartao && (_fechamento == null || _vencimento == null)) {
      setState(
        () =>
            _erro = 'Escolha o dia em que a fatura fecha e o dia em que vence.',
      );
      return;
    }
    if (_cartao && _fechamento == _vencimento) {
      setState(() => _erro = textoDoErro('cartao.ciclo'));
      return;
    }
    await _fazer(
      () => widget.sessao.nucleo.salvarConta(
        widget.sessao.espaco,
        widget.conta,
        DadosDaConta(
          nome: _nome.text,
          tipo: _tipo,
          saldoInicial: _negativo ? -_saldo.abs() : _saldo.abs(),
          arquivada: _arquivada,
          cor: _cor,
          icone: _icone,
          // campo de cartao so' vai em cartao: trocar o tipo apaga os dias e o limite
          diaFechamento: _cartao ? _fechamento : null,
          diaVencimento: _cartao ? _vencimento : null,
          limite: _cartao && _limite > 0 ? _limite : null,
          contaPagamento: _cartao ? _pagaCom : null,
        ),
      ),
    );
  }

  Future<void> _excluir() {
    final avisos = ScaffoldMessenger.of(context);
    final conta = widget.conta!;
    return _fazer(() async {
      await widget.sessao.nucleo.excluir(.conta, conta.id);
      avisarExcluido(
        avisos,
        widget.sessao,
        'Conta "${conta.dados.nome}" excluída.',
        .conta,
        conta.id,
      );
    });
  }

  @override
  Object? get digitado => (
    _nome.text,
    _tipo,
    _saldo,
    _negativo,
    _arquivada,
    _cor,
    _icone,
    _fechamento,
    _vencimento,
    _limite,
    _pagaCom,
  );

  @override
  Widget build(BuildContext context) => guardado(_tela(context));

  Widget _tela(BuildContext context) {
    final tema = Theme.of(context);
    final nova = widget.conta == null;
    return Scaffold(
      appBar: AppBar(
        title: Text(nova ? 'Nova conta' : 'Alterar conta'),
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
              TextField(
                key: const Key('nome'),
                controller: _nome,
                autofocus: nova,
                textCapitalization: .sentences,
                maxLength: nomeMaximo,
                decoration: const InputDecoration(
                  labelText: 'Nome',
                  counterText: '',
                ),
              ),
              const SizedBox(height: 16),
              Text('Tipo', style: tema.textTheme.titleSmall),
              const SizedBox(height: 8),
              Wrap(
                spacing: 8,
                children: [
                  for (final tipo in TipoDeConta.values)
                    ChoiceChip(
                      showCheckmark: false,
                      label: Text(nomeDoTipoDeConta(tipo)),
                      selected: _tipo == tipo,
                      onSelected: (_) => setState(() => _tipo = tipo),
                    ),
                ],
              ),
              if (_cartao) ...[
                const SizedBox(height: 16),
                _DiasDoCartao(
                  fechamento: _fechamento,
                  vencimento: _vencimento,
                  aoMudar: (fechamento, vencimento) => setState(() {
                    _fechamento = fechamento;
                    _vencimento = vencimento;
                  }),
                ),
                const SizedBox(height: 16),
                CampoDeValor(
                  key: const Key('limite'),
                  centavos: _limite,
                  rotulo: 'Limite (opcional)',
                  aoMudar: (centavos) => _limite = centavos,
                ),
                const SizedBox(height: 16),
                DropdownButtonFormField<String?>(
                  key: const Key('paga_com'),
                  isExpanded: true,
                  // conta que ainda nao chegou do outro aparelho fica fora da lista; o salvar mantem a que esta' gravada
                  initialValue: widget.sessao.conta(_pagaCom) == null
                      ? null
                      : _pagaCom,
                  decoration: const InputDecoration(
                    labelText: 'Conta que paga a fatura',
                  ),
                  items: [
                    const DropdownMenuItem(value: null, child: Text('Nenhuma')),
                    for (final conta in _quemPodePagar())
                      DropdownMenuItem(
                        value: conta.id,
                        child: Text(
                          conta.dados.arquivada
                              ? '${conta.dados.nome} (arquivada)'
                              : conta.dados.nome,
                        ),
                      ),
                  ],
                  onChanged: (id) => setState(() => _pagaCom = id),
                ),
              ],
              const SizedBox(height: 16),
              CampoDeValor(
                key: const Key('saldo_inicial'),
                centavos: _saldo,
                rotulo: 'Saldo ao começar',
                aoMudar: (centavos) => _saldo = centavos,
              ),
              SwitchListTile(
                contentPadding: .zero,
                title: const Text('O saldo ao começar é uma dívida'),
                subtitle: const Text('Conta no vermelho ou fatura em aberto.'),
                value: _negativo,
                onChanged: (v) => setState(() => _negativo = v),
              ),
              const SizedBox(height: 8),
              EscolherAparencia(
                cor: _cor,
                icone: _icone,
                aoMudarCor: (cor) => setState(() => _cor = cor),
                aoMudarIcone: (icone) => setState(() => _icone = icone),
              ),
              if (!nova)
                SwitchListTile(
                  contentPadding: .zero,
                  title: const Text('Arquivada'),
                  subtitle: const Text(
                    'Sai das listas de escolha. Os lançamentos continuam.',
                  ),
                  value: _arquivada,
                  onChanged: (v) => setState(() => _arquivada = v),
                ),
            ],
          ),
        ),
      ),
      // fora da lista: o botao fica a' vista por mais comprido que o formulario seja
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

/// O dia do fechamento e o do vencimento, com a explicacao do melhor dia de compra.
class _DiasDoCartao extends StatelessWidget {
  const _DiasDoCartao({
    required this.fechamento,
    required this.vencimento,
    required this.aoMudar,
  });

  final int? fechamento;
  final int? vencimento;
  final void Function(int? fechamento, int? vencimento) aoMudar;

  @override
  Widget build(BuildContext context) {
    final tema = Theme.of(context);
    final dias = [
      for (var d = 1; d <= 31; d++)
        DropdownMenuItem(
          value: d,
          child: Text(d > 28 ? 'Dia $d (ou o último)' : 'Dia $d'),
        ),
    ];
    // o campo fechado divide a linha com o outro: nele vai so' o dia, sem a explicacao
    List<Widget> escolhido(BuildContext _) => [
      for (var d = 1; d <= 31; d++) Text('Dia $d'),
    ];
    final iguais = fechamento != null && fechamento == vencimento;
    return Column(
      crossAxisAlignment: .stretch,
      children: [
        Row(
          children: [
            Expanded(
              child: DropdownButtonFormField<int>(
                key: const Key('dia_fechamento'),
                isExpanded: true,
                initialValue: fechamento,
                decoration: const InputDecoration(labelText: 'Fecha no'),
                items: dias,
                selectedItemBuilder: escolhido,
                onChanged: (d) => aoMudar(d, vencimento),
              ),
            ),
            const SizedBox(width: 12),
            Expanded(
              child: DropdownButtonFormField<int>(
                key: const Key('dia_vencimento'),
                isExpanded: true,
                initialValue: vencimento,
                decoration: const InputDecoration(labelText: 'Vence no'),
                items: dias,
                selectedItemBuilder: escolhido,
                onChanged: (d) => aoMudar(fechamento, d),
              ),
            ),
          ],
        ),
        const SizedBox(height: 6),
        Text(
          iguais
              ? 'O fechamento e o vencimento precisam ser dias diferentes.'
              : fechamento == null
              ? 'Está na fatura do cartão: "fechamento" e "vencimento".'
              : 'Melhor dia de compra: dia $fechamento. O que for comprado a partir dele entra na fatura seguinte.',
          key: const Key('ajuda_dos_dias'),
          style: tema.textTheme.bodySmall?.copyWith(
            color: iguais
                ? tema.colorScheme.error
                : tema.colorScheme.onSurfaceVariant,
          ),
        ),
      ],
    );
  }
}
