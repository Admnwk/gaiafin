// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

import 'package:material_ui/material_ui.dart';

/// O que le do nucleo e mora num dos destinos da casca: so' le enquanto esta' na tela.
///
/// Os cinco destinos ficam montados ao mesmo tempo, e cada gravacao fazia os escondidos relerem a projecao, as faturas e
/// a lista. O escondido espera, e rele quando volta a aparecer.
mixin LeAVista<T extends StatefulWidget> on State<T> {
  bool _aVista = false;

  /// Esta' no destino escolhido (ou fora da casca, sozinho na tela).
  bool get aVista => _aVista;

  /// Rele o que mudou desde a ultima leitura. Chamado quando aparece, a primeira vez inclusive.
  void lerSeMudou();

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    final agora = Visibility.of(context);
    if (agora == _aVista) return;
    _aVista = agora;
    if (agora) lerSeMudou();
  }
}
