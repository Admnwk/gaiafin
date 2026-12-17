// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

import 'formatos.dart';
import 'nucleo.dart';
import 'sessao.dart' show criarCategoriasPadrao;

/// Um lancamento dos dados de exemplo: ha' quantos dias, em que conta, em que categoria, quanto e o que.
typedef _Exemplo = (int, String, String?, int, String);

/// Dois meses de uma casa inventada. Os dias sao contados para tras a partir de hoje, para a lista sempre parecer
/// recente; os nomes e os valores nao sao de ninguem.
const List<_Exemplo> _lancamentos = [
  (0, 'Carteira', 'Padaria', -1450, 'Pão e café'),
  (0, 'Conta corrente', 'Aplicativo', -2390, 'Corrida para o centro'),
  (1, 'Cartão', 'Mercado', -23187, 'Compra da semana'),
  (1, 'Carteira', 'Feira', -6200, 'Feira de sábado'),
  (2, 'Conta corrente', 'Internet', -9990, 'Internet de casa'),
  (3, 'Cartão', 'Comer fora', -8640, 'Almoço com a turma'),
  (4, 'Conta corrente', 'Luz', -18743, 'Conta de luz'),
  (5, 'Conta corrente', 'Salário', 480000, 'Salário'),
  (5, 'Conta corrente', 'Aluguel', -165000, 'Aluguel'),
  (6, 'Cartão', 'Farmácia', -5480, 'Remédio da gripe'),
  (7, 'Cartão', 'Assinaturas', -3990, 'Filmes e séries'),
  (8, 'Carteira', 'Ônibus e metrô', -1000, 'Recarga do bilhete'),
  (9, 'Cartão', 'Mercado', -18722, 'Compra da semana'),
  (10, 'Conta corrente', 'Renda extra', 35000, 'Conserto para a vizinha'),
  (11, 'Cartão', 'Lazer', -7600, 'Cinema e pipoca'),
  (12, 'Conta corrente', 'Água', -8415, 'Conta de água'),
  (13, 'Cartão', 'Combustível', -21000, 'Gasolina'),
  (15, 'Cartão', 'Compras', -12990, 'Tênis'),
  (16, 'Cartão', 'Mercado', -20455, 'Compra da semana'),
  (17, 'Carteira', 'Padaria', -1820, 'Pão e bolo'),
  (19, 'Conta corrente', 'Condomínio', -42000, 'Condomínio'),
  (21, 'Cartão', 'Educação', -18900, 'Curso de inglês'),
  (23, 'Cartão', 'Mercado', -19630, 'Compra da semana'),
  (24, 'Cartão', 'Comer fora', -6450, 'Pizza de sexta'),
  (26, 'Conta corrente', 'Consulta', -25000, 'Dentista'),
  (28, 'Carteira', 'Feira', -5800, 'Feira de sábado'),
  (30, 'Cartão', 'Mercado', -21980, 'Compra da semana'),
  (32, 'Conta corrente', 'Internet', -9990, 'Internet de casa'),
  (34, 'Conta corrente', 'Luz', -17260, 'Conta de luz'),
  (35, 'Conta corrente', 'Salário', 480000, 'Salário'),
  (35, 'Conta corrente', 'Aluguel', -165000, 'Aluguel'),
  (37, 'Cartão', 'Assinaturas', -3990, 'Filmes e séries'),
  (38, 'Cartão', 'Mercado', -17844, 'Compra da semana'),
  (41, 'Cartão', 'Lazer', -15000, 'Show no parque'),
  (43, 'Cartão', 'Combustível', -19500, 'Gasolina'),
  (45, 'Conta corrente', 'Água', -7990, 'Conta de água'),
  (47, 'Cartão', 'Mercado', -22310, 'Compra da semana'),
  (49, 'Conta corrente', 'Condomínio', -42000, 'Condomínio'),
  (52, 'Cartão', 'Farmácia', -3275, 'Vitamina'),
  (55, 'Cartão', 'Outras despesas', -4500, 'Chaveiro'),
  // a terceira conta de agua faz a agua aparecer como sugestao de conta fixa
  (76, 'Conta corrente', 'Água', -8230, 'Conta de água'),
];

/// As contas fixas dos dados de exemplo, tiradas dos lancamentos acima: conta, categoria, valor, o que, e ha'
/// quantos dias foi a ultima vez (o dia do mes dela vira o dia da fixa, e a fixa comeca no mes seguinte, para nao
/// aparecer como atrasada o que ja' foi lancado).
const List<(String, String, int, String, int)> _fixas = [
  ('Conta corrente', 'Salário', 480000, 'Salário', 5),
  ('Conta corrente', 'Aluguel', -165000, 'Aluguel', 5),
  ('Conta corrente', 'Condomínio', -42000, 'Condomínio', 19),
  ('Conta corrente', 'Internet', -9990, 'Internet de casa', 2),
  ('Conta corrente', 'Luz', -18743, 'Conta de luz', 4),
  ('Cartão', 'Assinaturas', -3990, 'Filmes e séries', 7),
];

/// Uma transferencia dos dados de exemplo: ha' quantos dias, de onde, para onde, quanto e o que.
const List<(int, String, String, int, String)> _transferencias = [
  (2, 'Conta corrente', 'Carteira', 10000, 'Saque'),
  (6, 'Conta corrente', 'Poupança', 30000, 'Guardado do mês'),
  (20, 'Conta corrente', 'Carteira', 15000, 'Saque'),
  (36, 'Conta corrente', 'Poupança', 30000, 'Guardado do mês'),
];

/// Enche o banco dos dados de exemplo (ja' aberto e vazio): um espaco, quatro contas (o cartao com fechamento,
/// vencimento e limite), as categorias de comeco, dois meses e pouco de lancamentos que terminam hoje, uma compra
/// parcelada no cartao e as contas fixas.
Future<void> montarDemonstracao(Nucleo nucleo, DateTime hoje) async {
  final espaco = (await nucleo.criarEspaco('Casa de exemplo', .casa)).id;
  final contas = <String, String>{};
  for (final (nome, tipo, saldo, cor, icone) in const [
    ('Carteira', TipoDeConta.dinheiro, 8500, 'verde', 'carteira'),
    ('Conta corrente', TipoDeConta.corrente, 215000, 'azul', 'banco'),
    ('Poupança', TipoDeConta.poupanca, 500000, 'amarelo', 'cofre'),
    ('Cartão', TipoDeConta.cartao, 0, 'roxo', 'cartao'),
  ]) {
    final cartao = tipo == TipoDeConta.cartao;
    final conta = await nucleo.salvarConta(
      espaco,
      null,
      DadosDaConta(
        nome: nome,
        tipo: tipo,
        saldoInicial: saldo,
        arquivada: false,
        cor: cor,
        icone: icone,
        diaFechamento: cartao ? 3 : null,
        diaVencimento: cartao ? 10 : null,
        limite: cartao ? 600000 : null,
        contaPagamento: cartao ? contas['Conta corrente'] : null,
      ),
    );
    contas[nome] = conta.id;
  }
  await criarCategoriasPadrao(nucleo, espaco);
  final categorias = {
    for (final c in await nucleo.categorias(espaco)) c.dados.nome: c.id,
  };
  String dia(int atras) =>
      paraIso(DateTime(hoje.year, hoje.month, hoje.day - atras));

  // do mais antigo para o mais novo: a ordem de criacao acompanha a ordem dos dias
  for (final (atras, conta, categoria, valor, descricao)
      in _lancamentos.reversed) {
    await nucleo.salvarLancamento(
      espaco,
      null,
      DadosDoLancamento(
        conta: contas[conta]!,
        categoria: categorias[categoria],
        valor: valor,
        data: dia(atras),
        descricao: descricao,
      ),
    );
  }
  for (final (atras, origem, destino, valor, descricao)
      in _transferencias.reversed) {
    await nucleo.salvarTransferencia(
      espaco,
      null,
      DadosDaTransferencia(
        origem: contas[origem]!,
        destino: contas[destino]!,
        valor: valor,
        data: dia(atras),
        descricao: descricao,
      ),
    );
  }
  await nucleo.parcelar(
    espaco,
    DadosDoLancamento(
      conta: contas['Cartão']!,
      categoria: categorias['Compras'],
      valor: -149900,
      data: dia(20),
      descricao: 'Celular novo',
    ),
    10,
  );
  // a casa de exemplo paga a fatura em dia: as que ja' venceram foram pagas no vencimento pela conta corrente
  final cartao = await nucleo.cartao(contas['Cartão']!, paraIso(hoje));
  for (final fatura in cartao.faturas) {
    if (fatura.situacao != .vencida) continue;
    await nucleo.salvarTransferencia(
      espaco,
      null,
      DadosDaTransferencia(
        origem: contas['Conta corrente']!,
        destino: contas['Cartão']!,
        valor: fatura.restante,
        data: fatura.vencimento,
        descricao: 'Fatura do cartão',
      ),
    );
  }
  for (final (conta, categoria, valor, descricao, atras) in _fixas) {
    final ultima = DateTime(hoje.year, hoje.month, hoje.day - atras);
    await nucleo.salvarContaFixa(
      espaco,
      null,
      DadosDaContaFixa(
        conta: contas[conta]!,
        categoria: categorias[categoria],
        valor: valor,
        descricao: descricao,
        frequencia: .mensal,
        intervalo: 1,
        dia: ultima.day,
        inicio: paraIso(DateTime(ultima.year, ultima.month + 1)),
      ),
    );
  }
  // o plano do mes: um teto para o mes e dois por categoria, e uma meta guardada na poupanca
  final mes = mesIso(hoje);
  await nucleo.definirTeto(espaco, null, 450000, mes);
  await nucleo.definirTeto(espaco, categorias['Mercado'], 90000, mes);
  await nucleo.definirTeto(espaco, categorias['Comer fora'], 15000, mes);
  await nucleo.salvarMeta(
    espaco,
    null,
    DadosDaMeta(
      nome: 'Viagem de férias',
      alvo: 1200000,
      inicio: mesIso(DateTime(hoje.year, hoje.month - 6)),
      prazo: mesIso(DateTime(hoje.year, hoje.month + 12)),
      conta: contas['Poupança']!,
      cor: 'ciano',
      icone: 'cofre',
    ),
  );
}
