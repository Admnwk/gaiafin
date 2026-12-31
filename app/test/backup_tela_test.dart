// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

/// As telas do backup: a pasta, o aviso do Inicio, a senha do backup e restaurar na primeira vez e por cima.
library;

import 'dart:async';
import 'dart:typed_data';

import 'package:flutter_test/flutter_test.dart';
import 'package:gaiafin/nucleo.dart';
import 'package:gaiafin/sessao.dart';
import 'package:material_ui/material_ui.dart';

import 'banca.dart';

const _pasta = 'pasta-do-backup';

Future<Banca> _aberto(WidgetTester tester) async {
  final banca = await montar(tester, comBanco: true);
  await digitar(tester, pin);
  expect(banca.sessao.fase, Fase.aberta);
  return banca;
}

Future<void> _irAoBackup(WidgetTester tester) async {
  await tocar(tester, find.text('Ajustes'));
  await tocar(tester, find.byKey(const Key('abrir_backup')));
}

Future<void> _lancar(Banca banca) async {
  final sessao = banca.sessao;
  await banca.nucleo.salvarLancamento(
    sessao.espaco,
    null,
    DadosDoLancamento(
      conta: sessao.contas.first.id,
      valor: -1500,
      data: sessao.hoje,
      descricao: 'padaria',
    ),
  );
  await sessao.depoisDeGravar();
}

void main() {
  testWidgets(
    'escolher a pasta grava o primeiro backup e a situacao mostra quando',
    (tester) async {
      final banca = await _aberto(tester);
      await _irAoBackup(tester);
      expect(
        textoDe(tester, 'situacao_do_backup'),
        'Nenhum backup destes dados neste aparelho.',
      );
      final fazer = tester.widget<ListTile>(
        find.byKey(const Key('fazer_backup')),
      );
      expect(fazer.enabled, isFalse, reason: 'sem pasta');

      await tocar(tester, find.byKey(const Key('exportar_backup')));
      expect(find.text('Backup salvo.'), findsOneWidget);
      expect(
        textoDe(tester, 'situacao_do_backup'),
        'Último backup: 14/12/2026 às 10:00, salvo em outro lugar.',
      );

      banca.agora = banca.agora.add(const Duration(minutes: 1));
      banca.destino.proximaPasta = _pasta;
      await tocar(tester, find.byKey(const Key('pasta_do_backup')));
      expect(
        find.text('Pasta escolhida. O primeiro backup já está nela.'),
        findsOneWidget,
      );
      expect(banca.destino.pastas[_pasta]!.keys, [
        'gaiafin_${banca.preferencias.aparelho}_2026-12-14-1001.gfbak',
      ]);
      expect(
        textoDe(tester, 'situacao_do_backup'),
        'Último backup: 14/12/2026 às 10:01.',
      );

      banca.agora = banca.agora.add(const Duration(minutes: 2));
      await tocar(tester, find.byKey(const Key('fazer_backup')));
      expect(find.text('Backup gravado e conferido.'), findsOneWidget);
      expect(
        textoDe(tester, 'situacao_do_backup'),
        'Último backup: 14/12/2026 às 10:03.',
      );

      // a pasta sumiu: o backup falha, a situacao diz o motivo e a pasta pede para escolher de novo
      banca.destino.pastas.remove(_pasta);
      await tocar(tester, find.byKey(const Key('fazer_backup')));
      expect(
        textoDe(tester, 'situacao_do_backup'),
        startsWith('O último backup falhou: A pasta do backup sumiu'),
      );
      expect(
        find.textContaining('Toque para escolher de novo'),
        findsOneWidget,
      );
    },
  );

  testWidgets(
    'o Inicio avisa quando ha lancamento sem backup, e o aviso leva ao backup',
    (tester) async {
      final banca = await _aberto(tester);
      expect(find.byKey(const Key('cartao_do_backup')), findsNothing);
      await _lancar(banca);
      await tester.pumpAndSettle();
      expect(
        find.byKey(const Key('cartao_do_backup')),
        findsNothing,
        reason: 'os 7 dias contam de agora',
      );
      banca.agora = banca.agora.add(const Duration(days: 7));
      await banca.sessao.conferirODia();
      await tester.pumpAndSettle();
      expect(find.byKey(const Key('cartao_do_backup')), findsOneWidget);

      // sete dias sem um toque: o primeiro tranca
      await banca.sessao.bloquear();
      await tester.pumpAndSettle();
      await digitar(tester, pin);
      await tocar(tester, find.byKey(const Key('abrir_backup_do_inicio')));
      banca.destino.proximaPasta = _pasta;
      await tocar(tester, find.byKey(const Key('pasta_do_backup')));
      await tocar(tester, find.byType(BackButton));
      expect(find.byKey(const Key('cartao_do_backup')), findsNothing);

      // a falha do automatico (ao sair da tela) traz o aviso de volta, com o motivo
      await _lancar(banca);
      banca.destino.pastas.remove(_pasta);
      banca.agora = banca.agora.add(const Duration(days: 1));
      await banca.sessao.backupAutomatico();
      await tester.pumpAndSettle();
      expect(find.byKey(const Key('cartao_do_backup')), findsOneWidget);
      expect(find.textContaining('O último backup falhou'), findsOneWidget);
    },
  );

  testWidgets('a senha do backup: o PIN atual, 12 ou mais, as duas iguais', (
    tester,
  ) async {
    final banca = await _aberto(tester);
    await _irAoBackup(tester);
    await tocar(tester, find.byKey(const Key('senha_do_backup')));
    await tester.enterText(find.byKey(const Key('segredo_atual')), pin);
    await tocar(tester, find.byKey(const Key('confirmar_segredo')));

    await tester.enterText(
      find.byKey(const Key('senha_nova_do_backup')),
      'curta',
    );
    await tester.enterText(
      find.byKey(const Key('senha_repetida_do_backup')),
      'curta',
    );
    await tocar(tester, find.byKey(const Key('definir_senha_do_backup')));
    expect(find.text('Use 12 caracteres ou mais.'), findsOneWidget);

    await tester.enterText(
      find.byKey(const Key('senha_nova_do_backup')),
      'uma senha longa do backup',
    );
    await tester.enterText(
      find.byKey(const Key('senha_repetida_do_backup')),
      'uma senha longa do backupX',
    );
    await tocar(tester, find.byKey(const Key('definir_senha_do_backup')));
    expect(find.text('As duas não são iguais.'), findsOneWidget);

    await tester.enterText(
      find.byKey(const Key('senha_repetida_do_backup')),
      'uma senha longa do backup',
    );
    await tocar(tester, find.byKey(const Key('definir_senha_do_backup')));
    expect(banca.nucleo.senhaDoBackup, 'uma senha longa do backup');
    expect(find.textContaining('Senha do backup definida'), findsOneWidget);
    expect(find.textContaining('Definida: abre os backups'), findsOneWidget);
  });

  testWidgets('o PIN errado na senha do backup volta para o PIN', (
    tester,
  ) async {
    final banca = await _aberto(tester);
    await _irAoBackup(tester);
    await tocar(tester, find.byKey(const Key('senha_do_backup')));
    await tester.enterText(find.byKey(const Key('segredo_atual')), '99999999');
    await tocar(tester, find.byKey(const Key('confirmar_segredo')));
    await tester.enterText(
      find.byKey(const Key('senha_nova_do_backup')),
      'uma senha longa do backup',
    );
    await tester.enterText(
      find.byKey(const Key('senha_repetida_do_backup')),
      'uma senha longa do backup',
    );
    await tocar(tester, find.byKey(const Key('definir_senha_do_backup')));
    expect(find.byKey(const Key('segredo_atual')), findsOneWidget);
    expect(banca.nucleo.senhaDoBackup, isNull);
  });

  testWidgets('primeira vez: ja tenho um backup, pela frase, com PIN novo', (
    tester,
  ) async {
    final banca = await montar(tester);
    expect(banca.sessao.fase, Fase.primeiraVez);
    await tocar(tester, find.byKey(const Key('ja_tenho_backup')));

    // o arquivo que nao e' backup diz isso e deixa escolher outro
    banca.destino.proximoBackup = Uint8List.fromList([1, 2, 3]);
    await tocar(tester, find.byKey(const Key('escolher_backup')));
    expect(
      find.text('Esse arquivo não é um backup do gaiafin.'),
      findsOneWidget,
    );

    banca.destino.proximoBackup = banca.nucleo.backupDeOutroAparelho(
      criadoMs: DateTime(2026, 12, 1, 8, 30).millisecondsSinceEpoch,
    );
    await tocar(tester, find.byKey(const Key('escolher_backup')));
    expect(
      textoDe(tester, 'resumo_do_backup'),
      'Backup de 01/12/2026 às 08:30',
    );
    expect(
      find.byKey(const Key('abrir_com')),
      findsNothing,
      reason: 'sem senha do backup',
    );

    // a frase errada so' aparece depois do PIN, e volta para a frase
    final errada = fraseDeMentira.split(' ').reversed.join(' ');
    await tester.enterText(find.byKey(const Key('frase')), errada);
    await tester.pumpAndSettle();
    await tocar(tester, find.byKey(const Key('continuar_restaurar')));
    await digitar(tester, pin);
    await digitar(tester, pin);
    expect(
      find.text('Essa não é a frase de recuperação deste aparelho.'),
      findsOneWidget,
    );
    expect(banca.sessao.fase, Fase.primeiraVez);

    await tester.enterText(find.byKey(const Key('frase')), fraseDeMentira);
    await tester.pumpAndSettle();
    await tocar(tester, find.byKey(const Key('continuar_restaurar')));
    await digitar(tester, pin);
    await digitar(tester, pin);
    expect(banca.sessao.fase, Fase.aberta);
    expect(banca.nucleo.chaveDoBanco, 9);
    expect(find.byKey(const Key('ja_tenho_backup')), findsNothing);
  });

  testWidgets(
    'por cima: o aviso, a senha do backup, o PIN atual errado e o certo',
    (tester) async {
      final banca = await _aberto(tester);
      await _lancar(banca);
      banca.destino.proximaPasta = _pasta;
      await _irAoBackup(tester);
      await tocar(tester, find.byKey(const Key('pasta_do_backup')));
      await tocar(tester, find.byKey(const Key('restaurar_backup')));

      banca.destino.proximoBackup = banca.nucleo.backupDeOutroAparelho(
        senha: 'uma senha longa do backup',
      );
      await tocar(tester, find.byKey(const Key('escolher_backup')));
      await tocar(tester, find.text('Senha do backup').last);
      await tester.enterText(
        find.byKey(const Key('senha_do_backup_campo')),
        'uma senha longa do backup',
      );
      await tester.pumpAndSettle();
      await tocar(tester, find.byKey(const Key('continuar_restaurar')));
      expect(find.byKey(const Key('aviso_substitui_tudo')), findsOneWidget);
      expect(
        find.textContaining('na pasta do backup automático'),
        findsOneWidget,
      );

      await tester.enterText(
        find.byKey(const Key('segredo_atual')),
        '99999999',
      );
      await tester.pumpAndSettle();
      await tocar(tester, find.byKey(const Key('confirmar_restaurar')));
      expect(find.text('Não é esse. Tente de novo.'), findsOneWidget);
      expect(banca.nucleo.lancados, hasLength(1), reason: 'nada trocado');

      await tester.enterText(find.byKey(const Key('segredo_atual')), pin);
      await tester.pumpAndSettle();
      await tocar(tester, find.byKey(const Key('confirmar_restaurar')));
      // o backup era de outro aparelho: a frase do papel deixou de valer, e quem usa precisa saber
      expect(find.textContaining('agora são as dele'), findsOneWidget);
      expect(banca.nucleo.lancados, isEmpty);
      expect(banca.nucleo.chaveDoBanco, 9);
      expect(
        banca.destino.pastas[_pasta],
        hasLength(greaterThanOrEqualTo(2)),
        reason: 'o atual foi guardado antes',
      );
      expect(find.byKey(const Key('confirmar_restaurar')), findsNothing);
    },
  );

  testWidgets('por cima sem pasta: desistir de salvar o atual nao troca nada', (
    tester,
  ) async {
    final banca = await _aberto(tester);
    await _lancar(banca);
    await _irAoBackup(tester);
    await tocar(tester, find.byKey(const Key('restaurar_backup')));
    banca.destino.proximoBackup = banca.nucleo.backupDeOutroAparelho();
    await tocar(tester, find.byKey(const Key('escolher_backup')));
    await tester.enterText(find.byKey(const Key('frase')), fraseDeMentira);
    await tester.pumpAndSettle();
    await tocar(tester, find.byKey(const Key('continuar_restaurar')));
    expect(find.textContaining('você escolhe onde salvar'), findsOneWidget);
    banca.destino.desistirDeExportar = true;
    await tester.enterText(find.byKey(const Key('segredo_atual')), pin);
    await tester.pumpAndSettle();
    await tocar(tester, find.byKey(const Key('confirmar_restaurar')));
    expect(find.textContaining('Nada mudou'), findsOneWidget);
    expect(banca.nucleo.lancados, hasLength(1));
    expect(banca.nucleo.chaveDoBanco, 7);
  });

  testWidgets('o aviso do rodape sai com a tela que bloqueou', (tester) async {
    final banca = await _aberto(tester);
    banca.destino.proximaPasta = _pasta;
    await _irAoBackup(tester);
    await tocar(tester, find.byKey(const Key('pasta_do_backup')));
    expect(find.byType(SnackBar), findsOneWidget);
    await banca.sessao.bloquear();
    await tester.pumpAndSettle();
    expect(banca.sessao.fase, Fase.bloqueada);
    expect(find.byType(SnackBar), findsNothing);
  });

  testWidgets(
    'por cima que falha com o banco ja fechado: vai ao bloqueio, com o motivo',
    (tester) async {
      final banca = await _aberto(tester);
      banca.destino.proximaPasta = _pasta;
      await _irAoBackup(tester);
      await tocar(tester, find.byKey(const Key('pasta_do_backup')));
      await tocar(tester, find.byKey(const Key('restaurar_backup')));
      banca.destino.proximoBackup = banca.nucleo.backupDeOutroAparelho();
      await tocar(tester, find.byKey(const Key('escolher_backup')));
      await tester.enterText(find.byKey(const Key('frase')), fraseDeMentira);
      await tester.pumpAndSettle();
      await tocar(tester, find.byKey(const Key('continuar_restaurar')));
      banca.nucleo
        ..excecaoDepoisDaTroca = const Falha(
          codigo: 'arquivo.falha',
          esperaS: 0,
        )
        ..fechaAoFalhar = true;
      await tester.enterText(find.byKey(const Key('segredo_atual')), pin);
      await tester.pumpAndSettle();
      await tocar(tester, find.byKey(const Key('confirmar_restaurar')));
      expect(banca.sessao.fase, Fase.bloqueada);
      expect(
        textoDe(tester, 'aviso_do_bloqueio'),
        startsWith('A restauração não terminou.'),
      );
      await digitar(tester, pin);
      expect(banca.sessao.fase, Fase.aberta);
      // a noticia ja' foi dada: o proximo bloqueio nao a repete
      await banca.sessao.bloquear();
      await tester.pumpAndSettle();
      expect(textoDe(tester, 'aviso_do_bloqueio'), isEmpty);
    },
  );

  testWidgets(
    'com a biometria ligada, o motivo do bloqueio se le antes de abrir',
    (tester) async {
      final banca = await montar(tester, comBanco: true, biometria: true);
      await digitar(tester, pin);
      await banca.sessao.ligarBiometria();
      banca.destino.pastas[_pasta] = {};
      await banca.preferencias.usarPastaDoBackup(_pasta);
      banca.nucleo
        ..excecaoDepoisDaTroca = const Falha(
          codigo: 'arquivo.falha',
          esperaS: 0,
        )
        ..fechaAoFalhar = true;
      await expectLater(
        banca.sessao.restaurarPorCima(
          banca.nucleo.backupDeOutroAparelho(),
          AberturaDoBackup.frase,
          fraseDeMentira,
          pin,
        ),
        throwsA(isA<Falha>()),
      );
      await tester.pumpAndSettle();
      expect(banca.sessao.fase, Fase.bloqueada);
      expect(
        textoDe(tester, 'aviso_do_bloqueio'),
        startsWith('A restauração não terminou.'),
      );
      expect(find.byKey(const Key('biometria')), findsOneWidget);
    },
  );

  testWidgets(
    'o aplicativo bloqueou com o seletor aberto: o bloqueio diz que nada foi restaurado',
    (tester) async {
      final banca = await _aberto(tester);
      final seletor = banca.destino.seguraExportar = Completer<void>();
      final restaurando = expectLater(
        banca.sessao.restaurarPorCima(
          banca.nucleo.backupDeOutroAparelho(),
          AberturaDoBackup.frase,
          fraseDeMentira,
          pin,
        ),
        throwsA(isA<Falha>()),
      );
      await tester.pumpAndSettle();
      await banca.sessao.bloquear();
      await tester.pumpAndSettle();
      seletor.complete();
      await restaurando;
      await tester.pumpAndSettle();
      expect(
        textoDe(tester, 'aviso_do_bloqueio'),
        'A restauração não terminou: o aplicativo bloqueou antes. Nada mudou.',
      );
    },
  );

  testWidgets(
    'o aplicativo bloqueou e o backup de antes nao gravou: o bloqueio diz',
    (tester) async {
      final banca = await _aberto(tester);
      final seletor = banca.destino.seguraExportar = Completer<void>();
      final restaurando = expectLater(
        banca.sessao.restaurarPorCima(
          banca.nucleo.backupDeOutroAparelho(),
          AberturaDoBackup.frase,
          fraseDeMentira,
          pin,
        ),
        throwsA(isA<Falha>()),
      );
      await tester.pumpAndSettle();
      await banca.sessao.bloquear();
      await tester.pumpAndSettle();
      seletor.completeError(const Falha(codigo: 'arquivo.falha', esperaS: 0));
      await restaurando;
      await tester.pumpAndSettle();
      expect(
        textoDe(tester, 'aviso_do_bloqueio'),
        startsWith('A restauração não terminou.'),
      );
    },
  );

  testWidgets('nos dados de exemplo nao ha backup nos ajustes', (tester) async {
    final banca = await _aberto(tester);
    await banca.sessao.bloquear();
    await banca.sessao.entrarNaDemonstracao();
    await tester.pumpAndSettle();
    await tocar(tester, find.text('Ajustes'));
    expect(find.byKey(const Key('abrir_backup')), findsNothing);
    expect(find.byKey(const Key('cartao_do_backup')), findsNothing);
  });

  testWidgets('sem ler se ha senha do backup, a tela nao finge que nao ha', (
    tester,
  ) async {
    final banca = await _aberto(tester);
    banca.nucleo.senhaDoBackup = 'uma senha longa do backup';
    banca.nucleo.excecaoNaSenhaDoBackup = const Falha(
      codigo: 'banco.falha',
      esperaS: 0,
    );
    await _irAoBackup(tester);
    expect(find.text('Não foi possível ler agora.'), findsOneWidget);
    await tocar(tester, find.byKey(const Key('senha_do_backup')));
    await tester.enterText(find.byKey(const Key('segredo_atual')), pin);
    await tocar(tester, find.byKey(const Key('confirmar_segredo')));
    expect(find.byKey(const Key('tirar_senha_do_backup')), findsOneWidget);
  });
}
