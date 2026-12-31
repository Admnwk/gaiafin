// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

/// O relogio do aparelho (recuado, virada do dia) e as protecoes da sessao: ociosidade, PIN antigo, frase nova,
/// frase escondida e a entrada nos dados de exemplo.
library;

import 'package:flutter_test/flutter_test.dart';
import 'package:gaiafin/aplicativo.dart';
import 'package:gaiafin/sessao.dart';
import 'package:material_ui/material_ui.dart';

import 'banca.dart';

void main() {
  testWidgets('relogio do aparelho recuado na volta fecha o banco', (
    tester,
  ) async {
    final banca = await montar(tester, comBanco: true);
    await digitar(tester, pin);
    expect(banca.sessao.fase, Fase.aberta);

    // saiu as 10h e "voltou" as 9h: alguem recuou a hora para nao passar pelo PIN
    await sairEVoltar(tester, banca, const Duration(hours: -1));
    expect(banca.sessao.fase, Fase.bloqueada);
    expect(banca.nucleo.aberto, isFalse);
  });

  testWidgets(
    'aberto e parado na tela fecha sozinho; um toque recomeca a conta',
    (tester) async {
      final banca = await montar(tester, comBanco: true);
      await digitar(tester, pin);

      await tester.pump(tempoOcioso - const Duration(seconds: 20));
      expect(banca.sessao.fase, Fase.aberta);
      await tocar(tester, find.text('Ajustes'));
      await tester.pump(tempoOcioso - const Duration(seconds: 20));
      expect(banca.sessao.fase, Fase.aberta);

      await tester.pump(passoOcioso * 2);
      await tester.pumpAndSettle();
      expect(banca.sessao.fase, Fase.bloqueada);
      expect(banca.nucleo.aberto, isFalse);
      expect(find.text('Digite o seu PIN'), findsOneWidget);
    },
  );

  testWidgets('nos dados de exemplo a ociosidade nao fecha', (tester) async {
    final banca = await montar(tester);
    await tocar(tester, find.text('Ver com dados de exemplo'));
    expect(banca.sessao.demonstracao, isTrue);
    await tester.pump(tempoOcioso * 2);
    expect(banca.sessao.fase, Fase.aberta);
    expect(banca.sessao.demonstracao, isTrue);
  });

  testWidgets('a meia-noite com o aplicativo aberto troca o dia das telas', (
    tester,
  ) async {
    final banca = await montar(tester, comBanco: true);
    banca.agora = DateTime(2026, 12, 31, 23, 59, 30);
    await digitar(tester, pin);
    expect(banca.sessao.hoje, '2026-12-31');
    expect(find.textContaining('dezembro de 2026'), findsOneWidget);

    // o relogio passa da meia-noite com o aplicativo na tela, sem toque nem gravacao
    banca.agora = DateTime(2027, 1, 1, 0, 0, 2);
    await tester.pump(const Duration(seconds: 32));
    await tester.pumpAndSettle();
    expect(banca.sessao.hoje, '2027-01-01');
    expect(find.textContaining('janeiro de 2027'), findsOneWidget);
    expect(banca.sessao.fase, Fase.aberta);
  });

  testWidgets('voltar para a tela em outro dia rele o dia', (tester) async {
    final banca = await montar(tester, comBanco: true);
    banca.agora = DateTime(2026, 12, 31, 23, 59, 50);
    await digitar(tester, pin);
    expect(banca.sessao.hoje, '2026-12-31');

    // fora da tela 20 s, menos que o bloqueio, mas o dia virou
    await sairEVoltar(tester, banca, const Duration(seconds: 20));
    expect(banca.sessao.fase, Fase.aberta);
    expect(banca.sessao.hoje, '2027-01-01');
    expect(find.textContaining('janeiro de 2027'), findsOneWidget);
  });

  testWidgets('o PIN de 6 criado antes do minimo de 8 continua abrindo', (
    tester,
  ) async {
    final banca = await montar(tester, comBanco: true);
    // a guarda de antes: o nucleo nao anotava os digitos, e a situacao diz 6
    banca.nucleo.segredo = '135790';
    await banca.sessao.iniciar();
    await tester.pumpAndSettle();
    expect(banca.sessao.guarda?.digitos, 6);
    expect(find.bySemanticsLabel('0 de 6 dígitos'), findsOneWidget);

    await digitar(tester, '135790');
    expect(banca.sessao.fase, Fase.aberta);
  });

  testWidgets('o PIN novo tem 8 digitos', (tester) async {
    final banca = await montar(tester);
    await tocar(tester, find.text('Começar'));
    expect(find.bySemanticsLabel('0 de 8 dígitos'), findsOneWidget);
    // seis digitos nao bastam: a tela espera os oito
    await digitar(tester, '135790');
    expect(find.text('Repita o PIN'), findsNothing);
    await digitar(tester, '24');
    expect(find.text('Repita o PIN'), findsOneWidget);
    expect(banca.nucleo.segredo, isNull);
  });

  testWidgets('sair da frase nova sem anotar pede confirmacao', (tester) async {
    final banca = await montar(tester, comBanco: true);
    await digitar(tester, pin);
    await tocar(tester, find.text('Ajustes'));
    await tocar(tester, find.byKey(const Key('nova_frase')));
    await tester.enterText(find.byKey(const Key('segredo_atual')), pin);
    await tocar(tester, find.byKey(const Key('confirmar_segredo')));
    expect(find.text('Anote a frase de recuperação'), findsOneWidget);

    // voltar: o aviso aparece, e "continuar anotando" fica na frase
    await tester.binding.handlePopRoute();
    await tester.pumpAndSettle();
    expect(find.text('Sair sem anotar?'), findsOneWidget);
    await tocar(tester, find.byKey(const Key('continuar_anotando')));
    expect(find.text('Anote a frase de recuperação'), findsOneWidget);

    // "sair" sai, e a frase de antes continua a que abre
    await tester.binding.handlePopRoute();
    await tester.pumpAndSettle();
    await tocar(tester, find.byKey(const Key('sair_sem_anotar')));
    expect(find.text('Anote a frase de recuperação'), findsNothing);
    expect(find.byKey(const Key('nova_frase')), findsOneWidget);
    expect(banca.nucleo.frase, fraseDeMentira);
  });

  testWidgets('a frase da recuperacao pode ficar escondida', (tester) async {
    await montar(tester, comBanco: true);
    await tocar(tester, find.text('Esqueci o PIN'));
    await escrever(tester, const Key('frase'), 'abacate ba');
    expect(find.widgetWithText(ActionChip, 'bala'), findsOneWidget);
    TextField campo() =>
        tester.widget<TextField>(find.byKey(const Key('frase')));
    expect(campo().obscureText, isFalse);

    await tocar(tester, find.byKey(const Key('ocultar_frase')));
    expect(campo().obscureText, isTrue);
    // a sugestao mostraria a palavra que se digita
    expect(find.byType(ActionChip), findsNothing);
    expect(campo().controller!.text, 'abacate ba');

    await tocar(tester, find.byKey(const Key('ocultar_frase')));
    expect(campo().obscureText, isFalse);
    expect(find.widgetWithText(ActionChip, 'bala'), findsOneWidget);
  });

  testWidgets('dados de exemplo nao entram carregando nem por cima deles', (
    tester,
  ) async {
    final banca = await montar(tester);
    await tocar(tester, find.text('Ver com dados de exemplo'));
    expect(banca.sessao.demonstracao, isTrue);
    await expectLater(
      banca.sessao.entrarNaDemonstracao(),
      throwsA(isA<StateError>()),
    );
    expect(banca.sessao.demonstracao, isTrue);
  });
}
