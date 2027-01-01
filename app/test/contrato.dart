// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

/// O que o nucleo aceita e o que ele recusa, num roteiro so' para o nucleo de verdade e para o de mentira. O teste de tela
/// roda contra o de mentira: se ele aceitar o que o de verdade recusa, a tela passa no teste e falha na mao de quem usa.
library;

import 'dart:convert';
import 'dart:typed_data';

import 'package:gaiafin/limites.dart';
import 'package:gaiafin/nucleo.dart';

import 'importar_de_mentira.dart';
import 'nucleo_de_mentira.dart';

part 'contrato_cantos.dart';
part 'contrato_guarda.dart';
part 'contrato_registros.dart';

const pin = '28041793';

final casos = [...casosDosRegistros, ...casosDosCantos];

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
  Uint8List arquivo(List<LinhaDoExtrato> linhas) => arquivoCom([('1', linhas)]);

  Uint8List arquivoCom(List<(String, List<LinhaDoExtrato>)> contas) {
    if (n is NucleoDeMentira) {
      return arquivoDeMentira(
        contas: [
          for (final (numero, linhas) in contas)
            ContaDeMentira(numero: numero, linhas: linhas),
        ],
      );
    }
    String corpo(List<LinhaDoExtrato> linhas) => [
      for (final l in linhas)
        '<STMTTRN><TRNTYPE>OTHER<DTPOSTED>${l.data.replaceAll('-', '')}'
            '<TRNAMT>${(l.valor / 100).toStringAsFixed(2)}'
            '${l.fitid == null ? '' : '<FITID>${l.fitid}'}<MEMO>${l.descricao}</STMTTRN>',
    ].join('\n');
    final extratos = [
      for (final (numero, linhas) in contas)
        '<STMTTRNRS><STMTRS><CURDEF>BRL'
            '<BANKACCTFROM><BANKID>1<ACCTID>$numero<ACCTTYPE>CHECKING</BANKACCTFROM>'
            '<BANKTRANLIST>\n${corpo(linhas)}\n</BANKTRANLIST></STMTRS></STMTTRNRS>',
    ].join('\n');
    return utf8.encode(
      'OFXHEADER:100\nDATA:OFXSGML\nVERSION:102\nENCODING:UTF-8\n\n'
      '<OFX><BANKMSGSRSV1>$extratos</BANKMSGSRSV1></OFX>',
    );
  }

  /// Um aviso do aplicativo do banco na conta; devolve o que ficou na caixa dela.
  Future<List<ItemDaCaixa>> aviso(
    String conta, {
    String valor = '10,00',
    String data = '2026-12-05',
    String chave = 'k1',
  }) async {
    await receber(conta, valor: valor, data: data, chave: chave);
    return daCaixa(conta);
  }

  /// O aviso chega [segundos] depois das 15h; devolve `novos repetidos sem-fonte nao-lidos dia-ilegivel`.
  Future<String> receber(
    String conta, {
    String valor = '10,00',
    String data = '2026-12-05',
    String chave = 'k1',
    String? texto,
    int segundos = 0,
  }) async {
    await n.guardarFonte(pacote, conta, 'Banco', ligada: true);
    final r = await n.receberAvisos([
      AvisoDoAparelho(
        pacote: pacote,
        chave: '$conta $chave',
        quandoMs: DateTime.utc(
          2026,
          12,
          5,
          15,
          0,
          segundos,
        ).millisecondsSinceEpoch,
        data: data,
        titulo: 'Compra aprovada',
        texto: texto ?? 'Compra de R\$ $valor em PADARIA',
      ),
    ]);
    return '${r.novos} ${r.repetidos} ${r.semFonte} ${r.naoLidos} ${r.comDiaIlegivel.length}';
  }

  /// Le a linha digitada num espaco com nomes de toda sorte: `valor;duvida;conta;categoria;descricao`.
  Future<String> escrever(
    String linha, {
    bool comValor = false,
    bool comConta = false,
  }) async {
    final carteira = await conta('Carteira');
    await conta('Conta azul');
    final velha = await n.salvarConta(espaco, null, dadosDaConta('Antiga'));
    const d = NaturezaDaCategoria.despesa;
    final mercado = await categoria('Mercado');
    await categoria('Casa e jardim');
    await categoria('Salario', natureza: .receita);
    final some = await categoria('Lazer');
    await lancar(carteira, descricao: 'Pão da esquina', categoria: mercado.id);
    await lancar(await conta('Reserva'), descricao: 'Outro');
    await n.salvarConta(
      espaco,
      velha,
      const DadosDaConta(
        nome: 'Antiga',
        tipo: .corrente,
        saldoInicial: 0,
        arquivada: true,
      ),
    );
    await n.salvarCategoria(
      espaco,
      some,
      const DadosDaCategoria(nome: 'Lazer', natureza: d, arquivada: true),
    );
    await n.excluir(.conta, await conta('Apagada'));
    await (await outroEspaco()).conta('Vizinha');
    final r = await n.interpretar(
      espaco,
      linha,
      comValor: comValor,
      comConta: comConta,
    );
    final contas = {for (final c in await n.contas(espaco)) c.id: c.dados.nome};
    final categorias = {
      for (final c in await n.categorias(espaco)) c.id: c.dados.nome,
    };
    final duvida = r.duvida;
    return [
      r.valor,
      duvida == null ? null : '${duvida.valor} ${duvida.linha}',
      contas[r.conta],
      categorias[r.categoria],
      r.descricao,
    ].map((v) => v ?? '-').join(';');
  }

  Future<List<String>> usadas({bool receitas = false}) async {
    final h = await n.habitos(espaco);
    final nomes = {
      for (final c in await n.categorias(espaco)) c.id: c.dados.nome,
    };
    return [
      for (final id in receitas ? h.receitas : h.despesas) nomes[id] ?? id,
    ];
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
