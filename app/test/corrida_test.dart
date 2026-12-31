// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

/// Uma coisa de cada vez nas telas: o segundo toque no mesmo quadro, a resposta que chega depois da mais nova,
/// a falha que nao e' Falha.
library;

import 'dart:io';

import 'package:flutter_test/flutter_test.dart';
import 'package:gaiafin/aplicativo.dart';
import 'package:gaiafin/nucleo.dart';
import 'package:gaiafin/preferencias.dart';
import 'package:gaiafin/sessao.dart';
import 'package:material_ui/material_ui.dart';

import 'banca.dart';
import 'futuro_test.dart' show comCartao, compraEm3x, ver;

const String senha = 'segredo-longo-1';

/// Os dois toques chegam antes de o botao se apagar: o mesmo onPressed, chamado duas vezes no mesmo quadro.
Future<void> doisToques(WidgetTester tester, Key botao) async {
  final acao = tester.widget<ButtonStyleButton>(find.byKey(botao)).onPressed!;
  acao();
  acao();
  await tester.pumpAndSettle();
}

/// Uma fixa mensal de 1.500,00 na Carteira, no dia 14, desde hoje.
Future<ContaFixa> aluguel(Banca banca) async {
  final carteira = banca.sessao.contas.firstWhere(
    (c) => c.dados.nome == 'Carteira',
  );
  final fixa = await banca.nucleo.salvarContaFixa(
    banca.sessao.espaco,
    null,
    DadosDaContaFixa(
      conta: carteira.id,
      valor: -150000,
      descricao: 'Aluguel',
      frequencia: .mensal,
      intervalo: 1,
      dia: 14,
      inicio: banca.sessao.hoje,
    ),
  );
  await banca.sessao.recarregar();
  return fixa;
}

Future<Banca> aberto(WidgetTester tester) async {
  final banca = await montar(tester, comBanco: true);
  await digitar(tester, pin);
  return banca;
}

/// Primeira abertura ja' concluida, sem tela: para o que e' so' da sessao.
Future<Banca> sessaoAberta({bool biometria = false}) async {
  final banca = Banca(biometria: biometria);
  await banca.sessao.iniciar();
  await banca.sessao.criar(pin, .pin);
  await banca.sessao.concluirPrimeiraVez();
  return banca;
}

void main() {
  group('dois toques no mesmo quadro gravam uma vez so', () {
    testWidgets('conta nova', (tester) async {
      final banca = await aberto(tester);
      await tocar(tester, find.text('Contas'));
      await tocar(tester, find.byKey(const Key('nova_conta')));
      await tester.enterText(find.byKey(const Key('nome')), 'Poupança');
      final antes = banca.nucleo.gravacoes;
      await doisToques(tester, const Key('salvar'));
      expect(banca.nucleo.gravacoes - antes, 1);
      expect(
        banca.sessao.contas.where((c) => c.dados.nome == 'Poupança'),
        hasLength(1),
      );
    });

    testWidgets('categoria nova', (tester) async {
      final banca = await aberto(tester);
      await tocar(tester, find.text('Ajustes'));
      await tocar(tester, find.byKey(const Key('abrir_categorias')));
      await tocar(tester, find.byKey(const Key('nova_categoria')));
      await tester.enterText(find.byKey(const Key('nome')), 'Pet');
      final antes = banca.nucleo.gravacoes;
      await doisToques(tester, const Key('salvar'));
      expect(banca.nucleo.gravacoes - antes, 1);
      expect(
        banca.sessao.categorias.where((c) => c.dados.nome == 'Pet'),
        hasLength(1),
      );
    });

    testWidgets('conta fixa nova', (tester) async {
      final banca = await aberto(tester);
      await tocar(tester, find.text('Agenda').last);
      await tocar(tester, find.byKey(const Key('abrir_fixas')));
      await tocar(tester, find.byKey(const Key('nova_fixa')));
      await tester.enterText(find.byKey(const Key('descricao')), 'Aluguel');
      await tester.enterText(find.byKey(const Key('valor')), '150000');
      final antes = banca.nucleo.gravacoes;
      await doisToques(tester, const Key('salvar'));
      expect(banca.nucleo.gravacoes - antes, 1);
      expect(await banca.nucleo.contasFixas(banca.sessao.espaco), hasLength(1));
    });

    testWidgets('pagamento da fatura', (tester) async {
      final (banca, visa) = await comCartao(tester);
      await compraEm3x(banca, visa);
      await tocar(tester, find.text('Contas'));
      await tocar(tester, find.byKey(const Key('conta_Visa')));
      await tocar(tester, find.byKey(const Key('fatura_2027-01')));
      await tocar(tester, find.byKey(const Key('pagar_fatura')));
      await doisToques(tester, const Key('confirmar_pagamento'));
      expect(banca.nucleo.lancados.where((m) => m.transferencia), hasLength(1));
    });

    testWidgets('lancar a prevista', (tester) async {
      final banca = await aberto(tester);
      await aluguel(banca);
      await tester.pumpAndSettle();
      await tocar(tester, find.text('Agenda').last);
      await tocar(tester, find.byKey(const Key('agenda_Aluguel_2026-12-14')));
      final antes = banca.nucleo.gravacoes;
      await doisToques(tester, const Key('confirmar_prevista'));
      expect(banca.nucleo.gravacoes - antes, 1);
      expect(banca.nucleo.lancados, hasLength(1));
    });

    testWidgets('excluir a compra com dois toques longos', (tester) async {
      final (banca, visa) = await comCartao(tester);
      final parcelas = await compraEm3x(banca, visa);
      await tocar(tester, find.text('Contas'));
      await tocar(tester, find.byKey(const Key('conta_Visa')));
      final linha = tester.widget<ListTile>(
        find.byKey(Key('na_fatura_${parcelas[0].id}')),
      );
      final antes = banca.nucleo.gravacoes;
      linha.onLongPress!();
      linha.onLongPress!();
      await tester.pumpAndSettle();
      expect(banca.nucleo.gravacoes - antes, 1);
      // a segunda exclusao, se passasse, trocava este aviso por "nao encontrado"
      expect(find.text('3 parcelas de "Fone" excluídas.'), findsOneWidget);
    });

    testWidgets('Enter duas vezes na senha nova cria uma guarda', (
      tester,
    ) async {
      final banca = await montar(tester);
      await tocar(tester, find.text('Começar'));
      await tocar(tester, find.text('Prefiro uma senha'));
      await tester.enterText(find.byKey(const Key('senha')), senha);
      await tester.enterText(find.byKey(const Key('senha_repetida')), senha);
      final campo = tester.widget<TextField>(
        find.byKey(const Key('senha_repetida')),
      );
      campo.onSubmitted!(senha);
      campo.onSubmitted!(senha);
      await tester.pumpAndSettle();
      expect(banca.nucleo.guardasPedidas, 1);
      expect(find.text('Anote a frase de recuperação'), findsOneWidget);
    });

    testWidgets('Enter duas vezes na senha errada conta um erro', (
      tester,
    ) async {
      final banca = await montar(tester, comBanco: true, senha: senha);
      await tester.enterText(find.byKey(const Key('senha')), 'nao-e-essa');
      final campo = tester.widget<TextField>(find.byKey(const Key('senha')));
      campo.onSubmitted!('nao-e-essa');
      campo.onSubmitted!('nao-e-essa');
      await tester.pumpAndSettle();
      expect(banca.nucleo.erros, 1);
    });
  });

  group('a resposta velha nao passa por cima da nova', () {
    test('bloquear no meio de recarregar: as listas nao voltam', () async {
      final banca = await sessaoAberta();
      expect(banca.sessao.contas, isNotEmpty);
      // a ultima leitura (os totais) ja' esta' a caminho, com tudo lido do banco aberto, quando o banco fecha:
      // ela volta SEM erro, e e' a ficha da leitura que a impede de repor as listas
      banca.nucleo.atrasoNosTotais = const Duration(milliseconds: 80);
      final recarregou = banca.sessao.recarregar();
      await Future<void>.delayed(const Duration(milliseconds: 20));
      await banca.sessao.bloquear();
      await recarregou;
      expect(banca.sessao.fase, Fase.bloqueada);
      expect(banca.sessao.contas, isEmpty);
      expect(banca.sessao.posicao, isNull);
    });

    testWidgets('cartao: a fatura escolhida no meio da leitura fica', (
      tester,
    ) async {
      final (banca, visa) = await comCartao(tester);
      final parcelas = await compraEm3x(banca, visa);
      await tocar(tester, find.text('Contas'));
      await tocar(tester, find.byKey(const Key('conta_Visa')));
      expect(find.byKey(Key('na_fatura_${parcelas[0].id}')), findsOneWidget);

      // uma gravacao manda reler a fatura de janeiro, que demora; no meio, quem usa escolhe marco
      banca.nucleo.atrasoNaFatura = (mes) =>
          mes == '2027-01' ? const Duration(seconds: 2) : Duration.zero;
      final recarregou = banca.sessao.recarregar();
      await tester.pump();
      await tocar(tester, find.byKey(const Key('fatura_2027-03')));
      await tester.pump(const Duration(seconds: 3));
      await tester.pumpAndSettle();
      await recarregou;
      expect(find.byKey(Key('na_fatura_${parcelas[2].id}')), findsOneWidget);
      expect(find.byKey(Key('na_fatura_${parcelas[0].id}')), findsNothing);
    });

    test('biometria ligada e desligada juntas: vale a ultima', () async {
      final banca = await sessaoAberta(biometria: true);
      final ligou = banca.sessao.ligarBiometria();
      final desligou = banca.sessao.desligarBiometria();
      await Future.wait([ligou, desligou]);
      expect(banca.cofre.chave, isNull);
      expect(banca.preferencias.biometria, isFalse);
    });

    test("preferencias: a gravacao mais nova e' a que fica", () async {
      final armazem = ArmazemDeMentira()
        ..atrasos = [const Duration(milliseconds: 50)];
      final preferencias = Preferencias(armazem);
      final primeira = preferencias.ocultar(true);
      final segunda = preferencias.ocultar(false);
      await Future.wait([primeira, segunda]);
      expect(armazem.valores['ocultar_valores'], isFalse);
    });

    test('preferencias no arquivo: troca inteira, sem sobra', () async {
      final pasta = await Directory.systemTemp.createTemp('gaiafin_pref');
      addTearDown(() => pasta.delete(recursive: true));
      final caminho = '${pasta.path}${Platform.pathSeparator}p.json';
      final arquivo = ArquivoDePreferencias(caminho);
      await arquivo.gravar({'ocultar_valores': true});
      // a segunda troca o arquivo que ja' existe (no Windows tambem)
      await arquivo.gravar({'ocultar_valores': false, 'modo': 'dark'});
      expect(await arquivo.ler(), {'ocultar_valores': false, 'modo': 'dark'});
      expect(File('$caminho.tmp').existsSync(), isFalse);
    });

    test(
      "preferencias no arquivo: o disco que recusa e' falha, nao silencio",
      () async {
        final pasta = await Directory.systemTemp.createTemp('gaiafin_pref');
        addTearDown(() => pasta.delete(recursive: true));
        // a pasta do arquivo nao existe: o temporario nao abre
        final caminho =
            '${pasta.path}${Platform.pathSeparator}sumiu'
            '${Platform.pathSeparator}p.json';
        await expectLater(
          ArquivoDePreferencias(caminho).gravar({'biometria': true}),
          throwsA(isA<IOException>()),
        );
      },
    );

    test(
      'biometria que nao grava a preferencia nao deixa a chave no cofre',
      () async {
        final banca = await sessaoAberta(biometria: true);
        banca.armazem.excecaoAoGravar = const FileSystemException(
          'disco recusou',
        );
        await expectLater(
          banca.sessao.ligarBiometria(),
          throwsA(isA<FileSystemException>()),
        );
        expect(banca.cofre.chave, isNull);
        expect(banca.preferencias.biometria, isFalse);
      },
    );

    test(
      'pasta recusada com outra gravacao atras: a memoria fica igual ao disco',
      () async {
        final armazem = ArmazemDeMentira()
          ..excecaoAoGravar = const FileSystemException('disco');
        final preferencias = Preferencias(armazem);
        final pasta = preferencias.usarPastaDoBackup('P');
        final feito = preferencias.backupFeito(
          ms: 1,
          marca: 2,
          nome: 'a.gfbak',
          pedido: 'a.gfbak',
        );
        await expectLater(pasta, throwsA(isA<FileSystemException>()));
        await feito;
        // a escolha que falhou nao vale: nem na memoria, nem no disco
        expect(preferencias.pastaDoBackup, isNull);
        expect(armazem.valores['pasta_do_backup'], isNull);
        expect(
          armazem.valores['ultimo_backup_ms'],
          preferencias.ultimoBackupMs,
        );
      },
    );

    test('frase por conferir recusada com outra gravacao atras: a memoria fica igual ao disco', () async {
      final armazem = ArmazemDeMentira()
        ..valores = {'frase_conferida': true}
        ..excecaoAoGravar = const FileSystemException('disco');
      final preferencias = Preferencias(armazem);
      await preferencias.carregar();
      final frase = preferencias.marcarFrase(conferida: false);
      final tema = preferencias.escolherModo(ThemeMode.dark);
      await expectLater(frase, throwsA(isA<FileSystemException>()));
      await tema;
      expect(preferencias.fraseConferida, isTrue);
      expect(armazem.valores['frase_conferida'], isTrue);
    });

    test(
      'pasta recusada com um backup anotado atras: a falha antiga nao volta',
      () async {
        final armazem = ArmazemDeMentira();
        final preferencias = Preferencias(armazem);
        await preferencias.backupFalhou(codigo: 'arquivo.falha', ms: 1);
        armazem.excecaoAoGravar = const FileSystemException('disco');
        final pasta = preferencias.usarPastaDoBackup('P');
        final feito = preferencias.backupFeito(
          ms: 2,
          marca: 3,
          nome: 'b.gfbak',
          pedido: 'b.gfbak',
        );
        await expectLater(pasta, throwsA(isA<FileSystemException>()));
        await feito;
        expect(preferencias.falhaDoBackup, isNull);
        expect(preferencias.ultimoBackupMs, 2);
        expect(armazem.valores['falha_do_backup'], isNull);
      },
    );

    test(
      'duas frases por conferir em voo, a 1a recusada: a 2a fica valendo',
      () async {
        final armazem = ArmazemDeMentira()
          ..valores = {'frase_conferida': true}
          ..excecaoAoGravar = const FileSystemException('disco');
        final preferencias = Preferencias(armazem);
        await preferencias.carregar();
        final primeira = preferencias.marcarFrase(conferida: false);
        final segunda = preferencias.marcarFrase(conferida: false);
        await expectLater(primeira, throwsA(isA<FileSystemException>()));
        await segunda;
        expect(preferencias.fraseConferida, isFalse);
        expect(armazem.valores['frase_conferida'], isFalse);
      },
    );

    test('gosto que nao grava vale na tela e nao derruba quem tocou', () async {
      final armazem = ArmazemDeMentira()..recusasAoGravar = 4;
      final preferencias = Preferencias(armazem);
      final relatados = <FlutterErrorDetails>[];
      final antes = FlutterError.onError;
      FlutterError.onError = relatados.add;
      addTearDown(() => FlutterError.onError = antes);
      await preferencias.ocultar(true);
      await preferencias.escolherModo(ThemeMode.dark);
      await preferencias.dispensar('Visa|Academia');
      await preferencias.marcarFrase(conferida: true);
      expect(preferencias.ocultarValores, isTrue);
      expect(preferencias.modo, ThemeMode.dark);
      expect(preferencias.dispensadas, {'Visa|Academia'});
      expect(preferencias.fraseConferida, isTrue);
      expect(relatados, hasLength(4));
    });
  });

  group("a falha que nao e' Falha nao prende a tela", () {
    testWidgets('ler o aparelho falhou: diz e deixa tentar de novo', (
      tester,
    ) async {
      tester.view.physicalSize = const Size(390, 844);
      tester.view.devicePixelRatio = 1;
      addTearDown(tester.view.reset);
      final banca = Banca();
      banca.nucleo.excecaoNaSituacao = StateError('ponte');
      await tester.pumpWidget(Aplicativo(sessao: banca.sessao));
      await banca.sessao.iniciar();
      await tester.pumpAndSettle();
      // o erro foi relatado, e nao engolido
      expect(tester.takeException(), isA<StateError>());
      expect(find.byKey(const Key('falha_ao_iniciar')), findsOneWidget);
      expect(find.text('Algo deu errado.'), findsOneWidget);
      await tocar(tester, find.byKey(const Key('iniciar_de_novo')));
      expect(find.text('Sem cadastro'), findsOneWidget);
    });

    testWidgets('a guarda de um programa mais novo pede para atualizar', (
      tester,
    ) async {
      final banca = Banca();
      banca.nucleo.excecaoNaSituacao = const Falha(
        codigo: 'banco.versao_mais_nova',
        esperaS: 0,
      );
      await tester.pumpWidget(Aplicativo(sessao: banca.sessao));
      await banca.sessao.iniciar();
      await tester.pumpAndSettle();
      expect(tester.takeException(), isA<Falha>());
      expect(find.textContaining('Atualize o programa'), findsOneWidget);
      expect(find.text('Sem cadastro'), findsNothing);
    });

    testWidgets(
      "fechar e nao conseguir ler a guarda: diz, e nao vira primeira vez",
      (tester) async {
        final banca = await montar(tester, comBanco: true);
        banca.nucleo.excecaoNaSituacao = StateError('ponte');
        await banca.sessao.bloquear();
        await tester.pumpAndSettle();
        expect(tester.takeException(), isA<StateError>());
        expect(banca.sessao.fase, isNot(Fase.primeiraVez));
        expect(find.byKey(const Key('falha_ao_iniciar')), findsOneWidget);
        await tocar(tester, find.byKey(const Key('iniciar_de_novo')));
        expect(banca.sessao.fase, Fase.bloqueada);
      },
    );

    testWidgets('cofre quebrado no bloqueio: relata, e o PIN abre', (
      tester,
    ) async {
      final banca = await montar(tester, biometria: true);
      await primeiraAbertura(tester);
      await tocar(tester, find.text('Ligar a biometria'));
      expect(banca.sessao.fase, Fase.aberta);
      banca.cofre.excecaoNoTemChave = StateError('cofre');
      await banca.sessao.bloquear();
      await tester.pumpAndSettle();
      expect(tester.takeException(), isA<StateError>());
      expect(banca.sessao.fase, Fase.bloqueada);
      await digitar(tester, pin);
      expect(banca.sessao.fase, Fase.aberta);
    });

    testWidgets('abrir com o PIN: o teclado volta', (tester) async {
      final banca = await montar(tester, comBanco: true);
      banca.nucleo.excecaoAoAbrir = StateError('ponte');
      await digitar(tester, pin);
      expect(find.text('Algo deu errado.'), findsOneWidget);
      // e o defeito foi para o registro
      expect(tester.takeException(), isA<StateError>());
      await digitar(tester, pin);
      expect(banca.sessao.fase, Fase.aberta);
    });

    testWidgets('criar a guarda: avisa e deixa criar de novo', (tester) async {
      final banca = await montar(tester);
      await tocar(tester, find.text('Começar'));
      banca.nucleo.excecaoAoCriar = StateError('ponte');
      await digitar(tester, pin);
      await digitar(tester, pin);
      expect(find.text('Algo deu errado.'), findsOneWidget);
      expect(tester.takeException(), isA<StateError>());
      await digitar(tester, pin);
      await digitar(tester, pin);
      expect(banca.nucleo.guardasPedidas, 2);
      expect(find.text('Anote a frase de recuperação'), findsOneWidget);
    });

    testWidgets('lancar: a leitura da linha falhou, a linha vale como texto', (
      tester,
    ) async {
      final banca = await aberto(tester);
      await tocar(tester, find.byKey(const Key('lancar')));
      await digitar(tester, '1990');
      banca.nucleo.excecaoAoInterpretar = StateError('ponte');
      await tester.enterText(find.byKey(const Key('linha')), 'cinema');
      await tester.tap(find.byKey(const Key('salvar')));
      await tester.pumpAndSettle();
      expect(tester.takeException(), isA<StateError>());
      expect(banca.nucleo.lancados.single.descricao, 'cinema');
    });

    testWidgets('lancar: a leitura da linha falhou durante a digitacao', (
      tester,
    ) async {
      final banca = await aberto(tester);
      await tocar(tester, find.byKey(const Key('lancar')));
      banca.nucleo.excecaoAoInterpretar = StateError('ponte');
      // ninguem espera a leitura que o temporizador dispara: o erro nao pode ficar sem quem o trate
      await tester.enterText(find.byKey(const Key('linha')), 'cinema');
      await tester.pump(const Duration(milliseconds: 300));
      await tester.pumpAndSettle();
      expect(tester.takeException(), isA<StateError>());
      expect(find.byKey(const Key('salvar')), findsOneWidget);
    });

    testWidgets(
      'gravou e a releitura falhou: a tela fecha, nao grava de novo',
      (tester) async {
        final banca = await aberto(tester);
        await tocar(tester, find.text('Contas'));
        await tocar(tester, find.byKey(const Key('nova_conta')));
        await tester.enterText(find.byKey(const Key('nome')), 'Poupança');
        final antes = banca.nucleo.gravacoes;
        banca.nucleo.excecaoNasContas = StateError('ponte');
        await tocar(tester, find.byKey(const Key('salvar')));
        expect(tester.takeException(), isA<StateError>());
        expect(banca.nucleo.gravacoes - antes, 1);
        // a tela de nova conta fechou: nao ha' Salvar para tocar de novo
        expect(find.byKey(const Key('salvar')), findsNothing);
      },
    );

    testWidgets('fixas: a leitura falhou, sem roda eterna', (tester) async {
      final banca = await aberto(tester);
      await tocar(tester, find.text('Agenda').last);
      banca.nucleo.falhaNasFixas = 'banco.falha';
      await tocar(tester, find.byKey(const Key('abrir_fixas')));
      expect(find.byKey(const Key('fixas_falhou')), findsOneWidget);
      expect(find.byType(CircularProgressIndicator), findsNothing);
      banca.nucleo.falhaNasFixas = null;
      await tocar(tester, find.byKey(const Key('fixas_de_novo')));
      expect(find.byKey(const Key('fixas_vazio')), findsOneWidget);
    });

    testWidgets('cartao: a fatura que nao leu nao fica no cabecalho', (
      tester,
    ) async {
      final (banca, visa) = await comCartao(tester);
      final parcelas = await compraEm3x(banca, visa);
      await tocar(tester, find.text('Contas'));
      await tocar(tester, find.byKey(const Key('conta_Visa')));
      banca.nucleo.faturasQueFalham = {'2027-03'};
      await tocar(tester, find.byKey(const Key('fatura_2027-03')));
      expect(find.byType(SnackBar), findsOneWidget);
      bool escolhida(String mes) =>
          tester.widget<ChoiceChip>(find.byKey(Key('fatura_$mes'))).selected;
      expect(escolhida('2027-01'), isTrue);
      expect(escolhida('2027-03'), isFalse);
      expect(find.byKey(Key('na_fatura_${parcelas[0].id}')), findsOneWidget);
    });

    testWidgets('agenda: a leitura do mes falhou, sem roda eterna', (
      tester,
    ) async {
      // a agenda le o mes ja' na abertura, por tras do inicio
      final banca = await montar(tester, comBanco: true);
      banca.nucleo.falhaNasPrevistas = 'banco.falha';
      await digitar(tester, pin);
      await tocar(tester, find.text('Agenda').last);
      expect(
        await ver(tester, find.byKey(const Key('agenda_falhou'))),
        findsOneWidget,
      );
      expect(find.byType(CircularProgressIndicator), findsNothing);
      banca.nucleo.falhaNasPrevistas = null;
      await tocar(tester, find.byKey(const Key('agenda_de_novo')));
      expect(
        await ver(tester, find.byKey(const Key('agenda_vazia'))),
        findsOneWidget,
      );
    });

    testWidgets('agenda: o desfazer do pulo que falha avisa', (tester) async {
      final banca = await aberto(tester);
      await aluguel(banca);
      await tester.pumpAndSettle();
      await tocar(tester, find.text('Agenda').last);
      await tocar(tester, find.byKey(const Key('mes_seguinte')));
      const janeiro = Key('agenda_Aluguel_2027-01-14');
      expect(await ver(tester, find.byKey(janeiro)), findsOneWidget);
      await tocar(tester, find.byKey(const Key('acoes_Aluguel_2027-01-14')));
      await tocar(tester, find.text('Pular desta vez'));
      banca.nucleo.falhaAoGravar = 'registro.referencia';
      await tester.tap(find.text('Desfazer'));
      await tester.pumpAndSettle();
      expect(find.byKey(janeiro), findsNothing);
      expect(find.text('Pulada desta vez.'), findsNothing);
      expect(find.byType(SnackBar), findsOneWidget);
    });
  });
}
