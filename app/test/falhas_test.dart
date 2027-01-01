// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

/// O registro local das falhas: o que fica, o que nunca entra e a tela dele.
library;

import 'dart:convert';
import 'dart:io';

import 'package:flutter/foundation.dart';
import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:gaiafin/falhas.dart';
import 'package:gaiafin/nucleo.dart';
import 'package:gaiafin/telas/falhas.dart';
import 'package:material_ui/material_ui.dart';

import 'banca.dart';

/// O que nao pode aparecer no arquivo.
const segredo = 'Mercado 84,90';

void main() {
  late Directory pasta;
  late File arquivo;

  setUp(() {
    pasta = Directory.systemTemp.createTempSync('gaiafin_falhas');
    arquivo = File('${pasta.path}/falhas.json');
  });
  tearDown(() => pasta.deleteSync(recursive: true));

  test(
    'a anotada antes de se saber a pasta vai para o arquivo, sem a mensagem',
    () async {
      final registro = RegistroDeFalhas(
        agora: () => DateTime(2026, 12, 14, 10),
      );
      registro.anotar(
        const FormatException('nao li', segredo),
        StackTrace.fromString('#0 ler (package:gaiafin/x.dart:1)'),
        onde: 'ao ler',
      );
      registro.anotar(const Falha(codigo: 'banco.falha', esperaS: 0), null);
      await registro.ligar(arquivo);
      await registro.gravacao;
      final texto = arquivo.readAsStringSync();
      expect(texto, isNot(contains('Mercado')));
      expect(texto, contains('package:gaiafin/x.dart:1'));

      final outro = RegistroDeFalhas();
      await outro.ligar(arquivo);
      expect(outro.falhas.map((f) => f.tipo), [
        'banco.falha',
        'FormatException',
      ]);
      expect(outro.falhas.last.onde, 'ao ler');
      expect(outro.falhas.last.quando, '2026-12-14 10:00:00');
    },
  );

  test('a repetida vira uma so com a conta, e as antigas saem', () async {
    final registro = RegistroDeFalhas();
    await registro.ligar(arquivo);
    final pilha = StackTrace.fromString(
      [for (var i = 0; i < 90; i++) '#$i f'].join('\n'),
    );
    for (var i = 0; i < 300; i++) {
      registro.anotar(StateError('x'), pilha);
    }
    expect(registro.falhas.single.vezes, 300);
    expect(
      registro.falhas.single.pilha.split('\n').length,
      RegistroDeFalhas.linhasDaPilha,
    );
    for (var i = 0; i < 70; i++) {
      registro.anotar(StateError('x'), null, onde: 'parte $i');
    }
    expect(registro.falhas.length, RegistroDeFalhas.guardadas);
    expect(registro.falhas.first.onde, 'parte 69');
    await registro.gravacao;
    expect(
      (jsonDecode(arquivo.readAsStringSync()) as List).length,
      RegistroDeFalhas.guardadas,
    );
  });

  test('o arquivo estragado recomeca, com a propria falha anotada', () async {
    arquivo.writeAsBytesSync([0xff, 0x7b]);
    final registro = RegistroDeFalhas();
    await registro.ligar(arquivo);
    expect(registro.falhas.single.onde, 'ao ler o registro de falhas');
    await registro.gravacao;
    await registro.apagar();
    expect(registro.falhas, isEmpty);
    expect(arquivo.readAsStringSync(), '[]');
  });

  test('a que chega enquanto se le ou se apaga nao se perde', () async {
    final antes = RegistroDeFalhas();
    await antes.ligar(arquivo);
    antes.anotar(StateError('x'), null, onde: 'antiga');
    await antes.gravacao;

    final registro = RegistroDeFalhas();
    final ligando = registro.ligar(arquivo);
    registro.anotar(StateError('x'), null, onde: 'durante');
    await ligando;
    expect(registro.falhas.map((f) => f.onde), ['durante', 'antiga']);

    final apagando = registro.apagar();
    registro.anotar(StateError('x'), null, onde: 'depois');
    await apagando;
    await registro.gravacao;
    expect(registro.falhas.map((f) => f.onde), ['depois']);
    final relido = RegistroDeFalhas();
    await relido.ligar(arquivo);
    expect(relido.falhas.map((f) => f.onde), ['depois']);
  });

  test('o disco que recusa: o que havia fica, e o apagar diz', () async {
    // uma pasta no lugar do arquivo: nao se le nem se troca
    Directory(arquivo.path).createSync();
    final preso = RegistroDeFalhas();
    await preso.ligar(arquivo);
    expect(preso.falhas.single.onde, 'ao abrir o registro de falhas');
    // apagar o que nao se leu: ou sai do disco, ou quem pediu fica sabendo
    await expectLater(preso.apagar(), throwsA(isA<IOException>()));
    expect(preso.falhas, hasLength(1));
    expect(Directory(arquivo.path).existsSync(), isTrue);
    Directory(arquivo.path).deleteSync();
    arquivo.writeAsStringSync('o que nao se leu');
    await preso.apagar();
    expect(preso.falhas, isEmpty);
    expect(arquivo.readAsStringSync(), '[]');

    final registro = RegistroDeFalhas();
    await registro.ligar(arquivo);
    registro.anotar(StateError('x'), null, onde: 'fica');
    await registro.gravacao;
    final trava = Directory('${arquivo.path}.tmp')..createSync();
    await expectLater(registro.apagar(), throwsA(isA<IOException>()));
    expect(registro.falhas.single.onde, 'fica');
    trava.deleteSync();
    await registro.apagar();
    expect(arquivo.readAsStringSync(), '[]');
  });

  testWidgets(
    'a falha que ninguem tratou entra; o texto que o Flutter citaria, nao',
    (tester) async {
      final registro = RegistroDeFalhas();
      final deFora = FlutterError.onError;
      final doMotor = PlatformDispatcher.instance.onError;
      FlutterError.onError = (_) {};
      vigiarFalhas(registro);
      FlutterError.reportError(
        FlutterErrorDetails(
          exception: StateError(segredo),
          library: 'widgets library',
          context: ErrorDescription('building Text("$segredo")'),
        ),
      );
      FlutterError.reportError(
        FlutterErrorDetails(
          exception: StateError(segredo),
          library: 'gaiafin',
          context: ErrorDescription('ao gravar'),
        ),
      );
      expect(
        PlatformDispatcher.instance.onError!(ArgumentError(segredo), .empty),
        isFalse,
      );
      FlutterError.onError = deFora;
      PlatformDispatcher.instance.onError = doMotor;
      expect(
        [for (final f in registro.falhas.reversed) (f.tipo, f.onde)],
        [
          ('StateError', ''),
          ('StateError', 'ao gravar'),
          ('ArgumentError', ''),
        ],
      );
      expect(
        registro.falhas.map((f) => f.texto).join(),
        isNot(contains('84,90')),
      );
    },
  );

  testWidgets('a tela mostra, copia e apaga', (tester) async {
    final copiado = <String>[];
    tester.binding.defaultBinaryMessenger.setMockMethodCallHandler(
      SystemChannels.platform,
      (chamada) async {
        if (chamada.method == 'Clipboard.setData') {
          copiado.add((chamada.arguments as Map)['text'] as String);
        }
        return null;
      },
    );
    final registro = RegistroDeFalhas(agora: () => DateTime(2026, 12, 14, 10));
    await tester.pumpWidget(
      MaterialApp(home: TelaDeFalhas(registro: registro)),
    );
    expect(find.byKey(const Key('sem_falhas')), findsOneWidget);
    registro.anotar(StateError('x'), null, onde: 'ao gravar');
    await tester.pumpAndSettle();
    expect(find.textContaining('ao gravar'), findsOneWidget);
    await tester.tap(find.byKey(const Key('copiar_falhas')));
    await tester.pumpAndSettle();
    expect(
      copiado.single,
      startsWith('2026-12-14 10:00:00  StateError\nao gravar'),
    );
    await tester.tap(find.byKey(const Key('apagar_falhas')));
    await tester.pumpAndSettle();
    expect(find.byKey(const Key('sem_falhas')), findsOneWidget);
  });

  testWidgets('os Ajustes abrem o registro', (tester) async {
    await montar(tester, comBanco: true);
    await digitar(tester, pin);
    await tocar(tester, find.text('Ajustes'));
    await tocar(tester, find.byKey(const Key('abrir_falhas')));
    expect(find.byType(TelaDeFalhas), findsOneWidget);
  });
}
