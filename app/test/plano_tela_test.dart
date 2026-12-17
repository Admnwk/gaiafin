// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

/// As telas do plano do mes (E4c): o "Posso gastar hoje", os tetos e as metas.
library;

import 'package:flutter_test/flutter_test.dart';
import 'package:gaiafin/formatos.dart';
import 'package:gaiafin/nucleo.dart';
import 'package:material_ui/material_ui.dart';

import 'banca.dart';

// a banca esta' em 14/12/2026: faltam 18 dias, contando hoje
const int _dias = 18;

Future<void> _lancar(
  Banca banca,
  String conta,
  String? categoria,
  int valor,
  String data,
) async {
  await banca.nucleo.salvarLancamento(
    banca.sessao.espaco,
    null,
    DadosDoLancamento(
      conta: conta,
      categoria: categoria,
      valor: valor,
      data: data,
      descricao: 'teste',
    ),
  );
}

String _id(Banca banca, String categoria) =>
    banca.sessao.categorias.firstWhere((c) => c.dados.nome == categoria).id;

Future<void> _irAoPlano(WidgetTester tester) async {
  await tocar(tester, find.text('Plano').last);
  expect(find.byKey(const Key('tela_plano')), findsOneWidget);
}

Future<void> _definirTeto(
  WidgetTester tester,
  Finder linha,
  String digitos,
) async {
  await tocar(tester, linha);
  await tester.enterText(find.byKey(const Key('valor_do_teto')), digitos);
  await tocar(tester, find.byKey(const Key('salvar_teto')));
}

/// Rola ate' o [alvo]: para baixo, ou para cima com [subir].
Future<Finder> _ver(
  WidgetTester tester,
  Finder alvo, {
  bool subir = false,
}) async {
  if (alvo.evaluate().isEmpty) {
    await tester.scrollUntilVisible(
      alvo,
      subir ? -120 : 120,
      scrollable: find.byType(Scrollable).first,
    );
  }
  return alvo;
}

void main() {
  testWidgets(
    'sem teto e sem renda o cartao ensina; com teto, por dia e a conta parcela por parcela',
    (tester) async {
      final banca = await montar(tester, comBanco: true);
      await digitar(tester, pin);
      expect(find.byKey(const Key('posso_sem_base')), findsOneWidget);
      expect(find.byKey(const Key('por_dia')), findsNothing);

      // o botao do proprio cartao abre o teto do mes
      await tocar(tester, find.byKey(const Key('por_teto')));
      await tester.enterText(find.byKey(const Key('valor_do_teto')), '300000');
      await tocar(tester, find.byKey(const Key('salvar_teto')));
      expect(textoDe(tester, 'por_dia'), dinheiro(300000 ~/ _dias));

      final carteira = banca.sessao.contas.first.id;
      await _lancar(
        banca,
        carteira,
        _id(banca, 'Mercado'),
        -45000,
        '2026-12-03',
      );
      // a parcela de data futura no mes ja' esta' comprometida
      await _lancar(banca, carteira, _id(banca, 'Lazer'), -15000, '2026-12-28');
      await banca.sessao.depoisDeGravar();
      await tester.pumpAndSettle();
      const sobra = 300000 - 45000 - 15000;
      expect(textoDe(tester, 'por_dia'), dinheiro(sobra ~/ _dias));

      await tocar(tester, find.byKey(const Key('posso_gastar')));
      final conta = find.byKey(const Key('a_conta'));
      expect(conta, findsOneWidget);
      expect(textoDe(tester, 'conta_base'), dinheiro(300000));
      expect(
        find.descendant(of: conta, matching: find.text(dinheiro(-45000))),
        findsOneWidget,
      );
      expect(
        find.descendant(of: conta, matching: find.text('Lazer')),
        findsOneWidget,
      );
      expect(textoDe(tester, 'conta_sobra'), dinheiro(sobra));
      expect(textoDe(tester, 'conta_por_dia'), dinheiro(sobra ~/ _dias));
      expect(tester.takeException(), isNull);
    },
  );

  testWidgets('gasto acima do teto: "acima do plano", sem por dia negativo', (
    tester,
  ) async {
    final banca = await montar(tester, comBanco: true);
    await digitar(tester, pin);
    await banca.nucleo.definirTeto(banca.sessao.espaco, null, 10000, '2026-12');
    await _lancar(
      banca,
      banca.sessao.contas.first.id,
      _id(banca, 'Mercado'),
      -12550,
      '2026-12-10',
    );
    await banca.sessao.depoisDeGravar();
    await tester.pumpAndSettle();
    expect(
      textoDe(tester, 'acima_do_plano'),
      'Acima do plano em ${dinheiro(2550)}',
    );
    expect(find.byKey(const Key('por_dia')), findsNothing);
  });

  testWidgets(
    'teto por categoria: barra, aviso de 80% no inicio, zero recusado e tirar o teto',
    (tester) async {
      final banca = await montar(tester, comBanco: true);
      await digitar(tester, pin);
      await _lancar(
        banca,
        banca.sessao.contas.first.id,
        _id(banca, 'Mercado'),
        -8500,
        '2026-12-10',
      );
      await banca.sessao.depoisDeGravar();
      await _irAoPlano(tester);

      await _definirTeto(
        tester,
        find.byKey(const Key('teto_Mercado')),
        '10000',
      );
      expect(find.text('85% de ${dinheiro(10000)}'), findsOneWidget);
      final tetos = await banca.nucleo.tetos(banca.sessao.espaco);
      expect(tetos.single.categoria, _id(banca, 'Mercado'));
      expect(tetos.single.desde, '2026-12');

      // zero nao e' teto: o nucleo recusa e o dialogo diz por que
      await _definirTeto(tester, find.byKey(const Key('teto_Mercado')), '0');
      expect(find.byKey(const Key('erro')), findsOneWidget);
      expect(
        textoDe(tester, 'erro'),
        'O teto precisa ser maior que zero e ficar numa categoria de despesa.',
      );
      await tocar(tester, find.byKey(const Key('tirar_teto')));
      expect(find.text('85% de ${dinheiro(10000)}'), findsNothing);
      expect(
        (await banca.nucleo.plano(
          banca.sessao.espaco,
          '2026-12-14',
        )).categorias.single.teto,
        isNull,
      );

      // de volta ao teto, o aviso aparece no cartao do inicio
      await _definirTeto(
        tester,
        find.byKey(const Key('teto_Mercado')),
        '10000',
      );
      await tocar(tester, find.text('Início').last);
      expect(textoDe(tester, 'aviso_Mercado'), 'Mercado: 85% do teto');
      expect(tester.takeException(), isNull);
    },
  );

  testWidgets(
    'meta: criar com conta, aporte sugerido, o que falta sai do posso gastar',
    (tester) async {
      final banca = await montar(tester, comBanco: true);
      await digitar(tester, pin);
      final espaco = banca.sessao.espaco;
      final cartao = await banca.nucleo.salvarConta(
        espaco,
        null,
        const DadosDaConta(
          nome: 'Visa',
          tipo: TipoDeConta.cartao,
          saldoInicial: 0,
          arquivada: false,
          diaFechamento: 3,
          diaVencimento: 10,
        ),
      );
      final reserva = await banca.nucleo.salvarConta(
        espaco,
        null,
        const DadosDaConta(
          nome: 'Reserva',
          tipo: TipoDeConta.poupanca,
          saldoInicial: 0,
          arquivada: false,
        ),
      );
      await banca.nucleo.definirTeto(espaco, null, 300000, '2026-12');
      await banca.sessao.depoisDeGravar();
      await _irAoPlano(tester);
      expect(
        await _ver(tester, find.byKey(const Key('sem_metas'))),
        findsOneWidget,
      );

      await tocar(tester, find.byKey(const Key('nova_meta')));
      // o cartao nao guarda meta
      expect(find.byKey(const Key('conta_Visa')), findsNothing);
      expect(cartao.dados.nome, 'Visa');
      await tester.enterText(find.byKey(const Key('nome')), 'Viagem');
      await tester.enterText(find.byKey(const Key('alvo')), '120000');
      // sem conta escolhida a tela pede, sem ir ao nucleo
      await tocar(tester, find.byKey(const Key('salvar')));
      expect(
        textoDe(tester, 'erro'),
        'Escolha a conta em que o dinheiro fica.',
      );
      await tocar(tester, find.byKey(const Key('conta_Reserva')));
      await tocar(tester, find.byKey(const Key('salvar')));
      expect(find.byKey(const Key('tela_plano')), findsOneWidget);

      final meta = (await banca.nucleo.metas(espaco)).single;
      expect(meta.dados.inicio, '2026-12');
      // o prazo sugerido e' daqui a um ano: 13 meses contando este
      expect(meta.dados.prazo, '2027-12');
      expect(meta.dados.conta, reserva.id);
      const sugerido = (120000 + 12) ~/ 13;
      await _ver(tester, find.byKey(const Key('por_dia')), subir: true);
      expect(
        textoDe(tester, 'por_dia'),
        dinheiro((300000 - sugerido) ~/ _dias),
      );
      await _ver(tester, find.byKey(const Key('meta_mes_Viagem')));
      expect(
        textoDe(tester, 'meta_mes_Viagem'),
        'Neste mês: guardar ${dinheiro(sugerido)}; falta ${dinheiro(sugerido)}',
      );

      // uma conta guarda uma meta so': a segunda meta nao ve a Reserva
      await tocar(tester, find.byKey(const Key('nova_meta')));
      expect(find.byKey(const Key('conta_Reserva')), findsNothing);
      expect(find.byKey(const Key('conta_Carteira')), findsOneWidget);
      await tester.binding.handlePopRoute();
      await tester.pumpAndSettle();

      // excluir pela tela da meta
      await tocar(tester, find.byKey(const Key('meta_Viagem')));
      await tocar(tester, find.byKey(const Key('excluir')));
      expect(await banca.nucleo.metas(espaco), isEmpty);
      expect(
        await _ver(tester, find.byKey(const Key('sem_metas'))),
        findsOneWidget,
      );
      expect(tester.takeException(), isNull);
    },
  );

  testWidgets('o plano que nao leu avisa e nao tranca o resto do aplicativo', (
    tester,
  ) async {
    final banca = await montar(tester, comBanco: true);
    // o plano do nucleo de mentira passa pelas previstas
    banca.nucleo.falhaNasPrevistas = 'banco.falha';
    await digitar(tester, pin);
    expect(find.byKey(const Key('saldo')), findsOneWidget);
    expect(find.byKey(const Key('plano_falhou')), findsOneWidget);
    banca.nucleo.falhaNasPrevistas = null;
    await tocar(tester, find.byKey(const Key('plano_de_novo')));
    expect(find.byKey(const Key('plano_falhou')), findsNothing);
    expect(find.byKey(const Key('posso_sem_base')), findsOneWidget);
  });

  testWidgets(
    'o plano que nao leu nao afirma "sem teto" nem "sem metas" (achado da revisao 33b3956)',
    (tester) async {
      final banca = await montar(tester, comBanco: true);
      await digitar(tester, pin);
      final espaco = banca.sessao.espaco;
      await banca.nucleo.definirTeto(espaco, null, 300000, '2026-12');
      await banca.nucleo.salvarMeta(
        espaco,
        null,
        DadosDaMeta(
          nome: 'Viagem',
          alvo: 120000,
          inicio: '2026-12',
          prazo: '2027-12',
          conta: banca.sessao.contas.first.id,
        ),
      );
      banca.nucleo.falhaNasPrevistas = 'banco.falha';
      await banca.sessao.depoisDeGravar();
      await _irAoPlano(tester);
      expect(find.byKey(const Key('plano_falhou')), findsOneWidget);
      expect(find.byKey(const Key('plano_nao_lido')), findsOneWidget);
      expect(find.byKey(const Key('teto_do_mes')), findsNothing);
      expect(find.text('Sem teto'), findsNothing);
      expect(find.byKey(const Key('sem_metas')), findsNothing);

      banca.nucleo.falhaNasPrevistas = null;
      await tocar(tester, find.byKey(const Key('plano_de_novo')));
      expect(find.byKey(const Key('plano_nao_lido')), findsNothing);
      expect(find.byKey(const Key('teto_do_mes')), findsOneWidget);
      expect(
        await _ver(tester, find.byKey(const Key('meta_Viagem'))),
        findsOneWidget,
      );
      expect(tester.takeException(), isNull);
    },
  );
}
