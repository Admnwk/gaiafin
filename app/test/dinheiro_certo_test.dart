// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

/// O valor que a tela mostra e grava e' o que quem usa quis: a linha rapida, a conta fixa sugerida, a fatura com o
/// pagamento marcado, o extrato em outra moeda e o mesmo gasto vindo do aviso e do extrato.
library;

import 'package:flutter_test/flutter_test.dart';
import 'package:gaiafin/formatos.dart';
import 'package:gaiafin/nucleo.dart';
import 'package:gaiafin/telas/fixas.dart';
import 'package:gaiafin/textos.dart';
import 'package:material_ui/material_ui.dart';

import 'banca.dart';
import 'importar_de_mentira.dart';

const _pacote = 'br.exemplo.banco';

Future<Banca> _aberta(WidgetTester tester) async {
  final banca = await montar(tester, comBanco: true);
  await digitar(tester, pin);
  return banca;
}

Future<Conta> _novaConta(Banca banca, String nome, TipoDeConta tipo) async {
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
  return conta;
}

Future<List<Movimento>> _movimentos(Banca banca) => banca.nucleo.movimentos(
  banca.sessao.espaco,
  const FiltroDeMovimentos(limite: 50),
);

Future<void> _abrirLancar(WidgetTester tester) =>
    tocar(tester, find.byKey(const Key('lancar')));

Future<void> _linha(WidgetTester tester, String texto) =>
    escrever(tester, const Key('linha'), texto);

Future<void> _salvar(WidgetTester tester) =>
    tocar(tester, find.byKey(const Key('salvar')));

void main() {
  group('a linha rapida', () {
    testWidgets('Receita tocada antes de escrever grava receita', (
      tester,
    ) async {
      final banca = await _aberta(tester);
      await _abrirLancar(tester);
      await tocar(tester, find.text('Receita'));
      await _linha(tester, 'freela 500');
      await _salvar(tester);
      final salvo = (await _movimentos(banca)).single;
      expect((salvo.valor, salvo.descricao), (50000, 'freela'));
    });

    testWidgets('sem tocar no tipo, o sinal da linha escolhe', (tester) async {
      final banca = await _aberta(tester);
      await _abrirLancar(tester);
      await _linha(tester, 'freela +500');
      await _salvar(tester);
      expect((await _movimentos(banca)).single.valor, 50000);
    });

    testWidgets('mudar a descricao de um lancamento nao mexe no valor', (
      tester,
    ) async {
      final banca = await _aberta(tester);
      final conta = banca.sessao.contas.first;
      final antes = await banca.nucleo.salvarLancamento(
        banca.sessao.espaco,
        null,
        DadosDoLancamento(
          conta: conta.id,
          valor: -25000,
          data: banca.sessao.hoje,
          descricao: 'mercado',
        ),
      );
      await banca.sessao.depoisDeGravar();
      await tester.pumpAndSettle();
      await tocar(tester, find.text('mercado').first);
      expect(find.text('Alterar'), findsOneWidget);
      for (final texto in ['loja 24 horas', 'loja 30,00 +12']) {
        await _linha(tester, texto);
        expect(textoDe(tester, 'valor'), dinheiro(-25000));
        expect(find.byKey(const Key('usar_valor')), findsNothing);
      }
      await _linha(tester, 'loja 24 horas');
      await _salvar(tester);
      final salvo = (await _movimentos(banca)).single;
      expect(
        (salvo.id, salvo.valor, salvo.descricao),
        (antes.id, -25000, 'loja 24 horas'),
      );
    });

    testWidgets('o numero que pode ser do nome espera a decisao', (
      tester,
    ) async {
      final banca = await _aberta(tester);
      await _abrirLancar(tester);
      await _linha(tester, '99 taxi');
      expect(textoDe(tester, 'valor'), dinheiro(0));
      // salvar sem decidir nao grava, e diz o que falta
      await _salvar(tester);
      expect(
        textoDe(tester, 'aviso_do_lancar'),
        contains('Usar ${dinheiro(9900)} como valor'),
      );
      expect(await _movimentos(banca), isEmpty);
      await tocar(tester, find.byKey(const Key('usar_valor')));
      expect(textoDe(tester, 'valor'), dinheiro(-9900));
      expect(find.byKey(const Key('usar_valor')), findsNothing);
      await _salvar(tester);
      final salvo = (await _movimentos(banca)).single;
      expect((salvo.valor, salvo.descricao), (-9900, 'taxi'));
    });

    testWidgets('o valor do teclado fica, e o numero segue na descricao', (
      tester,
    ) async {
      final banca = await _aberta(tester);
      await _abrirLancar(tester);
      await _linha(tester, '99 taxi');
      for (final digito in ['2', '3', '5', '0']) {
        await tocar(tester, find.byKey(Key('tecla_$digito')));
      }
      expect(find.byKey(const Key('usar_valor')), findsNothing);
      await _linha(tester, '99 taxi 12,00');
      expect(textoDe(tester, 'valor'), dinheiro(-2350));
      await _salvar(tester);
      final salvo = (await _movimentos(banca)).single;
      expect((salvo.valor, salvo.descricao), (-2350, '99 taxi 12,00'));
    });

    testWidgets('trocar no teclado o valor lido devolve o numero ao nome', (
      tester,
    ) async {
      final banca = await _aberta(tester);
      await _abrirLancar(tester);
      await _linha(tester, 'uber 99');
      expect(textoDe(tester, 'valor'), dinheiro(-9900));
      for (var i = 0; i < 4; i++) {
        await tocar(tester, find.byKey(const Key('tecla_apagar')));
      }
      for (final digito in ['2', '5', '0', '0']) {
        await tocar(tester, find.byKey(Key('tecla_$digito')));
      }
      await _salvar(tester);
      final salvo = (await _movimentos(banca)).single;
      expect((salvo.valor, salvo.descricao), (-2500, 'uber 99'));
    });

    testWidgets('o valor trocado e o tipo mudado para transferencia: o numero '
        'volta para a descricao', (tester) async {
      final banca = await _aberta(tester);
      await _novaConta(banca, 'Nubank', .corrente);
      await tester.pumpAndSettle();
      await _abrirLancar(tester);
      await _linha(tester, 'aluguel 30');
      await tocar(tester, find.byKey(const Key('tecla_5')));
      await tocar(tester, find.text('Transferir'));
      await tocar(tester, find.byKey(const Key('destino_Nubank')));
      await _salvar(tester);
      final salvo = (await _movimentos(banca)).single;
      expect((salvo.valor, salvo.descricao), (30005, 'aluguel 30'));
    });

    testWidgets(
      'trocar o valor no teclado nao troca a conta que a tela mostra',
      (tester) async {
        final banca = await _aberta(tester);
        final nubank = await _novaConta(banca, 'Nubank', .corrente);
        await tester.pumpAndSettle();
        await _abrirLancar(tester);
        await _linha(tester, 'mercado 50 nubank');
        await tocar(tester, find.byKey(const Key('tecla_apagar')));
        await _salvar(tester);
        final salvo = (await _movimentos(banca)).single;
        expect((salvo.conta, salvo.valor), (nubank.id, -500));
        expect(salvo.descricao, contains('50'));
      },
    );

    testWidgets('o valor apagado ate o fim nao volta da linha ao salvar', (
      tester,
    ) async {
      final banca = await _aberta(tester);
      await _abrirLancar(tester);
      await _linha(tester, 'mercado 50');
      for (final tecla in [
        '1',
        'apagar',
        'apagar',
        'apagar',
        'apagar',
        'apagar',
      ]) {
        await tocar(tester, find.byKey(Key('tecla_$tecla')));
      }
      expect(textoDe(tester, 'valor'), dinheiro(0));
      await _salvar(tester);
      expect(textoDe(tester, 'aviso_do_lancar'), 'Digite o valor.');
      expect(await _movimentos(banca), isEmpty);
    });

    testWidgets('a mudanca desfeita antes da pausa nao perde a pergunta', (
      tester,
    ) async {
      await _aberta(tester);
      await _abrirLancar(tester);
      await _linha(tester, '99 taxi');
      await tester.enterText(find.byKey(const Key('linha')), '99 tax');
      await tester.pump(const Duration(milliseconds: 100));
      await _linha(tester, '99 taxi');
      expect(find.byKey(const Key('usar_valor')), findsOneWidget);
    });

    testWidgets('o valor lido sai junto com o numero apagado da linha', (
      tester,
    ) async {
      final banca = await _aberta(tester);
      await _abrirLancar(tester);
      await _linha(tester, 'mercado 84,90');
      expect(textoDe(tester, 'valor'), dinheiro(-8490));
      await _linha(tester, 'mercado');
      expect(textoDe(tester, 'valor'), dinheiro(0));
      await _salvar(tester);
      expect(textoDe(tester, 'aviso_do_lancar'), 'Digite o valor.');
      expect(await _movimentos(banca), isEmpty);
    });
  });

  test('a conta fixa sugerida comeca no mes seguinte ao ultimo pagamento', () {
    String inicio(int dia, String ultima, String hoje) =>
        inicioDaSugestao(dia, ultima, deIso(hoje));
    // paga no dia 3, antes do dia 5 de sempre: dezembro ja' foi
    expect(inicio(5, '2026-12-03', '2026-12-04'), '2027-01-05');
    // novembro foi o ultimo: dezembro ainda vem, no proprio dia inclusive
    expect(inicio(5, '2026-11-05', '2026-12-04'), '2026-12-05');
    expect(inicio(5, '2026-11-05', '2026-12-05'), '2026-12-05');
    expect(inicio(5, '2026-11-05', '2026-12-06'), '2027-01-05');
    // o dia que o mes nao tem vira o ultimo dele
    expect(inicio(31, '2027-01-31', '2027-02-01'), '2027-02-28');
  });

  testWidgets('a fatura vencida com o pagamento marcado nao aparece paga', (
    tester,
  ) async {
    final banca = await _aberta(tester);
    final visa = await _novaConta(banca, 'Visa', .cartao);
    final carteira = banca.sessao.contas.firstWhere(
      (c) => c.dados.nome == 'Carteira',
    );
    // hoje e' 14/12: a fatura fechou em 03/12 e venceu em 10/12
    await banca.nucleo.salvarLancamento(
      banca.sessao.espaco,
      null,
      DadosDoLancamento(
        conta: visa.id,
        valor: -5000,
        data: '2026-12-01',
        descricao: 'Fone',
      ),
    );
    await banca.nucleo.salvarTransferencia(
      banca.sessao.espaco,
      null,
      DadosDaTransferencia(
        origem: carteira.id,
        destino: visa.id,
        valor: 5000,
        data: '2026-12-20',
        descricao: 'Fatura',
      ),
    );
    await banca.sessao.depoisDeGravar();
    await tester.pumpAndSettle();
    await tocar(tester, find.text('Contas').last);
    await tocar(tester, find.byKey(const Key('conta_Visa')));
    await tocar(tester, find.byKey(const Key('fatura_2026-12')));
    expect(
      find.descendant(
        of: find.byKey(const Key('agendado')),
        matching: find.text(dinheiro(5000)),
      ),
      findsOneWidget,
    );
    // o dinheiro ainda nao saiu: continua devido
    expect(textoDe(tester, 'restante'), dinheiro(5000));
    // o que ja' esta' marcado nao se paga de novo
    expect(find.byKey(const Key('pagar_fatura')), findsNothing);
    final fatura = (await banca.nucleo.cartao(
      visa.id,
      banca.sessao.hoje,
    )).faturas.first;
    expect(fatura.situacao, SituacaoDaFatura.vencida);
  });

  testWidgets('o saque do cartao aparece na fatura do dia dele', (
    tester,
  ) async {
    final banca = await _aberta(tester);
    final visa = await _novaConta(banca, 'Visa', .cartao);
    final carteira = banca.sessao.contas.firstWhere(
      (c) => c.dados.nome == 'Carteira',
    );
    await banca.nucleo.salvarTransferencia(
      banca.sessao.espaco,
      null,
      DadosDaTransferencia(
        origem: visa.id,
        destino: carteira.id,
        valor: 3000,
        data: banca.sessao.hoje,
        descricao: 'saque',
      ),
    );
    await banca.sessao.depoisDeGravar();
    await tester.pumpAndSettle();
    await tocar(tester, find.text('Contas').last);
    await tocar(tester, find.byKey(const Key('conta_Visa')));
    expect(textoDe(tester, 'restante'), dinheiro(3000));
    expect(
      find.descendant(
        of: find.byKey(const Key('transferido_do_cartao')),
        matching: find.text(dinheiro(-3000)),
      ),
      findsOneWidget,
    );
  });

  testWidgets('a compra gravada no meio da leitura nao aparece como saque', (
    tester,
  ) async {
    final banca = await _aberta(tester);
    final visa = await _novaConta(banca, 'Visa', .cartao);
    await tester.pumpAndSettle();
    await tocar(tester, find.text('Contas').last);
    banca.nucleo.atrasoNaFatura = (_) => const Duration(seconds: 1);
    await tester.tap(find.byKey(const Key('conta_Visa')));
    await tester.pump(const Duration(milliseconds: 500));
    // a outra janela grava depois de as faturas serem lidas e antes de a lista chegar
    await banca.nucleo.salvarLancamento(
      banca.sessao.espaco,
      null,
      DadosDoLancamento(
        conta: visa.id,
        valor: -700,
        data: banca.sessao.hoje,
        descricao: 'cafe',
      ),
    );
    await tester.pumpAndSettle();
    expect(find.text('cafe'), findsOneWidget);
    expect(find.byKey(const Key('transferido_do_cartao')), findsNothing);
  });

  testWidgets('o extrato em outra moeda so entra depois da pergunta', (
    tester,
  ) async {
    final banca = await _aberta(tester);
    await _novaConta(banca, 'Corrente', .corrente);
    await tester.pumpAndSettle();
    banca.arquivos.proximo = arquivoDeMentira(
      contas: const [
        ContaDeMentira(
          numero: '9',
          moeda: 'USD',
          linhas: [
            LinhaDoExtrato(
              data: '2026-12-10',
              valor: -10000,
              descricao: 'HOTEL',
              fitid: 'U1',
            ),
          ],
        ),
      ],
      naoLidas: const [
        NaoLida(onde: 7, motivo: MotivoDaNaoLida.moeda, texto: 'EUR 10.00'),
      ],
    );
    await tocar(tester, find.text('Contas').last);
    await tocar(tester, find.byKey(const Key('importar_extrato')));
    await tocar(tester, find.byKey(const Key('escolher_arquivo')));
    expect(find.textContaining('em USD, não em reais'), findsOneWidget);

    Future<void> escolher() async {
      await tocar(tester, find.byKey(const Key('conta_no_arquivo_0')));
      await tester.tap(find.text('Corrente').last);
      await tester.pumpAndSettle();
      expect(find.text('Este extrato está em USD'), findsOneWidget);
    }

    await escolher();
    await tocar(tester, find.text('Voltar'));
    expect(find.byKey(const Key('importar')), findsNothing);
    await escolher();
    await tocar(tester, find.byKey(const Key('entrar_como_reais')));
    await tocar(tester, find.byKey(const Key('importar')));
    expect(await banca.nucleo.itensNaCaixa(banca.sessao.espaco), 1);
  });

  group('a caixa', () {
    Future<void> importar(
      Banca banca,
      String conta,
      List<LinhaDoExtrato> linhas,
    ) async {
      await banca.nucleo.importarArquivo(
        banca.sessao.espaco,
        arquivoDeMentira(contas: [ContaDeMentira(linhas: linhas)]),
        null,
        [DestinoDaConta(indice: 0, conta: conta, comoReais: false)],
      );
      await banca.sessao.depoisDeGravar();
    }

    testWidgets('o aviso e a linha do extrato do mesmo gasto viram um so', (
      tester,
    ) async {
      final banca = await _aberta(tester);
      final conta = (await _novaConta(banca, 'Corrente', .corrente)).id;
      await importar(banca, conta, const [
        LinhaDoExtrato(
          data: '2026-12-10',
          valor: -1290,
          descricao: 'PADARIA',
          fitid: 'P1',
        ),
      ]);
      await banca.nucleo.guardarFonte(_pacote, conta, 'Banco', ligada: true);
      await banca.nucleo.receberAvisos([
        const AvisoDoAparelho(
          pacote: _pacote,
          chave: 'k1',
          quandoMs: 1797000000000,
          data: '2026-12-11',
          titulo: 'Compra aprovada',
          texto: r'Compra de R$ 12,90 em PADARIA EXEMPLO',
        ),
      ]);
      await banca.sessao.depoisDeGravar();
      await tester.pumpAndSettle();
      final itens = await banca.nucleo.caixa(banca.sessao.espaco);
      final aviso = itens.firstWhere((i) => i.origem == OrigemDoItem.aviso);

      await tocar(tester, find.byKey(const Key('caixa_no_inicio')));
      expect(
        find.textContaining('O mesmo gasto que "PADARIA" do extrato'),
        findsOneWidget,
      );
      expect(find.byKey(Key('novo_${aviso.id}')), findsOneWidget);
      await tocar(tester, find.byKey(Key('juntar_ao_extrato_${aviso.id}')));
      final resta = (await banca.nucleo.caixa(banca.sessao.espaco)).single;
      expect(resta.origem, OrigemDoItem.extrato);
      await banca.nucleo.confirmarItens([resta.id]);
      expect((await _movimentos(banca)).single.valor, -1290);
    });

    testWidgets('a linha mandada de novo com outro valor mostra o de antes', (
      tester,
    ) async {
      final banca = await _aberta(tester);
      final conta = (await _novaConta(banca, 'Corrente', .corrente)).id;
      LinhaDoExtrato hotel(String data, int valor) => LinhaDoExtrato(
        data: data,
        valor: valor,
        descricao: 'HOTEL',
        fitid: 'H',
      );
      await importar(banca, conta, [hotel('2026-12-10', -10000)]);
      final reserva = await banca.nucleo.caixa(banca.sessao.espaco);
      await banca.nucleo.confirmarItens([reserva.single.id]);
      await importar(banca, conta, [hotel('2026-12-13', -10500)]);
      await tester.pumpAndSettle();
      await tocar(tester, find.byKey(const Key('caixa_no_inicio')));
      final item = (await banca.nucleo.caixa(banca.sessao.espaco)).single;
      expect(
        find.textContaining('com este código, de ${dinheiro(-10000)}'),
        findsOneWidget,
      );
      await tocar(tester, find.byKey(Key('novo_${item.id}')));
      expect(await _movimentos(banca), hasLength(2));
    });

    testWidgets('o digitado com a caixa aberta para o lote, que nao duplica', (
      tester,
    ) async {
      final banca = await _aberta(tester);
      final conta = (await _novaConta(banca, 'Corrente', .corrente)).id;
      await importar(banca, conta, const [
        LinhaDoExtrato(
          data: '2026-12-10',
          valor: -5000,
          descricao: 'MERCADO',
          fitid: 'M1',
        ),
        LinhaDoExtrato(
          data: '2026-12-11',
          valor: -700,
          descricao: 'CAFE',
          fitid: 'M2',
        ),
      ]);
      await tester.pumpAndSettle();
      await tocar(tester, find.byKey(const Key('caixa_no_inicio')));
      await tocar(tester, find.byKey(const Key('confirmar_lote')));
      // outra janela lanca o mesmo gasto enquanto a pergunta esta' aberta
      await banca.nucleo.salvarLancamento(
        banca.sessao.espaco,
        null,
        DadosDoLancamento(
          conta: conta,
          valor: -5000,
          data: '2026-12-10',
          descricao: 'mercado',
        ),
      );
      await tocar(tester, find.byKey(const Key('confirmar_lote_sim')));
      expect(find.text(textoDoErro('importar.tem_duvida')), findsOneWidget);
      expect(await _movimentos(banca), hasLength(1));
      expect(find.textContaining('Já lançado? "mercado"'), findsOneWidget);
    });
  });
}
