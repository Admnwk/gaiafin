// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

/// Os cantos das telas: o que some por baixo, o passo atras, o lote em curso, a lista que fica onde estava e os textos que
/// mudam com o segredo ou com a quantidade.
library;

import 'dart:async';
import 'dart:io';

import 'package:flutter_test/flutter_test.dart';
import 'package:gaiafin/nucleo.dart';
import 'package:gaiafin/preferencias.dart';
import 'package:gaiafin/sessao.dart';
import 'package:gaiafin/telas/agenda.dart';
import 'package:gaiafin/telas/cartao.dart';
import 'package:material_ui/material_ui.dart';

import 'banca.dart';
import 'importar_de_mentira.dart';
import 'nucleo_hostil.dart';

DadosDaConta _visa({bool arquivada = false, TipoDeConta tipo = .cartao}) =>
    DadosDaConta(
      nome: 'Visa',
      tipo: tipo,
      saldoInicial: 0,
      arquivada: arquivada,
      diaFechamento: tipo == .cartao ? 3 : null,
      diaVencimento: tipo == .cartao ? 10 : null,
    );

Future<(Banca, Conta)> _comCartao(WidgetTester tester) async {
  final banca = await montar(tester, comBanco: true);
  await digitar(tester, pin);
  final visa = await banca.nucleo.salvarConta(
    banca.sessao.espaco,
    null,
    _visa(),
  );
  await banca.sessao.depoisDeGravar();
  await tester.pumpAndSettle();
  return (banca, visa);
}

void main() {
  testWidgets('o cartao excluido ou trocado de tipo fecha a tela da fatura', (
    tester,
  ) async {
    for (final excluir in [true, false]) {
      final (banca, visa) = await _comCartao(tester);
      final navegador = tester.state<NavigatorState>(
        find.byType(Navigator).first,
      );
      unawaited(
        navegador.push<void>(
          MaterialPageRoute(
            builder: (_) => TelaCartao(sessao: banca.sessao, conta: visa),
          ),
        ),
      );
      await tester.pumpAndSettle();
      await tocar(tester, find.byKey(const Key('alterar_cartao')));
      if (excluir) {
        await tocar(tester, find.byKey(const Key('excluir')));
      } else {
        await tocar(tester, find.text('Conta corrente'));
        await tocar(tester, find.byKey(const Key('salvar')));
      }
      expect(find.byType(TelaCartao), findsNothing, reason: '$excluir');
      expect(
        banca.sessao.conta(visa.id)?.dados.tipo,
        excluir ? null : TipoDeConta.corrente,
      );
      await tester.pumpWidget(const SizedBox());
    }
  });

  testWidgets('a fatura do cartao arquivado continua na agenda', (
    tester,
  ) async {
    final (banca, visa) = await _comCartao(tester);
    await banca.nucleo.salvarLancamento(
      banca.sessao.espaco,
      null,
      DadosDoLancamento(
        conta: visa.id,
        valor: -5000,
        data: '2026-12-10',
        descricao: 'Compra',
      ),
    );
    await banca.nucleo.salvarConta(
      banca.sessao.espaco,
      visa,
      _visa(arquivada: true),
    );
    await banca.sessao.depoisDeGravar();
    final itens = await lerAgenda(
      banca.sessao,
      DateTime(2027),
      DateTime(2027, 1, 31),
    );
    expect(
      [for (final i in itens) (i.titulo, i.data, i.valor)],
      [('Fatura Visa', '2027-01-10', -5000)],
    );
  });

  testWidgets('no calendario a forma diz o que sai, entra e muda de conta', (
    tester,
  ) async {
    final banca = await montar(tester, comBanco: true);
    await digitar(tester, pin);
    final sessao = banca.sessao;
    final carteira = sessao.contas.first.id;
    final reserva = (await banca.nucleo.salvarConta(
      sessao.espaco,
      null,
      _visa(tipo: .poupanca),
    )).id;
    for (final (dia, valor) in [('20', -100), ('21', 100)]) {
      await banca.nucleo.salvarLancamento(
        sessao.espaco,
        null,
        DadosDoLancamento(
          conta: carteira,
          valor: valor,
          data: '2026-12-$dia',
          descricao: 'x',
        ),
      );
    }
    await banca.nucleo.salvarTransferencia(
      sessao.espaco,
      null,
      DadosDaTransferencia(
        origem: carteira,
        destino: reserva,
        valor: 100,
        data: '2026-12-22',
        descricao: '',
      ),
    );
    await sessao.depoisDeGravar();
    await tocar(tester, find.text('Agenda'));
    final formas = {
      for (final nome in ['sai_20', 'entra_21', 'muda_22'])
        tester.widget<Icon>(find.byKey(Key(nome))).icon,
    };
    expect(formas.length, 3);
    expect(find.byKey(const Key('entra_20')), findsNothing);
  });

  testWidgets('no "Repita o PIN" o Voltar volta a escolher o PIN', (
    tester,
  ) async {
    Future<void> repetir() async {
      expect(find.text('Repita o PIN'), findsOneWidget);
      await tester.binding.handlePopRoute();
      await tester.pumpAndSettle();
      expect(find.text('Repita o PIN'), findsNothing);
    }

    final banca = await montar(tester);
    await tocar(tester, find.text('Começar'));
    await digitar(tester, pin);
    await repetir();
    expect(find.text('Crie um PIN'), findsOneWidget);
    await digitar(tester, pin);
    await tocar(tester, find.byTooltip('Voltar'));
    expect(find.text('Crie um PIN'), findsOneWidget);
    await tocar(tester, find.byTooltip('Voltar'));
    expect(find.text('Começar'), findsOneWidget);

    await primeiraAbertura(tester);
    expect(banca.sessao.fase, Fase.aberta);
    await tocar(tester, find.text('Ajustes'));
    await tocar(tester, find.byKey(const Key('trocar_segredo')));
    await escrever(tester, const Key('segredo_atual'), pin);
    await tocar(tester, find.byKey(const Key('confirmar_segredo')));
    await digitar(tester, '28041793');
    await repetir();
    expect(find.text('Crie um PIN novo'), findsOneWidget);
  });

  testWidgets('com senha, as telas falam da senha', (tester) async {
    final banca = await montar(
      tester,
      comBanco: true,
      biometria: true,
      senha: 'uma senha boa',
    );
    await banca.sessao.abrir('uma senha boa');
    await tester.pumpAndSettle();
    await tocar(tester, find.text('Ajustes'));
    await tester.scrollUntilVisible(
      find.text('Trocar a senha'),
      200,
      scrollable: primeiraLista(),
    );
    expect(find.text('A senha continua valendo.'), findsOneWidget);
    await tocar(tester, find.byKey(const Key('trocar_segredo')));
    await escrever(tester, const Key('segredo_atual'), 'uma senha boa');
    await tocar(tester, find.byKey(const Key('confirmar_segredo')));
    await tocar(tester, find.text('Prefiro uma senha'));
    expect(find.text('Crie uma senha nova'), findsOneWidget);
    await escrever(tester, const Key('senha'), 'outra senha boa');
    await escrever(tester, const Key('senha_repetida'), 'outra senha boa');
    await tocar(tester, find.text('Continuar'));
    expect(find.text('Senha trocada.'), findsOneWidget);
  });

  testWidgets('com o lote em curso a linha da caixa nao se toca', (
    tester,
  ) async {
    final banca = await montar(tester, comBanco: true);
    await digitar(tester, pin);
    final sessao = banca.sessao;
    await banca.nucleo.importarArquivo(
      sessao.espaco,
      arquivoDeMentira(
        contas: [
          ContaDeMentira(
            numero: '1',
            linhas: [
              for (final (i, nome) in ['CAFE', 'FARMACIA'].indexed)
                LinhaDoExtrato(
                  data: '2026-12-11',
                  valor: -1000 - i,
                  descricao: nome,
                  fitid: 'F$i',
                ),
            ],
          ),
        ],
      ),
      null,
      [
        DestinoDaConta(
          indice: 0,
          conta: sessao.contas.first.id,
          comoReais: false,
        ),
      ],
    );
    await sessao.depoisDeGravar();
    await tester.pumpAndSettle();
    await tocar(tester, find.byKey(const Key('caixa_no_inicio')));
    await tocar(tester, find.byKey(const Key('confirmar_lote')));
    final solta = Completer<void>();
    (sessao.nucleo as NucleoHostil).segurar = solta.future;
    await tocar(tester, find.byKey(const Key('confirmar_lote_sim')));
    await tester.tap(find.text('CAFE'), warnIfMissed: false);
    await tester.pumpAndSettle();
    expect(find.byKey(const Key('tela_ajuste')), findsNothing);
    expect(
      tester
          .widget<IconButton>(find.byKey(const Key('importar_da_caixa')))
          .onPressed,
      isNull,
    );
    solta.complete();
    await tester.pumpAndSettle();
    expect(await banca.nucleo.itensNaCaixa(sessao.espaco), 0);
    expect(find.text('2 lançamentos confirmados.'), findsOneWidget);
  });

  testWidgets('alterar la embaixo nao leva a lista de volta ao topo', (
    tester,
  ) async {
    final banca = await montar(tester, comBanco: true);
    await digitar(tester, pin);
    final sessao = banca.sessao;
    for (var i = 0; i < 100; i++) {
      await banca.nucleo.salvarLancamento(
        sessao.espaco,
        null,
        DadosDoLancamento(
          conta: sessao.contas.first.id,
          valor: -100,
          data: '2026-12-10',
          descricao: 'Compra $i',
        ),
      );
    }
    await sessao.depoisDeGravar();
    await tester.pumpAndSettle();
    await tester.scrollUntilVisible(
      find.text('Compra 30'),
      400,
      scrollable: primeiraLista(),
    );
    await tester.pumpAndSettle();
    await sessao.depoisDeGravar();
    await tester.pumpAndSettle();
    expect(find.text('Compra 30'), findsOneWidget);
  });

  testWidgets('dois toques em Conferir a frase conferem uma vez', (
    tester,
  ) async {
    await montar(tester);
    await tocar(tester, find.text('Começar'));
    await digitar(tester, pin);
    await digitar(tester, pin);
    await tocar(tester, find.text('Anotei as 24 palavras'));
    final palavras = fraseDeMentira.split(' ');
    for (var n = 1; n <= palavras.length; n++) {
      if (find.text('Palavra $n').evaluate().isEmpty) continue;
      await tocar(tester, find.byKey(Key('opcao_${n}_${palavras[n - 1]}')));
    }
    final conferir = find.widgetWithText(FilledButton, 'Conferir');
    await tester.ensureVisible(conferir);
    await tester.pumpAndSettle();
    final toque = tester.widget<FilledButton>(conferir).onPressed!;
    toque();
    toque();
    await tester.pumpAndSettle();
    expect(tester.takeException(), isNull);
    expect(find.byKey(const Key('saldo')), findsOneWidget);
  });

  testWidgets('o ajuste do aparelho que falha vira aviso', (tester) async {
    final banca = await montar(tester, comBanco: true);
    await digitar(tester, pin);
    banca.avisos.existe = true;
    banca.avisos.falhaNoAjuste = StateError('o aparelho recusou');
    await tocar(tester, find.text('Ajustes'));
    await tocar(tester, find.byKey(const Key('abrir_avisos')));
    await tocar(tester, find.text('Abrir o ajuste'));
    expect(tester.takeException(), isA<StateError>());
    expect(find.text('Algo deu errado.'), findsOneWidget);
  });

  group('o arquivo das preferencias', () {
    late Directory pasta;
    late ArquivoDePreferencias armazem;

    setUp(() {
      pasta = Directory.systemTemp.createTempSync('gaiafin_preferencias');
      armazem = ArquivoDePreferencias('${pasta.path}/preferencias.json');
    });
    tearDown(() => pasta.deleteSync(recursive: true));

    test('que nao existe abre com os padroes', () async {
      expect(await armazem.ler(), isEmpty);
      expect(pasta.listSync(), isEmpty);
    });

    test('estragado vai para o lado e o backup desligado se anuncia', () async {
      for (final bytes in [
        [0xff, 0xfe, 0x00],
        '{"pasta_do_backup": "D:'.codeUnits,
        '[]'.codeUnits,
      ]) {
        File(armazem.caminho).writeAsBytesSync(bytes);
        final preferencias = Preferencias(armazem);
        await preferencias.carregar();
        expect(preferencias.falhaDoBackup, 'backup.preferencias');
        expect(preferencias.falhaDoBackupMs, isNotNull);
        expect(File('${armazem.caminho}.estragado').readAsBytesSync(), bytes);
        // na abertura seguinte o aviso continua, ate' se escolher a pasta
        await preferencias.carregar();
        expect(preferencias.falhaDoBackup, 'backup.preferencias');
        await preferencias.usarPastaDoBackup('D:');
        expect(preferencias.falhaDoBackup, isNull);
      }
    });

    test('estragado que nao se deixa trocar avisa na vez seguinte', () async {
      File(armazem.caminho).writeAsStringSync('{');
      // uma pasta no lugar do temporario: a gravacao dos padroes e' recusada
      final trava = Directory('${armazem.caminho}.tmp')..createSync();
      await expectLater(armazem.ler(), throwsA(isA<FileSystemException>()));
      trava.deleteSync();
      expect((await armazem.ler())['falha_do_backup'], 'backup.preferencias');
    });

    test(
      'que o sistema nao deixa ler sobe, e nada e gravado por cima',
      () async {
        Directory(armazem.caminho).createSync();
        await expectLater(armazem.ler(), throwsA(isA<FileSystemException>()));
        expect(Directory(armazem.caminho).existsSync(), isTrue);
      },
    );
  });
}
