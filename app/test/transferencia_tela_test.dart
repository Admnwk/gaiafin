// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

/// A caixa "A confirmar" com a linha que e' transferencia (E5e): o par dos dois extratos, a transferencia ja'
/// feita e o "e' transferencia" do ajuste, sobre o nucleo de mentira.
library;

import 'package:flutter_test/flutter_test.dart';
import 'package:gaiafin/nucleo.dart';
import 'package:material_ui/material_ui.dart';

import 'banca.dart';
import 'importar_de_mentira.dart';

Future<String> _novaConta(Banca banca, String nome, TipoDeConta tipo) async {
  final cartao = tipo == TipoDeConta.cartao;
  final conta = await banca.nucleo.salvarConta(
    banca.sessao.espaco,
    null,
    DadosDaConta(
      nome: nome,
      tipo: tipo,
      saldoInicial: 0,
      arquivada: false,
      diaFechamento: cartao ? 3 : null,
      diaVencimento: cartao ? 10 : null,
    ),
  );
  await banca.sessao.depoisDeGravar();
  return conta.id;
}

Future<Banca> _aberta(WidgetTester tester) async {
  final banca = await montar(tester, comBanco: true);
  await digitar(tester, pin);
  return banca;
}

/// Toca a opcao [texto] da folha de escolha aberta, rolando a folha (e nao a tela de tras) ate' ela.
Future<void> _naFolha(WidgetTester tester, String texto) async {
  final alvo = find.text(texto);
  if (alvo.evaluate().isEmpty) {
    await tester.scrollUntilVisible(
      alvo,
      120,
      scrollable: find.byType(Scrollable).last,
    );
  }
  await tester.tap(alvo.last);
  await tester.pumpAndSettle();
}

Future<List<ItemDaCaixa>> _caixa(Banca banca) =>
    banca.nucleo.caixa(banca.sessao.espaco);

Future<List<Movimento>> _transferencias(Banca banca) async => [
  for (final m in await banca.nucleo.movimentos(
    banca.sessao.espaco,
    const FiltroDeMovimentos(limite: 50),
  ))
    if (m.transferencia) m,
];

/// Importa na conta as linhas dadas e abre a caixa.
Future<void> _importar(
  WidgetTester tester,
  Banca banca,
  Map<String, List<LinhaDoExtrato>> porConta,
) async {
  final contas = porConta.entries.toList();
  await banca.nucleo.importarArquivo(
    banca.sessao.espaco,
    arquivoDeMentira(
      contas: [for (final c in contas) ContaDeMentira(linhas: c.value)],
    ),
    null,
    [
      for (final (i, c) in contas.indexed)
        DestinoDaConta(indice: i, conta: c.key, comoReais: false),
    ],
  );
  await banca.sessao.depoisDeGravar();
  await tester.pumpAndSettle();
}

void main() {
  testWidgets(
    'os dois lados do pagamento da fatura viram uma transferencia so e o lote deixa os dois de fora',
    (tester) async {
      final banca = await _aberta(tester);
      final corrente = await _novaConta(banca, 'Corrente', .corrente);
      final cartao = await _novaConta(banca, 'Visa', .cartao);
      await _importar(tester, banca, {
        corrente: const [
          LinhaDoExtrato(
            data: '2026-12-10',
            valor: -50000,
            descricao: 'PAGAMENTO FATURA',
            fitid: 'C1',
          ),
          LinhaDoExtrato(
            data: '2026-12-10',
            valor: -1000,
            descricao: 'CAFE',
            fitid: 'C2',
          ),
        ],
        cartao: const [
          LinhaDoExtrato(
            data: '2026-12-11',
            valor: 50000,
            descricao: 'PAGAMENTO RECEBIDO',
            fitid: 'K1',
          ),
          LinhaDoExtrato(
            data: '2026-12-11',
            valor: -2000,
            descricao: 'LOJA',
            fitid: 'K2',
          ),
        ],
      });
      await tocar(tester, find.byKey(const Key('caixa_no_inicio')));
      final itens = await _caixa(banca);
      String id(String descricao) =>
          itens.firstWhere((i) => i.descricao == descricao).id;

      // os dois lados perguntam; o lote so' leva os outros dois
      expect(
        find.byKey(Key('parear_${id('PAGAMENTO FATURA')}')),
        findsOneWidget,
      );
      expect(
        find.byKey(Key('parear_${id('PAGAMENTO RECEBIDO')}')),
        findsOneWidget,
      );
      expect(
        find.textContaining('"PAGAMENTO RECEBIDO" em Visa'),
        findsOneWidget,
      );
      expect(find.text('Confirmar os 2 sem dúvida'), findsOneWidget);

      await tocar(tester, find.byKey(Key('parear_${id('PAGAMENTO FATURA')}')));
      expect(find.text('PAGAMENTO FATURA'), findsNothing);
      expect(find.text('PAGAMENTO RECEBIDO'), findsNothing);
      expect(
        find.text('Virou uma transferência entre Corrente e Visa.'),
        findsOneWidget,
      );
      final feita = (await _transferencias(banca)).single;
      expect(
        (feita.conta, feita.destino, feita.valor, feita.data),
        (corrente, cartao, 50000, '2026-12-10'),
      );
      expect([for (final i in await _caixa(banca)) i.descricao]..sort(), [
        'CAFE',
        'LOJA',
      ]);
      // sobram os dois sem duvida
      expect(find.text('Confirmar os 2 sem dúvida'), findsOneWidget);
    },
  );

  testWidgets(
    'a linha casa com a transferencia ja digitada, e Novo lanca como gasto',
    (tester) async {
      final banca = await _aberta(tester);
      final corrente = await _novaConta(banca, 'Corrente', .corrente);
      final reserva = await _novaConta(banca, 'Reserva', .poupanca);
      final guardar = await banca.nucleo.salvarTransferencia(
        banca.sessao.espaco,
        null,
        DadosDaTransferencia(
          origem: corrente,
          destino: reserva,
          valor: 8000,
          data: '2026-12-10',
          descricao: 'guardar',
        ),
      );
      await banca.sessao.depoisDeGravar();
      await _importar(tester, banca, {
        corrente: const [
          LinhaDoExtrato(
            data: '2026-12-11',
            valor: -8000,
            descricao: 'TED RESERVA',
            fitid: 'T1',
          ),
          LinhaDoExtrato(
            data: '2026-12-11',
            valor: -8000,
            descricao: 'TED OUTRA',
            fitid: 'T2',
          ),
        ],
      });
      await tocar(tester, find.byKey(const Key('caixa_no_inicio')));
      final itens = await _caixa(banca);
      String id(String descricao) =>
          itens.firstWhere((i) => i.descricao == descricao).id;
      expect(find.textContaining('Corrente → Reserva'), findsNWidgets(2));
      // nenhum e' sem duvida: o lote nao aparece
      expect(find.byKey(const Key('confirmar_lote')), findsNothing);

      await tocar(
        tester,
        find.byKey(Key('casar_transferencia_${id('TED RESERVA')}')),
      );
      expect(find.text('TED RESERVA'), findsNothing);
      // a transferencia ficou como estava; a outra linha ja' nao a ve e virou gasto comum pelo deslize
      expect(await _transferencias(banca), [guardar]);
      expect(
        find.byKey(Key('casar_transferencia_${id('TED OUTRA')}')),
        findsNothing,
      );
      await tester.drag(
        find.byKey(ValueKey('deslizar_${id('TED OUTRA')}')),
        const Offset(500, 0),
      );
      await tester.pumpAndSettle();
      expect(await _caixa(banca), isEmpty);
    },
  );

  testWidgets(
    'no ajuste a linha vira transferencia para a conta escolhida, sem categoria e com o valor do extrato',
    (tester) async {
      final banca = await _aberta(tester);
      final corrente = await _novaConta(banca, 'Corrente', .corrente);
      final reserva = await _novaConta(banca, 'Reserva', .poupanca);
      await _importar(tester, banca, {
        reserva: const [
          LinhaDoExtrato(
            data: '2026-12-05',
            valor: 30000,
            descricao: 'TED RECEBIDA',
          ),
        ],
      });
      await tocar(tester, find.byKey(const Key('caixa_no_inicio')));
      await tocar(tester, find.text('TED RECEBIDA'));
      expect(find.byKey(const Key('categoria')), findsOneWidget);
      expect(find.text('Lançar'), findsOneWidget);

      await tocar(tester, find.byKey(const Key('transferencia')));
      // a propria conta nao e' oferecida
      expect(find.byKey(const Key('escolha_Reserva')), findsNothing);
      await _naFolha(tester, 'Corrente');
      expect(find.text('De Corrente'), findsOneWidget);
      expect(find.byKey(const Key('categoria')), findsNothing);
      expect(find.byKey(const Key('valor')), findsNothing);
      expect(find.byKey(const Key('valor_da_linha')), findsOneWidget);
      // desfazer a escolha volta ao lancamento; escolher de novo
      await tocar(tester, find.byKey(const Key('nao_e_transferencia')));
      expect(find.byKey(const Key('categoria')), findsOneWidget);
      await tocar(tester, find.byKey(const Key('transferencia')));
      await _naFolha(tester, 'Corrente');
      await tester.enterText(find.byKey(const Key('descricao')), 'Resgate');
      await tocar(tester, find.text('Transferir'));

      expect(await _caixa(banca), isEmpty);
      final feita = (await _transferencias(banca)).single;
      expect(
        (feita.conta, feita.destino, feita.valor, feita.data, feita.descricao),
        (corrente, reserva, 30000, '2026-12-05', 'Resgate'),
      );
    },
  );
}
