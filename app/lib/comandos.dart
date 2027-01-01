// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

/// O que se faz pelo teclado no computador. Uma lista so' (`telas/casca.dart`) serve os atalhos e a paleta: o que a paleta
/// mostra ao lado do nome e' o atalho que vale.
library;

import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

/// Algo que o aplicativo faz, com nome e, as vezes, atalho.
class Comando {
  const Comando({
    required this.nome,
    required this.icone,
    required this.fazer,
    this.chave = '',
    this.tecla,
    this.termos = '',
    this.porCima = false,
  });

  final String nome;
  final IconData icone;
  final VoidCallback fazer;

  /// Para os testes acharem.
  final String chave;

  /// A tecla que, junto com o Ctrl, chama este comando.
  final LogicalKeyboardKey? tecla;

  /// Outras palavras que tambem o acham na paleta.
  final String termos;

  /// Vale com outra tela na frente. Os demais so' valem na casca: nenhum abre nada por cima de um formulario.
  final bool porCima;

  /// O atalho como se le, ou `null`.
  String? get atalho => tecla == null ? null : 'Ctrl+${tecla!.keyLabel}';
}

/// A tecla que abre a paleta.
const LogicalKeyboardKey teclaDaPaleta = LogicalKeyboardKey.keyK;

/// O Ctrl, sozinho, esta' apertado. Com o Alt junto e' o AltGr, que escreve letra.
bool soComCtrl() {
  final teclado = HardwareKeyboard.instance;
  return teclado.isControlPressed &&
      !teclado.isAltPressed &&
      !teclado.isShiftPressed &&
      !teclado.isMetaPressed;
}

/// Nenhuma tecla de combinar esta' apertada.
bool semCombinar() {
  final teclado = HardwareKeyboard.instance;
  return !teclado.isControlPressed &&
      !teclado.isAltPressed &&
      !teclado.isShiftPressed &&
      !teclado.isMetaPressed;
}
