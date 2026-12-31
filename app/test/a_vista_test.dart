// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

/// Os cinco destinos ficam montados juntos: so' o que esta' na tela le do nucleo a cada gravacao.
library;

import 'package:flutter_test/flutter_test.dart';
import 'package:gaiafin/nucleo.dart';
import 'package:gaiafin/telas/agenda.dart';
import 'package:gaiafin/telas/fixas.dart';
import 'package:material_ui/material_ui.dart';

import 'banca.dart';

Future<Banca> _aberta(WidgetTester tester) async {
  final banca = await montar(tester, comBanco: true);
  await digitar(tester, pin);
  return banca;
}

String _carteira(Banca banca) =>
    banca.sessao.contas.firstWhere((c) => c.dados.nome == 'Carteira').id;

Future<void> _lancar(Banca banca, String descricao) async {
  await banca.nucleo.salvarLancamento(
    banca.sessao.espaco,
    null,
    DadosDoLancamento(
      conta: _carteira(banca),
      valor: -1000,
      data: banca.sessao.hoje,
      descricao: descricao,
    ),
  );
  await banca.sessao.depoisDeGravar();
}

DadosDaContaFixa _aluguel(
  String conta, {
  Frequencia frequencia = .mensal,
  int intervalo = 1,
  String inicio = '2026-10-05',
  int? dia,
}) => DadosDaContaFixa(
  conta: conta,
  valor: -5000,
  descricao: 'Aluguel',
  frequencia: frequencia,
  intervalo: intervalo,
  dia: dia,
  inicio: inicio,
);

void main() {
  testWidgets('a tela escondida nao le, e ao aparecer mostra o que mudou', (
    tester,
  ) async {
    final banca = await _aberta(tester);
    await _lancar(banca, 'Feira');
    await tester.pumpAndSettle();
    expect(find.text('Feira'), findsOneWidget);

    final previstas = banca.nucleo.pedidosDePrevistas;
    var lidas = previstas.length;
    await tocar(tester, find.text('Agenda').last);
    expect(previstas.length, greaterThan(lidas));

    // o Inicio e a Agenda ficaram para tras: nenhum dos dois le enquanto esta' escondido
    await tocar(tester, find.text('Contas').last);
    lidas = previstas.length;
    final projecoes = banca.nucleo.projecoes;
    await _lancar(banca, 'Padaria');
    await tester.pumpAndSettle();
    expect(previstas.length, lidas);
    expect(banca.nucleo.projecoes, projecoes);

    await tocar(tester, find.text('Início').last);
    expect(find.text('Padaria'), findsOneWidget);
    expect(previstas.length, greaterThan(lidas));

    // voltar sem nada novo nao le de novo
    lidas = previstas.length;
    await tocar(tester, find.text('Contas').last);
    await tocar(tester, find.text('Início').last);
    expect(previstas.length, lidas);

    // a Agenda, ao voltar, le o que perdeu
    await tocar(tester, find.text('Agenda').last);
    expect(banca.nucleo.projecoes, greaterThan(projecoes));
  });

  test('a repeticao muda quando passa a cair noutros periodos', () {
    DadosDaContaFixa f(Frequencia f, int n, String inicio, [int? dia]) =>
        _aluguel('c', frequencia: f, intervalo: n, inicio: inicio, dia: dia);
    final casos = [
      (f(.mensal, 1, '2026-01-05'), f(.mensal, 1, '2026-04-20', 9), false),
      (f(.mensal, 1, '2026-01-05'), f(.semanal, 1, '2026-01-05'), true),
      (f(.mensal, 1, '2026-01-05'), f(.mensal, 2, '2026-01-05'), true),
      (f(.mensal, 2, '2026-05-05'), f(.mensal, 2, '2025-11-05'), false),
      (f(.mensal, 2, '2026-01-05'), f(.mensal, 2, '2025-12-05'), true),
      // atravessa a troca de horario de verao de quem a tem
      (f(.semanal, 1, '2018-10-31'), f(.semanal, 1, '2018-11-07'), false),
      (f(.semanal, 1, '2026-01-05'), f(.semanal, 1, '2026-01-06'), true),
      (f(.semanal, 2, '2026-01-05'), f(.semanal, 2, '2026-01-12'), true),
      (f(.anual, 1, '2026-01-05'), f(.anual, 1, '2026-07-05'), false),
      (f(.anual, 2, '2026-01-05'), f(.anual, 2, '2027-01-05'), true),
    ];
    for (final (i, (de, para, muda)) in casos.indexed) {
      expect(mudaASequencia(de, para), muda, reason: 'caso $i');
      expect(mudaASequencia(para, de), muda, reason: 'caso $i ao contrario');
    }
  });

  test(
    'a atrasada sai com outra repeticao, antes do comeco ou depois do fim',
    () {
      final antes = _aluguel('c', inicio: '2026-10-05');
      DadosDaContaFixa com(String inicio, {String? fim, int? dia}) =>
          DadosDaContaFixa(
            conta: 'c',
            valor: -5000,
            descricao: 'Aluguel',
            frequencia: .mensal,
            intervalo: 1,
            dia: dia,
            inicio: inicio,
            fim: fim,
          );
      List<bool> saem(DadosDaContaFixa depois) => [
        for (final c in ['2026-10', '2026-11', '2026-12'])
          saiDaAgenda(c, antes, depois),
      ];
      expect(saem(com('2026-10-05')), [false, false, false]);
      expect(saem(com('2026-10-05', dia: 31)), [false, false, false]);
      expect(saem(com('2026-12-05')), [true, true, false]);
      expect(saem(com('2026-10-05', fim: '2026-11-05')), [false, false, true]);
      expect(saem(com('2026-10-05', fim: '2026-11-05', dia: 31)), [
        false,
        true,
        true,
      ]);
      // o dia 31 cai no ultimo dia de novembro
      expect(saem(com('2026-11-30', dia: 31)), [true, false, false]);

      final anual = _aluguel('c', frequencia: .anual, inicio: '2024-06-05');
      final maisTarde = _aluguel('c', frequencia: .anual, inicio: '2025-08-05');
      expect(saiDaAgenda('2024', anual, maisTarde), isTrue);
      expect(saiDaAgenda('2025', anual, maisTarde), isFalse);
      final semanal = _aluguel('c', frequencia: .semanal, inicio: '2026-12-01');
      final depois = _aluguel('c', frequencia: .semanal, inicio: '2026-12-08');
      expect(saiDaAgenda('2026-12-01', semanal, depois), isTrue);
      expect(saiDaAgenda('2026-12-08', semanal, depois), isFalse);
    },
  );

  testWidgets('mudar a repeticao avisa das atrasadas que saem da agenda', (
    tester,
  ) async {
    final banca = await _aberta(tester);
    final conta = _carteira(banca);
    // hoje e' 14/12: outubro, novembro e dezembro estao atrasadas
    final fixa = await banca.nucleo.salvarContaFixa(
      banca.sessao.espaco,
      null,
      _aluguel(conta),
    );
    banca.nucleo.relogio = () => banca.agora;
    await banca.sessao.depoisDeGravar();
    await tester.pumpAndSettle();

    Future<void> editarPara(String frequencia) async {
      tester
          .state<NavigatorState>(find.byType(Navigator).first)
          .push(
            MaterialPageRoute<void>(
              builder: (_) => TelaFixa(sessao: banca.sessao, fixa: fixa),
            ),
          );
      await tester.pumpAndSettle();
      await tocar(tester, find.text(frequencia));
      await tocar(tester, find.byKey(const Key('salvar')));
    }

    Future<Frequencia> gravada() async =>
        (await banca.nucleo.contasFixas(banca.sessao.espaco))
            .single
            .dados
            .frequencia;

    await editarPara('Todo ano');
    expect(
      textoDe(tester, 'atrasadas_que_saem'),
      startsWith('3 atrasadas desta conta saem da agenda.'),
    );
    await tocar(tester, find.text('Voltar'));
    // nada mudou, e o formulario continua aberto com o digitado
    expect(await gravada(), Frequencia.mensal);
    expect(find.byKey(const Key('salvar')), findsOneWidget);

    await tocar(tester, find.byKey(const Key('salvar')));
    await tocar(tester, find.byKey(const Key('mudar_assim_mesmo')));
    expect(await gravada(), Frequencia.anual);
    expect(find.byKey(const Key('salvar')), findsNothing);
    final hoje = banca.sessao.hoje;
    expect(
      await banca.nucleo.previstas(
        banca.sessao.espaco,
        desdeSempre,
        hoje,
        hoje,
      ),
      isEmpty,
    );
  });

  test('trocar o dia do vencimento nao tira nem inventa atrasada', () async {
    Future<List<String>> datas(int antes, int depois) async {
      final nucleo = NucleoDeMentira();
      await nucleo.criarGuarda(pin, .pin);
      final espaco = (await nucleo.criarEspaco('Casa', .pessoal)).id;
      final conta = await nucleo.salvarConta(
        espaco,
        null,
        const DadosDaConta(
          nome: 'Corrente',
          tipo: .corrente,
          saldoInicial: 0,
          arquivada: false,
        ),
      );
      nucleo.relogio = () => DateTime.utc(2026, 10, 10, 12);
      final fixa = await nucleo.salvarContaFixa(
        espaco,
        null,
        _aluguel(conta.id, inicio: '2026-01-01', dia: antes),
      );
      nucleo.relogio = () => DateTime.utc(2026, 12, 14, 12);
      await nucleo.salvarContaFixa(
        espaco,
        fixa,
        _aluguel(conta.id, inicio: '2026-01-01', dia: depois),
      );
      const hoje = '2026-12-14';
      return [
        for (final p in await nucleo.previstas(espaco, desdeSempre, hoje, hoje))
          p.data,
      ];
    }

    expect(await datas(15, 5), ['2026-10-05', '2026-11-05', '2026-12-05']);
    expect(await datas(5, 12), ['2026-11-12', '2026-12-12']);
  });
}
