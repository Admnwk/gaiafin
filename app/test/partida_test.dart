// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

/// O aplicativo ligando: a falha antes da primeira tela aparece, e o segundo programa na mesma pasta nao abre.
library;

import 'dart:io';

import 'package:flutter_test/flutter_test.dart';
import 'package:gaiafin/partida.dart';
import 'package:material_ui/material_ui.dart';

import 'banca.dart';

void main() {
  testWidgets(
    'a falha ao ligar aparece, sem o caminho, e deixa tentar de novo',
    (tester) async {
      final banca = Banca();
      var tentativas = 0;
      await tester.pumpWidget(
        Partida(
          ligar: () async {
            tentativas++;
            if (tentativas == 1) {
              throw const FileSystemException('nao criou', '/disco/dados');
            }
            return banca.sessao;
          },
        ),
      );
      await tester.pumpAndSettle();
      expect(tester.takeException(), isA<FileSystemException>());
      expect(textoDe(tester, 'falha_na_partida'), contains('pasta dos seus'));
      expect(find.textContaining('/disco'), findsNothing);
      await tocar(tester, find.byKey(const Key('ligar_de_novo')));
      expect(tentativas, 2);
      expect(find.text('Começar'), findsOneWidget);
    },
  );

  testWidgets('a parte do programa que falta tambem e dita', (tester) async {
    await tester.pumpWidget(
      Partida(ligar: () async => throw ArgumentError('fin_ffi.dll')),
    );
    await tester.pumpAndSettle();
    expect(tester.takeException(), isA<ArgumentError>());
    expect(textoDe(tester, 'falha_na_partida'), contains('instale outra vez'));
    expect(find.textContaining('fin_ffi'), findsNothing);
  });

  testWidgets('ja aberto em outra janela diz isso e nao e erro', (
    tester,
  ) async {
    await tester.pumpWidget(
      Partida(ligar: () async => throw const AbertoEmOutraJanela()),
    );
    await tester.pumpAndSettle();
    expect(tester.takeException(), isNull);
    expect(textoDe(tester, 'falha_na_partida'), contains('outra janela'));
  });

  test(
    'a pasta reservada recusa o segundo programa e volta a abrir depois',
    () async {
      final pasta = Directory.systemTemp.createTempSync('gaiafin-reserva');
      addTearDown(() => pasta.deleteSync(recursive: true));
      final primeiro = await reservarPasta(pasta.path);
      await expectLater(
        reservarPasta(pasta.path),
        throwsA(isA<AbertoEmOutraJanela>()),
      );
      await primeiro.close();
      final segundo = await reservarPasta(pasta.path);
      await segundo.close();
    },
    // so' no Windows a reserva vale tambem dentro do mesmo programa, que e' como o teste a confere
    skip: !Platform.isWindows,
  );

  test('o disco que nao sabe reservar abre assim mesmo', () async {
    final pasta = Directory.systemTemp.createTempSync('gaiafin-reserva');
    addTearDown(() => pasta.deleteSync(recursive: true));
    final aberto = await reservarPasta(
      pasta.path,
      reservar: (_) async => throw const FileSystemException(
        'nao reserva',
        '',
        OSError('nao suportado', 95),
      ),
    );
    await aberto.close();
  });

  test('a pasta que nao existe e falha da pasta, nao outra janela', () async {
    await expectLater(
      reservarPasta('${Directory.systemTemp.path}/gaiafin-nao-existe/dados'),
      throwsA(isA<FileSystemException>()),
    );
  });
}
