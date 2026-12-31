// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../pecas.dart';
import '../sessao.dart';
import 'agenda.dart';
import 'ajustes.dart';
import 'avisos.dart';
import 'contas.dart';
import 'inicio.dart';
import 'lancar.dart';
import 'plano.dart';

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

  Sessao get _sessao => widget.sessao;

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
                TelaInicio(sessao: _sessao),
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
                extended: tela.width >= 1200,
                labelType: tela.width >= 1200 ? .none : .all,
                leading: Padding(
                  padding: const .symmetric(vertical: 12),
                  child: lancar,
                ),
                selectedIndex: _destino,
                onDestinationSelected: (i) => setState(() => _destino = i),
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
        onDestinationSelected: (i) => setState(() => _destino = i),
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
