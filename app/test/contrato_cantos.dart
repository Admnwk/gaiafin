// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

part of 'contrato.dart';

/// Os cantos: o que duas telas raramente alcancam, mas em que os dois nucleos ja' responderam diferente.
final casosDosCantos = <Caso>[
  // ------------------------------------------------------------ lancar numa linha
  for (final (linha, espera) in const [
    ('mercado 84,90 carteira', '-8490;-;Carteira;Mercado;mercado'),
    ('mercado 50 carteira', '-5000;-;Carteira;Mercado;mercado'),
    (
      'mercado 30 antiga',
      '-;-3000 mercado 30,00 antiga;Reserva;Mercado;mercado 30 antiga',
    ),
    (
      'mercado 30 apagada',
      '-;-3000 mercado 30,00 apagada;Reserva;Mercado;mercado 30 apagada',
    ),
    (
      'mercado 30 vizinha',
      '-;-3000 mercado 30,00 vizinha;Reserva;Mercado;mercado 30 vizinha',
    ),
    ('lazer 30', '-3000;-;Reserva;-;lazer'),
    ('cinema 30', '-3000;-;Reserva;-;cinema'),
    ('merc 30 cart', '-3000;-;Carteira;Mercado;merc'),
    ('padaria 30 azul', '-3000;-;Conta azul;-;padaria'),
    ('conta de luz 120', '-12000;-;Reserva;-;conta de luz'),
    ('pao da esquina 12', '-1200;-;Carteira;Mercado;pao da esquina'),
    ('PAO da Esquina', '-;-;Carteira;Mercado;PAO da Esquina'),
    ('cinema R\$ 50', '-5000;-;Reserva;-;cinema'),
    ('cinema R\$50', '-5000;-;Reserva;-;cinema'),
    ('loja 24 horas', '-;-2400 loja 24,00 horas;Reserva;-;loja 24 horas'),
    ('loja 24', '-;-2400 loja 24,00;Reserva;-;loja 24'),
    ('ipva 2026', '-;-202600 ipva 2026,00;Reserva;-;ipva 2026'),
    ('ipva 2026,00', '-202600;-;Reserva;-;ipva'),
    ('99 taxi', '-;-9900 99,00 taxi;Reserva;-;99 taxi'),
    ('taxi 99 30', '-;-3000 taxi 99 30,00;Reserva;-;taxi 99 30'),
    ('taxi 99 30,00', '-3000;-;Reserva;-;taxi 99'),
    ('salario 5000', '500000;-;Reserva;Salario;salario'),
    ('cinema +30', '3000;-;Reserva;-;cinema'),
    ('cinema -30', '-3000;-;Reserva;-;cinema'),
    ('salario -30', '-3000;-;Reserva;Salario;salario'),
    ('cinema 0', '-;-;Reserva;-;cinema'),
    ('cinema 1.234,56', '-123456;-;Reserva;-;cinema'),
    ('cinema 1.234', '-123400;-;Reserva;-;cinema'),
    ('cinema 0.500', '-;-;Reserva;-;cinema 0.500'),
    ('cinema 7.5', '-750;-;Reserva;-;cinema'),
    ('cinema 7,555', '-;-;Reserva;-;cinema 7,555'),
    ('cinema 99999999999999', '-;-;Reserva;-;cinema 99999999999999'),
    ('casa 30', '-3000;-;Reserva;Casa e jardim;casa'),
    ('   ', '-;-;Reserva;-;'),
    ('30', '-3000;-;Reserva;-;'),
    ('presente de natal 80', '-8000;-;Reserva;-;presente de natal'),
    ('cinema 30 com carteira', '-3000;-;Carteira;-;cinema'),
    ('cinema na carteira 30', '-3000;-;Carteira;-;cinema'),
    ('com carteira 30', '-3000;-;Carteira;-;'),
    ('presente de natal 30 carteira', '-3000;-;Carteira;-;presente de natal'),
    ('cinema 30 conta azul', '-3000;-;Conta azul;-;cinema'),
    ('conta azul cinema 30', '-3000;-;Conta azul;-;cinema'),
    ('cinema 30 na CONTA AZUL', '-3000;-;Conta azul;-;cinema'),
    ('azul conta 30', '-3000;-;Reserva;-;azul conta'),
  ])
    Caso('escrever "$linha"', espera, (c) => c.escrever(linha)),
  Caso('escrever com o valor ja escolhido', '-;-;Carteira;-;loja 24', (c) {
    return c.escrever('loja 24 carteira', comValor: true);
  }),
  Caso(
    'escrever com o valor ja escolhido, no fim',
    '-;-;Carteira;Mercado;mercado 24',
    (c) {
      return c.escrever('mercado 24 carteira', comValor: true);
    },
  ),
  Caso(
    'escrever com a conta ja escolhida',
    '-2400;-;Reserva;Mercado;mercado carteira',
    (c) {
      return c.escrever('mercado 24 carteira', comConta: true);
    },
  ),

  // ------------------------------------------------------------ habitos
  Caso('a ultima conta usada foi arquivada', 'Antes', (c) async {
    await c.lancar(await c.conta('Antes'));
    final conta = await c.n.salvarConta(c.espaco, null, c.dadosDaConta('A'));
    await c.lancar(conta.id);
    await c.n.salvarConta(
      c.espaco,
      conta,
      const DadosDaConta(
        nome: 'A',
        tipo: .corrente,
        saldoInicial: 0,
        arquivada: true,
      ),
    );
    final usada = (await c.n.habitos(c.espaco)).conta;
    final contas = await c.n.contas(c.espaco);
    return contas.where((c) => c.id == usada).firstOrNull?.dados.nome ?? '-';
  }),
  Caso(
    'as mais usadas: no maximo, e a ultima no empate',
    'C3,C9,C8,C7,C6,C5,C4,C2',
    (c) async {
      final conta = await c.conta();
      for (var i = 0; i < 10; i++) {
        final categoria = (await c.categoria('C$i')).id;
        await c.lancar(conta, categoria: categoria);
        if (i == 3) await c.lancar(conta, categoria: categoria);
      }
      return (await c.usadas()).join(',');
    },
  ),
  Caso('a categoria arquivada nao e sugerida', '0', (c) async {
    final categoria = await c.categoria('A');
    await c.lancar(await c.conta(), categoria: categoria.id);
    await c.n.salvarCategoria(
      c.espaco,
      categoria,
      const DadosDaCategoria(nome: 'A', natureza: .despesa, arquivada: true),
    );
    return '${(await c.usadas()).length}';
  }),
  Caso('o estorno conta pelo sinal, nao pela natureza', '[] [A]', (c) async {
    final categoria = (await c.categoria('A')).id;
    await c.lancar(await c.conta(), valor: 500, categoria: categoria);
    return '${await c.usadas()} ${await c.usadas(receitas: true)}';
  }),

  // ------------------------------------------------------------ importacao e avisos: os cantos
  Caso('regra com texto longo demais', 'texto.invalido', (c) async {
    final categoria = (await c.categoria('A')).id;
    await c.n.salvarRegra(c.espaco, null, 'a' * 61, categoria);
  }),
  Caso('regra com quebra de linha', 'texto.invalido', (c) async {
    final categoria = (await c.categoria('A')).id;
    await c.n.salvarRegra(c.espaco, null, 'pao\ndoce', categoria);
  }),
  Caso('regra com caractere invisivel', '7 padaria', (c) async {
    final categoria = (await c.categoria('A')).id;
    final r = await c.n.salvarRegra(c.espaco, null, 'Pa\u200Bdaria', categoria);
    return '${r.contem.length} ${r.contem}';
  }),
  Caso('a mesma compra repetida dois minutos depois', '1 0 0 0 0', (c) async {
    final conta = await c.conta();
    await c.receber(conta);
    return c.receber(conta, segundos: 120);
  }),
  Caso('o mesmo aviso atualizado em seguida', '0 1 0 0 0 / 1 0 0 0 0', (
    c,
  ) async {
    final conta = await c.conta();
    await c.receber(conta);
    return '${await c.receber(conta, segundos: 60)} / ${await c.receber(conta, segundos: 61)}';
  }),
  Caso('o aviso que nao se le, mandado de novo', '0 0 0 1 0', (c) async {
    final conta = await c.conta();
    await c.receber(conta, texto: 'Oferta para voce');
    return c.receber(conta, texto: 'Oferta para voce');
  }),
  Caso('aviso com dia impossivel', '0 0 0 0 1', (c) async {
    return c.receber(await c.conta(), data: '2026-02-30');
  }),
  Caso('aviso grande demais', '0 0 0 1 0', (c) async {
    final texto = 'Compra de R\$ 10,00 em PADARIA ${'a' * 5000}';
    return c.receber(await c.conta(), texto: texto);
  }),
  Caso('o aviso ja substituido ocupa a linha dele', '0,0', (c) async {
    final conta = await c.conta();
    await c.aviso(conta);
    await c.extrato(conta, [linha()]);
    final itens = await c.aviso(conta, chave: 'k2');
    return [for (final i in itens) '${i.noExtrato.length}'].join(',');
  }),
  Caso('o aviso dos dois lados da transferencia', '1000 1', (c) async {
    final uma = await c.conta('Uma');
    final outra = await c.conta('Outra');
    final feita = await c.transferir(uma, outra);
    final saida = (await c.aviso(uma)).single;
    await c.n.casarTransferencia(saida.id, feita.id);
    await c.receber(outra, texto: 'Pix recebido de R\$ 10,00 em CONTA');
    final entrada = (await c.daCaixa(outra)).single;
    return '${entrada.valor} ${entrada.transferencias.length}';
  }),
  Caso(
    'duas contas no arquivo, a segunda nao existe',
    'registro.referencia 0',
    (c) async {
      final conta = await c.conta();
      final bytes = c.arquivoCom([
        ('1', [linha()]),
        ('2', [linha(valor: -2000)]),
      ]);
      String? recusa;
      try {
        await c.n.importarArquivo(c.espaco, bytes, null, [
          DestinoDaConta(indice: 0, conta: conta, comoReais: false),
          const DestinoDaConta(indice: 1, conta: ninguem, comoReais: false),
        ]);
      } on Falha catch (f) {
        recusa = f.codigo;
      }
      return '$recusa ${(await c.daCaixa(conta)).length}';
    },
  ),
  Caso('a conta lembra so o ultimo numero', 'false true', (c) async {
    final conta = await c.conta();
    final um = c.arquivoCom([
      ('11', [linha()]),
    ]);
    final dois = c.arquivoCom([
      ('22', [linha(fitid: 'F2')]),
    ]);
    for (final bytes in [um, dois]) {
      await c.n.importarArquivo(c.espaco, bytes, null, [
        DestinoDaConta(indice: 0, conta: conta, comoReais: false),
      ]);
    }
    return [
      for (final bytes in [um, dois])
        (await c.n.lerArquivo(c.espaco, bytes)).contas.single.contaLembrada ==
            conta,
    ].join(' ');
  }),
  Caso('confirmar duas vezes o mesmo item com duvida', 'importar.tem_duvida', (
    c,
  ) async {
    final conta = await c.conta();
    await c.lancar(conta);
    final item = (await c.extrato(conta, [linha()])).single.id;
    await c.n.confirmarItens([item, item]);
  }),
  Caso(
    'confirmar duas vezes o mesmo item deixa ele na caixa',
    'registro.nao_encontrado 1',
    (c) async {
      final conta = await c.conta();
      final item = (await c.extrato(conta, [linha()])).single.id;
      try {
        await c.n.confirmarItens([item, item]);
      } on Falha catch (f) {
        return '${f.codigo} ${(await c.daCaixa(conta)).length}';
      }
    },
  ),
  Caso('casar item com uma transferencia', 'registro.nao_encontrado', (
    c,
  ) async {
    final conta = await c.conta();
    final feita = await c.transferir(conta, await c.conta('Outra'));
    final item = (await c.extrato(conta, [linha()])).single.id;
    await c.n.casarItem(item, feita.id);
  }),
  Caso('casar transferencia com um lancamento', 'registro.nao_encontrado', (
    c,
  ) async {
    final conta = await c.conta();
    final feito = await c.lancar(conta);
    final item = (await c.extrato(conta, [linha()])).single.id;
    await c.n.casarTransferencia(item, feito.id);
  }),
  Caso('transferir item inexistente com dia impossivel', 'data.invalida', (
    c,
  ) async {
    await c.n.transferirItem(ninguem, await c.conta(), data: '2026-02-30');
  }),
  Caso('fonte com pacote longo demais', 'texto.invalido', (c) async {
    await c.n.guardarFonte('a' * 256, await c.conta(), 'A', ligada: true);
  }),
  Caso('fontes de mesmo rotulo, pelo pacote', 'a.um,b.dois', (c) async {
    final conta = await c.conta();
    await c.n.guardarFonte('b.dois', conta, 'Igual', ligada: true);
    await c.n.guardarFonte('a.um', conta, 'Igual', ligada: true);
    final fontes = await c.n.fontesDeCaptura();
    return [
      for (final f in fontes)
        if (f.conta == conta) f.pacote,
    ].join(',');
  }),
  Caso('nota com a chave em minusculas', 'texto.invalido', (c) async {
    final feito = await c.lancar(await c.conta());
    await c.n.lembrarNota(c.espaco, 'a' * 44, '1' * 14, feito.id);
  }),
  Caso('conhecer nota com a loja em minusculas', 'texto.invalido', (c) async {
    await c.n.notaConhecida(c.espaco, '1' * 44, 'a' * 14);
  }),

  // ------------------------------------------------------------ cartao, listas e busca: os cantos
  Caso('cartao excluido', 'registro.nao_encontrado', (c) async {
    final cartao = await c.cartao();
    await c.n.excluir(.conta, cartao);
    await c.n.cartao(cartao, '2026-12-05');
  }),
  Caso('fatura de cartao excluido', 'registro.nao_encontrado', (c) async {
    final cartao = await c.cartao();
    await c.n.excluir(.conta, cartao);
    await c.n.lancamentosDaFatura(cartao, '2026-12');
  }),
  Caso('fatura de cartao inexistente', 'registro.nao_encontrado', (c) async {
    await c.n.lancamentosDaFatura(ninguem, '2026-12');
  }),
  Caso('fatura de mes impossivel', 'data.invalida', (c) async {
    await c.n.lancamentosDaFatura(await c.cartao(), '2026-13');
  }),
  Caso('no mesmo dia da fatura, a mais nova primeiro', 'B,A,C', (c) async {
    final cartao = await c.cartao();
    await c.lancar(cartao, descricao: 'A');
    await c.lancar(cartao, descricao: 'B');
    await c.lancar(cartao, descricao: 'C', data: '2026-12-04');
    final lidos = await c.n.lancamentosDaFatura(cartao, '2026-12');
    return [for (final m in lidos) m.descricao].join(',');
  }),
  Caso('parcelar acima do limite, cada parcela dentro', '-750000000000', (
    c,
  ) async {
    final dados = await _compra(c, valor: -1500000000000);
    final feitas = await c.n.parcelar(c.espaco, dados, 2);
    return '${feitas.first.valor}';
  }),
  Caso('parcelar com cada parcela acima do limite', 'valor.fora_do_limite', (
    c,
  ) async {
    final dados = await _compra(c, valor: -3000000000000);
    await c.n.parcelar(c.espaco, dados, 2);
  }),
  Caso('parcelar em uma vez com dia impossivel', 'data.invalida', (c) async {
    final compra = await _compra(c);
    final dados = DadosDoLancamento(
      conta: compra.conta,
      valor: compra.valor,
      data: '2026-02-30',
      descricao: '',
    );
    await c.n.parcelar(c.espaco, dados, 1);
  }),
  Caso('a busca exige todas as palavras', '1 1 0 0', (c) async {
    await c.lancar(await c.conta(), descricao: 'a b c d e f g h');
    return [
      for (final t in ['h g f e d c b a', 'a a a', 'a b c d e f zzz', 'a zzz'])
        await _achados(c, t),
    ].join(' ');
  }),
  Caso('a busca com um texto enorme nao acha nada', '0', (c) async {
    await c.lancar(await c.conta(), descricao: 'x1 x2 x3');
    final texto = [for (var i = 1; i <= 5000; i++) 'x$i'].join(' ');
    return '${await _achados(c, texto)}';
  }),
  Caso('a busca sem acento, com til e com invisivel', '1 1 1 1', (c) async {
    await c.lancar(await c.conta(), descricao: 'Piñata Åland');
    return [
      for (final t in ['pinata', 'aland', 'pin\u0303ata', 'pi\u200Bnata'])
        await _achados(c, t),
    ].join(' ');
  }),
  Caso('a busca nao junta o fim de um campo com outro', '1 1', (c) async {
    await c.lancar(await c.conta('Corrente'), descricao: 'Pao');
    return '${await _achados(c, 'pao corrente')} ${await _achados(c, 'corr pa')}';
  }),
  Caso('a pagina tem no maximo 500', '500', (c) async {
    final dados = await _compra(c, valor: -100000);
    for (var i = 0; i < 5; i++) {
      await c.n.parcelar(c.espaco, dados, 120);
    }
    const filtro = FiltroDeMovimentos(limite: 600);
    return '${(await c.n.movimentos(c.espaco, filtro)).length}';
  }),
  Caso('os tetos vem do mes mais antigo', '2026-12,2027-01', (c) async {
    await c.n.definirTeto(c.espaco, null, 1000, '2027-01');
    await c.n.definirTeto(c.espaco, null, 2000, '2026-12');
    return [for (final t in await c.n.tetos(c.espaco)) t.desde].join(',');
  }),
  Caso('as metas do mesmo prazo vem pelo nome', 'Zero,Carro,Viagem', (c) async {
    await c.meta(await c.conta('A'), nome: 'Viagem');
    await c.meta(await c.conta('B'), nome: 'Carro');
    await c.meta(await c.conta('C'), nome: 'Zero', prazo: '2027-01');
    return [for (final m in await c.n.metas(c.espaco)) m.dados.nome].join(',');
  }),
  Caso('o teto antigo restaurado disputa com o novo', '[2000, 1000] 1000', (
    c,
  ) async {
    final antigo = await c.n.definirTeto(c.espaco, null, 1000, '2026-12');
    await c.n.excluir(.teto, antigo.id);
    await c.n.definirTeto(c.espaco, null, 2000, '2026-12');
    // a hora gravada vai ate' o milissegundo: numa maquina rapida as duas escritas empatariam, e o empate e' do id
    await Future<void>.delayed(const Duration(milliseconds: 5));
    await c.n.restaurar(.teto, antigo.id);
    final tetos = [for (final t in await c.n.tetos(c.espaco)) t.valor];
    return '$tetos ${(await c.n.plano(c.espaco, '2026-12-05')).base}';
  }),
  Caso(
    'restaurar o pulo de competencia que a regra perdeu',
    'recorrencia.competencia',
    (c) async {
      final fixa = await c.fixa(await c.conta(), inicio: '2099-01-05');
      final pulo = await c.n.pular(fixa.id, '2099-01');
      await c.n.excluir(.pulo, pulo);
      await c.n.salvarContaFixa(
        c.espaco,
        fixa,
        DadosDaContaFixa(
          conta: fixa.dados.conta,
          valor: fixa.dados.valor,
          descricao: fixa.dados.descricao,
          frequencia: .mensal,
          intervalo: 1,
          dia: 5,
          inicio: '2099-02-05',
        ),
      );
      await c.n.restaurar(.pulo, pulo);
    },
  ),
  Caso('a projecao para em 400 dias', '401 2028-01-09', (c) async {
    await c.conta();
    final dias = await c.n.projecao(c.espaco, '2026-12-05', '2029-12-05');
    return '${dias.length} ${dias.last.data}';
  }),
  Caso('o credito do cartao cobre a conta fixa', '0 0', (c) async {
    await c.conta();
    final cartao = await c.cartao();
    await c.lancar(cartao, valor: 100000);
    await c.fixa(cartao, inicio: '2099-01-05', fim: '2099-01-31');
    final dias = await c.n.projecao(c.espaco, '2099-01-01', '2099-03-31');
    return '${dias.last.saldo} ${dias.where((d) => d.saidas != 0).length}';
  }),
  Caso(
    'a conta fixa do cartao sai no vencimento',
    '2099-01-20 -4000,2099-02-20 -5000',
    (c) async {
      await c.conta();
      final cartao = await c.cartao();
      await c.lancar(cartao, valor: 1000, data: '2099-01-02');
      await c.fixa(cartao, inicio: '2099-01-05', fim: '2099-02-28');
      final dias = await c.n.projecao(c.espaco, '2099-01-01', '2099-03-31');
      return [
        for (final d in dias)
          if (d.saidas != 0) '${d.data} ${d.saidas}',
      ].join(',');
    },
  ),
  for (final (nome, ler) in <(String, Future<Object> Function(Cena))>[
    ('totais', (c) => c.n.totais(c.espaco, '2026-13-01', '2026-12-31')),
    ('posicao', (c) => c.n.posicao(c.espaco, ate: '2026-02-30')),
    (
      'previstas',
      (c) => c.n.previstas(c.espaco, '2026-02-30', '2026-12-31', '2026-12-05'),
    ),
    ('projecao', (c) => c.n.projecao(c.espaco, '2026-12-05', '2026-13-01')),
    ('plano', (c) => c.n.plano(c.espaco, '2026-02-30')),
    (
      'movimentos',
      (c) => c.n.movimentos(
        c.espaco,
        const FiltroDeMovimentos(limite: 0, de: '2026-02-30'),
      ),
    ),
  ])
    Caso('$nome com dia impossivel', 'data.invalida', ler),
  Caso('cartao com dia impossivel', 'data.invalida', (c) async {
    await c.n.cartao(await c.cartao(), '2026-02-30');
  }),

  // ------------------------------------------------------------ a marca do que mudou (o backup automatico)
  for (final (nome, espera, mexer)
      in <(String, String, Future<void> Function(Cena, Conta))>[
        ('criar espaco', 'mudou', (c, conta) => c.outroEspaco()),
        ('lancar', 'mudou', (c, conta) => c.lancar(conta.id)),
        ('escrita recusada', 'igual', (c, conta) => c.lancar(ninguem)),
        (
          'salvar sem mudar nada',
          'igual',
          (c, conta) => c.n.salvarConta(c.espaco, conta, conta.dados),
        ),
        (
          'mudar e voltar atras',
          'mudou',
          (c, conta) async {
            final id = await c.conta('Outra');
            await c.n.excluir(.conta, id);
            await c.n.restaurar(.conta, id);
          },
        ),
        (
          'o mesmo teto de novo',
          'igual',
          (c, conta) => c.n.definirTeto(c.espaco, null, 1000, '2026-12'),
        ),
        ('so ler', 'igual', (c, conta) => c.n.contas(c.espaco)),
        ('importar', 'mudou', (c, conta) => c.extrato(conta.id, [linha()])),
        (
          'receber aviso sem fonte',
          'igual',
          (c, conta) => c.n.receberAvisos([]),
        ),
      ])
    Caso('a marca depois de: $nome', espera, (c) async {
      final conta = await c.n.salvarConta(c.espaco, null, c.dadosDaConta('A'));
      await c.n.definirTeto(c.espaco, null, 1000, '2026-12');
      final antes = await c.n.marca();
      try {
        await mexer(c, conta);
      } on Falha {
        // a recusa e' o caso
      }
      return antes == await c.n.marca() ? 'igual' : 'mudou';
    }),
];

Future<int> _achados(Cena c, String texto) async => (await c.n.movimentos(
  c.espaco,
  FiltroDeMovimentos(limite: 0, texto: texto),
)).length;
