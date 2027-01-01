// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

import 'dart:async';
import 'dart:io';

import 'package:flutter/widgets.dart';
import 'package:flutter_rust_bridge/flutter_rust_bridge_for_generated.dart'
    show ExternalLibrary;
import 'package:path_provider/path_provider.dart';

import 'cofre.dart';
import 'falhas.dart';
import 'janela.dart';
import 'nucleo.dart';
import 'partida.dart';
import 'ponte/frb_generated.dart';
import 'preferencias.dart';
import 'sessao.dart';
import 'sobras.dart';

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

final Janela _janela = Janela(existe: Platform.isWindows, pasta: pastaDosDados);

/// O nucleo so' liga uma vez por programa: a segunda tentativa da partida nao o liga de novo.
bool _nucleoLigado = false;

/// A reserva da pasta dos dados, guardada enquanto o programa roda.
RandomAccessFile? _reserva;

Future<Sessao> _ligar() async {
  if (!_nucleoLigado) {
    await RustLib.init(
      externalLibrary: ExternalLibrary.open(nomeDaBiblioteca()),
    );
    _nucleoLigado = true;
  }
  final pasta = await pastaDosDados();
  // no telefone o sistema ja' abre um so'
  if (!Platform.isAndroid && !Platform.isIOS) {
    _reserva ??= await reservarPasta(pasta);
  }
  await registroDeFalhas.ligar(
    File('$pasta${Platform.pathSeparator}falhas.json'),
  );
  final temporaria = (await getTemporaryDirectory()).path;
  // sem segurar a abertura
  unawaited(
    varrerTemporaria(
      Directory(temporaria),
      DateTime.now(),
      comCopias: Platform.isAndroid,
    ),
  );
  final preferencias = Preferencias(
    ArquivoDePreferencias('$pasta${Platform.pathSeparator}preferencias.json'),
  );
  await preferencias.carregar();
  return Sessao(
    nucleo: NucleoDaPonte(pasta: pasta, pastaTemporaria: temporaria),
    cofre: const CofreDoCanal(),
    preferencias: preferencias,
    janela: _janela,
  );
}

/// Quanto a abertura espera pelo lugar guardado da janela: a pasta dos dados pode ser de rede e nao responder.
const Duration _esperaDoLugar = Duration(seconds: 2);

Future<void> main() async {
  WidgetsFlutterBinding.ensureInitialized();
  vigiarFalhas(registroDeFalhas);
  _janela.ouvir();
  // antes do primeiro quadro, que e' quem mostra a janela: depois dele ela pularia de lugar na frente de quem usa
  await _janela.voltarAoLugar().timeout(_esperaDoLugar, onTimeout: () {});
  runApp(const Partida(ligar: _ligar));
}
