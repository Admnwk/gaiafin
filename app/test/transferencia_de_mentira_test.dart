// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

/// A linha do extrato que e' transferencia no nucleo de mentira, no mesmo roteiro do teste da ponte
/// (`crates/fin-ffi/tests/transferencia_pela_ponte.rs`): as telas testadas contra ele veem o que veriam contra o
/// nucleo de verdade.
library;

import 'package:flutter_test/flutter_test.dart';
import 'package:gaiafin/nucleo.dart';

import 'importar_de_mentira.dart';
import 'nucleo_de_mentira.dart';

Future<String> _codigo(Future<Object?> chamada) async {
  try {
    await chamada;
  } on Falha catch (f) {
    return f.codigo;
  }
  fail('tem de falhar');
}

/// As mesmas linhas do OFX do teste da ponte: o pagamento da fatura sai da corrente e entra no cartao.
final _osDoisLados = arquivoDeMentira(
  contas: const [
    ContaDeMentira(
      numero: '111-1',
      linhas: [
        LinhaDoExtrato(
          data: '2026-12-10',
          valor: -50000,
          descricao: 'PAGAMENTO FATURA',
          fitid: 'C1',
        ),
        LinhaDoExtrato(
          data: '2026-12-11',
          valor: -8000,
          descricao: 'TED RESERVA',
          fitid: 'C2',
        ),
      ],
    ),
    ContaDeMentira(
      numero: 'CARTAO-1',
      tipo: TipoNoArquivo.cartao,
      linhas: [
        LinhaDoExtrato(
          data: '2026-12-11',
          valor: 50000,
          descricao: 'PAGAMENTO RECEBIDO',
          fitid: 'K1',
        ),
        LinhaDoExtrato(
          data: '2026-12-12',
          valor: 2000,
          descricao: 'ESTORNO',
          fitid: 'K2',
        ),
      ],
    ),
  ],
);

void main() {
  late NucleoDeMentira n;
  late String espaco;

  setUp(() async {
    n = NucleoDeMentira();
    await n.criarGuarda('13579024', TipoDeSegredo.pin);
    espaco = (await n.criarEspaco('Casa', TipoDeEspaco.pessoal)).id;
  });

  Future<String> conta(String nome, TipoDeConta tipo) async {
    final cartao = tipo == TipoDeConta.cartao;
    return (await n.salvarConta(
      espaco,
      null,
      DadosDaConta(
        nome: nome,
        tipo: tipo,
        saldoInicial: 0,
        arquivada: false,
        diaFechamento: cartao ? 3 : null,
        diaVencimento: cartao ? 10 : null,
      ),
    )).id;
  }

  Future<void> importar(String corrente, String cartao) =>
      n.importarArquivo(espaco, _osDoisLados, null, [
        DestinoDaConta(indice: 0, conta: corrente, comoReais: false),
        DestinoDaConta(indice: 1, conta: cartao, comoReais: false),
      ]);

  Future<ItemDaCaixa> item(String descricao) async =>
      (await n.caixa(espaco)).firstWhere((i) => i.descricao == descricao);

  test(
    'os dois extratos viram par e a transferencia feita e oferecida',
    () async {
      final corrente = await conta('Corrente', TipoDeConta.corrente);
      final cartao = await conta('Cartao', TipoDeConta.cartao);
      final reserva = await conta('Reserva', TipoDeConta.poupanca);
      final guardar = await n.salvarTransferencia(
        espaco,
        null,
        DadosDaTransferencia(
          origem: corrente,
          destino: reserva,
          valor: 8000,
          data: '2026-12-11',
          descricao: 'guardar',
        ),
      );
      await importar(corrente, cartao);
      expect(await n.itensNaCaixa(espaco), 4);

      final pagamento = await item('PAGAMENTO FATURA');
      final recebido = await item('PAGAMENTO RECEBIDO');
      final ted = await item('TED RESERVA');
      final par = pagamento.pares.single;
      expect(
        (par.id, par.conta, par.data, par.valor, par.descricao),
        (recebido.id, cartao, '2026-12-11', 50000, 'PAGAMENTO RECEBIDO'),
      );
      expect(recebido.pares.single.id, pagamento.id);
      expect(pagamento.transferencias, isEmpty);
      expect(ted.transferencias, [guardar]);
      expect(ted.pares, isEmpty);

      final estorno = await item('ESTORNO');
      expect(
        await _codigo(n.parearItens(pagamento.id, estorno.id)),
        'importar.nao_casa',
      );
      final feita = await n.parearItens(recebido.id, pagamento.id);
      expect(feita.transferencia, isTrue);
      expect(
        (feita.conta, feita.destino, feita.valor, feita.data),
        (corrente, cartao, 50000, '2026-12-10'),
      );
      expect(
        await _codigo(n.parearItens(recebido.id, pagamento.id)),
        'registro.nao_encontrado',
      );

      expect(
        await _codigo(n.casarTransferencia(estorno.id, guardar.id)),
        'importar.nao_casa',
      );
      expect(await n.casarTransferencia(ted.id, guardar.id), guardar);

      expect(
        await _codigo(n.transferirItem(estorno.id, cartao)),
        'transferencia.mesma_conta',
      );
      expect(
        await _codigo(n.transferirItem(estorno.id, espaco)),
        'registro.referencia',
      );
      final devolvido = await n.transferirItem(
        estorno.id,
        corrente,
        data: '2026-12-13',
        descricao: 'Devolucao',
      );
      expect(
        (
          devolvido.conta,
          devolvido.destino,
          devolvido.valor,
          devolvido.data,
          devolvido.descricao,
        ),
        (corrente, cartao, 2000, '2026-12-13', 'Devolucao'),
      );
      expect(await n.itensNaCaixa(espaco), 0);

      // o mesmo arquivo de novo: nada volta
      await importar(corrente, cartao);
      expect(await n.itensNaCaixa(espaco), 0);
    },
  );
}
