// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../comandos.dart';
import '../limites.dart';
import 'fixas.dart' show semAcento;

/// Abre a paleta: escrever acha o comando, as setas andam, o Enter faz. Devolve o escolhido, que quem chamou faz depois
/// de ela fechar. [livres]: o que se pode fazer com o proprio texto escrito (lancar, buscar).
Future<Comando?> abrirPaleta(
  BuildContext context, {
  required List<Comando> comandos,
  required List<Comando> Function(String texto) livres,
}) => showDialog<Comando>(
  context: context,
  builder: (_) => _Paleta(comandos: comandos, livres: livres),
);

/// Os comandos que tem todas as palavras de [texto], primeiro os que comecam por ele. O texto com numero parece um gasto
/// (`mercado 84,90`): o que se faz com ele vem antes.
List<Comando> acharComandos(
  String texto,
  List<Comando> comandos,
  List<Comando> livres,
) {
  final procurado = semAcento(texto.trim());
  if (procurado.isEmpty) return comandos;
  final palavras = procurado.split(RegExp(r'\s+'));
  final comecam = <Comando>[];
  final tem = <Comando>[];
  for (final comando in comandos) {
    final nome = semAcento(comando.nome);
    final tudo = '$nome ${semAcento(comando.termos)}';
    if (!palavras.every(tudo.contains)) continue;
    (nome.startsWith(procurado) ? comecam : tem).add(comando);
  }
  final achados = [...comecam, ...tem];
  return procurado.contains(RegExp(r'\d'))
      ? [...livres, ...achados]
      : [...achados, ...livres];
}

class _Paleta extends StatefulWidget {
  const _Paleta({required this.comandos, required this.livres});

  final List<Comando> comandos;
  final List<Comando> Function(String texto) livres;

  @override
  State<_Paleta> createState() => _EstadoDaPaleta();
}

class _EstadoDaPaleta extends State<_Paleta> {
  final _texto = TextEditingController();
  final _escolhido = GlobalKey();
  late List<Comando> _achados = widget.comandos;
  int _indice = 0;
  bool _saiu = false;

  @override
  void dispose() {
    _texto.dispose();
    super.dispose();
  }

  void _procurar(String texto) => setState(() {
    _achados = acharComandos(
      texto,
      widget.comandos,
      texto.trim().isEmpty ? const [] : widget.livres(texto.trim()),
    );
    _indice = 0;
  });

  void _andar(int passo) {
    if (_achados.isEmpty) return;
    setState(() => _indice = (_indice + passo) % _achados.length);
    WidgetsBinding.instance.addPostFrameCallback((_) {
      final linha = _escolhido.currentContext;
      if (linha != null) Scrollable.ensureVisible(linha, alignment: 0.5);
    });
  }

  /// O segundo Enter chega com a paleta ja' saindo: sem isto, fecharia a tela de baixo.
  void _sair([Comando? comando]) {
    if (_saiu) return;
    _saiu = true;
    Navigator.of(context).pop(comando);
  }

  void _fazer(int indice) {
    if (indice < _achados.length) _sair(_achados[indice]);
  }

  KeyEventResult _tecla(FocusNode _, KeyEvent evento) {
    if (evento is KeyUpEvent) return .ignored;
    final tecla = evento.logicalKey;
    if (tecla == LogicalKeyboardKey.arrowDown) {
      _andar(1);
    } else if (tecla == LogicalKeyboardKey.arrowUp) {
      _andar(-1);
    } else if (tecla == LogicalKeyboardKey.enter ||
        tecla == LogicalKeyboardKey.numpadEnter) {
      if (evento is KeyDownEvent) _fazer(_indice);
    } else if (tecla == teclaDaPaleta && soComCtrl()) {
      if (evento is KeyDownEvent) _sair();
    } else {
      return .ignored;
    }
    return .handled;
  }

  @override
  Widget build(BuildContext context) {
    final tema = Theme.of(context);
    return Dialog(
      key: const Key('paleta'),
      // presa no alto: o campo nao anda quando a lista encolhe
      alignment: .topCenter,
      insetPadding: const .fromLTRB(24, 64, 24, 24),
      child: ConstrainedBox(
        constraints: const BoxConstraints(maxWidth: 560, maxHeight: 480),
        child: Focus(
          onKeyEvent: _tecla,
          child: Column(
            mainAxisSize: .min,
            children: [
              Padding(
                padding: const .fromLTRB(16, 16, 16, 8),
                child: TextField(
                  key: const Key('texto_da_paleta'),
                  controller: _texto,
                  autofocus: true,
                  inputFormatters: [
                    LengthLimitingTextInputFormatter(descricaoMaxima),
                  ],
                  decoration: const InputDecoration(
                    hintText: 'O que você quer fazer? Ex.: mercado 84,90',
                    prefixIcon: Icon(Icons.search),
                  ),
                  onChanged: _procurar,
                ),
              ),
              Flexible(
                child: SingleChildScrollView(
                  padding: const .only(bottom: 12),
                  child: Column(
                    children: [
                      for (final (i, comando) in _achados.indexed)
                        KeyedSubtree(
                          key: i == _indice ? _escolhido : ValueKey(i),
                          child: ListTile(
                            key: Key('comando_${comando.chave}'),
                            dense: true,
                            selected: i == _indice,
                            selectedTileColor:
                                tema.colorScheme.primaryContainer,
                            selectedColor: tema.colorScheme.onPrimaryContainer,
                            contentPadding: const .symmetric(horizontal: 20),
                            leading: Icon(comando.icone),
                            title: Text(
                              comando.nome,
                              maxLines: 1,
                              overflow: .ellipsis,
                              style: tema.textTheme.bodyLarge,
                            ),
                            trailing: comando.atalho == null
                                ? null
                                : Text(
                                    comando.atalho!,
                                    style: tema.textTheme.labelMedium,
                                  ),
                            onTap: () => _fazer(i),
                          ),
                        ),
                    ],
                  ),
                ),
              ),
            ],
          ),
        ),
      ),
    );
  }
}
