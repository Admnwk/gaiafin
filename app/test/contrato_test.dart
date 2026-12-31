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

/// Os casos dos registros usam o mesmo [nucleo] (cada um cria o seu espaco); os da guarda, um [novo] cada.
void _oContrato(Nucleo Function() nucleo, Nucleo Function() novo) {
  for (final caso in casos) {
    test(caso.nome, () async {
      expect(await caso.rodar(await Cena.nova(nucleo())), caso.espera);
    });
  }
  for (final caso in casosDaGuarda) {
    test(caso.nome, () async => expect(await caso.rodar(novo()), caso.espera));
  }
}

void main() {
  test('cada caso tem um nome so dele', () {
    final nomes = [
      for (final c in casos) c.nome,
      for (final c in casosDaGuarda) c.nome,
    ];
    expect(nomes.toSet().length, nomes.length);
  });

  group('nucleo de mentira:', () {
    // o relogio ligado: o cadastro da conta fixa e' de agora, como no de verdade
    NucleoDeMentira novo() => NucleoDeMentira()..relogio = DateTime.now;
    final nucleo = novo();
    setUpAll(() => nucleo.criarGuarda(pin, .pin));
    _oContrato(() => nucleo, novo);
  });

  final pedida = Platform.environment['GAIAFIN_BIBLIOTECA'] ?? '';
  final biblioteca = pedida.isEmpty
      ? '../target/release/${nomeDaBiblioteca()}'
      : pedida;
  final falta = pedida.isEmpty && !File(biblioteca).existsSync();

  group(
    'nucleo de verdade:',
    () {
      late Directory raiz;
      late Nucleo nucleo;
      Nucleo novo() {
        final pasta = raiz.createTempSync().path;
        return NucleoDaPonte(pasta: pasta, pastaTemporaria: pasta);
      }

      setUpAll(() async {
        await RustLib.init(externalLibrary: ExternalLibrary.open(biblioteca));
        raiz = Directory.systemTemp.createTempSync('gaiafin_contrato');
        nucleo = novo();
        await nucleo.criarGuarda(pin, .pin);
      });
      tearDownAll(() async {
        await nucleo.fechar();
        RustLib.dispose();
        raiz.deleteSync(recursive: true);
      });
      _oContrato(() => nucleo, novo);
    },
    skip: falta
        ? 'sem a biblioteca em $biblioteca: cargo build --release -p fin-ffi'
        : null,
  );
}
