// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

import 'dart:math';

import 'package:material_ui/material_ui.dart';

import '../pecas.dart';

/// Mostra as palavras da frase de recuperacao, numeradas, para quem usa anotar.
class MostrarFrase extends StatelessWidget {
  const MostrarFrase({super.key, required this.frase, required this.aoAnotar});

  /// As palavras separadas por um espaco.
  final String frase;
  final VoidCallback aoAnotar;

  @override
  Widget build(BuildContext context) {
    final tema = Theme.of(context);
    final palavras = frase.split(' ');
    return Coluna(
      child: Column(
        children: [
          Expanded(
            child: ListView(
              padding: const .fromLTRB(24, 8, 24, 16),
              children: [
                Text(
                  'Anote a frase de recuperação',
                  style: tema.textTheme.headlineSmall,
                ),
                const SizedBox(height: 8),
                Text(
                  'Se você esquecer o PIN, só estas ${palavras.length} palavras, nesta ordem, abrem os seus dados. '
                  'Anote no papel e guarde longe do aparelho. Ninguém mais tem essa frase.',
                  style: tema.textTheme.bodyMedium?.copyWith(
                    color: tema.colorScheme.onSurfaceVariant,
                  ),
                ),
                const SizedBox(height: 20),
                LayoutBuilder(
                  builder: (context, espaco) {
                    final colunas = espaco.maxWidth >= 480 ? 3 : 2;
                    final largura =
                        (espaco.maxWidth - (colunas - 1) * 8) / colunas;
                    return Wrap(
                      spacing: 8,
                      runSpacing: 8,
                      children: [
                        for (final (i, palavra) in palavras.indexed)
                          SizedBox(
                            width: largura,
                            child: _Palavra(numero: i + 1, palavra: palavra),
                          ),
                      ],
                    );
                  },
                ),
              ],
            ),
          ),
          // fora da lista: o botao fica a' vista sem precisar rolar
          Padding(
            padding: const .fromLTRB(24, 8, 24, 16),
            child: SizedBox(
              width: double.infinity,
              child: FilledButton(
                onPressed: aoAnotar,
                child: Text('Anotei as ${palavras.length} palavras'),
              ),
            ),
          ),
        ],
      ),
    );
  }
}

class _Palavra extends StatelessWidget {
  const _Palavra({required this.numero, required this.palavra});

  final int numero;
  final String palavra;

  @override
  Widget build(BuildContext context) {
    final tema = Theme.of(context);
    return Container(
      padding: const .symmetric(horizontal: 12, vertical: 10),
      decoration: BoxDecoration(
        color: tema.colorScheme.surfaceContainer,
        borderRadius: .circular(10),
      ),
      child: Row(
        children: [
          SizedBox(
            width: 26,
            child: Text(
              '$numero',
              style: tema.textTheme.labelMedium?.copyWith(
                color: tema.colorScheme.onSurfaceVariant,
              ),
            ),
          ),
          Expanded(
            child: Text(
              palavra,
              key: Key('palavra_$numero'),
              style: tema.textTheme.titleMedium,
              maxLines: 1,
              overflow: .ellipsis,
            ),
          ),
        ],
      ),
    );
  }
}

/// Quantas palavras da frase quem usa confere antes de seguir.
const int palavrasConferidas = 3;

/// Confere a anotacao: pede algumas palavras da frase pela posicao, cada uma entre quatro opcoes.
class ConferirFrase extends StatefulWidget {
  const ConferirFrase({
    super.key,
    required this.frase,
    required this.aoConferir,
    required this.aoVerDeNovo,
    this.sorteio,
  });

  final String frase;
  final VoidCallback aoConferir;
  final VoidCallback aoVerDeNovo;

  /// De onde saem as posicoes pedidas e a ordem das opcoes; o teste passa um sorteio conhecido.
  final Random? sorteio;

  @override
  State<ConferirFrase> createState() => _EstadoDeConferirFrase();
}

class _EstadoDeConferirFrase extends State<ConferirFrase> {
  late final List<String> _palavras = widget.frase.split(' ');
  late final List<int> _posicoes;
  late final List<List<String>> _opcoes;
  final Map<int, String> _escolhas = {};
  bool _errou = false;

  @override
  void initState() {
    super.initState();
    final sorteio = widget.sorteio ?? Random.secure();
    final todas = List<int>.generate(_palavras.length, (i) => i)
      ..shuffle(sorteio);
    _posicoes = todas.take(palavrasConferidas).toList()..sort();
    _opcoes = [
      for (final posicao in _posicoes)
        ({..._outras(posicao, sorteio), _palavras[posicao]}.toList()
          ..shuffle(sorteio)),
    ];
  }

  /// Tres palavras da frase diferentes da palavra da posicao.
  Set<String> _outras(int posicao, Random sorteio) {
    final diferentes = _palavras.toSet()..remove(_palavras[posicao]);
    return (diferentes.toList()..shuffle(sorteio)).take(3).toSet();
  }

  void _conferir() {
    final certo = _posicoes.every((p) => _escolhas[p] == _palavras[p]);
    if (certo) {
      widget.aoConferir();
    } else {
      setState(() {
        _errou = true;
        _escolhas.clear();
      });
    }
  }

  @override
  Widget build(BuildContext context) {
    final tema = Theme.of(context);
    return Coluna(
      child: Column(
        children: [
          Expanded(
            child: ListView(
              padding: const .fromLTRB(24, 8, 24, 16),
              children: [
                Text('Confira a anotação', style: tema.textTheme.headlineSmall),
                const SizedBox(height: 8),
                Text(
                  'Escolha a palavra de cada posição, como está no seu papel.',
                  style: tema.textTheme.bodyMedium?.copyWith(
                    color: tema.colorScheme.onSurfaceVariant,
                  ),
                ),
                for (final (i, posicao) in _posicoes.indexed) ...[
                  const SizedBox(height: 20),
                  Text(
                    'Palavra ${posicao + 1}',
                    style: tema.textTheme.titleMedium,
                  ),
                  const SizedBox(height: 8),
                  Wrap(
                    spacing: 8,
                    runSpacing: 4,
                    children: [
                      for (final opcao in _opcoes[i])
                        ChoiceChip(
                          key: Key('opcao_${posicao + 1}_$opcao'),
                          // sem o visto: marcar nao muda o tamanho da ficha nem empurra as vizinhas
                          showCheckmark: false,
                          label: Text(opcao),
                          selected: _escolhas[posicao] == opcao,
                          onSelected: (_) => setState(() {
                            _escolhas[posicao] = opcao;
                            _errou = false;
                          }),
                        ),
                    ],
                  ),
                ],
                const SizedBox(height: 20),
                if (_errou)
                  Padding(
                    padding: const .only(bottom: 12),
                    child: Text(
                      'Alguma palavra não bate com a frase. Veja a frase de novo e confira o papel.',
                      style: tema.textTheme.bodyMedium?.copyWith(
                        color: tema.colorScheme.error,
                      ),
                    ),
                  ),
              ],
            ),
          ),
          Padding(
            padding: const .fromLTRB(24, 8, 24, 8),
            child: Column(
              crossAxisAlignment: .stretch,
              children: [
                FilledButton(
                  onPressed: _escolhas.length == _posicoes.length
                      ? _conferir
                      : null,
                  child: const Text('Conferir'),
                ),
                const SizedBox(height: 4),
                TextButton(
                  onPressed: widget.aoVerDeNovo,
                  child: const Text('Ver a frase de novo'),
                ),
              ],
            ),
          ),
        ],
      ),
    );
  }
}
