// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

/// As telas que perdiam o digitado, travavam ou nao cabiam: o Voltar no meio, a exclusao sem volta, a tela deitada, a
/// letra grande, o valor escondido, a virada do mes, a pasta que nao responde e o fechar da janela.
library;

import 'dart:async';
import 'dart:typed_data';
import 'dart:ui' show AppExitResponse;

import 'package:flutter/rendering.dart';
import 'package:flutter/services.dart' show LogicalKeyboardKey;
import 'package:flutter_test/flutter_test.dart';
import 'package:gaiafin/aplicativo.dart';
import 'package:gaiafin/backup.dart'
    show BackupNaPasta, nomeDoBackup, prazoDaPasta;
import 'package:gaiafin/nucleo.dart';
import 'package:gaiafin/sessao.dart';
import 'package:gaiafin/telas/frase.dart';
import 'package:gaiafin/tema.dart';
import 'package:gaiafin/uma_vez.dart';
import 'package:material_ui/material_ui.dart';

import 'banca.dart';
import 'importar_de_mentira.dart';

Future<Banca> _aberta(
  WidgetTester tester, {
  Size tamanho = const Size(390, 844),
}) async {
  final banca = await montar(tester, comBanco: true, tamanho: tamanho);
  await digitar(tester, pin);
  expect(banca.sessao.fase, Fase.aberta);
  return banca;
}

Future<Movimento> _lancar(
  Banca b, {
  int valor = -25000,
  String descricao = 'mercado',
  String? data,
}) async {
  final m = await b.nucleo.salvarLancamento(
    b.sessao.espaco,
    null,
    DadosDoLancamento(
      conta: b.sessao.contas.first.id,
      valor: valor,
      data: data ?? b.sessao.hoje,
      descricao: descricao,
    ),
  );
  await b.sessao.depoisDeGravar();
  return m;
}

Future<Conta> _conta(Banca b, String nome) async {
  final conta = await b.nucleo.salvarConta(
    b.sessao.espaco,
    null,
    DadosDaConta(
      nome: nome,
      tipo: .corrente,
      saldoInicial: 0,
      arquivada: false,
    ),
  );
  await b.sessao.depoisDeGravar();
  return conta;
}

/// Uma conta fixa com os ultimos meses sem resposta.
Future<ContaFixa> _aluguelAtrasado(Banca b) async {
  final fixa = await b.nucleo.salvarContaFixa(
    b.sessao.espaco,
    null,
    DadosDaContaFixa(
      conta: b.sessao.contas.first.id,
      valor: -5000,
      descricao: 'Aluguel',
      frequencia: .mensal,
      intervalo: 1,
      dia: 5,
      inicio: '2026-08-05',
    ),
  );
  await b.sessao.depoisDeGravar();
  return fixa;
}

Future<void> _importar(Banca b, List<LinhaDoExtrato> linhas) async {
  await b.nucleo.importarArquivo(
    b.sessao.espaco,
    arquivoDeMentira(
      contas: [ContaDeMentira(numero: '1', linhas: linhas)],
    ),
    null,
    [
      DestinoDaConta(
        indice: 0,
        conta: b.sessao.contas.first.id,
        comoReais: false,
      ),
    ],
  );
  await b.sessao.depoisDeGravar();
}

const _posto = LinhaDoExtrato(
  data: '2026-12-09',
  valor: -4590,
  descricao: 'POSTO BOA VIAGEM',
  fitid: 'C2',
);

Future<void> _voltar(WidgetTester tester) async {
  await tester.binding.handlePopRoute();
  await tester.pumpAndSettle();
}

final _pergunta = find.byKey(const Key('descartar_digitado'));

/// O Voltar com algo digitado pergunta; "Continuar" deixa tudo como estava e "Descartar" sai.
Future<void> _perguntaAntesDeSair(WidgetTester tester, Finder tela) async {
  await _voltar(tester);
  expect(_pergunta, findsOneWidget);
  await tocar(tester, find.byKey(const Key('continuar_digitando')));
  expect(tela, findsOneWidget);
  await _voltar(tester);
  await tocar(tester, _pergunta);
  expect(tela, findsNothing);
}

/// O X da janela com algo digitado: pergunta, e "Continuar" nao fecha.
Future<void> _fecharPergunta(WidgetTester tester) async {
  AppExitResponse? resposta;
  unawaited(tester.binding.handleRequestAppExit().then((r) => resposta = r));
  await tester.pumpAndSettle();
  expect(resposta, isNull);
  await tocar(tester, find.byKey(const Key('continuar_digitando')));
  expect(resposta, AppExitResponse.cancel);
}

/// A pasta na nuvem que nao responde.
class _SemResposta extends DestinoDeMentira {
  _SemResposta(super.agora);

  final pedido = Completer<String>();
  Completer<void>? seguraListar;

  /// Responde, mas demora isto em cada pedido.
  Duration? demora;

  @override
  Future<Uint8List> ler(String pasta, String nome) async {
    if (demora case final demora?) await Future<void>.delayed(demora);
    return super.ler(pasta, nome);
  }

  @override
  Future<List<BackupNaPasta>> listar(String pasta) async {
    await seguraListar?.future;
    return super.listar(pasta);
  }

  @override
  Future<String> gravar(String pasta, String nome, Uint8List bytes) async {
    final demora = this.demora;
    if (demora == null) return pedido.future;
    await Future<void>.delayed(demora);
    return super.gravar(pasta, nome, bytes);
  }
}

Future<(Sessao, _SemResposta)> _comPastaSemResposta(Banca b) async {
  final destino = _SemResposta(() => b.agora);
  final sessao = Sessao(
    nucleo: b.nucleo,
    cofre: b.cofre,
    preferencias: b.preferencias,
    destino: destino,
    avisos: b.avisos,
    agora: () => b.agora,
  );
  await sessao.iniciar();
  await sessao.criar(pin, TipoDeSegredo.pin);
  await sessao.concluirPrimeiraVez();
  destino.pastas['p'] = {};
  await b.preferencias.usarPastaDoBackup('p');
  return (sessao, destino);
}

/// Uma tela que grava e sai, com uma gravacao que o teste segura.
class _Gravadora extends StatefulWidget {
  const _Gravadora(this.gravar);

  final Future<void> Function() gravar;

  @override
  State<_Gravadora> createState() => _EstadoDaGravadora();
}

class _EstadoDaGravadora extends State<_Gravadora> with UmaDeCadaVez {
  @override
  Widget build(BuildContext context) => Scaffold(
    body: TextButton(
      onPressed: () => umaVez(() async {
        await widget.gravar();
        sair('feito');
      }),
      child: const Text('gravar'),
    ),
  );
}

void main() {
  group('o Voltar durante a gravacao', () {
    testWidgets('nao fecha a tela de baixo', (tester) async {
      final banca = await _aberta(tester);
      await _lancar(banca);
      await tester.pumpAndSettle();
      await tocar(tester, find.text('mercado').first);
      banca.nucleo.atrasoAoInterpretar = const Duration(milliseconds: 300);
      await tester.enterText(find.byKey(const Key('linha')), 'feira');
      await tester.pump();
      await tester.tap(find.byKey(const Key('salvar')));
      await tester.pump(const Duration(milliseconds: 150));
      await tester.binding.handlePopRoute();
      await tester.pump(const Duration(milliseconds: 100));
      await tester.pump(const Duration(milliseconds: 100));
      await tester.pumpAndSettle();
      expect(find.byType(NavigationBar), findsOneWidget);
      expect(_pergunta, findsNothing);
      expect(find.text('feira'), findsWidgets);
    });

    for (final (nome, porCima) in [
      ('a tela que ja saiu nao fecha a de baixo', false),
      ('o que abriu por cima sai junto', true),
    ]) {
      testWidgets(nome, (tester) async {
        final gravacao = Completer<void>();
        final navegador = GlobalKey<NavigatorState>();
        await tester.pumpWidget(
          MaterialApp(
            navigatorKey: navegador,
            home: const Scaffold(body: Text('inicio')),
          ),
        );
        Object? devolvido;
        unawaited(
          navegador.currentState!
              .push<Object?>(
                MaterialPageRoute(
                  builder: (_) => _Gravadora(() => gravacao.future),
                ),
              )
              .then((r) => devolvido = r),
        );
        await tester.pumpAndSettle();
        await tester.tap(find.text('gravar'));
        await tester.pump();
        if (porCima) {
          unawaited(
            navegador.currentState!.push<void>(
              MaterialPageRoute(builder: (_) => const Text('por cima')),
            ),
          );
          await tester.pumpAndSettle();
          gravacao.complete();
        } else {
          navegador.currentState!.pop();
          // a animacao da saida ainda corre: a tela existe, mas nao esta' mais na pilha
          await tester.pump(const Duration(milliseconds: 20));
          gravacao.complete();
        }
        await tester.pumpAndSettle();
        expect(find.text('inicio'), findsOneWidget);
        expect(find.text('por cima'), findsNothing);
        expect(devolvido, porCima ? 'feito' : null);
      });
    }
  });

  group('digitou e tocou em Voltar', () {
    testWidgets('a conta pergunta, e o que foi digitado fica', (tester) async {
      final banca = await _aberta(tester);
      await tocar(tester, find.text('Contas'));
      await tocar(tester, find.byKey(const Key('nova_conta')));
      final nome = find.byKey(const Key('nome'));
      await _voltar(tester);
      expect(_pergunta, findsNothing);
      expect(nome, findsNothing);
      await tocar(tester, find.byKey(const Key('nova_conta')));
      await tester.enterText(nome, 'Conta da viagem');
      await _perguntaAntesDeSair(tester, nome);
      expect(banca.sessao.contas, hasLength(1));
    });

    testWidgets('a pergunta fechada sem escolha fica na tela', (tester) async {
      await _aberta(tester);
      await tocar(tester, find.text('Contas'));
      await tocar(tester, find.byKey(const Key('nova_conta')));
      await tester.enterText(find.byKey(const Key('nome')), 'Viagem');
      await _voltar(tester);
      await _voltar(tester);
      expect(_pergunta, findsNothing);
      expect(find.text('Viagem'), findsOneWidget);
    });

    testWidgets('a conta que voltou ao que era nao pergunta', (tester) async {
      final banca = await _aberta(tester);
      final nome = banca.sessao.contas.first.dados.nome;
      await tocar(tester, find.text('Contas'));
      await tocar(tester, find.byKey(Key('conta_$nome')));
      await tester.enterText(find.byKey(const Key('nome')), 'outro');
      await tester.enterText(find.byKey(const Key('nome')), nome);
      await _voltar(tester);
      expect(_pergunta, findsNothing);
      expect(find.byKey(const Key('nome')), findsNothing);
    });

    testWidgets('o lancar, pelo Voltar e pelo X', (tester) async {
      await _aberta(tester);
      final linha = find.byKey(const Key('linha'));
      await tocar(tester, find.byKey(const Key('lancar')));
      await tocar(tester, find.byTooltip('Fechar'));
      expect(_pergunta, findsNothing);
      expect(linha, findsNothing);
      await tocar(tester, find.byKey(const Key('lancar')));
      await digitar(tester, '1500');
      await tocar(tester, find.byTooltip('Fechar'));
      expect(_pergunta, findsOneWidget);
      await tocar(tester, find.byKey(const Key('continuar_digitando')));
      expect(textoDe(tester, 'valor'), contains('15,00'));
      await _perguntaAntesDeSair(tester, linha);
    });

    testWidgets('o lancamento alterado', (tester) async {
      final banca = await _aberta(tester);
      await _lancar(banca);
      await tester.pumpAndSettle();
      final linha = find.byKey(const Key('linha'));
      await tocar(tester, find.text('mercado').first);
      await _voltar(tester);
      expect(linha, findsNothing);
      await tocar(tester, find.text('mercado').first);
      await escrever(tester, const Key('linha'), 'feira');
      await _perguntaAntesDeSair(tester, linha);
    });

    testWidgets('a categoria, a fixa, a meta e a regra', (tester) async {
      await _aberta(tester);
      await tocar(tester, find.text('Agenda').last);
      await tocar(tester, find.byKey(const Key('abrir_fixas')));
      await tocar(tester, find.byKey(const Key('nova_fixa')));
      final descricao = find.byKey(const Key('descricao'));
      await tester.enterText(descricao, 'Aluguel');
      await _perguntaAntesDeSair(tester, descricao);
      await _voltar(tester);

      await tocar(tester, find.text('Plano').last);
      await tocar(tester, find.byKey(const Key('nova_meta')));
      final nome = find.byKey(const Key('nome'));
      await tester.enterText(nome, 'Viagem');
      await _perguntaAntesDeSair(tester, nome);

      await tocar(tester, find.text('Ajustes').last);
      await tocar(tester, find.text('Categorias'));
      await tocar(tester, find.byKey(const Key('nova_categoria')));
      await tester.enterText(nome, 'Pets');
      await _perguntaAntesDeSair(tester, nome);
      await _voltar(tester);

      await tocar(tester, find.text('Regras de categoria'));
      await tocar(tester, find.byKey(const Key('nova_regra')));
      final texto = find.byKey(const Key('texto_da_regra'));
      await tester.enterText(texto, 'posto');
      await _perguntaAntesDeSair(tester, texto);
    });

    testWidgets('o ajuste da linha importada', (tester) async {
      final banca = await _aberta(tester);
      await _importar(banca, const [_posto]);
      await tester.pumpAndSettle();
      await tocar(tester, find.byKey(const Key('caixa_no_inicio')));
      await tocar(tester, find.text('POSTO BOA VIAGEM'));
      final descricao = find.byKey(const Key('descricao'));
      await tester.enterText(descricao, 'Gasolina');
      await _perguntaAntesDeSair(tester, descricao);
    });

    testWidgets('a frase de recuperacao digitada no bloqueio', (tester) async {
      await montar(tester, comBanco: true);
      await tocar(tester, find.text('Esqueci o PIN'));
      final frase = find.byKey(const Key('frase'));
      await tester.enterText(frase, 'abacate abaixo');
      await tester.pumpAndSettle();
      await _perguntaAntesDeSair(tester, frase);
      expect(find.text('Digite o seu PIN'), findsOneWidget);
    });
  });

  group('excluir tem volta', () {
    testWidgets('a conta', (tester) async {
      final banca = await _aberta(tester);
      final conta = await _conta(banca, 'Reserva');
      await tester.pumpAndSettle();
      await tocar(tester, find.text('Contas'));
      await tocar(tester, find.byKey(const Key('conta_Reserva')));
      await tocar(tester, find.byKey(const Key('excluir')));
      expect(banca.sessao.conta(conta.id), isNull);
      await tocar(tester, find.text('Desfazer'));
      expect(banca.sessao.conta(conta.id), isNotNull);
      expect(find.byKey(const Key('conta_Reserva')), findsOneWidget);
    });

    testWidgets('a categoria, a meta e a conta fixa', (tester) async {
      final banca = await _aberta(tester);
      final espaco = banca.sessao.espaco;
      final conta = await _conta(banca, 'Reserva');
      final categoria = await banca.nucleo.salvarCategoria(
        espaco,
        null,
        const DadosDaCategoria(
          nome: 'AAA pets',
          natureza: .despesa,
          arquivada: false,
        ),
      );
      final meta = await banca.nucleo.salvarMeta(
        espaco,
        null,
        DadosDaMeta(
          nome: 'Viagem',
          alvo: 10000,
          inicio: '2026-12',
          prazo: '2027-12',
          conta: conta.id,
        ),
      );
      await banca.nucleo.salvarContaFixa(
        espaco,
        null,
        DadosDaContaFixa(
          conta: conta.id,
          valor: -5000,
          descricao: 'Aluguel',
          frequencia: .mensal,
          intervalo: 1,
          dia: 20,
          inicio: '2026-12-20',
        ),
      );
      await banca.sessao.depoisDeGravar();
      await tester.pumpAndSettle();

      Future<void> excluirEDesfazer(Finder linha) async {
        await tocar(tester, linha);
        await tocar(tester, find.byKey(const Key('excluir')));
        expect(linha, findsNothing);
        await tocar(tester, find.text('Desfazer'));
        expect(linha, findsOneWidget);
      }

      await tocar(tester, find.text('Agenda').last);
      await tocar(tester, find.byKey(const Key('abrir_fixas')));
      await excluirEDesfazer(find.byKey(const Key('fixa_Aluguel')));
      await _voltar(tester);
      await tocar(tester, find.text('Plano').last);
      await excluirEDesfazer(find.byKey(const Key('meta_Viagem')));
      expect(banca.sessao.metas.single.id, meta.id);
      await tocar(tester, find.text('Ajustes').last);
      await tocar(tester, find.text('Categorias'));
      await excluirEDesfazer(find.byKey(const Key('categoria_AAA pets')));
      expect(banca.sessao.categoria(categoria.id), isNotNull);
    });

    testWidgets('a linha descartada da caixa', (tester) async {
      final banca = await _aberta(tester);
      await _importar(banca, const [_posto]);
      await tester.pumpAndSettle();
      await tocar(tester, find.byKey(const Key('caixa_no_inicio')));
      await tester.drag(find.text('POSTO BOA VIAGEM'), const Offset(-600, 0));
      await tester.pumpAndSettle();
      expect(find.text('POSTO BOA VIAGEM'), findsNothing);
      await tocar(tester, find.text('Desfazer'));
      expect(find.text('POSTO BOA VIAGEM'), findsOneWidget);
    });

    testWidgets('as marcadas puladas de uma vez', (tester) async {
      final banca = await _aberta(tester);
      await _aluguelAtrasado(banca);
      await tester.pumpAndSettle();
      await tocar(tester, find.text('Agenda').last);
      final aviso = find.byKey(const Key('resolver_atrasadas')).last;
      await tocar(tester, aviso);
      await tocar(tester, find.byKey(const Key('pular_marcadas')));
      expect(find.byKey(const Key('resolver_atrasadas')), findsNothing);
      await tocar(tester, find.text('Desfazer'));
      expect(find.byKey(const Key('resolver_atrasadas')), findsWidgets);
    });

    testWidgets('as puladas depois de lancar outras: diz que so elas voltam', (
      tester,
    ) async {
      final banca = await _aberta(tester);
      final fixa = await _aluguelAtrasado(banca);
      await tester.pumpAndSettle();
      await tocar(tester, find.text('Agenda').last);
      await tocar(tester, find.byKey(const Key('resolver_atrasadas')).last);
      final meses = [
        for (final c in tester.widgetList<CheckboxListTile>(
          find.byType(CheckboxListTile),
        ))
          (c.key! as ValueKey<String>).value.split('_').last,
      ];
      expect(meses.length, greaterThan(3));
      // resolvida por fora: lancar para na segunda, e as outras ficam para pular
      final presa = meses[1];
      await banca.nucleo.pular(fixa.id, presa);
      await tocar(tester, find.byKey(const Key('lancar_marcadas')));
      await tocar(tester, find.byKey(Key('atrasada_${fixa.id}_$presa')));
      await tocar(tester, find.byKey(const Key('pular_marcadas')));
      expect(find.text('Desfazer as puladas'), findsOneWidget);
      await tocar(tester, find.text('Desfazer as puladas'));
      await tocar(tester, find.byKey(const Key('resolver_atrasadas')).last);
      expect(find.byType(CheckboxListTile), findsNWidgets(meses.length - 2));
    });

    testWidgets('uma que nao volta nao prende as outras, e se tenta de novo', (
      tester,
    ) async {
      final banca = await _aberta(tester);
      await _aluguelAtrasado(banca);
      await tester.pumpAndSettle();
      await tocar(tester, find.text('Agenda').last);
      await tocar(tester, find.byKey(const Key('resolver_atrasadas')).last);
      final antes = find.byType(CheckboxListTile).evaluate().length;
      expect(antes, greaterThan(3));
      await tocar(tester, find.byKey(const Key('pular_marcadas')));
      // a segunda falha, uma vez
      banca.nucleo.gravacoesAntesDeFalhar = 1;
      await tocar(tester, find.text('Desfazer'));
      expect(find.textContaining('1 conta fixa segue pulada'), findsOneWidget);
      await tocar(tester, find.byKey(const Key('resolver_atrasadas')).last);
      expect(find.byType(CheckboxListTile), findsNWidgets(antes - 1));
      await _voltar(tester);
      await tocar(tester, find.text('Tentar de novo'));
      await tocar(tester, find.byKey(const Key('resolver_atrasadas')).last);
      expect(find.byType(CheckboxListTile), findsNWidgets(antes));
    });

    testWidgets('as puladas antes de uma falhar, com a folha fechada', (
      tester,
    ) async {
      final banca = await _aberta(tester);
      final fixa = await _aluguelAtrasado(banca);
      await tester.pumpAndSettle();
      await tocar(tester, find.text('Agenda').last);
      await tocar(tester, find.byKey(const Key('resolver_atrasadas')).last);
      final antes = find.byType(CheckboxListTile).evaluate().length;
      expect(antes, greaterThan(1));
      final ultima =
          (tester
                      .widgetList<CheckboxListTile>(
                        find.byType(CheckboxListTile),
                      )
                      .last
                      .key!
                  as ValueKey<String>)
              .value
              .split('_')
              .last;
      // resolvida por fora: a ultima do lote falha
      await banca.nucleo.pular(fixa.id, ultima);
      await tocar(tester, find.byKey(const Key('pular_marcadas')));
      expect(find.byType(CheckboxListTile), findsOneWidget);
      // arrastada para baixo, como quem desiste
      await tester.flingFrom(
        tester.getRect(find.byType(BottomSheet)).topCenter +
            const Offset(0, 16),
        const Offset(0, 300),
        2000,
      );
      await tester.pumpAndSettle();
      expect(find.byType(BottomSheet), findsNothing);
      await tocar(tester, find.text('Desfazer'));
      await tocar(tester, find.byKey(const Key('resolver_atrasadas')).last);
      expect(find.byType(CheckboxListTile), findsNWidgets(antes - 1));
    });
  });

  group('cabe na tela', () {
    for (final (largura, altura, letra) in [
      (640.0, 360.0, 1.0),
      (640.0, 360.0, 1.5),
      (568.0, 320.0, 1.0),
      (844.0, 390.0, 1.0),
      (320.0, 568.0, 2.0),
    ]) {
      testWidgets(
        'o PIN e o Lancar em ${largura.toInt()} x ${altura.toInt()}, letra $letra',
        (tester) async {
          tester.platformDispatcher.textScaleFactorTestValue = letra;
          addTearDown(tester.platformDispatcher.clearTextScaleFactorTestValue);
          // o estouro de uma tela reprova o teste sozinho; aqui se confere que o que se toca esta' ao alcance
          await montar(tester, comBanco: true, tamanho: Size(largura, altura));
          for (final d in pin.split('')) {
            await tocar(tester, find.byKey(Key('tecla_$d')));
          }
          await tocar(tester, find.byKey(const Key('lancar')));
          for (final d in '1500'.split('')) {
            await tocar(tester, find.byKey(Key('tecla_$d')));
          }
          // na tela pequena com letra grande o valor pode estar acima ou abaixo da dobra
          await tester.scrollUntilVisible(
            find.byKey(const Key('valor')),
            40,
            scrollable: primeiraLista(),
          );
          expect(textoDe(tester, 'valor'), contains('15,00'));
          await tocar(tester, find.byKey(const Key('linha')));
          await tocar(tester, find.byKey(const Key('salvar')));
          expect(find.byKey(const Key('linha')), findsNothing);
        },
      );
    }

    for (final (largura, letra) in [(360.0, 2.0), (320.0, 2.0), (360.0, 1.0)]) {
      testWidgets(
        'as palavras da frase inteiras em ${largura.toInt()}, letra $letra',
        (tester) async {
          tester.view.physicalSize = Size(largura, 640);
          tester.view.devicePixelRatio = 1;
          addTearDown(tester.view.reset);
          await tester.pumpWidget(
            MaterialApp(
              theme: temaDe(.light),
              home: MediaQuery(
                data: MediaQueryData(
                  size: Size(largura, 640),
                  textScaler: TextScaler.linear(letra),
                ),
                child: Scaffold(
                  body: MostrarFrase(
                    // oito letras largas: a palavra mais comprida da lista tem oito
                    frase: List.filled(24, 'mmmmmmmm').join(' '),
                    aoAnotar: () {},
                  ),
                ),
              ),
            ),
          );
          await tester.scrollUntilVisible(
            find.byKey(const Key('palavra_1')),
            120,
          );
          final palavra = tester.renderObject<RenderParagraph>(
            find.descendant(
              of: find.byKey(const Key('palavra_1')),
              matching: find.byType(RichText),
            ),
          );
          expect(palavra.didExceedMaxLines, isFalse);
          expect(
            palavra.size.width,
            greaterThanOrEqualTo(palavra.getMaxIntrinsicWidth(double.infinity)),
          );
        },
      );
    }
  });

  group('valores escondidos', () {
    testWidgets('a caixa de entrada nao mostra nenhum', (tester) async {
      final banca = await _aberta(tester);
      await _lancar(
        banca,
        valor: -4590,
        descricao: 'gasolina',
        data: '2026-12-09',
      );
      await _importar(banca, const [_posto]);
      await banca.preferencias.ocultar(true);
      await tester.pumpAndSettle();
      await tocar(tester, find.byKey(const Key('caixa_no_inicio')));
      expect(find.text('POSTO BOA VIAGEM'), findsOneWidget);
      expect(find.textContaining('45,90'), findsNothing);
    });

    testWidgets('o aviso do que foi salvo', (tester) async {
      final banca = await _aberta(tester);
      await banca.preferencias.ocultar(true);
      await tocar(tester, find.byKey(const Key('lancar')));
      await digitar(tester, '1500');
      await tocar(tester, find.byKey(const Key('salvar')));
      expect(find.textContaining('Lançamento de'), findsOneWidget);
      expect(find.textContaining('15,00'), findsNothing);
    });
  });

  testWidgets('a regra nasce da descricao com mais de 60 letras', (
    tester,
  ) async {
    final banca = await _aberta(tester);
    final comprida =
        'COMPRA CARTAO DEBITO SUPERMERCADO BOM PRECO DO BAIRRO NOVO FILIAL 0123 SAO PAULO';
    await _importar(banca, [
      LinhaDoExtrato(
        data: '2026-12-09',
        valor: -4590,
        descricao: comprida,
        fitid: 'C2',
      ),
    ]);
    await tester.pumpAndSettle();
    await tocar(tester, find.byKey(const Key('caixa_no_inicio')));
    await tocar(tester, find.text(comprida));
    await tocar(tester, find.byKey(const Key('categoria')));
    final categoria = banca.sessao.categoriasEmUso.firstWhere(
      (c) => c.dados.natureza == .despesa && c.dados.pai == null,
    );
    await tocar(tester, find.text(categoria.dados.nome).last);
    await tocar(tester, find.byKey(const Key('confirmar')));
    await tocar(tester, find.byKey(const Key('regra_sim')));
    final regra = (await banca.nucleo.regras(banca.sessao.espaco)).single;
    expect(regra.contem.length, lessThanOrEqualTo(60));
    expect(comprida.toLowerCase(), startsWith(regra.contem.toLowerCase()));
    // corta entre palavras, e nao no meio de uma
    expect(comprida[regra.contem.length], ' ');
  });

  group('o relogio', () {
    testWidgets('a Agenda acompanha a virada do ano', (tester) async {
      final banca = await montar(tester, comBanco: true);
      banca.agora = DateTime(2026, 12, 31, 23, 50);
      await digitar(tester, pin);
      await tocar(tester, find.text('Agenda').last);
      expect(textoDe(tester, 'mes_da_agenda'), contains('ezembro'));
      banca.agora = DateTime(2027, 1, 1, 0, 1);
      await banca.sessao.conferirODia();
      await tester.pumpAndSettle();
      expect(textoDe(tester, 'mes_da_agenda'), contains('aneiro'));
    });

    testWidgets('o mes que quem usa escolheu fica na virada', (tester) async {
      final banca = await montar(tester, comBanco: true);
      banca.agora = DateTime(2026, 12, 31, 23, 50);
      await digitar(tester, pin);
      await tocar(tester, find.text('Agenda').last);
      await tocar(tester, find.byKey(const Key('mes_anterior')));
      banca.agora = DateTime(2027, 1, 1, 0, 1);
      await banca.sessao.conferirODia();
      await tester.pumpAndSettle();
      expect(textoDe(tester, 'mes_da_agenda'), contains('ovembro'));
    });

    testWidgets('o computador que dormiu acorda trancado', (tester) async {
      final banca = await _aberta(tester);
      // dormindo, o temporizador nao bate: so' o relogio do aparelho andou
      banca.agora = banca.agora.add(const Duration(minutes: 30));
      await tester.pump(passoOcioso);
      await tester.pumpAndSettle();
      expect(banca.sessao.fase, Fase.bloqueada);
    });

    testWidgets('o toque de quem achou o computador acordado tranca', (
      tester,
    ) async {
      final banca = await _aberta(tester);
      banca.agora = banca.agora.add(const Duration(minutes: 30));
      await tester.tap(find.text('Contas').last);
      await tester.pumpAndSettle();
      expect(banca.sessao.fase, Fase.bloqueada);
    });

    for (final como in ['o Enter', 'o toque']) {
      testWidgets('$como depois do prazo tranca e nao grava', (tester) async {
        final banca = await _aberta(tester);
        await tocar(tester, find.text('Contas').last);
        await tocar(tester, find.byKey(const Key('nova_conta')));
        await tester.enterText(find.byKey(const Key('nome')), 'Viagem');
        await tester.pumpAndSettle();
        final salvar = find.byKey(const Key('salvar'));
        Focus.of(
          tester.element(
            find.descendant(of: salvar, matching: find.byType(Text)),
          ),
        ).requestFocus();
        await tester.pump();
        final antes = banca.nucleo.gravacoes;
        banca.agora = banca.agora.add(const Duration(minutes: 30));
        if (como == 'o Enter') {
          await tester.sendKeyEvent(LogicalKeyboardKey.enter);
        } else {
          await tester.tap(salvar);
        }
        await tester.pumpAndSettle();
        expect(banca.sessao.fase, Fase.bloqueada);
        expect(banca.nucleo.gravacoes, antes);
        await digitar(tester, pin);
        expect(
          banca.sessao.contas.map((c) => c.dados.nome),
          isNot(contains('Viagem')),
        );
      });
    }

    testWidgets('o toque duplo depois do prazo tranca e nao abre nada', (
      tester,
    ) async {
      final banca = await _aberta(tester);
      banca.agora = banca.agora.add(const Duration(minutes: 30));
      final lancar = tester.getCenter(find.byKey(const Key('lancar')));
      await tester.tapAt(lancar);
      // o bloqueio termina antes do proximo quadro, com o Inicio ainda desenhado
      for (var i = 0; i < 200 && banca.sessao.fase != .bloqueada; i++) {
        await Future<void>.value();
      }
      expect(banca.sessao.fase, Fase.bloqueada);
      await tester.tapAt(lancar);
      await tester.pumpAndSettle();
      expect(tester.takeException(), isNull);
      expect(banca.sessao.fase, Fase.bloqueada);
      await digitar(tester, pin);
      expect(find.byKey(const Key('linha')), findsNothing);
    });

    testWidgets('o Enter dentro do prazo grava', (tester) async {
      final banca = await _aberta(tester);
      await tocar(tester, find.text('Contas').last);
      await tocar(tester, find.byKey(const Key('nova_conta')));
      await tester.enterText(find.byKey(const Key('nome')), 'Viagem');
      await tester.pumpAndSettle();
      Focus.of(
        tester.element(
          find.descendant(
            of: find.byKey(const Key('salvar')),
            matching: find.byType(Text),
          ),
        ),
      ).requestFocus();
      await tester.pump();
      await tester.sendKeyEvent(LogicalKeyboardKey.enter);
      await tester.pumpAndSettle();
      expect(banca.sessao.contas.map((c) => c.dados.nome), contains('Viagem'));
    });

    testWidgets('o relogio que recua um pouco nao tranca', (tester) async {
      final banca = await _aberta(tester);
      banca.agora = banca.agora.subtract(const Duration(seconds: 2));
      await tester.pump(passoOcioso);
      await tester.tap(find.text('Contas').last);
      await tester.pumpAndSettle();
      expect(banca.sessao.fase, Fase.aberta);
    });
  });

  testWidgets('a transferencia marcada para depois aparece na Agenda e abre', (
    tester,
  ) async {
    final banca = await _aberta(tester);
    final reserva = await _conta(banca, 'Reserva');
    final carteira = banca.sessao.contas.firstWhere((c) => c.id != reserva.id);
    await banca.nucleo.salvarTransferencia(
      banca.sessao.espaco,
      null,
      DadosDaTransferencia(
        origem: carteira.id,
        destino: reserva.id,
        valor: 7000,
        data: '2026-12-20',
        descricao: '',
      ),
    );
    await banca.sessao.depoisDeGravar();
    await tester.pumpAndSettle();
    final entre = find.textContaining('${carteira.dados.nome} → Reserva');
    expect(entre, findsOneWidget, reason: 'O que vem, no Inicio');
    await tocar(tester, find.text('Agenda').last);
    final linha = find.byKey(const Key('agenda_Transferência_2026-12-20'));
    await tocar(tester, linha.last);
    await tocar(tester, find.byKey(const Key('excluir')));
    expect(linha, findsNothing);
  });

  testWidgets('duas transferencias iguais no mesmo dia aparecem as duas', (
    tester,
  ) async {
    final banca = await _aberta(tester);
    final reserva = await _conta(banca, 'Reserva');
    final carteira = banca.sessao.contas.firstWhere((c) => c.id != reserva.id);
    for (var i = 0; i < 2; i++) {
      await banca.nucleo.salvarTransferencia(
        banca.sessao.espaco,
        null,
        DadosDaTransferencia(
          origem: carteira.id,
          destino: reserva.id,
          valor: 7000,
          data: '2026-12-20',
          descricao: '',
        ),
      );
    }
    await banca.sessao.depoisDeGravar();
    await tester.pumpAndSettle();
    final linhas = find.byKey(const Key('agenda_Transferência_2026-12-20'));
    expect(linhas, findsNWidgets(2), reason: 'O que vem, no Inicio');
    await tocar(tester, find.text('Agenda').last);
    expect(linhas, findsWidgets);
    expect(tester.takeException(), isNull);
  });

  group('a pasta do backup que nao responde', () {
    testWidgets('nao segura o bloqueio', (tester) async {
      final banca = Banca();
      final (sessao, destino) = await _comPastaSemResposta(banca);
      unawaited(sessao.bloquear());
      await tester.pump(esperaDoBackupAoSair);
      await tester.pump();
      expect(sessao.fase, Fase.bloqueada);
      expect(banca.preferencias.falhaDoBackup, isNotNull);
      // abre de novo na hora, com a pasta ainda sem resposta
      await sessao.abrir(pin);
      expect(sessao.fase, Fase.aberta);
      // e a segunda saida tambem nao espera pela primeira
      unawaited(sessao.bloquear());
      await tester.pump(esperaDoBackupAoSair);
      await tester.pump();
      expect(sessao.fase, Fase.bloqueada);
      destino.pedido.complete('chegou tarde.gfbak');
      await tester.pump(prazoDaPasta);
      await tester.pump(prazoDaPasta);
    });

    testWidgets('o motivo do aviso continua o dela depois de trancar', (
      tester,
    ) async {
      final banca = Banca();
      final (sessao, destino) = await _comPastaSemResposta(banca);
      await banca.preferencias.comecarBackup(
        'p',
        (aparelho) => nomeDoBackup(aparelho, banca.agora),
      );
      final listar = destino.seguraListar = Completer<void>();
      unawaited(sessao.bloquear());
      await tester.pump(esperaDoBackupAoSair);
      await tester.pump();
      expect(sessao.fase, Fase.bloqueada);
      // a pasta responde com o banco ja' fechado
      listar.complete();
      await tester.pump(const Duration(seconds: 1));
      expect(banca.preferencias.falhaDoBackup, 'backup.sem_resposta');
      await tester.pump(prazoDaPasta);
    });

    testWidgets('lenta, mas respondendo, o backup termina e conta', (
      tester,
    ) async {
      final banca = Banca();
      final (sessao, destino) = await _comPastaSemResposta(banca);
      destino.demora = esperaDoBackupAoSair * 0.7;
      unawaited(sessao.bloquear());
      await tester.pump(destino.demora!);
      await tester.pump(destino.demora!);
      await tester.pump(destino.demora!);
      await tester.pump(destino.demora!);
      expect(sessao.fase, Fase.bloqueada);
      expect(banca.preferencias.falhaDoBackup, isNull);
      expect(banca.preferencias.ultimoBackupMs, isNotNull);
      await tester.pump(prazoDaPasta);
    });

    testWidgets('calada so na limpeza dos velhos, o backup conta', (
      tester,
    ) async {
      final banca = Banca();
      final (sessao, destino) = await _comPastaSemResposta(banca);
      destino
        ..demora = const Duration(milliseconds: 1)
        ..seguraListar = Completer<void>();
      unawaited(sessao.bloquear());
      await tester.pump(const Duration(seconds: 1));
      expect(banca.preferencias.ultimoBackupMs, isNotNull);
      await tester.pump(esperaDoBackupAoSair);
      await tester.pump(const Duration(seconds: 1));
      expect(sessao.fase, Fase.bloqueada);
      expect(banca.preferencias.falhaDoBackup, isNull);
      await tester.pump(prazoDaPasta);
      expect(banca.preferencias.falhaDoBackup, isNull);
    });

    testWidgets('o nucleo que demora nao e culpa da pasta', (tester) async {
      final banca = Banca();
      final (sessao, destino) = await _comPastaSemResposta(banca);
      destino.demora = const Duration(milliseconds: 1);
      final gerar = banca.nucleo.seguraMarca = Completer<void>();
      unawaited(sessao.bloquear());
      await tester.pump(esperaDoBackupAoSair * 2);
      await tester.pump(esperaDoBackupAoSair);
      gerar.complete();
      for (var i = 0; i < 5; i++) {
        await tester.pump(const Duration(seconds: 1));
      }
      expect(sessao.fase, Fase.bloqueada);
      expect(banca.preferencias.falhaDoBackup, isNull);
      expect(banca.preferencias.ultimoBackupMs, isNotNull);
      await tester.pump(prazoDaPasta);
    });

    testWidgets('vira falha dita a quem pediu o backup', (tester) async {
      final banca = Banca();
      final (sessao, _) = await _comPastaSemResposta(banca);
      Object? falha;
      unawaited(sessao.fazerBackup().catchError((Object e) => falha = e));
      await tester.pump(prazoDaPasta);
      await tester.pump();
      expect(
        falha,
        isA<Falha>().having((f) => f.codigo, 'codigo', 'backup.sem_resposta'),
      );
    });
  });

  testWidgets('o que se escolheu em Lancar, sem valor ainda, tambem conta', (
    tester,
  ) async {
    await _aberta(tester);
    final tela = find.byKey(const Key('linha'));
    // so' olhou, ou trocou o tipo: sai sem pergunta
    await tocar(tester, find.byKey(const Key('lancar')));
    await tocar(tester, find.text('Receita'));
    await _voltar(tester);
    expect(tela, findsNothing);
    await tocar(tester, find.byKey(const Key('lancar')));
    await tocar(tester, find.text('Ontem'));
    await _perguntaAntesDeSair(tester, tela);
    await tocar(tester, find.byKey(const Key('lancar')));
    await tocar(tester, find.byKey(const Key('parcelas_3')));
    await _perguntaAntesDeSair(tester, tela);
  });

  group('fechar a janela', () {
    testWidgets('faz antes o backup do dia', (tester) async {
      final banca = await _aberta(tester);
      await _lancar(banca);
      banca.destino.proximaPasta = 'p';
      await banca.sessao.escolherPastaDoBackup();
      await _lancar(banca, descricao: 'novo');
      banca.agora = banca.agora.add(const Duration(days: 2));
      final antes = banca.destino.pastas['p']!.length;
      final resposta = await tester.binding.handleRequestAppExit();
      await tester.pumpAndSettle();
      expect(resposta, AppExitResponse.exit);
      expect(banca.destino.pastas['p']!.length, antes + 1);
      expect(banca.sessao.fase, Fase.bloqueada);
    });

    testWidgets('no meio de uma restauracao, espera o ultimo passo dela', (
      tester,
    ) async {
      final banca = await montar(tester, comBanco: true, biometria: true);
      await digitar(tester, pin);
      await banca.sessao.ligarBiometria();
      banca.destino.proximaPasta = 'p';
      await banca.sessao.escolherPastaDoBackup();
      final dedo = Completer<void>();
      banca.cofre.aoGuardar = () => dedo.future;
      unawaited(
        banca.sessao.restaurarPorCima(
          banca.nucleo.backupDeOutroAparelho(),
          AberturaDoBackup.frase,
          fraseDeMentira,
          pin,
        ),
      );
      await tester.pump();
      AppExitResponse? resposta;
      unawaited(
        tester.binding.handleRequestAppExit().then((r) => resposta = r),
      );
      await tester.pump(const Duration(seconds: 1));
      expect(resposta, isNull);
      // a tela trancada pede o dedo sozinha: aqui ninguem o poe
      banca.cofre.falhaAoLer = 'cofre.cancelado';
      dedo.complete();
      await tester.pumpAndSettle();
      expect(resposta, AppExitResponse.exit);
      expect(banca.cofre.chave!.first, 9, reason: 'a do banco restaurado');
      expect(banca.sessao.fase, Fase.bloqueada);
    });

    testWidgets('no meio da gravacao, espera por ela e nao pergunta', (
      tester,
    ) async {
      final banca = await _aberta(tester);
      await tocar(tester, find.text('Contas').last);
      await tocar(tester, find.byKey(const Key('nova_conta')));
      await tester.enterText(find.byKey(const Key('nome')), 'Viagem');
      final gravar = banca.nucleo.seguraConta = Completer<void>();
      await tester.tap(find.byKey(const Key('salvar')));
      await tester.pump();
      AppExitResponse? resposta;
      unawaited(
        tester.binding.handleRequestAppExit().then((r) => resposta = r),
      );
      await tester.pump(const Duration(seconds: 1));
      expect(resposta, isNull);
      expect(_pergunta, findsNothing);
      gravar.complete();
      await tester.pumpAndSettle();
      expect(_pergunta, findsNothing);
      expect(resposta, AppExitResponse.exit);
      await digitar(tester, pin);
      expect(banca.sessao.contas.map((c) => c.dados.nome), contains('Viagem'));
    });

    testWidgets('no meio de um lote, espera o lote inteiro', (tester) async {
      final banca = await _aberta(tester);
      await _aluguelAtrasado(banca);
      await tester.pumpAndSettle();
      await tocar(tester, find.text('Agenda').last);
      await tocar(tester, find.byKey(const Key('resolver_atrasadas')).last);
      final gravar = banca.nucleo.seguraPular = Completer<void>();
      await tester.tap(find.byKey(const Key('pular_marcadas')));
      await tester.pump();
      AppExitResponse? resposta;
      unawaited(
        tester.binding.handleRequestAppExit().then((r) => resposta = r),
      );
      await tester.pump(const Duration(seconds: 1));
      expect(resposta, isNull);
      gravar.complete();
      await tester.pumpAndSettle();
      expect(resposta, AppExitResponse.exit);
      await digitar(tester, pin);
      expect(find.byKey(const Key('aviso_atrasadas')), findsNothing);
    });

    testWidgets('a troca do PIN pedida durante a espera tambem termina', (
      tester,
    ) async {
      final banca = await _aberta(tester);
      final acao = Completer<void>();
      unawaited(UmaDeCadaVez.contar(() => acao.future));
      AppExitResponse? resposta;
      unawaited(
        tester.binding.handleRequestAppExit().then((r) => resposta = r),
      );
      await tester.pump(const Duration(seconds: 1));
      final troca = banca.nucleo.seguraTrocaDoSegredo = Completer<void>();
      unawaited(banca.sessao.trocarSegredo(pin, '24681357', TipoDeSegredo.pin));
      acao.complete();
      await tester.pump(const Duration(seconds: 20));
      expect(resposta, isNull);
      troca.complete();
      await tester.pumpAndSettle();
      expect(resposta, AppExitResponse.exit);
      expect(banca.nucleo.segredo, '24681357');
    });

    testWidgets('no meio de um Desfazer, espera por ele', (tester) async {
      final banca = await _aberta(tester);
      await _importar(banca, const [_posto]);
      await tester.pumpAndSettle();
      await tocar(tester, find.byKey(const Key('caixa_no_inicio')));
      await tester.drag(find.text('POSTO BOA VIAGEM'), const Offset(-600, 0));
      await tester.pumpAndSettle();
      final gravar = banca.nucleo.seguraDesfazerDescarte = Completer<void>();
      await tester.tap(find.text('Desfazer'));
      await tester.pump();
      AppExitResponse? resposta;
      unawaited(
        tester.binding.handleRequestAppExit().then((r) => resposta = r),
      );
      await tester.pump(const Duration(seconds: 1));
      expect(resposta, isNull);
      gravar.complete();
      await tester.pumpAndSettle();
      expect(resposta, AppExitResponse.exit);
    });

    testWidgets('recuperando pela frase, espera e nao pergunta', (
      tester,
    ) async {
      final banca = await montar(tester, comBanco: true);
      await tocar(tester, find.text('Esqueci o PIN'));
      await tester.enterText(find.byKey(const Key('frase')), fraseDeMentira);
      await tester.pumpAndSettle();
      await tocar(tester, find.text('Continuar'));
      await digitar(tester, '24681357');
      final abrir = banca.nucleo.seguraRecuperar = Completer<void>();
      for (final d in '24681357'.split('')) {
        await tester.tap(find.byKey(Key('tecla_$d')));
        await tester.pump();
      }
      AppExitResponse? resposta;
      unawaited(
        tester.binding.handleRequestAppExit().then((r) => resposta = r),
      );
      await tester.pump(const Duration(seconds: 1));
      expect(resposta, isNull);
      abrir.complete();
      // o programa sai com a tela ainda girando: nao ha' o que esperar assentar
      await tester.pump(const Duration(seconds: 1));
      expect(_pergunta, findsNothing);
      expect(resposta, AppExitResponse.exit);
    });

    testWidgets('com a frase digitada no bloqueio, pergunta', (tester) async {
      final banca = await montar(tester, comBanco: true);
      await tocar(tester, find.text('Esqueci o PIN'));
      await tester.enterText(find.byKey(const Key('frase')), 'abacate abaixo');
      await _fecharPergunta(tester);
      expect(banca.sessao.fase, Fase.bloqueada);
      expect(find.text('abacate abaixo'), findsOneWidget);
    });

    testWidgets('com a frase digitada na primeira abertura, pergunta', (
      tester,
    ) async {
      final banca = await montar(tester);
      banca.destino.proximoBackup = banca.nucleo.backupDeOutroAparelho();
      await tocar(tester, find.text('Já tenho um backup'));
      final frase = find.byKey(const Key('frase'));
      if (frase.evaluate().isEmpty) {
        await tocar(tester, find.byKey(const Key('escolher_backup')));
      }
      await tester.enterText(frase, 'abacate abaixo');
      await _fecharPergunta(tester);
      expect(banca.sessao.fase, Fase.primeiraVez);
      expect(find.text('abacate abaixo'), findsOneWidget);
    });

    testWidgets('com o item ja lancado e a regra oferecida, nao pergunta', (
      tester,
    ) async {
      final banca = await _aberta(tester);
      await _importar(banca, const [_posto]);
      await tester.pumpAndSettle();
      await tocar(tester, find.byKey(const Key('caixa_no_inicio')));
      await tocar(tester, find.text('POSTO BOA VIAGEM'));
      await tocar(tester, find.byKey(const Key('categoria')));
      final categoria = banca.sessao.categoriasEmUso.firstWhere(
        (c) => c.dados.natureza == .despesa && c.dados.pai == null,
      );
      await tocar(tester, find.text(categoria.dados.nome).last);
      await tocar(tester, find.byKey(const Key('confirmar')));
      expect(find.byKey(const Key('oferta_de_regra')), findsOneWidget);
      AppExitResponse? resposta;
      unawaited(
        tester.binding.handleRequestAppExit().then((r) => resposta = r),
      );
      await tester.pumpAndSettle();
      expect(_pergunta, findsNothing);
      expect(resposta, AppExitResponse.exit);
    });

    testWidgets('com algo digitado, pergunta', (tester) async {
      await _aberta(tester);
      await tocar(tester, find.text('Contas').last);
      await tocar(tester, find.byKey(const Key('nova_conta')));
      await tester.enterText(find.byKey(const Key('nome')), 'Viagem');
      AppExitResponse? resposta;
      unawaited(
        tester.binding.handleRequestAppExit().then((r) => resposta = r),
      );
      await tester.pumpAndSettle();
      expect(resposta, isNull);
      await tocar(tester, find.byKey(const Key('continuar_digitando')));
      expect(resposta, AppExitResponse.cancel);
      expect(find.text('Viagem'), findsOneWidget);
      unawaited(
        tester.binding.handleRequestAppExit().then((r) => resposta = r),
      );
      await tester.pumpAndSettle();
      await tocar(tester, _pergunta);
      expect(resposta, AppExitResponse.exit);
    });
  });
}
