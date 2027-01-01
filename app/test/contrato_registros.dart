// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

part of 'contrato.dart';

/// Troca o tipo da conta, sem os dias do cartao quando deixa de ser um.
Future<void> _trocarDeTipo(Cena c, String conta, TipoDeConta tipo) async {
  final antes = (await c.n.contas(c.espaco)).firstWhere((x) => x.id == conta);
  final cartao = tipo == TipoDeConta.cartao;
  await c.n.salvarConta(
    c.espaco,
    antes,
    c.dadosDaConta(
      antes.dados.nome,
      tipo: tipo,
      fecha: cartao ? 10 : null,
      vence: cartao ? 20 : null,
    ),
  );
}

final casosDosRegistros = <Caso>[
  // ------------------------------------------------------------ contas e categorias
  Caso('conta sem nome', 'registro.incompleto', (c) => c.conta('  ')),
  Caso(
    'conta com nome longo demais',
    'texto.invalido',
    (c) => c.conta('a' * 300),
  ),
  Caso(
    'conta corrente com dia de fechamento',
    'cartao.ciclo',
    (c) => c.n.salvarConta(
      c.espaco,
      null,
      c.dadosDaConta('Corrente', fecha: 10, vence: 20),
    ),
  ),
  Caso(
    'cartao so com o fechamento',
    'cartao.ciclo',
    (c) => c.n.salvarConta(
      c.espaco,
      null,
      c.dadosDaConta('Visa', tipo: .cartao, fecha: 10),
    ),
  ),
  Caso(
    'cartao que fecha e vence no mesmo dia',
    'cartao.ciclo',
    (c) => c.n.salvarConta(
      c.espaco,
      null,
      c.dadosDaConta('Visa', tipo: .cartao, fecha: 10, vence: 10),
    ),
  ),
  Caso('cartao com a conta de pagamento inexistente', 'registro.referencia', (
    c,
  ) {
    final dados = c.dadosDaConta('Visa', tipo: .cartao, pagamento: ninguem);
    return c.n.salvarConta(c.espaco, null, dados);
  }),
  Caso(
    'conta em espaco inexistente',
    'registro.referencia',
    (c) => c.n.salvarConta(ninguem, null, c.dadosDaConta('Corrente')),
  ),
  Caso('alterar conta excluida', 'registro.nao_encontrado', (c) async {
    final conta = await c.n.salvarConta(
      c.espaco,
      null,
      c.dadosDaConta('Corrente'),
    );
    await c.n.excluir(.conta, conta.id);
    await c.n.salvarConta(c.espaco, conta, c.dadosDaConta('Outra'));
  }),
  Caso('categoria sem nome', 'registro.incompleto', (c) => c.categoria(' ')),
  Caso('categoria com mae inexistente', 'registro.referencia', (c) {
    return c.categoria('Feira', pai: ninguem);
  }),
  Caso('categoria neta', 'categoria.nivel', (c) async {
    final mae = await c.categoria('Mercado');
    final filha = await c.categoria('Feira', pai: mae.id);
    await c.categoria('Fruta', pai: filha.id);
  }),
  Caso('categoria de outra natureza que a mae', 'categoria.natureza', (
    c,
  ) async {
    final mae = await c.categoria('Mercado');
    await c.categoria('Bonus', natureza: .receita, pai: mae.id);
  }),
  Caso('categoria com lancamento muda de natureza', 'ok', (c) async {
    final categoria = await c.categoria('Mercado');
    await c.lancar(await c.conta(), categoria: categoria.id);
    await c.categoria('Mercado', natureza: .receita, antes: categoria);
  }),
  Caso('categoria mae muda de natureza', 'categoria.natureza', (c) async {
    final mae = await c.categoria('Mercado');
    await c.categoria('Feira', pai: mae.id);
    await c.categoria('Mercado', natureza: .receita, antes: mae);
  }),
  Caso('categoria com filha ganha mae', 'categoria.nivel', (c) async {
    final mae = await c.categoria('Mercado');
    await c.categoria('Feira', pai: mae.id);
    final outra = await c.categoria('Casa');
    await c.categoria('Mercado', pai: outra.id, antes: mae);
  }),

  // ------------------------------------------------------------ lancamento e transferencia
  Caso('lancamento de valor zero', 'lancamento.valor_zero', (c) async {
    await c.lancar(await c.conta(), valor: 0);
  }),
  Caso('lancamento acima do limite', 'valor.fora_do_limite', (c) async {
    await c.lancar(await c.conta(), valor: 9000000000000000);
  }),
  Caso(
    'lancamento em conta inexistente',
    'registro.referencia',
    (c) => c.lancar(ninguem),
  ),
  Caso('lancamento em conta de outro espaco', 'registro.referencia', (c) async {
    final outro = await c.outroEspaco();
    await c.lancar(await outro.conta());
  }),
  Caso('lancamento em conta excluida', 'registro.referencia', (c) async {
    final conta = await c.conta();
    await c.n.excluir(.conta, conta);
    await c.lancar(conta);
  }),
  Caso('lancamento com categoria excluida', 'registro.referencia', (c) async {
    final categoria = (await c.categoria('Mercado')).id;
    await c.n.excluir(.categoria, categoria);
    await c.lancar(await c.conta(), categoria: categoria);
  }),
  Caso('lancamento com categoria inexistente', 'registro.referencia', (
    c,
  ) async {
    await c.lancar(await c.conta(), categoria: ninguem);
  }),
  Caso('lancamento com data impossivel', 'data.invalida', (c) async {
    await c.lancar(await c.conta(), data: '2026-02-30');
  }),
  Caso('lancamento sem descricao', 'descricao ""', (c) async {
    final feito = await c.lancar(await c.conta(), descricao: '  ');
    return 'descricao "${feito.descricao}"';
  }),
  Caso(
    'lancamento com espacos em volta da descricao',
    'descricao "Pao  doce"',
    (c) async {
      final feito = await c.lancar(await c.conta(), descricao: '  Pao  doce ');
      return 'descricao "${feito.descricao}"';
    },
  ),
  Caso('lancamento com descricao longa demais', 'texto.invalido', (c) async {
    await c.lancar(await c.conta(), descricao: 'a' * 500);
  }),
  Caso('alterar lancamento excluido', 'registro.nao_encontrado', (c) async {
    final conta = await c.conta();
    final feito = await c.lancar(conta);
    await c.n.excluir(.lancamento, feito.id);
    await c.lancar(conta, valor: -2000, antes: feito);
  }),
  Caso('alterar o que a outra janela ja mudou', 'registro.mudou', (c) async {
    final conta = await c.conta();
    final feito = await c.lancar(conta);
    await c.lancar(conta, valor: -2000, antes: feito);
    await c.lancar(conta, valor: -3000, antes: feito);
  }),
  Caso('alterar outro campo que o da outra janela', '-2000 Pao', (c) async {
    final conta = await c.conta();
    final feito = await c.lancar(conta);
    await c.lancar(conta, valor: -2000, antes: feito);
    final fim = await c.lancar(conta, descricao: 'Pao', antes: feito);
    return '${fim.valor} ${fim.descricao}';
  }),
  Caso('alterar a descricao da parcela mantem a compra', 'true 1/3 2026-12', (
    c,
  ) async {
    final cartao = await c.cartao();
    final feitas = await c.n.parcelar(
      c.espaco,
      DadosDoLancamento(
        conta: cartao,
        valor: -3000,
        data: '2026-12-05',
        descricao: 'TV',
      ),
      3,
    );
    final feita = await c.lancar(
      cartao,
      descricao: 'TV nova',
      antes: feitas.first,
    );
    return '${feita.grupo == feitas.first.grupo} ${feita.parcela}/${feita.parcelas} ${feita.fatura}';
  }),
  Caso('transferencia para a mesma conta', 'transferencia.mesma_conta', (
    c,
  ) async {
    final conta = await c.conta();
    await c.transferir(conta, conta);
  }),
  Caso('transferencia de valor zero', 'transferencia.valor', (c) async {
    await c.transferir(await c.conta('A'), await c.conta('B'), valor: 0);
  }),
  Caso('transferencia de valor negativo', 'transferencia.valor', (c) async {
    await c.transferir(await c.conta('A'), await c.conta('B'), valor: -100);
  }),
  Caso('transferencia para conta inexistente', 'registro.referencia', (
    c,
  ) async {
    await c.transferir(await c.conta(), ninguem);
  }),
  Caso('os limites das telas sao os do nucleo', 'ok ok ok ok', (c) async {
    Future<String> noLimite(int maximo, Future<Object> Function(int) f) async {
      await f(maximo);
      try {
        await f(maximo + 1);
        return 'aceitou ${maximo + 1}';
      } on Falha {
        return 'ok';
      }
    }

    final conta = await c.conta();
    final compra = await _compra(c);
    return [
      await noLimite(nomeMaximo, (n) => c.conta('a' * n)),
      await noLimite(nomeMaximo, (n) => c.categoria('b' * n)),
      await noLimite(
        descricaoMaxima,
        (n) => c.lancar(conta, descricao: 'c' * n),
      ),
      await noLimite(parcelasMaximas, (n) => c.n.parcelar(c.espaco, compra, n)),
    ].join(' ');
  }),
  Caso(
    'no mes curto a fatura fecha na vespera do vencimento',
    '2026-02-27 2026-02-28 2026-03-30 2026-03-31',
    (c) async {
      final visa = await c.n.salvarConta(
        c.espaco,
        null,
        c.dadosDaConta('Visa', tipo: .cartao, fecha: 30, vence: 31),
      );
      await c.lancar(visa.id, data: '2026-02-26');
      await c.lancar(visa.id, data: '2026-02-27');
      final faturas = (await c.n.cartao(visa.id, '2026-02-27')).faturas;
      return [
        for (final mes in ['2026-02', '2026-03'])
          for (final f in faturas.where((f) => f.mes == mes && f.valor == 1000))
            '${f.fechamento} ${f.vencimento}',
      ].join(' ');
    },
  ),
  Caso(
    'a que vence no mes seguinte fecha no ultimo dia do mes curto',
    '2026-05 2026-04-30 2026-05-30',
    (c) async {
      final visa = await c.n.salvarConta(
        c.espaco,
        null,
        c.dadosDaConta('Visa', tipo: .cartao, fecha: 31, vence: 30),
      );
      await c.lancar(visa.id, data: '2026-04-29');
      return [
        for (final f in (await c.n.cartao(visa.id, '2026-04-29')).faturas)
          if (f.valor == 1000) '${f.mes} ${f.fechamento} ${f.vencimento}',
      ].join(' ');
    },
  ),
  Caso('parcelar em uma vez', 'lancamento.parcela', (c) async {
    await c.n.parcelar(c.espaco, await _compra(c), 1);
  }),
  Caso('parcelar em mais vezes que centavos', 'lancamento.parcela', (c) async {
    await c.n.parcelar(c.espaco, await _compra(c, valor: -2), 3);
  }),
  Caso('parcelar em conta inexistente', 'registro.referencia', (c) async {
    final compra = DadosDoLancamento(
      conta: ninguem,
      valor: -3000,
      data: '2026-12-05',
      descricao: 'TV',
    );
    await c.n.parcelar(c.espaco, compra, 3);
  }),

  // ------------------------------------------------------------ excluir e restaurar
  for (final tipo in TipoDeRegistro.values) ...[
    Caso('excluir ${tipo.name} que nao existe', 'registro.nao_encontrado', (c) {
      return c.n.excluir(tipo, ninguem);
    }),
    Caso('restaurar ${tipo.name} que nao existe', 'registro.nao_encontrado', (
      c,
    ) {
      return c.n.restaurar(tipo, ninguem);
    }),
  ],
  Caso('excluir duas vezes', 'registro.nao_encontrado', (c) async {
    final feito = await c.lancar(await c.conta());
    await c.n.excluir(.lancamento, feito.id);
    await c.n.excluir(.lancamento, feito.id);
  }),
  Caso('restaurar o que nao foi excluido', 'ok', (c) async {
    final feito = await c.lancar(await c.conta());
    await c.n.restaurar(.lancamento, feito.id);
  }),
  Caso('excluir com o tipo errado', 'registro.nao_encontrado', (c) async {
    final feito = await c.lancar(await c.conta());
    await c.n.excluir(.transferencia, feito.id);
  }),
  Caso('excluir conta com lancamento', 'registro.em_uso', (c) async {
    final conta = await c.conta();
    await c.lancar(conta);
    await c.n.excluir(.conta, conta);
  }),
  Caso('excluir conta com transferencia', 'registro.em_uso', (c) async {
    final destino = await c.conta('B');
    await c.transferir(await c.conta('A'), destino);
    await c.n.excluir(.conta, destino);
  }),
  Caso('excluir conta com conta fixa', 'registro.em_uso', (c) async {
    final conta = await c.conta();
    await c.fixa(conta);
    await c.n.excluir(.conta, conta);
  }),
  Caso('excluir conta com meta', 'registro.em_uso', (c) async {
    final conta = await c.conta();
    await c.meta(conta);
    await c.n.excluir(.conta, conta);
  }),
  Caso('excluir conta que paga o cartao', 'registro.em_uso', (c) async {
    final conta = await c.conta();
    await c.n.salvarConta(
      c.espaco,
      null,
      c.dadosDaConta('Visa', tipo: .cartao, pagamento: conta),
    );
    await c.n.excluir(.conta, conta);
  }),
  Caso('excluir conta com item na caixa', 'registro.em_uso', (c) async {
    final conta = await c.conta();
    await c.extrato(conta, [linha()]);
    await c.n.excluir(.conta, conta);
  }),
  Caso('excluir categoria com lancamento', 'registro.em_uso', (c) async {
    final categoria = (await c.categoria('Mercado')).id;
    await c.lancar(await c.conta(), categoria: categoria);
    await c.n.excluir(.categoria, categoria);
  }),
  Caso('excluir categoria com filha', 'registro.em_uso', (c) async {
    final mae = (await c.categoria('Mercado')).id;
    await c.categoria('Feira', pai: mae);
    await c.n.excluir(.categoria, mae);
  }),
  Caso('excluir categoria com conta fixa', 'registro.em_uso', (c) async {
    final categoria = (await c.categoria('Casa')).id;
    await c.fixa(await c.conta(), categoria: categoria);
    await c.n.excluir(.categoria, categoria);
  }),
  Caso('excluir categoria com teto', 'tetos 1', (c) async {
    final categoria = (await c.categoria('Casa')).id;
    await c.n.definirTeto(c.espaco, categoria, 1000, '2026-12');
    await c.n.excluir(.categoria, categoria);
    return 'tetos ${(await c.n.tetos(c.espaco)).length}';
  }),
  Caso('excluir categoria com regra', 'regras 1', (c) async {
    final categoria = (await c.categoria('Casa')).id;
    await c.n.salvarRegra(c.espaco, null, 'padaria', categoria);
    await c.n.excluir(.categoria, categoria);
    return 'regras ${(await c.n.regras(c.espaco)).length}';
  }),
  Caso('excluir conta fixa com ocorrencia lancada', 'ok', (c) async {
    final fixa = await c.fixa(await c.conta());
    await c.n.confirmar(fixa.id, '2026-11', const AjusteDaPrevista());
    await c.n.excluir(.contaFixa, fixa.id);
  }),
  Caso('restaurar lancamento de conta excluida', 'registro.referencia', (
    c,
  ) async {
    final conta = await c.conta();
    final feito = await c.lancar(conta);
    await c.n.excluir(.lancamento, feito.id);
    await c.n.excluir(.conta, conta);
    await c.n.restaurar(.lancamento, feito.id);
  }),
  Caso('restaurar categoria de mae excluida', 'registro.referencia', (c) async {
    final mae = (await c.categoria('Mercado')).id;
    final filha = (await c.categoria('Feira', pai: mae)).id;
    await c.n.excluir(.categoria, filha);
    await c.n.excluir(.categoria, mae);
    await c.n.restaurar(.categoria, filha);
  }),
  Caso('restaurar meta de conta que ganhou outra', 'registro.em_uso', (
    c,
  ) async {
    final conta = await c.conta();
    final meta = await c.meta(conta);
    await c.n.excluir(.meta, meta.id);
    await c.meta(conta, nome: 'Carro');
    await c.n.restaurar(.meta, meta.id);
  }),
  Caso(
    'restaurar a ocorrencia que ja foi lancada de novo',
    'recorrencia.ja_resolvida',
    (c) async {
      final fixa = await c.fixa(await c.conta());
      const ajuste = AjusteDaPrevista();
      final feita = await c.n.confirmar(fixa.id, '2026-11', ajuste);
      await c.n.excluir(.lancamento, feita.id);
      await c.n.confirmar(fixa.id, '2026-11', ajuste);
      await c.n.restaurar(.lancamento, feita.id);
    },
  ),
  Caso(
    'restaurar o pulo da ocorrencia ja lancada',
    'recorrencia.ja_resolvida',
    (c) async {
      final fixa = await c.fixa(await c.conta());
      final pulo = await c.n.pular(fixa.id, '2026-11');
      await c.n.excluir(.pulo, pulo);
      await c.n.confirmar(fixa.id, '2026-11', const AjusteDaPrevista());
      await c.n.restaurar(.pulo, pulo);
    },
  ),
  Caso('excluir compra que nao existe', 'registro.nao_encontrado', (c) {
    return c.n.excluirCompra(ninguem);
  }),
  Caso('restaurar compra de conta excluida', 'registro.referencia', (c) async {
    final compra = await _compra(c);
    final feitas = await c.n.parcelar(c.espaco, compra, 2);
    final ids = await c.n.excluirCompra(feitas.first.grupo!);
    await c.n.excluir(.conta, compra.conta);
    await c.n.restaurarCompra(ids);
  }),
  Caso('restaurar compra que nao existe', 'registro.nao_encontrado', (c) {
    return c.n.restaurarCompra([ninguem]);
  }),

  // ------------------------------------------------------------ contas fixas, tetos e metas
  Caso('conta fixa de valor zero', 'lancamento.valor_zero', (c) async {
    await c.fixa(await c.conta(), valor: 0);
  }),
  Caso(
    'conta fixa em conta inexistente',
    'registro.referencia',
    (c) => c.fixa(ninguem),
  ),
  Caso('conta fixa com o fim antes do comeco', 'recorrencia.regra', (c) async {
    await c.fixa(await c.conta(), fim: '2026-10-01');
  }),
  Caso('conta fixa com intervalo zero', 'recorrencia.regra', (c) async {
    await c.fixa(await c.conta(), intervalo: 0);
  }),
  Caso('conta fixa com dia impossivel', 'recorrencia.regra', (c) async {
    await c.fixa(await c.conta(), dia: 32);
  }),
  Caso('conta fixa semanal com dia do mes', 'ok', (c) async {
    await c.fixa(await c.conta(), frequencia: .semanal);
  }),
  Caso('conta fixa sem descricao', 'ok', (c) async {
    await c.fixa(await c.conta(), descricao: ' ');
  }),
  Caso('lancar a mesma ocorrencia duas vezes', 'recorrencia.ja_resolvida', (
    c,
  ) async {
    final fixa = await c.fixa(await c.conta());
    await c.n.confirmar(fixa.id, '2026-11', const AjusteDaPrevista());
    await c.n.confirmar(fixa.id, '2026-11', const AjusteDaPrevista());
  }),
  Caso('pular a ocorrencia lancada', 'recorrencia.ja_resolvida', (c) async {
    final fixa = await c.fixa(await c.conta());
    await c.n.confirmar(fixa.id, '2026-11', const AjusteDaPrevista());
    await c.n.pular(fixa.id, '2026-11');
  }),
  Caso('lancar ocorrencia que a regra nao tem', 'recorrencia.competencia', (
    c,
  ) async {
    final fixa = await c.fixa(await c.conta());
    await c.n.confirmar(fixa.id, '2026-10', const AjusteDaPrevista());
  }),
  Caso('lancar de conta fixa que nao existe', 'registro.nao_encontrado', (c) {
    return c.n.confirmar(ninguem, '2026-11', const AjusteDaPrevista());
  }),
  Caso('lancar a ocorrencia com valor zero', 'lancamento.valor_zero', (
    c,
  ) async {
    final fixa = await c.fixa(await c.conta());
    await c.n.confirmar(fixa.id, '2026-11', const AjusteDaPrevista(valor: 0));
  }),
  Caso('lancar a ocorrencia em conta inexistente', 'registro.referencia', (
    c,
  ) async {
    final fixa = await c.fixa(await c.conta());
    const ajuste = AjusteDaPrevista(conta: ninguem);
    await c.n.confirmar(fixa.id, '2026-11', ajuste);
  }),
  Caso('teto de valor zero', 'teto.valor', (c) {
    return c.n.definirTeto(c.espaco, null, 0, '2026-12');
  }),
  Caso('teto com mes impossivel', 'data.invalida', (c) {
    return c.n.definirTeto(c.espaco, null, 1000, '2026-13');
  }),
  Caso('teto de categoria inexistente', 'registro.referencia', (c) {
    return c.n.definirTeto(c.espaco, ninguem, 1000, '2026-12');
  }),
  Caso('teto de categoria de receita', 'categoria.natureza', (c) async {
    final salario = await c.categoria('Salario', natureza: .receita);
    await c.n.definirTeto(c.espaco, salario.id, 1000, '2026-12');
  }),
  Caso('teto de categoria filha', 'categoria.nivel', (c) async {
    final mae = await c.categoria('Mercado');
    final filha = await c.categoria('Feira', pai: mae.id);
    await c.n.definirTeto(c.espaco, filha.id, 1000, '2026-12');
  }),
  Caso('meta sem nome', 'registro.incompleto', (c) async {
    await c.meta(await c.conta(), nome: ' ');
  }),
  Caso('meta de alvo zero', 'meta.campos', (c) async {
    await c.meta(await c.conta(), alvo: 0);
  }),
  Caso('meta com o prazo antes do comeco', 'meta.campos', (c) async {
    await c.meta(await c.conta(), prazo: '2026-11');
  }),
  Caso(
    'meta em cartao',
    'registro.referencia',
    (c) async => c.meta(await c.cartao()),
  ),
  Caso(
    'meta em conta inexistente',
    'registro.referencia',
    (c) => c.meta(ninguem),
  ),
  Caso('duas metas na mesma conta', 'registro.em_uso', (c) async {
    final conta = await c.conta();
    await c.meta(conta);
    await c.meta(conta, nome: 'Carro');
  }),
  Caso('regra de uma letra', 'texto.invalido', (c) async {
    final categoria = await c.categoria('Mercado');
    await c.n.salvarRegra(c.espaco, null, 'a', categoria.id);
  }),
  Caso('regra de categoria inexistente', 'registro.referencia', (c) {
    return c.n.salvarRegra(c.espaco, null, 'padaria', ninguem);
  }),
  Caso('duas regras com o mesmo texto', 'regras 2', (c) async {
    final categoria = (await c.categoria('Mercado')).id;
    await c.n.salvarRegra(c.espaco, null, 'padaria', categoria);
    await c.n.salvarRegra(c.espaco, null, 'Padaria', categoria);
    return 'regras ${(await c.n.regras(c.espaco)).length}';
  }),
  Caso('cartao sem os dias nao tem fatura', 'cartao.fatura', (c) async {
    final visa = await c.n.salvarConta(
      c.espaco,
      null,
      c.dadosDaConta('Visa', tipo: .cartao),
    );
    await c.n.cartao(visa.id, '2026-12-05');
  }),

  // ------------------------------------------------------------ a caixa: extrato e avisos
  Caso('confirmar duas vezes o mesmo item', 'registro.nao_encontrado', (
    c,
  ) async {
    final item = (await c.extrato(await c.conta(), [linha()])).single.id;
    await c.n.confirmarItem(item, const AjusteDoItem());
    await c.n.confirmarItem(item, const AjusteDoItem());
  }),
  Caso('confirmar item com valor zero', 'lancamento.valor_zero', (c) async {
    final item = (await c.extrato(await c.conta(), [linha()])).single.id;
    await c.n.confirmarItem(item, const AjusteDoItem(valor: 0));
  }),
  Caso('confirmar item com categoria inexistente', 'registro.referencia', (
    c,
  ) async {
    final item = (await c.extrato(await c.conta(), [linha()])).single.id;
    await c.n.confirmarItem(item, const AjusteDoItem(categoria: ninguem));
  }),
  Caso('confirmar item que nao existe', 'registro.nao_encontrado', (c) {
    return c.n.confirmarItem(ninguem, const AjusteDoItem());
  }),
  Caso(
    'confirmar o lote com o mesmo item duas vezes',
    'registro.nao_encontrado',
    (c) async {
      final item = (await c.extrato(await c.conta(), [linha()])).single.id;
      await c.n.confirmarItens([item, item]);
    },
  ),
  Caso('confirmar o lote com duvida', 'importar.tem_duvida', (c) async {
    final conta = await c.conta();
    await c.lancar(conta);
    final item = (await c.extrato(conta, [linha()])).single.id;
    await c.n.confirmarItens([item]);
  }),
  Caso('descartar duas vezes', 'registro.nao_encontrado', (c) async {
    final item = (await c.extrato(await c.conta(), [linha()])).single.id;
    await c.n.descartarItem(item);
    await c.n.descartarItem(item);
  }),
  Caso('desfazer o descarte', 'na caixa 1', (c) async {
    final conta = await c.conta();
    final item = (await c.extrato(conta, [linha()])).single.id;
    await c.n.descartarItem(item);
    await c.n.desfazerDescarte(item);
    return 'na caixa ${(await c.daCaixa(conta)).length}';
  }),
  Caso('desfazer o descarte com a conta excluida', 'registro.referencia', (
    c,
  ) async {
    final conta = await c.conta();
    final item = (await c.extrato(conta, [linha()])).single.id;
    await c.n.descartarItem(item);
    await c.n.excluir(.conta, conta);
    await c.n.desfazerDescarte(item);
  }),
  Caso('a conta que guarda meta nao vira cartao', 'conta.tipo', (c) async {
    final conta = await c.conta();
    await c.meta(conta);
    await _trocarDeTipo(c, conta, .cartao);
  }),
  Caso('a conta que paga um cartao nao vira cartao', 'conta.tipo', (c) async {
    final conta = await c.conta();
    await c.n.salvarConta(
      c.espaco,
      null,
      c.dadosDaConta(
        'Visa',
        tipo: .cartao,
        fecha: 10,
        vence: 20,
        pagamento: conta,
      ),
    );
    await _trocarDeTipo(c, conta, .cartao);
  }),
  Caso('a compra do cartao que virou corrente se edita', 'null', (c) async {
    final cartao = await c.cartao();
    final compra = await c.lancar(cartao);
    await _trocarDeTipo(c, cartao, .corrente);
    final editada = await c.lancar(cartao, descricao: 'Feira', antes: compra);
    return '${editada.fatura}';
  }),
  Caso('desfazer o descarte de item pendente', 'registro.nao_encontrado', (
    c,
  ) async {
    final item = (await c.extrato(await c.conta(), [linha()])).single.id;
    await c.n.desfazerDescarte(item);
  }),
  Caso('desfazer o descarte de item confirmado', 'registro.nao_encontrado', (
    c,
  ) async {
    final item = (await c.extrato(await c.conta(), [linha()])).single.id;
    await c.n.confirmarItem(item, const AjusteDoItem());
    await c.n.desfazerDescarte(item);
  }),
  Caso('importar em conta de outro espaco', 'registro.referencia', (c) async {
    final outro = await c.outroEspaco();
    await c.extrato(await outro.conta(), [linha()]);
  }),
  Caso('importar de novo o mesmo arquivo', 'na caixa 1', (c) async {
    final conta = await c.conta();
    await c.extrato(conta, [linha()]);
    return 'na caixa ${(await c.extrato(conta, [linha()])).length}';
  }),
  Caso('importar de novo o item descartado', 'na caixa 0', (c) async {
    final conta = await c.conta();
    await c.n.descartarItem((await c.extrato(conta, [linha()])).single.id);
    return 'na caixa ${(await c.extrato(conta, [linha()])).length}';
  }),
  Caso('importar de novo o lancamento excluido', 'na caixa 0', (c) async {
    final conta = await c.conta();
    final item = (await c.extrato(conta, [linha()])).single.id;
    final feito = await c.n.confirmarItem(item, const AjusteDoItem());
    await c.n.excluir(.lancamento, feito.id);
    return 'na caixa ${(await c.extrato(conta, [linha()])).length}';
  }),
  Caso('casar com lancamento de outro valor', 'importar.nao_casa', (c) async {
    final conta = await c.conta();
    final feito = await c.lancar(conta, valor: -2000);
    final item = (await c.extrato(conta, [linha()])).single.id;
    await c.n.casarItem(item, feito.id);
  }),
  Caso('casar com lancamento de outra conta', 'importar.nao_casa', (c) async {
    final feito = await c.lancar(await c.conta('A'));
    final item = (await c.extrato(await c.conta('B'), [linha()])).single.id;
    await c.n.casarItem(item, feito.id);
  }),
  Caso('casar com lancamento excluido', 'importar.nao_casa', (c) async {
    final conta = await c.conta();
    final feito = await c.lancar(conta);
    final item = (await c.extrato(conta, [linha()])).single.id;
    await c.n.excluir(.lancamento, feito.id);
    await c.n.casarItem(item, feito.id);
  }),
  Caso('casar com lancamento de muito tempo antes', 'ok', (c) async {
    final conta = await c.conta();
    final feito = await c.lancar(conta, data: '2026-10-01');
    final item = (await c.extrato(conta, [linha()])).single.id;
    await c.n.casarItem(item, feito.id);
  }),
  Caso('casar com lancamento que nao existe', 'registro.nao_encontrado', (
    c,
  ) async {
    final item = (await c.extrato(await c.conta(), [linha()])).single.id;
    await c.n.casarItem(item, ninguem);
  }),
  Caso('duas linhas casam com o mesmo lancamento', 'importar.nao_casa', (
    c,
  ) async {
    final conta = await c.conta();
    final feito = await c.lancar(conta);
    final itens = await c.extrato(conta, [linha(), linha(fitid: 'F2')]);
    await c.n.casarItem(itens[0].id, feito.id);
    await c.n.casarItem(itens[1].id, feito.id);
  }),
  Caso('dois avisos casam com o mesmo lancamento', 'importar.nao_casa', (
    c,
  ) async {
    final conta = await c.conta();
    final feito = await c.lancar(conta);
    await c.aviso(conta);
    final itens = await c.aviso(conta, chave: 'k2');
    await c.n.casarItem(itens[0].id, feito.id);
    await c.n.casarItem(itens[1].id, feito.id);
  }),
  Caso('aviso e extrato casam com o mesmo lancamento', 'ok', (c) async {
    final conta = await c.conta();
    final feito = await c.lancar(conta);
    await c.n.casarItem((await c.aviso(conta)).single.id, feito.id);
    final item = (await c.extrato(conta, [linha()])).single.id;
    await c.n.casarItem(item, feito.id);
  }),
  Caso('o extrato toma o lugar do aviso pendente', 'extrato', (c) async {
    final conta = await c.conta();
    await c.aviso(conta);
    final itens = await c.extrato(conta, [linha()]);
    return [for (final i in itens) i.origem.name].join(',');
  }),
  Caso('o aviso depois do extrato pergunta', 'no extrato 1', (c) async {
    final conta = await c.conta();
    await c.extrato(conta, [linha()]);
    final aviso = (await c.aviso(conta)).firstWhere((i) => i.origem == .aviso);
    return 'no extrato ${aviso.noExtrato.length}';
  }),
  Caso('juntar o aviso a linha de outro valor', 'importar.nao_casa', (c) async {
    final conta = await c.conta();
    final doExtrato = (await c.extrato(conta, [linha(valor: -2000)])).single;
    final aviso = (await c.aviso(conta)).firstWhere((i) => i.origem == .aviso);
    await c.n.juntarAoExtrato(aviso.id, doExtrato.id);
  }),
  Caso('juntar a linha do extrato ao aviso', 'importar.nao_casa', (c) async {
    final conta = await c.conta();
    final doExtrato = (await c.extrato(conta, [linha()])).single;
    final aviso = (await c.aviso(conta)).firstWhere((i) => i.origem == .aviso);
    await c.n.juntarAoExtrato(doExtrato.id, aviso.id);
  }),
  Caso('juntar o mesmo aviso duas vezes', 'registro.nao_encontrado', (c) async {
    final conta = await c.conta();
    final doExtrato = (await c.extrato(conta, [linha()])).single;
    final aviso = (await c.aviso(conta)).firstWhere((i) => i.origem == .aviso);
    await c.n.juntarAoExtrato(aviso.id, doExtrato.id);
    await c.n.juntarAoExtrato(aviso.id, doExtrato.id);
  }),
  Caso('juntar o aviso a linha de muito tempo antes', 'ok', (c) async {
    final conta = await c.conta();
    final antiga = linha(data: '2026-10-01');
    final doExtrato = (await c.extrato(conta, [antiga])).single;
    final aviso = (await c.aviso(conta)).firstWhere((i) => i.origem == .aviso);
    await c.n.juntarAoExtrato(aviso.id, doExtrato.id);
  }),
  Caso('dois avisos juntos a mesma linha', 'ok', (c) async {
    final conta = await c.conta();
    final doExtrato = (await c.extrato(conta, [linha()])).single;
    await c.aviso(conta);
    final avisos = (await c.aviso(
      conta,
      chave: 'k2',
    )).where((i) => i.origem == .aviso);
    for (final aviso in avisos) {
      await c.n.juntarAoExtrato(aviso.id, doExtrato.id);
    }
  }),
  Caso('transferir o item para a propria conta', 'transferencia.mesma_conta', (
    c,
  ) async {
    final conta = await c.conta();
    final item = (await c.extrato(conta, [linha()])).single.id;
    await c.n.transferirItem(item, conta);
  }),
  Caso('transferir o item para conta de outro espaco', 'registro.referencia', (
    c,
  ) async {
    final outro = await c.outroEspaco();
    final item = (await c.extrato(await c.conta(), [linha()])).single.id;
    await c.n.transferirItem(item, await outro.conta());
  }),
  Caso('casar com transferencia do lado errado', 'importar.nao_casa', (
    c,
  ) async {
    final conta = await c.conta('A');
    final feita = await c.transferir(await c.conta('B'), conta);
    final item = (await c.extrato(conta, [linha()])).single.id;
    await c.n.casarTransferencia(item, feita.id);
  }),
  Caso('duas linhas casam com a mesma transferencia', 'importar.nao_casa', (
    c,
  ) async {
    final conta = await c.conta('A');
    final feita = await c.transferir(conta, await c.conta('B'));
    final itens = await c.extrato(conta, [linha(), linha(fitid: 'F2')]);
    await c.n.casarTransferencia(itens[0].id, feita.id);
    await c.n.casarTransferencia(itens[1].id, feita.id);
  }),
  Caso('parear linhas da mesma conta', 'importar.nao_casa', (c) async {
    final itens = await c.extrato(await c.conta(), [
      linha(),
      linha(valor: 1000, fitid: 'F2'),
    ]);
    await c.n.parearItens(itens[0].id, itens[1].id);
  }),
  Caso('parear linhas de valores diferentes', 'importar.nao_casa', (c) async {
    final a = (await c.extrato(await c.conta('A'), [linha()])).single;
    final daOutra = [linha(valor: 2000, fitid: 'F2')];
    final b = (await c.extrato(await c.conta('B'), daOutra)).single;
    await c.n.parearItens(a.id, b.id);
  }),
  Caso('fonte com pacote fora da forma', 'ok', (c) async {
    final conta = await c.conta();
    await c.n.guardarFonte('banco', conta, 'Banco', ligada: true);
  }),
  Caso('fonte em conta excluida', 'registro.referencia', (c) async {
    final conta = await c.conta();
    await c.n.excluir(.conta, conta);
    await c.n.guardarFonte(pacote, conta, 'Banco', ligada: true);
  }),
  Caso('nota de lancamento excluido', 'registro.referencia', (c) async {
    final feito = await c.lancar(await c.conta());
    await c.n.excluir(.lancamento, feito.id);
    await c.n.lembrarNota(c.espaco, '3' * 44, '1' * 14, feito.id);
  }),
  Caso('nota de lancamento de outro espaco', 'registro.referencia', (c) async {
    final outro = await c.outroEspaco();
    final feito = await outro.lancar(await outro.conta());
    await c.n.lembrarNota(c.espaco, '4' * 44, '1' * 14, feito.id);
  }),
  // ------------------------------------------------------------ duas janelas e dois espacos
  Caso('a conta mudada nas duas janelas', 'registro.mudou', (c) async {
    final conta = await c.n.salvarConta(c.espaco, null, c.dadosDaConta('A'));
    await c.n.salvarConta(c.espaco, conta, c.dadosDaConta('B'));
    await c.n.salvarConta(c.espaco, conta, c.dadosDaConta('C'));
  }),
  Caso('a categoria mudada nas duas janelas', 'registro.mudou', (c) async {
    final categoria = await c.categoria('A');
    await c.categoria('B', antes: categoria);
    await c.categoria('C', antes: categoria);
  }),
  Caso('a regra mudada nas duas janelas', 'registro.mudou', (c) async {
    final categoria = (await c.categoria('Mercado')).id;
    final regra = await c.n.salvarRegra(c.espaco, null, 'pao', categoria);
    await c.n.salvarRegra(c.espaco, regra, 'padaria', categoria);
    await c.n.salvarRegra(c.espaco, regra, 'feira', categoria);
  }),
  Caso('salvar sem mudar nada', '-2000', (c) async {
    final conta = await c.conta();
    final feito = await c.lancar(conta);
    await c.lancar(conta, valor: -2000, antes: feito);
    return '${(await c.lancar(conta, antes: feito)).valor}';
  }),
  Caso('mudar a data do gasto no cartao muda a fatura', '2026-12 2027-01', (
    c,
  ) async {
    final cartao = await c.cartao();
    final feito = await c.lancar(cartao);
    final outro = await c.lancar(cartao, data: '2026-12-15', antes: feito);
    return '${feito.fatura} ${outro.fatura}';
  }),
  Caso('tirar o gasto do cartao tira a fatura', 'null', (c) async {
    final feito = await c.lancar(await c.cartao());
    return '${(await c.lancar(await c.conta(), antes: feito)).fatura}';
  }),
  Caso('simbolo de cor fora da forma', 'texto.invalido', (c) {
    return c.n.salvarConta(
      c.espaco,
      null,
      const DadosDaConta(
        nome: 'A',
        tipo: .corrente,
        saldoInicial: 0,
        arquivada: false,
        cor: 'Azul Claro',
      ),
    );
  }),
  Caso('conta corrente com limite', 'cartao.campos', (c) {
    final dados = c.dadosDaConta('A', limite: 1000);
    return c.n.salvarConta(c.espaco, null, dados);
  }),
  Caso('cartao pago por outro cartao', 'registro.referencia', (c) async {
    final outro = await c.cartao();
    final dados = c.dadosDaConta('Visa', tipo: .cartao, pagamento: outro);
    await c.n.salvarConta(c.espaco, null, dados);
  }),
  Caso('o teto do mesmo mes troca de valor', '2000', (c) async {
    await c.n.definirTeto(c.espaco, null, 1000, '2026-12');
    await c.n.definirTeto(c.espaco, null, 2000, '2026-12');
    return [for (final t in await c.n.tetos(c.espaco)) t.valor].join(',');
  }),
  Caso('o que venceu antes do cadastro nao e previsto', '0', (c) async {
    await c.fixa(await c.conta(), inicio: '2020-01-05');
    final (de, ate, hoje) = ('2020-01-01', '2020-12-31', '2099-01-01');
    return '${(await c.n.previstas(c.espaco, de, ate, hoje)).length}';
  }),
  Caso('cadastrada com o relogio adiantado vale do inicio', '12 5', (c) async {
    await c.fixa(await c.conta(), inicio: '2020-01-05');
    final (de, ate, hoje) = ('2020-01-01', '2020-12-31', '2020-06-01');
    final todas = await c.n.previstas(c.espaco, de, ate, hoje);
    return '${todas.length} ${todas.where((p) => p.atrasada).length}';
  }),
  Caso('um espaco nao ve o que e do outro', '0,0,0,0,0,0,0,0,null', (c) async {
    final outro = await c.outroEspaco();
    final conta = await outro.conta();
    await outro.lancar(conta);
    await outro.fixa(conta);
    await outro.meta(conta);
    await outro.categoria('Mercado');
    await outro.n.definirTeto(outro.espaco, null, 1000, '2026-12');
    await outro.extrato(conta, [linha(valor: -7000)]);
    final (n, e) = (c.n, c.espaco);
    const tudo = FiltroDeMovimentos(limite: 0);
    final totais = await n.totais(e, '2026-01-01', '2026-12-31');
    return [
      (await n.contas(e)).length,
      (await n.categorias(e)).length,
      (await n.movimentos(e, tudo)).length,
      (await n.contasFixas(e)).length,
      (await n.metas(e)).length,
      (await n.tetos(e)).length,
      (await n.caixa(e)).length,
      totais.saidas,
      (await n.habitos(e)).conta,
    ].join(',');
  }),
  Caso('a linha mandada de novo em outro dia pergunta', '2026-12-05,null', (
    c,
  ) async {
    final conta = await c.conta();
    await c.extrato(conta, [linha()]);
    final itens = await c.extrato(conta, [linha(data: '2026-12-06')]);
    return [for (final i in itens) i.outroValor?.data].join(',');
  }),
  Caso('a de antes descartada nao pergunta', 'null', (c) async {
    final conta = await c.conta();
    await c.n.descartarItem((await c.extrato(conta, [linha()])).single.id);
    final itens = await c.extrato(conta, [linha(data: '2026-12-06')]);
    return [for (final i in itens) i.outroValor?.data].join(',');
  }),
];

Future<DadosDoLancamento> _compra(Cena c, {int valor = -3000}) async =>
    DadosDoLancamento(
      conta: await c.cartao(),
      valor: valor,
      data: '2026-12-05',
      descricao: 'TV',
    );
