// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

import 'dart:async';

import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:gaiafin/cofre.dart';
import 'package:gaiafin/nucleo.dart';

void main() {
  TestWidgetsFlutterBinding.ensureInitialized();

  testWidgets('a biometria que nao responde e cancelada no aparelho', (
    tester,
  ) async {
    final pedidos = <String>[];
    tester.binding.defaultBinaryMessenger.setMockMethodCallHandler(
      const MethodChannel('gaiafin/cofre'),
      (chamada) {
        pedidos.add(chamada.method);
        return chamada.method == 'cancelar'
            ? Future.value()
            : Completer<Object?>().future;
      },
    );
    const cofre = CofreDoCanal(existe: true);
    for (final pedir in <Future<Object?> Function()>[
      () => cofre.guardar(Uint8List(32)).then((_) => null),
      cofre.ler,
    ]) {
      Object? falha;
      unawaited(pedir().then((_) {}, onError: (Object e) => falha = e));
      await tester.pump(CofreDoCanal.prazoDaBiometria * 0.9);
      expect(falha, isNull);
      await tester.pump(CofreDoCanal.prazoDaBiometria * 0.2);
      await tester.pump();
      expect((falha! as Falha).codigo, 'cofre.falha');
    }
    expect(pedidos, ['guardar', 'cancelar', 'ler', 'cancelar']);
  });

  test('a chave lida e de quem pediu: da para apagar da memoria', () async {
    // no aparelho a resposta do canal chega so' para leitura; a do canal de mentira comum, nao
    const canal = MethodChannel('gaiafin/cofre');
    final mensageiro =
        TestDefaultBinaryMessengerBinding.instance.defaultBinaryMessenger;
    final guardada = Uint8List.fromList(List.generate(32, (i) => i + 1));
    mensageiro.setMockMessageHandler(
      canal.name,
      (_) async =>
          canal.codec.encodeSuccessEnvelope(guardada).asUnmodifiableView(),
    );
    addTearDown(() => mensageiro.setMockMessageHandler(canal.name, null));
    final chave = await const CofreDoCanal(existe: true).ler();
    expect(chave, guardada);
    chave.fillRange(0, chave.length, 0);
    expect(chave, everyElement(0));
  });
}
