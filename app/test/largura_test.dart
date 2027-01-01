// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

/// A janela larga: as duas colunas de cada destino, a largura em que elas nascem e as outras telas sem estouro.
library;

import 'package:flutter_test/flutter_test.dart';
import 'package:gaiafin/pecas.dart';
import 'package:gaiafin/telas/agenda.dart';
import 'package:gaiafin/tema.dart';
import 'package:material_ui/material_ui.dart';

import 'banca.dart';
import 'base_test.dart' show contraste;

const _janelas = [Size(1280, 800), Size(1920, 1080)];

Future<Banca> _exemplo(WidgetTester tester, Size tamanho) async {
  final banca = await montar(tester, tamanho: tamanho);
  await tocar(tester, find.text('Ver com dados de exemplo'));
  return banca;
}

/// Pelo trilho: o Inicio tambem tem um cartao chamado "Contas".
Future<void> _ir(WidgetTester tester, String destino) => tocar(
  tester,
  find.descendant(
    of: find.byType(NavigationRail),
    matching: find.text(destino),
  ),
);

/// Os dois estao na tela, sem rolar, um em cada coluna.
void _ladoALado(WidgetTester tester, Finder esquerda, Finder direita) {
  expect(esquerda.hitTestable(), findsOneWidget);
  expect(direita.hitTestable(), findsOneWidget);
  expect(
    tester.getRect(esquerda).right,
    lessThan(tester.getRect(direita).left),
    reason: '$esquerda ao lado de $direita',
  );
}

void main() {
  for (final tamanho in _janelas) {
    final nome = '${tamanho.width.toInt()}x${tamanho.height.toInt()}';

    testWidgets('$nome: cada destino usa as duas colunas', (tester) async {
      await _exemplo(tester, tamanho);
      _ladoALado(
        tester,
        find.byKey(const Key('saldo')),
        find.byKey(const Key('busca')),
      );
      // o que vem aparece junto do calendario, e nao embaixo dele
      await _ir(tester, 'Agenda');
      _ladoALado(
        tester,
        find.byKey(const Key('mes_da_agenda')),
        find.text('O que vem no mês'),
      );
      await _ir(tester, 'Plano');
      _ladoALado(
        tester,
        find.byKey(const Key('teto_do_mes')),
        find.byKey(const Key('nova_meta')),
      );
      await _ir(tester, 'Contas');
      _ladoALado(
        tester,
        find.byKey(const Key('conta_Carteira')),
        find.byKey(const Key('importar_extrato')),
      );
      _ladoALado(
        tester,
        find.text('Total'),
        find.byKey(const Key('importar_extrato')),
      );
      await _ir(tester, 'Ajustes');
      _ladoALado(
        tester,
        find.byKey(const Key('abrir_categorias')),
        find.byKey(const Key('diagnostico')),
      );
      expect(tester.takeException(), isNull);
    });

    testWidgets('$nome: nada se estica alem do que se le numa olhada', (
      tester,
    ) async {
      await _exemplo(tester, tamanho);
      final saldo = tester.getRect(find.byKey(const Key('saldo')));
      final busca = tester.getRect(find.byKey(const Key('busca')));
      expect(busca.right - saldo.left, lessThanOrEqualTo(1200));
      await _ir(tester, 'Contas');
      final conta = tester.getRect(find.byKey(const Key('conta_Carteira')));
      expect(conta.width, lessThanOrEqualTo(600));
    });

    testWidgets('$nome: as outras telas abrem sem estouro', (tester) async {
      final banca = await _exemplo(tester, tamanho);
      Future<void> abrirEVoltar(String destino, String chave) async {
        await _ir(tester, destino);
        await tocar(tester, find.byKey(Key(chave)));
        expect(tester.takeException(), isNull, reason: chave);
        final navegador = tester.state<NavigatorState>(
          find.byType(Navigator).first,
        );
        expect(navegador.canPop(), isTrue, reason: '$chave abre por cima');
        await tester.binding.handlePopRoute();
        await tester.pumpAndSettle();
        expect(navegador.canPop(), isFalse, reason: '$chave fecha');
      }

      await abrirEVoltar('Início', 'lancar');
      await abrirEVoltar('Início', 'posso_gastar');
      await abrirEVoltar('Agenda', 'abrir_fixas');
      await abrirEVoltar('Plano', 'nova_meta');
      await abrirEVoltar('Contas', 'nova_conta');
      await abrirEVoltar('Contas', 'conta_Cartão');
      await abrirEVoltar('Contas', 'importar_extrato');
      await abrirEVoltar('Ajustes', 'abrir_categorias');
      await abrirEVoltar('Ajustes', 'abrir_regras');
      await abrirEVoltar('Ajustes', 'diagnostico');
      await abrirEVoltar('Ajustes', 'abrir_falhas');
      expect(banca.sessao.demonstracao, isTrue);
    });
  }

  testWidgets('alargar a janela nunca tira a segunda coluna', (tester) async {
    await _exemplo(tester, const Size(760, 800));
    await _ir(tester, 'Contas');
    bool duas() =>
        tester.getTopLeft(find.byKey(const Key('importar_extrato'))).dx >
        tester.getTopRight(find.byKey(const Key('conta_Carteira'))).dx;
    expect(duas(), isFalse);
    var abriu = false;
    for (var largura = 760.0; largura <= 1400; largura += 20) {
      tester.view.physicalSize = Size(largura, 800);
      await tester.pumpAndSettle();
      expect(tester.takeException(), isNull, reason: '$largura');
      if (abriu) expect(duas(), isTrue, reason: 'sumiu em $largura');
      abriu = duas();
    }
    expect(abriu, isTrue);
  });

  testWidgets('as colunas rolam cada uma por si', (tester) async {
    await _exemplo(tester, const Size(1280, 500));
    await _ir(tester, 'Agenda');
    final mes = find.byKey(const Key('mes_da_agenda'));
    final titulo = find.text('O que vem no mês');
    final onde = tester.getTopLeft(titulo);
    final antes = tester.getTopLeft(mes).dy;
    await tester.drag(mes, const Offset(0, -30));
    await tester.pumpAndSettle();
    expect(tester.getTopLeft(mes).dy, lessThan(antes));
    expect(tester.getTopLeft(titulo), onde);
  });

  testWidgets('na agenda o valor da linha sem menu para na margem', (
    tester,
  ) async {
    await _exemplo(tester, const Size(1280, 800));
    await _ir(tester, 'Agenda');
    // a fatura deste mes ja' venceu no dia do teste: a do mes seguinte e' a linha sem menu
    await tocar(tester, find.byKey(const Key('mes_seguinte')));
    var semMenu = 0;
    for (final linha in find.byType(LinhaDaAgenda).hitTestable().evaluate()) {
      final esta = find.byElementPredicate((e) => e == linha);
      final menu = find.descendant(
        of: esta,
        matching: find.byType(PopupMenuButton<int>),
      );
      if (menu.evaluate().isNotEmpty) continue;
      semMenu++;
      final valor = find.descendant(of: esta, matching: find.byType(Valor));
      expect(tester.getRect(esta).right - tester.getRect(valor).right, 20);
    }
    expect(semMenu, greaterThan(0));
  });

  testWidgets('deitado e largo, o botao de lancar nao tapa o fim da coluna', (
    tester,
  ) async {
    // baixa demais para o trilho: o botao flutua sobre as colunas
    await _exemplo(tester, const Size(1100, 460));
    for (final destino in ['Agenda', 'Plano', 'Contas']) {
      await tocar(
        tester,
        find.descendant(
          of: find.byType(NavigationBar),
          matching: find.text(destino),
        ),
      );
      final colunas = find.descendant(
        of: find.byType(DuasColunas),
        matching: find.byType(ListView),
      );
      expect(colunas, findsNWidgets(2), reason: destino);
      for (final coluna in tester.widgetList<ListView>(colunas)) {
        final botao = tester.getRect(find.byKey(const Key('lancar')));
        final fim = tester.getRect(colunas.first).bottom;
        expect(
          (coluna.padding! as EdgeInsets).bottom,
          greaterThanOrEqualTo(fim - botao.top),
          reason: destino,
        );
      }
    }
  });

  testWidgets('letra grande na janela larga nao estoura', (tester) async {
    tester.platformDispatcher.textScaleFactorTestValue = 2;
    addTearDown(tester.platformDispatcher.clearTextScaleFactorTestValue);
    await _exemplo(tester, const Size(1280, 800));
    for (final destino in ['Agenda', 'Plano', 'Contas', 'Ajustes', 'Início']) {
      await _ir(tester, destino);
      expect(tester.takeException(), isNull, reason: destino);
    }
  });

  test('no escuro o contorno do dialogo e da folha aparece', () {
    final tema = temaDe(Brightness.dark);
    final fundo = paletaDe(Brightness.dark).fundo;
    // a tela de tras fica apagada pelo veu do dialogo: o contorno se mede contra ela e contra o proprio dialogo
    final apagado = Color.alphaBlend(Colors.black54, fundo);
    for (final forma in [
      tema.dialogTheme.shape!,
      tema.bottomSheetTheme.shape!,
    ]) {
      final lado = (forma as OutlinedBorder).side;
      expect(lado.style, BorderStyle.solid);
      expect(contraste(lado.color, fundo), greaterThanOrEqualTo(3));
      expect(contraste(lado.color, apagado), greaterThanOrEqualTo(3));
    }
  });
}
