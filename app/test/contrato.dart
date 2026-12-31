// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

/// O que o nucleo aceita e o que ele recusa, num roteiro so' para o nucleo de verdade e para o de mentira. O teste de tela
/// roda contra o de mentira: se ele aceitar o que o de verdade recusa, a tela passa no teste e falha na mao de quem usa.
library;

import 'dart:convert';
import 'dart:typed_data';

import 'package:gaiafin/nucleo.dart';

import 'importar_de_mentira.dart';
import 'nucleo_de_mentira.dart';

/// Um identificador bem formado que ninguem tem.
const ninguem = '01980000-0000-7000-8000-000000000001';

const pacote = 'com.exemplo.banco';

/// Um caso do contrato: o que o [roteiro] tem de responder (`ok`, o codigo da recusa ou o resumo que ele monta).
class Caso {
  const Caso(this.nome, this.espera, this.roteiro);

  final String nome;
  final String espera;
  final Future<dynamic> Function(Cena c) roteiro;

  /// `ok` quando o roteiro termina sem dizer nada.
  Future<String> rodar(Cena cena) async {
    try {
      final resposta = await roteiro(cena);
      return resposta is String ? resposta : 'ok';
    } on Falha catch (f) {
      return f.codigo;
    }
  }
}

/// Um espaco novo no nucleo [n], com os atalhos dos roteiros.
class Cena {
  Cena(this.n, this.espaco);

  final Nucleo n;
  final String espaco;

  static Future<Cena> nova(Nucleo nucleo) async =>
      Cena(nucleo, (await nucleo.criarEspaco('Casa', .pessoal)).id);

  Future<Cena> outroEspaco() => nova(n);

  DadosDaConta dadosDaConta(
    String nome, {
    TipoDeConta tipo = .corrente,
    int? fecha,
    int? vence,
    int? limite,
    String? pagamento,
  }) => DadosDaConta(
    nome: nome,
    tipo: tipo,
    saldoInicial: 0,
    arquivada: false,
    diaFechamento: fecha,
    diaVencimento: vence,
    limite: limite,
    contaPagamento: pagamento,
  );

  Future<String> conta([String nome = 'Corrente']) async =>
      (await n.salvarConta(espaco, null, dadosDaConta(nome))).id;

  Future<String> cartao() async => (await n.salvarConta(
    espaco,
    null,
    dadosDaConta('Visa', tipo: .cartao, fecha: 10, vence: 20),
  )).id;

  Future<Categoria> categoria(
    String nome, {
    NaturezaDaCategoria natureza = .despesa,
    String? pai,
    Categoria? antes,
  }) => n.salvarCategoria(
    espaco,
    antes,
    DadosDaCategoria(
      nome: nome,
      natureza: natureza,
      pai: pai,
      arquivada: false,
    ),
  );

  Future<Movimento> lancar(
    String conta, {
    int valor = -1000,
    String data = '2026-12-05',
    String descricao = 'Padaria',
    String? categoria,
    Movimento? antes,
  }) => n.salvarLancamento(
    espaco,
    antes,
    DadosDoLancamento(
      conta: conta,
      categoria: categoria,
      valor: valor,
      data: data,
      descricao: descricao,
    ),
  );

  Future<Movimento> transferir(
    String origem,
    String destino, {
    int valor = 1000,
    String data = '2026-12-05',
  }) => n.salvarTransferencia(
    espaco,
    null,
    DadosDaTransferencia(
      origem: origem,
      destino: destino,
      valor: valor,
      data: data,
      descricao: 'Saque',
    ),
  );

  Future<ContaFixa> fixa(
    String conta, {
    int valor = -5000,
    int intervalo = 1,
    int? dia = 5,
    String inicio = '2026-11-05',
    String? fim,
    String? categoria,
    Frequencia frequencia = .mensal,
    String descricao = 'Aluguel',
  }) => n.salvarContaFixa(
    espaco,
    null,
    DadosDaContaFixa(
      conta: conta,
      categoria: categoria,
      valor: valor,
      descricao: descricao,
      frequencia: frequencia,
      intervalo: intervalo,
      dia: dia,
      inicio: inicio,
      fim: fim,
    ),
  );

  Future<Meta> meta(
    String conta, {
    int alvo = 10000,
    String inicio = '2026-12',
    String prazo = '2027-12',
    String nome = 'Viagem',
  }) => n.salvarMeta(
    espaco,
    null,
    DadosDaMeta(
      nome: nome,
      alvo: alvo,
      inicio: inicio,
      prazo: prazo,
      conta: conta,
    ),
  );

  /// Importa as linhas na conta e devolve o que ficou na caixa dela, do dia mais novo para o mais antigo.
  Future<List<ItemDaCaixa>> extrato(
    String conta,
    List<LinhaDoExtrato> linhas,
  ) async {
    await n.importarArquivo(espaco, arquivo(linhas), null, [
      DestinoDaConta(indice: 0, conta: conta, comoReais: false),
    ]);
    return daCaixa(conta);
  }

  Future<List<ItemDaCaixa>> daCaixa(String conta) async =>
      (await n.caixa(espaco)).where((i) => i.conta == conta).toList();

  /// O mesmo extrato para os dois: OFX para o de verdade, o arquivo de mentira para o outro.
  Uint8List arquivo(List<LinhaDoExtrato> linhas) {
    if (n is NucleoDeMentira) {
      return arquivoDeMentira(
        contas: [ContaDeMentira(numero: '1', linhas: linhas)],
      );
    }
    final corpo = [
      for (final l in linhas)
        '<STMTTRN><TRNTYPE>OTHER<DTPOSTED>${l.data.replaceAll('-', '')}'
            '<TRNAMT>${(l.valor / 100).toStringAsFixed(2)}'
            '${l.fitid == null ? '' : '<FITID>${l.fitid}'}<MEMO>${l.descricao}</STMTTRN>',
    ].join('\n');
    return utf8.encode(
      'OFXHEADER:100\nDATA:OFXSGML\nVERSION:102\nENCODING:UTF-8\n\n'
      '<OFX><BANKMSGSRSV1><STMTTRNRS><STMTRS><CURDEF>BRL'
      '<BANKACCTFROM><BANKID>1<ACCTID>1<ACCTTYPE>CHECKING</BANKACCTFROM>'
      '<BANKTRANLIST>\n$corpo\n</BANKTRANLIST></STMTRS></STMTTRNRS></BANKMSGSRSV1></OFX>',
    );
  }

  /// Um aviso do aplicativo do banco na conta; devolve o que ficou na caixa dela.
  Future<List<ItemDaCaixa>> aviso(
    String conta, {
    String valor = '10,00',
    String data = '2026-12-05',
    String chave = 'k1',
  }) async {
    await n.guardarFonte(pacote, conta, 'Banco', ligada: true);
    await n.receberAvisos([
      AvisoDoAparelho(
        pacote: pacote,
        chave: '$conta $chave',
        quandoMs: DateTime.utc(2026, 12, 5, 15).millisecondsSinceEpoch,
        data: data,
        titulo: 'Compra aprovada',
        texto: 'Compra de R\$ $valor em PADARIA',
      ),
    ]);
    return daCaixa(conta);
  }
}

LinhaDoExtrato linha({
  String data = '2026-12-05',
  int valor = -1000,
  String descricao = 'PADARIA',
  String? fitid = 'F1',
}) => LinhaDoExtrato(
  data: data,
  valor: valor,
  descricao: descricao,
  fitid: fitid,
);

final casos = <Caso>[
  // ------------------------------------------------------------ contas e categorias
  Caso('conta sem nome', 'texto.invalido', (c) => c.conta('  ')),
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
  Caso('categoria sem nome', 'texto.invalido', (c) => c.categoria(' ')),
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
  Caso('excluir conta com item na caixa', 'na caixa 1 contador 1', (c) async {
    final conta = await c.conta();
    await c.extrato(conta, [linha()]);
    await c.n.excluir(.conta, conta);
    return 'na caixa ${(await c.n.caixa(c.espaco)).length} contador ${await c.n.itensNaCaixa(c.espaco)}';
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
  Caso('meta sem nome', 'texto.invalido', (c) async {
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
  Caso('confirmar item de conta excluida', 'registro.referencia', (c) async {
    final conta = await c.conta();
    final item = (await c.extrato(conta, [linha()])).single.id;
    await c.n.excluir(.conta, conta);
    await c.n.confirmarItem(item, const AjusteDoItem());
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

const pin = '28041793';

/// Um caso da guarda, da sessao ou do backup: cada um num nucleo recem-instalado, sem nada gravado.
class CasoDaGuarda {
  const CasoDaGuarda(this.nome, this.espera, this.roteiro);

  final String nome;
  final String espera;
  final Future<dynamic> Function(Nucleo n) roteiro;

  Future<String> rodar(Nucleo n) async {
    try {
      final resposta = await roteiro(n);
      return resposta is String ? resposta : 'ok';
    } on Falha catch (f) {
      return f.codigo;
    } finally {
      await n.fechar();
    }
  }
}

final casosDaGuarda = <CasoDaGuarda>[
  CasoDaGuarda('criar com PIN em sequencia', 'guarda.segredo_fraco', (n) async {
    await n.criarGuarda('12345678', .pin);
  }),
  CasoDaGuarda('criar com senha curta', 'guarda.segredo_fraco', (n) async {
    await n.criarGuarda('abc', .senha);
  }),
  CasoDaGuarda('criar duas vezes', 'guarda.ja_existe', (n) async {
    await n.criarGuarda(pin, .pin);
    await n.criarGuarda(pin, .pin);
  }),
  CasoDaGuarda(
    'abrir sem guarda',
    'guarda.ausente',
    (n) => n.abrirComSegredo(pin),
  ),
  CasoDaGuarda('abrir com o PIN errado', 'guarda.segredo_errado', (n) async {
    await n.criarGuarda(pin, .pin);
    await n.fechar();
    await n.abrirComSegredo('39152804');
  }),
  CasoDaGuarda('o quinto erro faz esperar', '5 guarda.aguarde', (n) async {
    await n.criarGuarda(pin, .pin);
    await n.fechar();
    for (var i = 0; i < 5; i++) {
      try {
        await n.abrirComSegredo('39152804');
      } on Falha catch (f) {
        if (f.codigo != 'guarda.segredo_errado') return '$i ${f.codigo}';
      }
    }
    final s = await n.situacaoDaGuarda();
    try {
      await n.abrirComSegredo(pin);
    } on Falha catch (f) {
      return '${s!.erros} ${f.codigo}';
    }
  }),
  CasoDaGuarda('trocar para um PIN fraco', 'guarda.segredo_fraco', (n) async {
    await n.criarGuarda(pin, .pin);
    await n.trocarSegredo(pin, '11111111', .pin);
  }),
  CasoDaGuarda('trocar com o PIN atual errado', 'guarda.segredo_errado', (
    n,
  ) async {
    await n.criarGuarda(pin, .pin);
    await n.trocarSegredo('39152804', '50617293', .pin);
  }),
  CasoDaGuarda('trocar o PIN: o antigo nao abre', 'guarda.segredo_errado', (
    n,
  ) async {
    await n.criarGuarda(pin, .pin);
    await n.trocarSegredo(pin, '50617293', .pin);
    await n.fechar();
    await n.abrirComSegredo(pin);
  }),
  CasoDaGuarda('recuperar com a frase errada', 'guarda.frase_errada', (
    n,
  ) async {
    await n.criarGuarda(pin, .pin);
    await n.recuperarComFrase('nao e a frase', '50617293', .pin);
  }),
  CasoDaGuarda('recuperar com um PIN fraco', 'guarda.segredo_fraco', (n) async {
    final frase = await n.criarGuarda(pin, .pin);
    await n.recuperarComFrase(frase, '11111111', .pin);
  }),
  CasoDaGuarda('recuperar sem guarda', 'guarda.ausente', (n) async {
    await n.recuperarComFrase('nao e a frase', '50617293', .pin);
  }),
  CasoDaGuarda('recuperar com a frase em maiusculas', 'ok', (n) async {
    final frase = await n.criarGuarda(pin, .pin);
    final dita = '  ${frase.toUpperCase().replaceAll(' ', '  ')} ';
    await n.recuperarComFrase(dita, '50617293', .pin);
  }),
  CasoDaGuarda('trocar por uma frase que nao e frase', 'guarda.frase_errada', (
    n,
  ) async {
    await n.criarGuarda(pin, .pin);
    await n.trocarFrase(pin, 'uma duas tres');
  }),
  CasoDaGuarda('a frase so sorteada nao vale', 'guarda.frase_errada', (
    n,
  ) async {
    await n.criarGuarda(pin, .pin);
    final nova = await n.sortearFrase(pin);
    await n.recuperarComFrase(nova, '50617293', .pin);
  }),
  CasoDaGuarda('a frase trocada tira a antiga', 'guarda.frase_errada', (
    n,
  ) async {
    final antiga = await n.criarGuarda(pin, .pin);
    await n.trocarFrase(pin, await n.sortearFrase(pin));
    await n.recuperarComFrase(antiga, '50617293', .pin);
  }),
  CasoDaGuarda(
    'ler com a sessao fechada',
    'sessao.fechada',
    (n) => n.espacos(),
  ),
  CasoDaGuarda('gravar com a sessao fechada', 'sessao.fechada', (n) async {
    await n.criarEspaco('Casa', .pessoal);
  }),
  CasoDaGuarda('excluir com a sessao fechada', 'sessao.fechada', (n) async {
    await n.excluir(.conta, ninguem);
  }),
  CasoDaGuarda('espaco sem nome', 'texto.invalido', (n) async {
    await n.criarGuarda(pin, .pin);
    await n.criarEspaco(' ', .pessoal);
  }),
  CasoDaGuarda('comecar vazio com o banco no lugar', 'espacos 1', (n) async {
    await n.criarGuarda(pin, .pin);
    await n.criarEspaco('Casa', .pessoal);
    await n.fechar();
    await n.comecarVazio(pin);
    return 'espacos ${(await n.espacos()).length}';
  }),
  CasoDaGuarda('a chave do aparelho abre', 'espacos 0', (n) async {
    await n.criarGuarda(pin, .pin);
    final chave = await n.chaveParaOAparelho();
    await n.fechar();
    await n.abrirComChave(chave);
    return 'espacos ${(await n.espacos()).length}';
  }),
  CasoDaGuarda('outra chave nao abre', 'banco.chave_errada', (n) async {
    await n.criarGuarda(pin, .pin);
    await n.fechar();
    await n.abrirComChave(List.filled(32, 1));
  }),
  CasoDaGuarda('chave de outro tamanho nao abre', 'banco.chave_errada', (
    n,
  ) async {
    await n.criarGuarda(pin, .pin);
    await n.fechar();
    await n.abrirComChave(List.filled(8, 1));
  }),
  CasoDaGuarda(
    'a chave do aparelho com os dados de exemplo',
    'sessao.demonstracao',
    (n) async {
      await n.abrirDemonstracao();
      await n.chaveParaOAparelho();
    },
  ),
  CasoDaGuarda('backup dos dados de exemplo', 'sessao.demonstracao', (n) async {
    await n.abrirDemonstracao();
    await n.fazerBackup();
  }),
  CasoDaGuarda(
    'backup com a sessao fechada',
    'sessao.fechada',
    (n) => n.fazerBackup(),
  ),
  CasoDaGuarda('conferir o que nao e backup', 'backup.nao_e_backup', (n) async {
    await n.criarGuarda(pin, .pin);
    await n.conferirBackup(Uint8List.fromList([1, 2, 3]));
  }),
  CasoDaGuarda('resumo do que nao e backup', 'backup.nao_e_backup', (n) async {
    await n.resumoDoBackup(Uint8List.fromList([1, 2, 3]));
  }),
  CasoDaGuarda('senha do backup curta', 'guarda.segredo_fraco', (n) async {
    await n.criarGuarda(pin, .pin);
    await n.definirSenhaDoBackup(pin, 'curta');
  }),
  CasoDaGuarda('senha do backup com o PIN errado', 'guarda.segredo_errado', (
    n,
  ) async {
    await n.criarGuarda(pin, .pin);
    await n.definirSenhaDoBackup('39152804', 'uma senha bem longa');
  }),
  CasoDaGuarda('abrir pela senha o backup sem senha', 'backup.sem_senha', (
    n,
  ) async {
    await n.criarGuarda(pin, .pin);
    final bytes = await n.fazerBackup();
    await n.conferirRestauracao(bytes, .senha, 'uma senha bem longa', pin);
  }),
  CasoDaGuarda('abrir o backup com a senha errada', 'backup.senha_errada', (
    n,
  ) async {
    await n.criarGuarda(pin, .pin);
    await n.definirSenhaDoBackup(pin, 'uma senha bem longa');
    final bytes = await n.fazerBackup();
    await n.conferirRestauracao(bytes, .senha, 'outra senha bem longa', pin);
  }),
  CasoDaGuarda(
    'conferir a restauracao com o PIN errado',
    'guarda.segredo_errado',
    (n) async {
      final frase = await n.criarGuarda(pin, .pin);
      final bytes = await n.fazerBackup();
      await n.conferirRestauracao(bytes, .frase, frase, '39152804');
    },
  ),
  CasoDaGuarda('restaurar com a frase errada', 'guarda.frase_errada', (
    n,
  ) async {
    await n.criarGuarda(pin, .pin);
    final bytes = await n.fazerBackup();
    await n.restaurarPorCima(bytes, .frase, 'nao e a frase', pin);
  }),
  CasoDaGuarda(
    'restaurar pela primeira vez onde ja ha dados',
    'guarda.ja_existe',
    (n) async {
      final frase = await n.criarGuarda(pin, .pin);
      final bytes = await n.fazerBackup();
      await n.restaurarNaPrimeiraVez(bytes, .frase, frase, pin, .pin);
    },
  ),
  CasoDaGuarda('o backup traz de volta o que havia', '2 1 1', (n) async {
    final frase = await n.criarGuarda(pin, .pin);
    final c = await Cena.nova(n);
    final conta = await c.conta();
    await c.lancar(conta);
    // vence depois de qualquer dia em que o teste rode
    final fixa = await c.fixa(conta, inicio: '2099-01-05');
    await c.n.confirmar(fixa.id, '2099-01', const AjusteDaPrevista());
    await c.extrato(conta, [linha(valor: -7000)]);
    final bytes = await n.fazerBackup();
    await c.lancar(conta, descricao: 'Depois');
    await n.descartarItem((await c.daCaixa(conta)).single.id);
    await n.restaurarPorCima(bytes, .frase, frase, pin);
    final vistos = await n.movimentos(
      c.espaco,
      const FiltroDeMovimentos(limite: 0),
    );
    final (de, ate, hoje) = ('2099-01-01', '2099-02-28', '2099-01-01');
    final previstas = await n.previstas(c.espaco, de, ate, hoje);
    return '${vistos.length} ${(await c.daCaixa(conta)).length} ${previstas.length}';
  }),
];

Future<DadosDoLancamento> _compra(Cena c, {int valor = -3000}) async =>
    DadosDoLancamento(
      conta: await c.cartao(),
      valor: valor,
      data: '2026-12-05',
      descricao: 'TV',
    );
