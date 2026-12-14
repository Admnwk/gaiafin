// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

import 'dart:async';

import 'package:flutter_test/flutter_test.dart';
import 'package:gaiafin/aplicativo.dart';
import 'package:gaiafin/ponte/api.dart';
import 'package:material_ui/material_ui.dart';

Autoteste resultado({bool ilegivel = true}) => Autoteste(
  versao: '0.0.1',
  cifra: '4.20.0 community',
  esquema: 1,
  linha: 'gravado e lido pelo núcleo',
  arquivoIlegivel: ilegivel,
  outraChaveRecusada: true,
  passou: ilegivel,
);

Future<void> naTelaDoCelular(WidgetTester tester) async {
  tester.view.physicalSize = const Size(390, 800);
  tester.view.devicePixelRatio = 1;
  addTearDown(tester.view.reset);
}

void main() {
  testWidgets('mostra a espera e depois o que o nucleo devolveu', (
    tester,
  ) async {
    await naTelaDoCelular(tester);
    final pronto = Completer<Autoteste>();
    await tester.pumpWidget(Aplicativo(executarAutoteste: () => pronto.future));
    expect(find.byKey(const Key('autoteste_rodando')), findsOneWidget);

    pronto.complete(resultado());
    await tester.pumpAndSettle();

    expect(
      find.text('O banco cifrado funciona neste aparelho.'),
      findsOneWidget,
    );
    expect(find.text('4.20.0 community'), findsOneWidget);
    expect(find.text('gravado e lido pelo núcleo'), findsOneWidget);
    expect(find.text('sim'), findsNWidgets(2));
    expect(find.byIcon(Icons.check_circle_outline), findsNWidgets(2));
  });

  testWidgets('prova que falhou aparece como falha, nao como certo', (
    tester,
  ) async {
    await naTelaDoCelular(tester);
    await tester.pumpWidget(
      Aplicativo(executarAutoteste: () async => resultado(ilegivel: false)),
    );
    await tester.pumpAndSettle();

    expect(find.text('O banco cifrado não passou no teste.'), findsOneWidget);
    expect(find.text('O banco cifrado funciona neste aparelho.'), findsNothing);
    expect(find.text('não'), findsOneWidget);
    expect(find.byIcon(Icons.cancel_outlined), findsOneWidget);
  });

  testWidgets('erro do nucleo vira texto de tela e da para tentar de novo', (
    tester,
  ) async {
    await naTelaDoCelular(tester);
    var chamadas = 0;
    await tester.pumpWidget(
      Aplicativo(
        executarAutoteste: () async {
          chamadas++;
          if (chamadas == 1) {
            throw const Falha(codigo: 'banco.sem_cifra', esperaS: 0);
          }
          return resultado();
        },
      ),
    );
    await tester.pumpAndSettle();

    expect(find.byKey(const Key('autoteste_falhou')), findsOneWidget);
    expect(
      find.text('Este programa foi montado sem a cifra do banco.'),
      findsOneWidget,
    );
    expect(find.textContaining('banco.sem_cifra'), findsNothing);

    await tester.tap(find.text('Tentar de novo'));
    await tester.pumpAndSettle();

    expect(chamadas, 2);
    expect(
      find.text('O banco cifrado funciona neste aparelho.'),
      findsOneWidget,
    );
  });

  testWidgets('rodar de novo chama o nucleo outra vez', (tester) async {
    await naTelaDoCelular(tester);
    var chamadas = 0;
    await tester.pumpWidget(
      Aplicativo(
        executarAutoteste: () async {
          chamadas++;
          return resultado();
        },
      ),
    );
    await tester.pumpAndSettle();
    expect(chamadas, 1);

    await tester.ensureVisible(find.byKey(const Key('autoteste_rodar')));
    await tester.tap(find.byKey(const Key('autoteste_rodar')));
    await tester.pumpAndSettle();

    expect(chamadas, 2);
  });
}
