// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

/// O teclado no computador: os atalhos, a paleta de comandos e o Esc.
library;

import 'dart:async';

import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:gaiafin/comandos.dart';
import 'package:gaiafin/janela.dart';
import 'package:gaiafin/sessao.dart';
import 'package:gaiafin/telas/ajustes.dart';
import 'package:gaiafin/telas/paleta.dart';
import 'package:gaiafin/uma_vez.dart';
import 'package:material_ui/material_ui.dart';

import 'banca.dart';

Future<Banca> _noComputador(
  WidgetTester tester, {
  Size tamanho = const Size(1280, 800),
  bool comJanela = true,
}) async {
  final mensageiro =
      TestDefaultBinaryMessengerBinding.instance.defaultBinaryMessenger;
  mensageiro.setMockMethodCallHandler(
    Janela.canal,
    (pedido) async => pedido.method == 'proteger' ? true : null,
  );
  addTearDown(() => mensageiro.setMockMethodCallHandler(Janela.canal, null));
  final banca = await montar(
    tester,
    comBanco: true,
    tamanho: tamanho,
    janela: comJanela ? Janela(existe: true) : null,
  );
  await digitar(tester, pin);
  return banca;
}

Future<void> _ctrl(
  WidgetTester tester,
  LogicalKeyboardKey tecla, {
  LogicalKeyboardKey? comMais,
}) async {
  await tester.sendKeyDownEvent(LogicalKeyboardKey.controlLeft);
  if (comMais != null) await tester.sendKeyDownEvent(comMais);
  await tester.sendKeyEvent(tecla);
  if (comMais != null) await tester.sendKeyUpEvent(comMais);
  await tester.sendKeyUpEvent(LogicalKeyboardKey.controlLeft);
  await tester.pumpAndSettle();
}

Future<void> _tecla(WidgetTester tester, LogicalKeyboardKey tecla) async {
  await tester.sendKeyEvent(tecla);
  await tester.pumpAndSettle();
}

int? _destino(WidgetTester tester) =>
    tester.widget<NavigationRail>(find.byType(NavigationRail)).selectedIndex;

final _paleta = find.byKey(const Key('paleta'));
final _textoDaPaleta = find.byKey(const Key('texto_da_paleta'));

void main() {
  testWidgets('cada atalho leva ao lugar dele, e o Esc volta', (tester) async {
    final banca = await _noComputador(tester);
    for (final (i, tecla) in const [
      LogicalKeyboardKey.digit1,
      LogicalKeyboardKey.digit2,
      LogicalKeyboardKey.digit3,
      LogicalKeyboardKey.digit4,
      LogicalKeyboardKey.digit5,
    ].indexed) {
      await _ctrl(tester, tecla);
      expect(_destino(tester), i);
    }
    await _ctrl(tester, LogicalKeyboardKey.keyN);
    expect(find.text('Salvar'), findsOneWidget);
    await _tecla(tester, LogicalKeyboardKey.escape);
    expect(find.text('Salvar'), findsNothing);
    await _ctrl(tester, LogicalKeyboardKey.keyI);
    expect(find.byKey(const Key('tela_importar')), findsOneWidget);
    await _tecla(tester, LogicalKeyboardKey.escape);
    expect(find.byKey(const Key('tela_importar')), findsNothing);
    // na casca o Esc nao faz nada
    await _tecla(tester, LogicalKeyboardKey.escape);
    expect(_destino(tester), 4);
    await _ctrl(tester, LogicalKeyboardKey.keyH);
    expect(banca.preferencias.ocultarValores, isTrue);
    await _ctrl(tester, LogicalKeyboardKey.keyH);
    expect(banca.preferencias.ocultarValores, isFalse);
    await _ctrl(tester, LogicalKeyboardKey.keyL);
    expect(banca.sessao.fase, Fase.bloqueada);
    // trancado, nenhum vale
    await _ctrl(tester, LogicalKeyboardKey.keyN);
    await _ctrl(tester, teclaDaPaleta);
    expect(find.text('Salvar'), findsNothing);
    expect(_paleta, findsNothing);
  });

  testWidgets('no telefone o teclado ligado nele nao tem atalho', (
    tester,
  ) async {
    await _noComputador(tester, comJanela: false);
    await _ctrl(tester, teclaDaPaleta);
    await _ctrl(tester, LogicalKeyboardKey.digit3);
    expect(_paleta, findsNothing);
    expect(_destino(tester), 0);
    expect(find.byKey(const Key('abrir_paleta')), findsNothing);
  });

  testWidgets('o AltGr e o Shift nao viram atalho', (tester) async {
    await _noComputador(tester);
    for (final mais in const [
      LogicalKeyboardKey.altRight,
      LogicalKeyboardKey.shiftLeft,
    ]) {
      await _ctrl(tester, LogicalKeyboardKey.digit3, comMais: mais);
      expect(_destino(tester), 0);
    }
  });

  testWidgets('com formulario na frente nada abre por cima nem se perde', (
    tester,
  ) async {
    final banca = await _noComputador(tester);
    await _ctrl(tester, LogicalKeyboardKey.keyN);
    await escrever(tester, const Key('linha'), 'padaria');
    await _ctrl(tester, teclaDaPaleta);
    expect(_paleta, findsNothing);
    expect(
      find.text('Feche esta tela (Esc) para usar o atalho.'),
      findsOneWidget,
    );
    // Ctrl+5 nao e' o digito 5 do teclado de valor
    await _ctrl(tester, LogicalKeyboardKey.digit5);
    expect(find.text('R\$ 0,05'), findsNothing);
    for (final (nome, atalho) in [
      ('Esc', () => _tecla(tester, LogicalKeyboardKey.escape)),
      ('Ctrl+L', () => _ctrl(tester, LogicalKeyboardKey.keyL)),
    ]) {
      await atalho();
      expect(
        find.byKey(const Key('descartar_digitado')),
        findsOneWidget,
        reason: nome,
      );
      await tocar(tester, find.byKey(const Key('continuar_digitando')));
      expect(banca.sessao.fase, Fase.aberta);
      expect(find.text('padaria'), findsOneWidget);
    }
    await _ctrl(tester, LogicalKeyboardKey.keyL);
    await tocar(tester, find.byKey(const Key('descartar_digitado')));
    expect(banca.sessao.fase, Fase.bloqueada);
  });

  testWidgets('bloquear com a gravacao em curso espera por ela', (
    tester,
  ) async {
    final banca = await _noComputador(tester);
    for (final falha in [null, 'banco.falha']) {
      if (banca.sessao.fase == Fase.bloqueada) await digitar(tester, pin);
      await _ctrl(tester, LogicalKeyboardKey.keyN);
      await escrever(tester, const Key('linha'), 'padaria 10,00');
      final trava = Completer<void>();
      banca.hostil.segurar = trava.future;
      banca.nucleo.falhaAoGravar = falha;
      await tester.tap(find.byKey(const Key('salvar')));
      await tester.pump();
      await tester.sendKeyDownEvent(LogicalKeyboardKey.controlLeft);
      await tester.sendKeyEvent(LogicalKeyboardKey.keyL);
      await tester.sendKeyUpEvent(LogicalKeyboardKey.controlLeft);
      await tester.pump(const Duration(milliseconds: 500));
      // nem tranca nem diz que nada foi salvo antes de saber
      expect(banca.sessao.fase, Fase.aberta);
      expect(find.byKey(const Key('descartar_digitado')), findsNothing);
      await tester.pump(const Duration(milliseconds: 500));
      expect(find.text('Terminando de gravar para bloquear.'), findsOneWidget);
      trava.complete();
      await tester.pumpAndSettle();
      if (falha == null) {
        expect(banca.sessao.fase, Fase.bloqueada);
      } else {
        // a que falhou nao tranca por cima do erro: pergunta
        expect(banca.sessao.fase, Fase.aberta);
        expect(find.text('Terminando de gravar para bloquear.'), findsNothing);
        await tocar(tester, find.byKey(const Key('continuar_digitando')));
        expect(find.byKey(const Key('aviso_do_lancar')), findsOneWidget);
      }
    }
  });

  testWidgets(
    'bloquear com a frase nova ou a senha do backup por definir pergunta',
    (tester) async {
      final banca = await _noComputador(tester);
      await _ctrl(tester, LogicalKeyboardKey.digit5);
      // na janela larga a primeira rolagem da tela e' a do trilho
      Future<void> tocarNosAjustes(String chave) async {
        await tester.scrollUntilVisible(
          find.byKey(Key(chave)),
          120,
          scrollable: find
              .descendant(
                of: find.byType(TelaAjustes),
                matching: find.byType(Scrollable),
              )
              .first,
        );
        await tocar(tester, find.byKey(Key(chave)));
      }

      await tocarNosAjustes('nova_frase');
      await tester.enterText(find.byKey(const Key('segredo_atual')), pin);
      await tocar(tester, find.byKey(const Key('confirmar_segredo')));
      expect(banca.sessao.anotandoFrase, isTrue);
      await _ctrl(tester, LogicalKeyboardKey.keyL);
      await tocar(tester, find.byKey(const Key('continuar_digitando')));
      expect(banca.sessao.fase, Fase.aberta);
      expect(banca.sessao.anotandoFrase, isTrue);
      await _ctrl(tester, LogicalKeyboardKey.keyL);
      await tocar(tester, find.byKey(const Key('descartar_digitado')));
      expect(banca.sessao.fase, Fase.bloqueada);
      // a senha do backup escrita e ainda nao definida
      await digitar(tester, pin);
      await _ctrl(tester, LogicalKeyboardKey.digit5);
      await tocarNosAjustes('abrir_backup');
      await tocar(tester, find.byKey(const Key('senha_do_backup')));
      await tester.enterText(find.byKey(const Key('segredo_atual')), pin);
      await tocar(tester, find.byKey(const Key('confirmar_segredo')));
      final senha = find.byKey(const Key('senha_nova_do_backup'));
      await tester.enterText(senha, 'doze letras ou mais');
      await _ctrl(tester, LogicalKeyboardKey.keyL);
      await tocar(tester, find.byKey(const Key('continuar_digitando')));
      expect(banca.sessao.fase, Fase.aberta);
      await tester.enterText(
        find.byKey(const Key('senha_repetida_do_backup')),
        'doze letras ou mais',
      );
      await tocar(tester, find.byKey(const Key('definir_senha_do_backup')));
      // definida, nao ha' mais o que perder
      await _ctrl(tester, LogicalKeyboardKey.keyL);
      expect(banca.sessao.fase, Fase.bloqueada);
    },
  );

  testWidgets('o aviso da espera fica por cima da folha e nao tira o erro', (
    tester,
  ) async {
    final banca = await _noComputador(tester);
    final casca = tester.element(find.byType(NavigationRail));
    unawaited(
      showModalBottomSheet<void>(
        context: casca,
        builder: (_) => const SizedBox(height: 300, child: Text('folha')),
      ),
    );
    await tester.pumpAndSettle();
    final trava = Completer<void>();
    unawaited(UmaDeCadaVez.contar(() => trava.future));
    await tester.sendKeyDownEvent(LogicalKeyboardKey.controlLeft);
    await tester.sendKeyEvent(LogicalKeyboardKey.keyL);
    await tester.sendKeyUpEvent(LogicalKeyboardKey.controlLeft);
    await tester.pump(const Duration(milliseconds: 500));
    await tester.pump();
    final espera = find.text('Terminando de gravar para bloquear.');
    expect(espera.hitTestable(), findsOneWidget);
    // outra gravacao falha enquanto isso: as duas mensagens convivem
    ScaffoldMessenger.of(casca)
        .showSnackBar(const SnackBar(content: Text('falhou')));
    await tester.pump(const Duration(seconds: 1));
    expect(find.text('falhou'), findsOneWidget);
    expect(espera, findsOneWidget);
    trava.complete();
    await tester.pumpAndSettle();
    expect(espera, findsNothing);
    expect(banca.sessao.fase, Fase.bloqueada);
  });

  testWidgets('a paleta acha, anda com as setas e faz com o Enter', (
    tester,
  ) async {
    await _noComputador(tester);
    await _ctrl(tester, teclaDaPaleta);
    expect(_paleta, findsOneWidget);
    await tester.enterText(_textoDaPaleta, 'AGENDA');
    await tester.pump();
    await _tecla(tester, LogicalKeyboardKey.enter);
    expect(_paleta, findsNothing);
    expect(_destino(tester), 1);
    // o segundo item, pela seta; a seta para cima volta ao primeiro
    await _ctrl(tester, teclaDaPaleta);
    await _tecla(tester, LogicalKeyboardKey.arrowDown);
    await _tecla(tester, LogicalKeyboardKey.arrowDown);
    await _tecla(tester, LogicalKeyboardKey.arrowUp);
    await _tecla(tester, LogicalKeyboardKey.arrowUp);
    await _tecla(tester, LogicalKeyboardKey.enter);
    expect(find.text('Salvar'), findsOneWidget);
    await _tecla(tester, LogicalKeyboardKey.escape);
    // Esc e Ctrl+K fecham sem fazer nada
    for (final fechar in [
      () => _tecla(tester, LogicalKeyboardKey.escape),
      () => _ctrl(tester, teclaDaPaleta),
    ]) {
      await tocar(tester, find.byKey(const Key('abrir_paleta')));
      expect(_paleta, findsOneWidget);
      await fechar();
      expect(_paleta, findsNothing);
      expect(_destino(tester), 1);
    }
  });

  testWidgets('dois Enter no mesmo quadro fazem uma vez so', (tester) async {
    await _noComputador(tester);
    await _ctrl(tester, teclaDaPaleta);
    await tester.sendKeyEvent(LogicalKeyboardKey.enter);
    await tester.sendKeyEvent(LogicalKeyboardKey.enter);
    await tester.pumpAndSettle();
    expect(find.text('Salvar'), findsOneWidget);
    await _tecla(tester, LogicalKeyboardKey.escape);
    expect(find.text('Salvar'), findsNothing);
    expect(_destino(tester), 0);
  });

  testWidgets('o gasto escrito na paleta ja abre lido no Lancar', (
    tester,
  ) async {
    await _noComputador(tester);
    await _ctrl(tester, teclaDaPaleta);
    await tester.enterText(_textoDaPaleta, 'mercado 84,90');
    await tester.pump();
    await _tecla(tester, LogicalKeyboardKey.enter);
    expect(find.text('mercado 84,90'), findsOneWidget);
    expect(textoDe(tester, 'valor'), contains('84,90'));
  });

  testWidgets('o gasto escrito entra mesmo com defeito nos habitos', (
    tester,
  ) async {
    final banca = await _noComputador(tester);
    banca.nucleo.erroNosHabitos = StateError('defeito');
    await _ctrl(tester, teclaDaPaleta);
    await tester.enterText(_textoDaPaleta, 'mercado 84,90');
    await tester.pump();
    await _tecla(tester, LogicalKeyboardKey.enter);
    expect(tester.takeException(), isStateError);
    expect(textoDe(tester, 'valor'), contains('84,90'));
  });

  testWidgets('buscar poe o cursor no campo, na janela larga e na estreita', (
    tester,
  ) async {
    for (final tamanho in const [Size(1280, 800), Size(380, 520)]) {
      await _noComputador(tester, tamanho: tamanho);
      await _ctrl(tester, LogicalKeyboardKey.digit4);
      await _ctrl(tester, LogicalKeyboardKey.keyF);
      final campo = find.byKey(const Key('busca'));
      expect(campo.hitTestable(), findsOneWidget, reason: '$tamanho');
      expect(tester.widget<TextField>(campo).focusNode!.hasFocus, isTrue);
      await _ctrl(tester, teclaDaPaleta);
      await tester.enterText(_textoDaPaleta, 'padaria');
      await tester.pump();
      await tocar(tester, find.byKey(const Key('comando_buscar_texto')));
      expect(tester.widget<TextField>(campo).controller!.text, 'padaria');
      await tester.pumpWidget(const SizedBox());
    }
  });

  test('a procura ignora acento e ordem, e o numero poe o gasto antes', () {
    Comando comando(String nome, [String termos = '']) =>
        Comando(nome: nome, icone: Icons.add, termos: termos, fazer: () {});
    final todos = [
      comando('Importar extrato', 'ofx'),
      comando('Início'),
      comando('Cartão azul', 'cartao fatura'),
    ];
    final livres = [comando('livre')];
    List<String> nomes(String texto) => [
      for (final c in acharComandos(texto, todos, livres)) c.nome,
    ];
    expect(nomes('  '), ['Importar extrato', 'Início', 'Cartão azul']);
    expect(nomes('inicio'), ['Início', 'livre']);
    expect(nomes('azul fatura'), ['Cartão azul', 'livre']);
    expect(nomes('OFX'), ['Importar extrato', 'livre']);
    expect(nomes('zzz'), ['livre']);
    expect(nomes('azul 2'), ['livre']);
  });
}
