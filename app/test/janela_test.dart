// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

/// A janela do computador vista do aplicativo: o que ele pede ao canal e o que faz com o arquivo solto do Explorador.
library;

import 'dart:convert';
import 'dart:io';

import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:gaiafin/janela.dart';
import 'package:gaiafin/tema.dart';
import 'package:material_ui/material_ui.dart';

import 'banca.dart';
import 'importar_de_mentira.dart';

final _mensageiro =
    TestDefaultBinaryMessengerBinding.instance.defaultBinaryMessenger;

/// A janela de mentira: guarda os pedidos e responde o que o teste mandar.
class _JanelaDeMentira {
  _JanelaDeMentira() {
    _mensageiro.setMockMethodCallHandler(Janela.canal, (pedido) async {
      pedidos.add((pedido.method, pedido.arguments));
      return switch (pedido.method) {
        'proteger' => atende,
        'posicao' => lugar,
        'posicionar' => true,
        _ => null,
      };
    });
    addTearDown(() {
      _mensageiro.setMockMethodCallHandler(Janela.canal, null);
      Janela.canal.setMethodCallHandler(null);
    });
  }

  final pedidos = <(String, Object?)>[];
  bool atende = true;
  List<int>? lugar = [10, 20, 900, 700, 1];

  List<Object?> de(String metodo) => [
    for (final (nome, valor) in pedidos)
      if (nome == metodo) valor,
  ];

  /// A janela conta algo ao aplicativo.
  Future<void> conta(String metodo, [Object? valor]) =>
      _mensageiro.handlePlatformMessage(
        Janela.canal.name,
        Janela.canal.codec.encodeMethodCall(MethodCall(metodo, valor)),
        (_) {},
      );
}

Future<(Banca, _JanelaDeMentira)> _noComputador(
  WidgetTester tester, {
  bool aberta = true,
  bool atende = true,
  Future<String> Function()? pasta,
}) async {
  final janela = _JanelaDeMentira()..atende = atende;
  final banca = await montar(
    tester,
    comBanco: true,
    tamanho: const Size(1280, 800),
    janela: Janela(existe: true, pasta: pasta)..ouvir(),
  );
  if (aberta) await digitar(tester, pin);
  return (banca, janela);
}

final _extrato = arquivoDeMentira(
  contas: [
    const ContaDeMentira(
      numero: '111-1',
      linhas: [
        LinhaDoExtrato(
          data: '2026-12-08',
          valor: -1000,
          descricao: 'CAFE DO ZE',
          fitid: 'C1',
        ),
      ],
    ),
  ],
);

void main() {
  TestWidgetsFlutterBinding.ensureInitialized();

  testWidgets('a captura de tela nasce protegida, e quem usa desliga', (
    tester,
  ) async {
    final (banca, janela) = await _noComputador(tester);
    expect(janela.de('proteger'), [true]);
    await tester.tap(find.text('Ajustes').last);
    await tester.pumpAndSettle();
    await tocar(tester, find.byKey(const Key('proteger_da_captura')));
    expect(janela.de('proteger'), [true, false]);
    expect(banca.armazem.valores['proteger_da_captura'], false);
    await tocar(tester, find.byKey(const Key('proteger_da_captura')));
    expect(janela.de('proteger'), [true, false, true]);
  });

  testWidgets('o sistema que recusa a protecao aparece na tela', (
    tester,
  ) async {
    await _noComputador(tester, aberta: false, atende: false);
    expect(
      find.text('O Windows não deixou proteger a janela da captura de tela.'),
      findsOneWidget,
    );
  });

  testWidgets('no telefone nada disto aparece nem se pede', (tester) async {
    final janela = _JanelaDeMentira();
    await montar(tester, comBanco: true);
    await digitar(tester, pin);
    await tester.tap(find.text('Ajustes').last);
    await tester.pumpAndSettle();
    expect(find.byKey(const Key('ocultar_valores')), findsOneWidget);
    expect(find.byKey(const Key('proteger_da_captura')), findsNothing);
    expect(janela.pedidos, isEmpty);
  });

  testWidgets('a barra de titulo segue o tema do aplicativo', (tester) async {
    final (banca, janela) = await _noComputador(tester, aberta: false);
    int rgb(Color cor) => cor.toARGB32() & 0xFFFFFF;
    Map<String, Object> cores(Brightness brilho) => {
      'escura': brilho == Brightness.dark,
      'fundo': rgb(paletaDe(brilho).fundo),
      'texto': rgb(paletaDe(brilho).texto),
    };
    expect(janela.de('barra'), [cores(.light)]);
    await banca.preferencias.escolherModo(.dark);
    await tester.pumpAndSettle();
    expect(janela.de('barra'), [cores(.light), cores(.dark)]);
  });

  testWidgets('trancado nao aceita arquivo; aberto aceita', (tester) async {
    final (banca, janela) = await _noComputador(tester, aberta: false);
    expect(janela.de('aceitarArquivos'), [false]);
    await digitar(tester, pin);
    expect(janela.de('aceitarArquivos'), [false, true]);
    await banca.sessao.bloquear();
    await tester.pumpAndSettle();
    expect(janela.de('aceitarArquivos'), [false, true, false]);
    // o que ja' estava no ar e cai depois do bloqueio nao abre nada
    banca.arquivos.soltos['a.ofx'] = _extrato;
    await janela.conta('arquivo.solto', ['a.ofx']);
    await tester.pumpAndSettle();
    expect(find.byKey(const Key('tela_importar')), findsNothing);
  });

  testWidgets('o extrato solto abre a importacao ja lida', (tester) async {
    final (banca, janela) = await _noComputador(tester);
    banca.arquivos.soltos['a.ofx'] = _extrato;
    await janela.conta('arquivo.sobre', 1);
    await tester.pumpAndSettle();
    expect(find.text('Solte para importar o extrato'), findsOneWidget);
    await janela.conta('arquivo.solto', ['a.ofx']);
    await tester.pumpAndSettle();
    expect(find.byKey(const Key('arquivo_no_ar')), findsNothing);
    expect(find.byKey(const Key('conta_no_arquivo_0')), findsOneWidget);
    // soltar outro com a importacao aberta troca o arquivo, sem empilhar outra tela
    await janela.conta('arquivo.solto', ['sumiu.ofx']);
    await tester.pumpAndSettle();
    expect(find.byKey(const Key('tela_importar')), findsOneWidget);
    expect(find.byKey(const Key('erro')), findsOneWidget);
  });

  testWidgets('varios arquivos, ou um formulario na frente: avisa e nao abre', (
    tester,
  ) async {
    final (banca, janela) = await _noComputador(tester);
    banca.arquivos.soltos['a.ofx'] = _extrato;
    await janela.conta('arquivo.solto', ['a.ofx', 'b.ofx']);
    await tester.pumpAndSettle();
    expect(find.text('Solte um arquivo de cada vez.'), findsOneWidget);
    await tocar(tester, find.byKey(const Key('lancar')));
    await janela.conta('arquivo.solto', ['a.ofx']);
    await tester.pumpAndSettle();
    expect(
      find.text('Feche esta tela e solte o arquivo de novo.'),
      findsOneWidget,
    );
    expect(find.byKey(const Key('tela_importar')), findsNothing);
  });

  test('o lugar da janela vai e volta pelo arquivo', () async {
    final pasta = Directory.systemTemp.createTempSync('gaiafin_janela');
    addTearDown(() => pasta.deleteSync(recursive: true));
    final de = _JanelaDeMentira();
    final janela = Janela(existe: true, pasta: () async => pasta.path);
    await janela.voltarAoLugar();
    expect(de.pedidos, isEmpty);
    await janela.guardarLugar();
    final arquivo = File('${pasta.path}${Platform.pathSeparator}janela.json');
    expect(jsonDecode(arquivo.readAsStringSync()), [10, 20, 900, 700, 1]);
    await janela.voltarAoLugar();
    expect(de.de('posicionar'), [
      [10, 20, 900, 700, 1],
    ]);
    for (final ruim in ['{', '[1,2]', '["a",1,2,3,4]', '']) {
      arquivo.writeAsStringSync(ruim);
      await janela.voltarAoLugar();
    }
    expect(de.de('posicionar'), hasLength(1));
  });
}
