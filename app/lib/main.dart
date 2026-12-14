// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

import 'dart:io';

import 'package:flutter/widgets.dart';
import 'package:flutter_rust_bridge/flutter_rust_bridge_for_generated.dart'
    show ExternalLibrary;
import 'package:path_provider/path_provider.dart';

import 'aplicativo.dart';
import 'ponte/api.dart' as nucleo;
import 'ponte/frb_generated.dart';

/// O arquivo da biblioteca do nucleo: no Windows fica ao lado do executavel; no Android, dentro do pacote.
String nomeDaBiblioteca() =>
    Platform.isWindows ? 'fin_ffi.dll' : 'libfin_ffi.so';

Future<void> main() async {
  WidgetsFlutterBinding.ensureInitialized();
  await RustLib.init(externalLibrary: ExternalLibrary.open(nomeDaBiblioteca()));
  runApp(
    Aplicativo(
      executarAutoteste: () async {
        final pasta = await getTemporaryDirectory();
        return nucleo.autoteste(pasta: pasta.path);
      },
    ),
  );
}
