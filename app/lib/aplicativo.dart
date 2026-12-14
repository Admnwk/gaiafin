// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

import 'package:material_ui/material_ui.dart';

import 'ponte/api.dart' show Autoteste;
import 'telas/tela_autoteste.dart';

/// A cor de onde os dois temas saem.
const Color corBase = Color(0xFF1F6F5B);

/// O aplicativo. Recebe de fora o que chama o nucleo, para as telas serem testadas sem ele.
class Aplicativo extends StatelessWidget {
  const Aplicativo({super.key, required this.executarAutoteste});

  final Future<Autoteste> Function() executarAutoteste;

  @override
  Widget build(BuildContext context) {
    return MaterialApp(
      title: 'gaiafin',
      debugShowCheckedModeBanner: false,
      theme: ThemeData(colorScheme: .fromSeed(seedColor: corBase)),
      darkTheme: ThemeData(
        colorScheme: .fromSeed(seedColor: corBase, brightness: .dark),
      ),
      home: TelaAutoteste(executar: executarAutoteste),
    );
  }
}
