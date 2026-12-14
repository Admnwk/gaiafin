// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

import 'dart:io';

import 'package:flutter/widgets.dart';
import 'package:flutter_rust_bridge/flutter_rust_bridge_for_generated.dart'
    show ExternalLibrary;
import 'package:path_provider/path_provider.dart';

import 'aplicativo.dart';
import 'cofre.dart';
import 'nucleo.dart';
import 'ponte/frb_generated.dart';
import 'preferencias.dart';
import 'sessao.dart';

/// O nome do arquivo do nucleo em cada sistema.
String nomeDaBiblioteca() =>
    Platform.isWindows ? 'fin_ffi.dll' : 'libfin_ffi.so';

/// Onde os dados moram. No computador, a variavel de ambiente `GAIAFIN_PASTA` escolhe outra pasta (um pen drive,
/// uma pasta de teste); sem ela, e no telefone, vale a pasta que o sistema reserva ao aplicativo.
Future<String> pastaDosDados() async {
  final escolhida = Platform.environment['GAIAFIN_PASTA'] ?? '';
  if (escolhida.isEmpty || Platform.isAndroid || Platform.isIOS) {
    return (await getApplicationSupportDirectory()).path;
  }
  await Directory(escolhida).create(recursive: true);
  return escolhida;
}

Future<void> main() async {
  WidgetsFlutterBinding.ensureInitialized();
  await RustLib.init(externalLibrary: ExternalLibrary.open(nomeDaBiblioteca()));
  final pasta = await pastaDosDados();
  final temporaria = (await getTemporaryDirectory()).path;
  final preferencias = Preferencias(
    ArquivoDePreferencias('$pasta${Platform.pathSeparator}preferencias.json'),
  );
  await preferencias.carregar();
  final sessao = Sessao(
    nucleo: NucleoDaPonte(pasta: pasta, pastaTemporaria: temporaria),
    cofre: const CofreDoCanal(),
    preferencias: preferencias,
  );
  runApp(Aplicativo(sessao: sessao));
  await sessao.iniciar();
}
