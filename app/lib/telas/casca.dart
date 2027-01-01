// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

import 'dart:async';

import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../comandos.dart';
import '../pecas.dart';
import '../sessao.dart';
import 'agenda.dart';
import 'ajustes.dart';
import 'avisos.dart';
import 'backup.dart';
import 'caixa.dart';
import 'categorias.dart';
import 'contas.dart';
import 'importar.dart';
import 'inicio.dart';
import 'lancar.dart';
import 'paleta.dart';
import 'plano.dart';
import 'regras.dart';
import 'saida.dart';

const List<(String, IconData, IconData)> _destinos = [
  ('Início', Icons.home_outlined, Icons.home),
  ('Agenda', Icons.calendar_month_outlined, Icons.calendar_month),
  ('Plano', Icons.donut_large_outlined, Icons.donut_large),
  (
    'Contas',
    Icons.account_balance_wallet_outlined,
    Icons.account_balance_wallet,
  ),
  ('Ajustes', Icons.settings_outlined, Icons.settings),
];

/// O bloqueio foi pedido e espera a gravacao que esta' em curso.
class _Espera extends StatelessWidget {
  const _Espera();

  @override
  Widget build(BuildContext context) {
    final cores = Theme.of(context).colorScheme;
    return SafeArea(
      child: Align(
        alignment: .topCenter,
        child: Padding(
          padding: const .all(16),
          child: Material(
            color: cores.inverseSurface,
            borderRadius: .circular(12),
            elevation: 6,
            child: Padding(
              padding: const .symmetric(horizontal: 20, vertical: 14),
              child: Text(
                'Terminando de gravar para bloquear.',
                style: TextStyle(color: cores.onInverseSurface),
              ),
            ),
          ),
        ),
      ),
    );
  }
}

/// A moldura do aplicativo aberto: os cinco destinos, o botao de lancar e, nos dados de exemplo, a faixa que
/// avisa. No bolso os destinos ficam embaixo; na janela larga, num trilho ao lado.
class Casca extends StatefulWidget {
  const Casca({super.key, required this.sessao});

  final Sessao sessao;

  @override
  State<Casca> createState() => _EstadoDaCasca();
}

class _EstadoDaCasca extends State<Casca> {
  int _destino = 0;

  final _busca = PedidoDeBusca();
  bool _bloqueando = false;

  Sessao get _sessao => widget.sessao;

  /// Os atalhos e a paleta sao do computador.
  bool get _comTeclado => _sessao.janela.existe;

  @override
  void initState() {
    super.initState();
    if (_comTeclado) FocusManager.instance.addLateKeyEventHandler(_aoTeclar);
  }

  @override
  void dispose() {
    FocusManager.instance.removeLateKeyEventHandler(_aoTeclar);
    _busca.dispose();
    super.dispose();
  }

  void _ir(int destino) => setState(() => _destino = destino);

  void _buscar([String? texto]) {
    _ir(0);
    _busca.pedir(texto);
  }

  /// Bloquear pelo teclado vale de qualquer tela: espera o que ela esta' gravando e, com algo digitado, pergunta antes.
  Future<void> _bloquear() async {
    if (_bloqueando) return;
    _bloqueando = true;
    // a espera que se nota diz o que esta' havendo, senao o atalho parece que nao fez nada. Por cima de tudo, e nao no pe'
    // da tela: la' ele ficaria atras de uma folha aberta, ou tiraria da vista o erro da gravacao que falhou
    final porCima = Navigator.of(context).overlay;
    OverlayEntry? espera;
    final aviso = Timer(const Duration(milliseconds: 300), () {
      if (!mounted || porCima == null) return;
      porCima.insert(espera = OverlayEntry(builder: (_) => const _Espera()));
    });
    void terminou() {
      aviso.cancel();
      espera
        ?..remove()
        ..dispose();
      espera = null;
    }

    try {
      final pode = await nadaSePerde(_sessao, () {
        terminou();
        return mounted ? context : null;
      });
      // trancou sozinho durante a espera
      if (pode && mounted && _sessao.fase == .aberta) await _sessao.bloquear();
    } finally {
      terminou();
      _bloqueando = false;
    }
  }

  static const _digitos = [
    LogicalKeyboardKey.digit1,
    LogicalKeyboardKey.digit2,
    LogicalKeyboardKey.digit3,
    LogicalKeyboardKey.digit4,
    LogicalKeyboardKey.digit5,
  ];

  List<Comando> _comandos() {
    final oculto = _sessao.preferencias.ocultarValores;
    final exemplo = _sessao.demonstracao;
    return [
      Comando(
        nome: 'Lançar',
        icone: Icons.add,
        chave: 'lancar',
        tecla: LogicalKeyboardKey.keyN,
        termos: 'novo gasto despesa receita transferir',
        fazer: () => unawaited(abrirLancar(context, _sessao)),
      ),
      Comando(
        nome: 'Buscar lançamento',
        icone: Icons.search,
        chave: 'buscar',
        tecla: LogicalKeyboardKey.keyF,
        termos: 'procurar achar',
        fazer: _buscar,
      ),
      Comando(
        nome: 'Importar extrato',
        icone: Icons.upload_file,
        chave: 'importar',
        tecla: LogicalKeyboardKey.keyI,
        termos: 'ofx csv banco planilha arquivo',
        fazer: () => unawaited(abrirImportar(context, _sessao)),
      ),
      Comando(
        nome: 'A confirmar',
        icone: Icons.inbox_outlined,
        chave: 'caixa',
        termos: 'caixa importados',
        fazer: () => unawaited(abrirCaixa(context, _sessao)),
      ),
      Comando(
        nome: oculto ? 'Mostrar os valores' : 'Esconder os valores',
        icone: oculto
            ? Icons.visibility_outlined
            : Icons.visibility_off_outlined,
        chave: 'esconder',
        tecla: LogicalKeyboardKey.keyH,
        porCima: true,
        fazer: () => unawaited(_sessao.preferencias.ocultar(!oculto)),
      ),
      Comando(
        nome: exemplo ? 'Sair dos dados de exemplo' : 'Bloquear agora',
        icone: exemplo ? Icons.logout : Icons.lock_outline,
        chave: 'bloquear',
        tecla: LogicalKeyboardKey.keyL,
        termos: 'trancar fechar',
        porCima: true,
        fazer: () => unawaited(_bloquear()),
      ),
      for (final (i, (nome, icone, _)) in _destinos.indexed)
        Comando(
          nome: nome,
          icone: icone,
          chave: 'destino_$i',
          tecla: _digitos[i],
          termos: 'ir para',
          fazer: () => _ir(i),
        ),
      for (final conta in _sessao.contasEmUso)
        Comando(
          nome: conta.dados.nome,
          icone: conta.dados.tipo == .cartao
              ? Icons.credit_card
              : Icons.account_balance_outlined,
          chave: 'conta_${conta.dados.nome}',
          termos: conta.dados.tipo == .cartao ? 'cartao fatura' : 'conta',
          fazer: () => unawaited(abrirConta(context, _sessao, conta)),
        ),
      if (!exemplo)
        Comando(
          nome: 'Backup dos dados',
          icone: Icons.backup_outlined,
          chave: 'backup',
          termos: 'copia seguranca restaurar',
          fazer: () => unawaited(abrirTelaDoBackup(context, _sessao)),
        ),
      Comando(
        nome: 'Categorias',
        icone: Icons.label_outline,
        chave: 'categorias',
        fazer: () => unawaited(abrirCategorias(context, _sessao)),
      ),
      Comando(
        nome: 'Regras de categoria',
        icone: Icons.rule,
        chave: 'regras',
        fazer: () => unawaited(
          Navigator.of(context).push<void>(
            MaterialPageRoute(builder: (_) => TelaRegras(sessao: _sessao)),
          ),
        ),
      ),
    ];
  }

  /// O que se faz com o texto escrito na paleta, que nao e' nome de comando nenhum.
  List<Comando> _comOTexto(String texto) => [
    Comando(
      nome: 'Lançar “$texto”',
      icone: Icons.add,
      chave: 'lancar_texto',
      fazer: () => unawaited(abrirLancar(context, _sessao, linha: texto)),
    ),
    Comando(
      nome: 'Buscar “$texto”',
      icone: Icons.search,
      chave: 'buscar_texto',
      fazer: () => _buscar(texto),
    ),
  ];

  Future<void> _abrirPaleta() async {
    final comando = await abrirPaleta(
      context,
      comandos: _comandos(),
      livres: _comOTexto,
    );
    // o bloqueio pode ter vindo com a paleta aberta
    if (mounted && _sessao.fase == .aberta) comando?.fazer();
  }

  /// So' chega aqui a tecla que nenhum campo usou.
  KeyEventResult _aoTeclar(KeyEvent evento) {
    if (evento is! KeyDownEvent || _sessao.fase != .aberta || !soComCtrl()) {
      return .ignored;
    }
    final tecla = evento.logicalKey;
    final comando = _comandos().where((c) => c.tecla == tecla).firstOrNull;
    if (comando == null && tecla != teclaDaPaleta) return .ignored;
    // algo por cima da casca: um formulario, um dialogo
    if (Navigator.of(context).canPop() && comando?.porCima != true) {
      ScaffoldMessenger.of(context)
        ..hideCurrentSnackBar()
        ..showSnackBar(
          const SnackBar(
            content: Text('Feche esta tela (Esc) para usar o atalho.'),
          ),
        );
      return .handled;
    }
    if (comando == null) {
      unawaited(_abrirPaleta());
    } else {
      comando.fazer();
    }
    return .handled;
  }

  @override
  Widget build(BuildContext context) {
    final tema = Theme.of(context);
    final tela = MediaQuery.sizeOf(context);
    // no celular deitado o trilho com os cinco destinos nao cabe na altura: eles ficam embaixo
    final larga = tela.width >= larguraDeJanela && !telaDeitada(context);
    // com o teclado do sistema aberto o botao flutuaria por cima da lista, tapando valor
    final comTeclado = MediaQuery.viewInsetsOf(context).bottom > 0;
    final lancar = FloatingActionButton.extended(
      key: const Key('lancar'),
      tooltip: _comTeclado ? 'Lançar (Ctrl+N)' : null,
      onPressed: () => abrirLancar(context, _sessao),
      icon: const Icon(Icons.add),
      label: const Text('Lançar'),
    );
    final faixas = <Widget>[
      if (_sessao.demonstracao)
        Material(
          color: tema.colorScheme.tertiaryContainer,
          child: Padding(
            padding: const .fromLTRB(16, 6, 8, 6),
            child: Row(
              children: [
                Icon(
                  Icons.science_outlined,
                  size: 20,
                  color: tema.colorScheme.onTertiaryContainer,
                ),
                const SizedBox(width: 12),
                Expanded(
                  child: Text(
                    'Dados de exemplo. Nada aqui é seu, e nada fica gravado.',
                    key: const Key('faixa_de_exemplo'),
                    style: tema.textTheme.bodyMedium?.copyWith(
                      color: tema.colorScheme.onTertiaryContainer,
                    ),
                  ),
                ),
                TextButton(
                  key: const Key('sair_da_faixa'),
                  style: TextButton.styleFrom(
                    foregroundColor: tema.colorScheme.onTertiaryContainer,
                  ),
                  onPressed: () => unawaited(_sessao.bloquear()),
                  child: const Text('Sair'),
                ),
              ],
            ),
          ),
        ),
      // o que a entrega da fila de avisos do banco trouxe (ou deixou de fora), ate' quem usa dispensar
      if (_sessao.entregaDosAvisos != null || _sessao.falhaDosAvisos != null)
        FaixaDosAvisos(sessao: _sessao),
      if (!_sessao.demonstracao && !_sessao.preferencias.fraseConferida)
        Material(
          color: tema.colorScheme.errorContainer,
          child: Padding(
            padding: const .fromLTRB(16, 6, 8, 6),
            child: Row(
              children: [
                Icon(
                  Icons.key_outlined,
                  size: 20,
                  color: tema.colorScheme.onErrorContainer,
                ),
                const SizedBox(width: 12),
                Expanded(
                  child: Text(
                    'A frase de recuperação ainda não foi anotada e conferida.',
                    key: const Key('faixa_da_frase'),
                    style: tema.textTheme.bodyMedium?.copyWith(
                      color: tema.colorScheme.onErrorContainer,
                    ),
                  ),
                ),
                TextButton(
                  key: const Key('anotar_a_frase'),
                  onPressed: () => Navigator.of(context).push<void>(
                    MaterialPageRoute(
                      builder: (_) => TelaNovaFrase(sessao: _sessao),
                    ),
                  ),
                  child: const Text('Anotar'),
                ),
              ],
            ),
          ),
        ),
    ];
    final corpo = Column(
      children: [
        // com a letra grande numa tela pequena as faixas tomariam tudo: passam a rolar
        if (faixas.isNotEmpty)
          ConstrainedBox(
            key: const Key('faixas'),
            constraints: BoxConstraints(maxHeight: tela.height * 0.4),
            child: SingleChildScrollView(
              child: Column(mainAxisSize: .min, children: faixas),
            ),
          ),
        Expanded(
          child: IndexedStack(
            index: _destino,
            children: [
              for (final (i, destino) in [
                TelaInicio(sessao: _sessao, pedido: _busca),
                TelaAgenda(sessao: _sessao),
                TelaPlano(sessao: _sessao),
                TelaContas(sessao: _sessao),
                TelaAjustes(sessao: _sessao),
              ].indexed)
                // o escondido espera para ler: a roda dele, girando fora da vista, gastaria bateria a' toa
                TickerMode(enabled: i == _destino, child: destino),
            ],
          ),
        ),
      ],
    );
    if (larga) {
      return Scaffold(
        body: SafeArea(
          child: Row(
            children: [
              NavigationRail(
                scrollable: true,
                extended: tela.width >= larguraDoTrilhoAberto,
                labelType: tela.width >= larguraDoTrilhoAberto ? .none : .all,
                leading: Padding(
                  padding: const .symmetric(vertical: 12),
                  child: lancar,
                ),
                trailing: _comTeclado
                    ? IconButton(
                        key: const Key('abrir_paleta'),
                        tooltip: 'Tudo pelo teclado (Ctrl+K)',
                        icon: const Icon(Icons.keyboard_outlined),
                        onPressed: () => unawaited(_abrirPaleta()),
                      )
                    : null,
                selectedIndex: _destino,
                onDestinationSelected: _ir,
                destinations: [
                  for (final (nome, icone, cheio) in _destinos)
                    NavigationRailDestination(
                      icon: Icon(icone),
                      selectedIcon: Icon(cheio),
                      label: Text(nome),
                    ),
                ],
              ),
              const VerticalDivider(width: 1),
              Expanded(child: corpo),
            ],
          ),
        ),
      );
    }
    return Scaffold(
      body: SafeArea(bottom: false, child: corpo),
      floatingActionButton: _destino < _destinos.length - 1 && !comTeclado
          ? lancar
          : null,
      bottomNavigationBar: NavigationBar(
        selectedIndex: _destino,
        onDestinationSelected: _ir,
        destinations: [
          for (final (nome, icone, cheio) in _destinos)
            NavigationDestination(
              icon: Icon(icone),
              selectedIcon: Icon(cheio),
              label: nome,
            ),
        ],
      ),
    );
  }
}
