// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

/// O mesmo contrato (`contrato.dart`) nos dois nucleos. O de verdade precisa da biblioteca compilada
/// (`cargo build --release -p fin-ffi`), na pasta `target/release` ou no caminho da variavel `GAIAFIN_BIBLIOTECA`. Sem ela
/// os casos dele ficam de fora e o teste diz; com a variavel definida, a biblioteca que falta reprova.
library;

import 'dart:io';

import 'package:flutter_rust_bridge/flutter_rust_bridge_for_generated.dart'
    show ExternalLibrary;
import 'package:flutter_test/flutter_test.dart';
import 'package:gaiafin/main.dart' show nomeDaBiblioteca;
import 'package:gaiafin/nucleo.dart';
import 'package:gaiafin/ponte/frb_generated.dart';

import 'contrato.dart';
import 'nucleo_de_mentira.dart';

const _pin = '28041793';

void _oContrato(Nucleo Function() nucleo) {
  for (final caso in casos) {
    test(caso.nome, () async {
      expect(await caso.rodar(await Cena.nova(nucleo())), caso.espera);
    });
  }
}

void main() {
  test('cada caso tem um nome so dele', () {
    final nomes = [for (final c in casos) c.nome];
    expect(nomes.toSet().length, nomes.length);
  });

  group('nucleo de mentira:', () {
    final nucleo = NucleoDeMentira();
    setUpAll(() => nucleo.criarGuarda(_pin, .pin));
    _oContrato(() => nucleo);
  });

  final pedida = Platform.environment['GAIAFIN_BIBLIOTECA'] ?? '';
  final biblioteca = pedida.isEmpty
      ? '../target/release/${nomeDaBiblioteca()}'
      : pedida;
  final falta = pedida.isEmpty && !File(biblioteca).existsSync();

  group(
    'nucleo de verdade:',
    () {
      late Directory pasta;
      late Nucleo nucleo;
      setUpAll(() async {
        await RustLib.init(externalLibrary: ExternalLibrary.open(biblioteca));
        pasta = Directory.systemTemp.createTempSync('gaiafin_contrato');
        nucleo = NucleoDaPonte(pasta: pasta.path, pastaTemporaria: pasta.path);
        await nucleo.criarGuarda(_pin, .pin);
      });
      tearDownAll(() async {
        await nucleo.fechar();
        RustLib.dispose();
        pasta.deleteSync(recursive: true);
      });
      _oContrato(() => nucleo);
    },
    skip: falta
        ? 'sem a biblioteca em $biblioteca: cargo build --release -p fin-ffi'
        : null,
  );
}
