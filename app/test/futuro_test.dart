// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

import 'package:flutter_test/flutter_test.dart';
import 'package:gaiafin/formatos.dart';
import 'package:gaiafin/nucleo.dart';
import 'package:gaiafin/pecas.dart';
import 'package:gaiafin/telas/agenda.dart';
import 'package:gaiafin/telas/contas.dart';
import 'package:gaiafin/telas/fixas.dart';
import 'package:material_ui/material_ui.dart';

import 'banca.dart';

/// Abre o banco e cria o cartao Visa (fecha dia 3, vence dia 10, limite de 5.000,00, pago pela Carteira).
Future<(Banca, Conta)> comCartao(WidgetTester tester) async {
  final banca = await montar(tester, comBanco: true);
  await digitar(tester, pin);
  final carteira = banca.sessao.contas.firstWhere(
    (c) => c.dados.nome == 'Carteira',
  );
  final visa = await banca.nucleo.salvarConta(
    banca.sessao.espaco,
    null,
    DadosDaConta(
      nome: 'Visa',
      tipo: TipoDeConta.cartao,
      saldoInicial: 0,
      arquivada: false,
      diaFechamento: 3,
      diaVencimento: 10,
      limite: 500000,
      contaPagamento: carteira.id,
    ),
  );
  await banca.sessao.recarregar();
  await tester.pumpAndSettle();
  return (banca, visa);
}

/// Uma compra de 300,00 em 3x no cartao, no dia de hoje (14/12, depois do fechamento do dia 3).
Future<List<Movimento>> compraEm3x(Banca banca, Conta cartao) async {
  final parcelas = await banca.nucleo.parcelar(
    banca.sessao.espaco,
    DadosDoLancamento(
      conta: cartao.id,
      valor: -30000,
      data: banca.sessao.hoje,
      descricao: 'Fone',
    ),
    3,
  );
  await banca.sessao.recarregar();
  return parcelas;
}

/// Rola a lista ate' o alvo ser montado (o calendario de 6 semanas empurra a lista para baixo da tela).
Future<Finder> ver(WidgetTester tester, Finder alvo) async {
  if (alvo.evaluate().isEmpty) {
    await tester.scrollUntilVisible(alvo, 120, scrollable: primeiraLista());
  }
  return alvo;
}

void main() {
  testWidgets('conta de cartao: os dias, o limite e quem paga ficam gravados', (
    tester,
  ) async {
    final banca = await montar(tester, comBanco: true);
    await digitar(tester, pin);
    await tocar(tester, find.text('Contas'));
    await tocar(tester, find.byKey(const Key('nova_conta')));
    await tester.enterText(find.byKey(const Key('nome')), 'Visa');
    await tocar(tester, find.text('Cartão de crédito'));
    expect(find.byKey(const Key('dia_fechamento')), findsOneWidget);

    await tocar(tester, find.byKey(const Key('dia_fechamento')));
    await tocar(tester, find.text('Dia 3').last);
    await tocar(tester, find.byKey(const Key('dia_vencimento')));
    await tocar(tester, find.text('Dia 10').last);
    await tester.enterText(find.byKey(const Key('limite')), '500000');
    await tocar(tester, find.byKey(const Key('paga_com')));
    await tocar(tester, find.text('Carteira').last);
    await tocar(tester, find.byKey(const Key('salvar')));

    final visa = banca.sessao.contas.firstWhere((c) => c.dados.nome == 'Visa');
    final carteira = banca.sessao.contas.firstWhere(
      (c) => c.dados.nome == 'Carteira',
    );
    expect(visa.dados.tipo, TipoDeConta.cartao);
    expect(visa.dados.diaFechamento, 3);
    expect(visa.dados.diaVencimento, 10);
    expect(visa.dados.limite, 500000);
    expect(visa.dados.contaPagamento, carteira.id);

    // cartao com os dias abre a tela do cartao, nao o formulario
    await tocar(tester, find.byKey(const Key('conta_Visa')));
    expect(find.byKey(const Key('regua')), findsOneWidget);
    expect(find.byKey(const Key('melhor_dia')), findsOneWidget);
    expect(find.text('Nenhum lançamento nesta fatura.'), findsOneWidget);
  });

  testWidgets(
    'cartao: 3 parcelas em 3 faturas, pagar a fatura e excluir a compra',
    (tester) async {
      final (banca, visa) = await comCartao(tester);
      final parcelas = await compraEm3x(banca, visa);
      expect(parcelas.map((p) => p.fatura), ['2027-01', '2027-02', '2027-03']);
      expect(parcelas.map((p) => p.valor), [-10000, -10000, -10000]);

      await tocar(tester, find.text('Contas'));
      await tocar(tester, find.byKey(const Key('conta_Visa')));
      // a compra de 14/12 passou do fechamento de 03/12: a primeira parcela vence em 10/01
      for (final mes in ['2027-01', '2027-02', '2027-03']) {
        expect(find.byKey(Key('fatura_$mes')), findsOneWidget);
      }
      expect(textoDe(tester, 'restante'), dinheiro(10000));
      expect(find.byKey(Key('na_fatura_${parcelas[0].id}')), findsOneWidget);
      expect(find.textContaining('parcela 1/3'), findsOneWidget);

      await tocar(tester, find.byKey(const Key('fatura_2027-03')));
      expect(find.byKey(Key('na_fatura_${parcelas[2].id}')), findsOneWidget);
      expect(find.textContaining('parcela 3/3'), findsOneWidget);

      // pagar a de janeiro pela Carteira: o pagamento e' transferencia para o cartao
      await tocar(tester, find.byKey(const Key('fatura_2027-01')));
      await tocar(tester, find.byKey(const Key('pagar_fatura')));
      // um zero a mais no valor: o pagamento a mais fica dito antes de lancar
      final valor = find.descendant(
        of: find.byType(CampoDeValor),
        matching: find.byType(TextField),
      );
      expect(find.byKey(const Key('pagamento_a_mais')), findsNothing);
      await tester.enterText(valor, '1000000');
      await tester.pumpAndSettle();
      expect(find.textContaining('${dinheiro(990000)} a mais'), findsOneWidget);
      // arrastar a folha para baixo tambem pergunta, e ela volta ao lugar com o que foi digitado
      final folha = tester.getRect(find.byType(BottomSheet));
      await tester.flingFrom(
        folha.topCenter + const Offset(0, 16),
        const Offset(0, 300),
        2000,
      );
      await tester.pumpAndSettle();
      await tocar(tester, find.byKey(const Key('continuar_digitando')));
      expect(tester.getRect(find.byType(BottomSheet)), folha);
      expect(find.textContaining('${dinheiro(990000)} a mais'), findsOneWidget);
      await tester.enterText(valor, '10000');
      await tester.pumpAndSettle();
      expect(find.byKey(const Key('pagamento_a_mais')), findsNothing);
      await tocar(tester, find.byKey(const Key('confirmar_pagamento')));
      expect(find.text('Pagamento lançado.'), findsOneWidget);
      final pagamento = banca.nucleo.lancados.singleWhere(
        (m) => m.transferencia,
      );
      expect(pagamento.destino, visa.id);
      expect(pagamento.valor, 10000);
      expect(textoDe(tester, 'restante'), dinheiro(0));

      // excluir a compra tira as 3 parcelas, e o desfazer traz de volta
      await tocar(tester, find.byKey(const Key('fatura_2027-02')));
      await tocar(tester, find.byKey(Key('na_fatura_${parcelas[1].id}')));
      await tocar(tester, find.byKey(const Key('excluir_compra')));
      expect(find.text('3 parcelas de "Fone" excluídas.'), findsOneWidget);
      expect(banca.nucleo.lancados.where((m) => m.grupo != null), isEmpty);
      await tester.tap(find.text('Desfazer'));
      await tester.pumpAndSettle();
      expect(banca.nucleo.lancados.where((m) => m.grupo != null), hasLength(3));
    },
  );

  testWidgets('lancar: despesa em 3x vira 3 parcelas, a sobra na primeira', (
    tester,
  ) async {
    final banca = await montar(tester, comBanco: true);
    await digitar(tester, pin);
    await tocar(tester, find.byKey(const Key('lancar')));
    await digitar(tester, '10000');
    await tocar(tester, find.byKey(const Key('parcelas_3')));
    // o texto reparte como o nucleo: nunca soma mais que o total (antes: "3x de 33,34" = 100,02)
    expect(
      find.text(
        'Parcelas: 3x de ${dinheiro(3333)} (a 1ª de ${dinheiro(3334)})',
      ),
      findsOneWidget,
    );
    await escrever(tester, const Key('linha'), 'geladeira');
    await tester.testTextInput.receiveAction(TextInputAction.done);
    await tester.pumpAndSettle();
    expect(
      find.text('Compra em 3x salva, a 1ª de ${dinheiro(3334)}'),
      findsOneWidget,
    );

    final parcelas = banca.nucleo.lancados
      ..sort((a, b) => a.data.compareTo(b.data));
    expect(parcelas.map((p) => p.valor), [-3334, -3333, -3333]);
    expect(parcelas.map((p) => p.data), [
      '2026-12-14',
      '2027-01-14',
      '2027-02-14',
    ]);
    expect(parcelas.map((p) => p.parcela), [1, 2, 3]);
    expect(parcelas.map((p) => p.grupo).toSet(), hasLength(1));

    // a lista e o saldo sao de hoje: so' a 1a parcela saiu; as outras esperam na Agenda
    expect(textoDe(tester, 'saldo'), dinheiro(-3334));
    expect(find.text('geladeira'), findsOneWidget);
    await tocar(tester, find.text('Agenda').last);
    await tocar(tester, find.byKey(const Key('mes_seguinte')));
    const segunda = Key('agenda_geladeira (2/3)_2027-01-14');
    expect(await ver(tester, find.byKey(segunda)), findsOneWidget);
    await tocar(tester, find.byKey(segunda));
    expect(find.byType(TextField), findsWidgets);
  });

  test('texto das parcelas: as primeiras levam a sobra, como o nucleo', () {
    expect(textoDasParcelas(-10000, 4), '4x de ${dinheiro(2500)}');
    expect(
      textoDasParcelas(10001, 4),
      '4x de ${dinheiro(2500)} (a 1ª de ${dinheiro(2501)})',
    );
    expect(
      textoDasParcelas(149903, 10),
      '10x de ${dinheiro(14990)} (as 3 primeiras de ${dinheiro(14991)})',
    );
  });

  testWidgets('lancar: dois toques em Salvar gravam uma vez so', (
    tester,
  ) async {
    final banca = await montar(tester, comBanco: true);
    await digitar(tester, pin);
    banca.nucleo.atrasoAoInterpretar = const Duration(milliseconds: 200);
    await tocar(tester, find.byKey(const Key('lancar')));
    await digitar(tester, '1990');
    // sem esperar a leitura da linha: o Salvar le a linha de novo, e o segundo toque chega no meio
    await tester.enterText(find.byKey(const Key('linha')), 'cinema');
    final salvar = tester.widget<FilledButton>(find.byKey(const Key('salvar')));
    salvar.onPressed!();
    salvar.onPressed!();
    await tester.pump(const Duration(seconds: 1));
    await tester.pumpAndSettle();
    expect(banca.nucleo.lancados, hasLength(1));
  });

  testWidgets(
    'cartao: o desfazer da compra que nao pode voltar nao traz parcela nenhuma',
    (tester) async {
      final (banca, visa) = await comCartao(tester);
      final parcelas = await compraEm3x(banca, visa);
      await tocar(tester, find.text('Contas'));
      await tocar(tester, find.byKey(const Key('conta_Visa')));
      await tocar(tester, find.byKey(Key('na_fatura_${parcelas[0].id}')));
      await tocar(tester, find.byKey(const Key('excluir_compra')));
      banca.nucleo.falhaAoGravar = 'registro.referencia';
      await tester.tap(find.text('Desfazer'));
      await tester.pumpAndSettle();
      expect(banca.nucleo.lancados.where((m) => m.grupo != null), isEmpty);
      expect(
        find.text('A conta ou a categoria escolhida não existe mais.'),
        findsOneWidget,
      );
    },
  );

  testWidgets(
    'fixas: criar, ver na agenda e no inicio, lancar e pular com desfazer',
    (tester) async {
      final banca = await montar(tester, comBanco: true);
      await digitar(tester, pin);
      await tocar(tester, find.text('Agenda').last);
      expect(find.byKey(const Key('agenda_vazia')), findsOneWidget);

      await tocar(tester, find.byKey(const Key('abrir_fixas')));
      expect(find.byKey(const Key('fixas_vazio')), findsOneWidget);
      await tocar(tester, find.byKey(const Key('nova_fixa')));
      await tester.enterText(find.byKey(const Key('descricao')), 'Aluguel');
      await tester.enterText(find.byKey(const Key('valor')), '150000');
      await tocar(tester, find.byKey(const Key('salvar')));
      expect(find.byKey(const Key('fixa_Aluguel')), findsOneWidget);
      final fixa = (await banca.nucleo.contasFixas(banca.sessao.espaco)).single;
      expect(fixa.dados.valor, -150000);
      expect(fixa.dados.frequencia, Frequencia.mensal);
      expect(fixa.dados.inicio, '2026-12-14');

      // o voltar do sistema
      await tester.binding.handlePopRoute();
      await tester.pumpAndSettle();
      expect(
        find.byKey(const Key('agenda_Aluguel_2026-12-14')),
        findsOneWidget,
      );
      expect(find.byKey(const Key('saldo_previsto')), findsOneWidget);

      await tocar(tester, find.text('Início').last);
      expect(
        find.descendant(
          of: find.byKey(const Key('o_que_vem')),
          matching: find.text('Aluguel'),
        ),
        findsOneWidget,
      );

      // lancar a de dezembro: vira lancamento ligado 'a fixa e sai da agenda
      await tocar(tester, find.text('Agenda').last);
      await tocar(tester, find.byKey(const Key('agenda_Aluguel_2026-12-14')));
      await tocar(tester, find.byKey(const Key('confirmar_prevista')));
      final lancado = banca.nucleo.lancados.single;
      expect(lancado.recorrencia, fixa.id);
      expect(lancado.valor, -150000);
      expect(lancado.data, '2026-12-14');
      expect(find.byKey(const Key('agenda_Aluguel_2026-12-14')), findsNothing);

      // pular a de janeiro, e desfazer
      await tocar(tester, find.byKey(const Key('mes_seguinte')));
      const janeiro = Key('agenda_Aluguel_2027-01-14');
      expect(await ver(tester, find.byKey(janeiro)), findsOneWidget);
      await tocar(tester, find.byKey(const Key('acoes_Aluguel_2027-01-14')));
      await tocar(tester, find.text('Pular desta vez'));
      expect(find.text('Pulada desta vez.'), findsOneWidget);
      expect(find.byKey(janeiro), findsNothing);
      await tester.tap(find.text('Desfazer'));
      await tester.pumpAndSettle();
      expect(find.byKey(janeiro), findsOneWidget);
    },
  );

  testWidgets('conta de cartao: fechar e vencer no mesmo dia nao grava', (
    tester,
  ) async {
    final banca = await montar(tester, comBanco: true);
    await digitar(tester, pin);
    await tocar(tester, find.text('Contas'));
    await tocar(tester, find.byKey(const Key('nova_conta')));
    await tester.enterText(find.byKey(const Key('nome')), 'Visa');
    await tocar(tester, find.text('Cartão de crédito'));
    for (final campo in ['dia_fechamento', 'dia_vencimento']) {
      await tocar(tester, find.byKey(Key(campo)));
      await tester.scrollUntilVisible(
        find.text('Dia 31 (ou o último)'),
        200,
        scrollable: find.byType(Scrollable).last,
      );
      await tocar(tester, find.text('Dia 31 (ou o último)').last);
    }
    await tocar(tester, find.byKey(const Key('salvar')));

    expect(
      textoDe(tester, 'erro'),
      'O fechamento e o vencimento precisam ser dias diferentes.',
    );
    expect(banca.sessao.contas.where((c) => c.dados.nome == 'Visa'), isEmpty);
  });

  testWidgets('conta fixa: o fim antes do comeco nao grava e a tela diz', (
    tester,
  ) async {
    final (banca, visa) = await comCartao(tester);
    tester
        .state<NavigatorState>(find.byType(Navigator).first)
        .push(
          MaterialPageRoute<void>(
            builder: (_) => TelaFixa(
              sessao: banca.sessao,
              rascunho: DadosDaContaFixa(
                conta: visa.id,
                valor: -9990,
                descricao: 'Internet',
                frequencia: .mensal,
                intervalo: 1,
                inicio: '2027-02-10',
                fim: '2027-02-09',
              ),
            ),
          ),
        );
    await tester.pumpAndSettle();
    await tocar(tester, find.byKey(const Key('salvar')));

    expect(
      textoDe(tester, 'erro'),
      'O fim precisa ser no dia do começo ou depois dele.',
    );
    expect(await banca.nucleo.contasFixas(banca.sessao.espaco), isEmpty);
    expect(
      tester.widget<TextField>(find.byKey(const Key('descricao'))).maxLength,
      200,
    );
  });

  testWidgets(
    'agenda: a fatura do cartao aparece no vencimento e abre o cartao',
    (tester) async {
      final (banca, visa) = await comCartao(tester);
      await compraEm3x(banca, visa);
      await tocar(tester, find.text('Agenda').last);
      await tocar(tester, find.byKey(const Key('mes_seguinte')));
      const fatura = Key('agenda_Fatura Visa_2027-01-10');
      expect(await ver(tester, find.byKey(fatura)), findsOneWidget);
      await tocar(tester, find.byKey(fatura));
      expect(find.byKey(const Key('regua')), findsOneWidget);
      expect(textoDe(tester, 'restante'), dinheiro(10000));
    },
  );

  testWidgets('sugestao de fixa: aceitar vira fixa, dispensar some', (
    tester,
  ) async {
    final banca = await montar(tester, comBanco: true);
    await digitar(tester, pin);
    final carteira = banca.sessao.contas.firstWhere(
      (c) => c.dados.nome == 'Carteira',
    );
    banca.nucleo.sugestoes = [
      SugestaoDeFixa(
        conta: carteira.id,
        descricao: 'Internet',
        valor: -9990,
        dia: 10,
        ultima: '2026-12-10',
        meses: 3,
      ),
      SugestaoDeFixa(
        conta: carteira.id,
        descricao: 'Academia',
        valor: -12000,
        dia: 5,
        ultima: '2026-12-05',
        meses: 4,
      ),
    ];
    await tocar(tester, find.text('Agenda').last);
    await tocar(tester, find.byKey(const Key('abrir_fixas')));
    expect(find.byKey(const Key('sugestao_Internet')), findsOneWidget);
    expect(find.byKey(const Key('sugestao_Academia')), findsOneWidget);

    // dois toques antes do nucleo responder: uma fixa so'
    final aceitar = tester.widget<FilledButton>(
      find.byKey(const Key('aceitar_Internet')),
    );
    aceitar.onPressed!();
    aceitar.onPressed!();
    await tester.pumpAndSettle();
    expect(find.text('"Internet" virou conta fixa.'), findsOneWidget);
    expect(find.byKey(const Key('sugestao_Internet')), findsNothing);
    expect(find.byKey(const Key('fixa_Internet')), findsOneWidget);
    final internet = (await banca.nucleo.contasFixas(banca.sessao.espaco))
        .single;
    expect(internet.dados.dia, 10);
    expect(internet.dados.valor, -9990);
    // o mes do ultimo pagamento ja' foi: comeca no seguinte
    expect(internet.dados.inicio, '2027-01-10');

    await tocar(tester, find.byKey(const Key('dispensar_Academia')));
    expect(find.byKey(const Key('sugestao_Academia')), findsNothing);
    expect(await banca.nucleo.contasFixas(banca.sessao.espaco), hasLength(1));
    expect(banca.preferencias.dispensadas, hasLength(1));
  });

  testWidgets(
    'agenda: o lancamento futuro fora do cartao aparece mesmo atras de varias paginas do cartao',
    (tester) async {
      final (banca, visa) = await comCartao(tester);
      final carteira = banca.sessao.contas.firstWhere(
        (c) => c.dados.nome == 'Carteira',
      );
      for (final dia in ['2026-12-28', '2026-12-29', '2026-12-30']) {
        await banca.nucleo.salvarLancamento(
          banca.sessao.espaco,
          null,
          DadosDoLancamento(
            conta: visa.id,
            valor: -1000,
            data: dia,
            descricao: 'Cartao $dia',
          ),
        );
      }
      await banca.nucleo.salvarLancamento(
        banca.sessao.espaco,
        null,
        DadosDoLancamento(
          conta: carteira.id,
          valor: -5000,
          data: '2026-12-15',
          descricao: 'Feira',
        ),
      );
      for (final porPagina in [1, 2, 3]) {
        final itens = await lerAgenda(
          banca.sessao,
          DateTime(2026, 12),
          DateTime(2026, 12, 31),
          porPagina: porPagina,
        );
        expect(
          itens.where((i) => i.lancamento?.descricao == 'Feira'),
          hasLength(1),
          reason: 'porPagina $porPagina',
        );
      }
    },
  );

  testWidgets(
    'agenda: o saldo previsto do mes anterior nao fica sob o mes novo que falhou',
    (tester) async {
      final banca = await montar(tester, comBanco: true);
      await digitar(tester, pin);
      await tocar(tester, find.text('Agenda').last);
      expect(find.byKey(const Key('saldo_previsto')), findsOneWidget);
      banca.nucleo.excecaoNaProjecao = const Falha(
        codigo: 'banco.falha',
        esperaS: 0,
      );
      await tocar(tester, find.byKey(const Key('mes_seguinte')));
      expect(find.byKey(const Key('saldo_previsto')), findsNothing);
    },
  );

  testWidgets(
    'conta de cartao: abre com a conta que paga arquivada, e mostra qual e',
    (tester) async {
      final (banca, visa) = await comCartao(tester);
      final carteira = banca.sessao.contas.firstWhere(
        (c) => c.dados.nome == 'Carteira',
      );
      await banca.nucleo.salvarConta(
        banca.sessao.espaco,
        carteira,
        DadosDaConta(
          nome: carteira.dados.nome,
          tipo: carteira.dados.tipo,
          saldoInicial: carteira.dados.saldoInicial,
          arquivada: true,
        ),
      );
      await banca.sessao.recarregar();
      final atual = banca.sessao.contas.firstWhere((c) => c.id == visa.id);
      await tester.pumpWidget(
        MaterialApp(
          home: TelaConta(sessao: banca.sessao, conta: atual),
        ),
      );
      await tester.pumpAndSettle();
      expect(tester.takeException(), isNull);
      expect(find.text('Carteira (arquivada)'), findsOneWidget);
    },
  );

  testWidgets(
    'inicio: o que vem que nao foi lido avisa, e nao some como se nada viesse',
    (tester) async {
      final banca = await montar(tester, comBanco: true);
      banca.nucleo.falhaNasPrevistas = 'banco.falha';
      await digitar(tester, pin);
      expect(find.byKey(const Key('o_que_vem_falhou')), findsOneWidget);
      banca.nucleo.falhaNasPrevistas = null;
      await tocar(tester, find.byKey(const Key('o_que_vem_de_novo')));
      expect(find.byKey(const Key('o_que_vem_falhou')), findsNothing);
    },
  );
  testWidgets(
    'atrasadas de meses atras: aviso no inicio, entrada nao confirmada, resolver de uma vez',
    (tester) async {
      final banca = await montar(tester, comBanco: true);
      await digitar(tester, pin);
      final carteira = banca.sessao.contas.firstWhere(
        (c) => c.dados.nome == 'Carteira',
      );
      Future<ContaFixa> fixa(String nome, int valor, int dia, String inicio) =>
          banca.nucleo.salvarContaFixa(
            banca.sessao.espaco,
            null,
            DadosDaContaFixa(
              conta: carteira.id,
              valor: valor,
              descricao: nome,
              frequencia: Frequencia.mensal,
              intervalo: 1,
              dia: dia,
              inicio: inicio,
            ),
          );
      // ninguem abriu o app desde setembro: 3 alugueis e 3 salarios de meses anteriores, mais os de dezembro
      final aluguel = await fixa('Aluguel', -100000, 5, '2026-09-05');
      final salario = await fixa('Salario', 300000, 1, '2026-09-01');
      await banca.sessao.depoisDeGravar();
      await tester.pumpAndSettle();

      // inicio: o aviso no lugar das seis linhas antigas; o "O que vem" mostra so' as de dezembro
      final aviso = find.byKey(const Key('aviso_atrasadas'));
      expect(aviso, findsOneWidget);
      expect(
        find.descendant(of: aviso, matching: find.textContaining('6 contas')),
        findsOneWidget,
      );
      expect(find.byKey(const Key('agenda_Aluguel_2026-09-05')), findsNothing);
      expect(
        find.byKey(const Key('agenda_Aluguel_2026-12-05')),
        findsOneWidget,
      );

      // agenda: o salario atrasado nao e' divida, e' "nao confirmada"; o aluguel atrasado segue "atrasada"
      await tocar(tester, find.text('Agenda').last);
      final salarioDez = await ver(
        tester,
        find.byKey(const Key('agenda_Salario_2026-12-01')),
      );
      expect(
        find.descendant(
          of: salarioDez,
          matching: find.textContaining('não confirmada'),
        ),
        findsOneWidget,
      );
      expect(
        find.descendant(
          of: await ver(
            tester,
            find.byKey(const Key('agenda_Aluguel_2026-12-05')),
          ),
          matching: find.textContaining('atrasada'),
        ),
        findsOneWidget,
      );

      // resolver: desmarca o salario de setembro e lanca as outras cinco, cada uma no dia em que caiu
      await tester.scrollUntilVisible(
        find.byKey(const Key('resolver_atrasadas')),
        -120,
        scrollable: primeiraLista(),
      );
      await tocar(tester, find.byKey(const Key('resolver_atrasadas')));
      await tocar(tester, find.byKey(Key('atrasada_${salario.id}_2026-09')));
      await tocar(tester, find.byKey(const Key('lancar_marcadas')));
      expect(find.text('5 contas fixas resolvidas.'), findsOneWidget);
      final lancados = banca.nucleo.lancados;
      expect(lancados, hasLength(5));
      expect(
        lancados.where((m) => m.recorrencia == aluguel.id).map((m) => m.data),
        containsAll(['2026-09-05', '2026-10-05', '2026-11-05']),
      );
      // o salario de setembro, desmarcado, continua a' espera: lancar o de novembro nao o tira da agenda
      final restam = await banca.nucleo.previstas(
        banca.sessao.espaco,
        '1900-01-01',
        '2026-12-14',
        '2026-12-14',
      );
      expect(restam.map((p) => p.data), [
        '2026-09-01',
        '2026-12-01',
        '2026-12-05',
      ]);
      expect(
        await ver(tester, find.byKey(const Key('agenda_Salario_2026-09-01'))),
        findsOneWidget,
      );
    },
  );
}
