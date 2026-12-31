// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

/// A importacao do nucleo de mentira no mesmo roteiro do teste da ponte (`crates/fin-ffi/tests/importacao_pela_ponte.rs`):
/// as telas da caixa testadas contra ele veem o que veriam contra o nucleo de verdade.
library;

import 'dart:typed_data';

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

DadosDaConta _conta(String nome, TipoDeConta tipo) {
  final cartao = tipo == TipoDeConta.cartao;
  return DadosDaConta(
    nome: nome,
    tipo: tipo,
    saldoInicial: 0,
    arquivada: false,
    diaFechamento: cartao ? 3 : null,
    diaVencimento: cartao ? 10 : null,
  );
}

DestinoDaConta _destino(int indice, String conta) =>
    DestinoDaConta(indice: indice, conta: conta, comoReais: false);

/// As mesmas linhas da amostra `ofx_duas_contas.ofx` do leitor.
final Uint8List _duasContas = arquivoDeMentira(
  contas: const [
    ContaDeMentira(
      numero: '111-1',
      linhas: [
        LinhaDoExtrato(
          data: '2026-12-08',
          valor: -1000,
          descricao: 'CAFE',
          fitid: 'C1',
        ),
        LinhaDoExtrato(
          data: '2026-12-08',
          valor: -1000,
          descricao: 'CAFE',
          fitid: 'C1',
        ),
      ],
    ),
    ContaDeMentira(
      numero: 'CARTAO-9876',
      tipo: TipoNoArquivo.cartao,
      saldo: -120050,
      linhas: [
        LinhaDoExtrato(
          data: '2026-12-09',
          valor: -8990,
          descricao: 'LOJA ONLINE',
          fitid: 'K1',
        ),
        LinhaDoExtrato(
          data: '2026-12-10',
          valor: 50000,
          descricao: 'PAGAMENTO FATURA',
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

  test('sem sessao nada e lido', () async {
    await n.fechar();
    expect(await _codigo(n.lerArquivo(espaco, _duasContas)), 'sessao.fechada');
    expect(await _codigo(n.caixa(espaco)), 'sessao.fechada');
  });

  test(
    'arquivo de duas contas vai para a caixa e o repetido so conta',
    () async {
      final corrente = (await n.salvarConta(
        espaco,
        null,
        _conta('Corrente', TipoDeConta.corrente),
      )).id;
      final visa = (await n.salvarConta(
        espaco,
        null,
        _conta('Visa', TipoDeConta.cartao),
      )).id;
      final mercado = (await n.salvarCategoria(
        espaco,
        null,
        const DadosDaCategoria(
          nome: 'Mercado',
          natureza: NaturezaDaCategoria.despesa,
          arquivada: false,
        ),
      )).id;
      final digitado = (await n.salvarLancamento(
        espaco,
        null,
        DadosDoLancamento(
          conta: visa,
          valor: 50000,
          data: '2026-12-09',
          descricao: 'paguei a fatura',
        ),
      )).id;

      final lido = await n.lerArquivo(espaco, _duasContas);
      expect(lido.formato, FormatoDoArquivo.ofx);
      expect(lido.planilha, isNull);
      expect(lido.jaImportado, isEmpty);
      expect(
        [
          for (final c in lido.contas)
            (c.numero, c.tipo, c.linhas, c.de, c.ate, c.saldo, c.contaLembrada),
        ],
        [
          (
            '111-1',
            TipoNoArquivo.corrente,
            2,
            '2026-12-08',
            '2026-12-08',
            null,
            null,
          ),
          (
            'CARTAO-9876',
            TipoNoArquivo.cartao,
            2,
            '2026-12-09',
            '2026-12-10',
            -120050,
            null,
          ),
        ],
      );

      for (final ruim in [
        <DestinoDaConta>[],
        [_destino(2, corrente)],
        [_destino(0, corrente), _destino(0, visa)],
      ]) {
        expect(
          await _codigo(n.importarArquivo(espaco, _duasContas, null, ruim)),
          'importar.destino',
        );
      }
      expect(await n.itensNaCaixa(espaco), 0);

      final feitas = await n.importarArquivo(espaco, _duasContas, null, [
        _destino(1, visa),
        _destino(0, corrente),
      ]);
      expect(
        [
          for (final r in feitas)
            (r.conta, r.formato, r.lidas, r.novas, r.repetidas),
        ],
        [
          (visa, FormatoDoArquivo.ofx, 2, 2, 0),
          (corrente, FormatoDoArquivo.ofx, 2, 2, 0),
        ],
      );
      expect(await n.itensNaCaixa(espaco), 4);

      final deNovo = await n.lerArquivo(espaco, _duasContas);
      expect(deNovo.jaImportado, hasLength(2));
      expect(
        [for (final c in deNovo.contas) c.contaLembrada],
        [corrente, visa],
      );
      final repetido = await n.importarArquivo(espaco, _duasContas, null, [
        _destino(0, corrente),
        _destino(1, visa),
      ]);
      expect(
        [for (final r in repetido) (r.novas, r.repetidas)],
        [(0, 2), (0, 2)],
      );
      expect(await n.itensNaCaixa(espaco), 4);

      final regra = await n.salvarRegra(espaco, null, ' Café ', mercado);
      expect(regra.contem, 'cafe');
      expect(await n.salvarRegra(espaco, regra, 'CAFE', mercado), regra);
      expect(
        await _codigo(n.salvarRegra(espaco, null, 'x', mercado)),
        'texto.invalido',
      );

      final itens = await n.caixa(espaco);
      expect(
        [for (final i in itens) (i.data, i.valor, i.descricao, i.categoria)],
        [
          ('2026-12-10', 50000, 'PAGAMENTO FATURA', null),
          ('2026-12-09', -8990, 'LOJA ONLINE', null),
          ('2026-12-08', -1000, 'CAFE', mercado),
          ('2026-12-08', -1000, 'CAFE', mercado),
        ],
      );
      expect([for (final m in itens[0].candidatos) m.id], [digitado]);
      expect(itens.skip(1).every((i) => i.candidatos.isEmpty), isTrue);

      final casado = await n.casarItem(itens[0].id, digitado);
      expect((casado.id, casado.descricao), (digitado, 'paguei a fatura'));
      expect(
        await _codigo(n.casarItem(itens[1].id, digitado)),
        'importar.nao_casa',
      );
      final sem = await n.confirmarItem(
        itens[2].id,
        const AjusteDoItem(descricao: 'cafe da esquina'),
      );
      expect(
        (sem.conta, sem.categoria, sem.valor, sem.descricao),
        (corrente, null, -1000, 'cafe da esquina'),
      );
      final lote = await n.confirmarItens([itens[3].id]);
      expect(lote.single.categoria, mercado);
      await n.descartarItem(itens[1].id);
      expect(
        await _codigo(n.confirmarItem(itens[1].id, const AjusteDoItem())),
        'registro.nao_encontrado',
      );
      expect(await n.itensNaCaixa(espaco), 0);

      await n.excluir(TipoDeRegistro.regra, regra.id);
      expect(await n.regras(espaco), isEmpty);
      await n.restaurar(TipoDeRegistro.regra, regra.id);
      expect(await n.regras(espaco), [regra]);
    },
  );

  test('confirmar em lote e tudo ou nada', () async {
    final corrente = (await n.salvarConta(
      espaco,
      null,
      _conta('Corrente', TipoDeConta.corrente),
    )).id;
    await n.importarArquivo(espaco, _duasContas, null, [_destino(0, corrente)]);
    final itens = await n.caixa(espaco);
    await n.descartarItem(itens[1].id);
    expect(
      await _codigo(n.confirmarItens([itens[0].id, itens[1].id])),
      'registro.nao_encontrado',
    );
    expect(await n.itensNaCaixa(espaco), 1);
    expect(n.lancados, isEmpty);
  });

  test('planilha usa o palpite, lembra o molde e aceita o escolhido', () async {
    final corrente = (await n.salvarConta(
      espaco,
      null,
      _conta('Corrente', TipoDeConta.corrente),
    )).id;
    final planilha = arquivoDeMentira(
      campos: const ['Data', 'Lançamento', 'Valor'],
      contas: const [
        ContaDeMentira(
          tipo: TipoNoArquivo.desconhecida,
          linhas: [
            LinhaDoExtrato(
              data: '2026-12-02',
              valor: -123456,
              descricao: 'MERCADO',
            ),
          ],
        ),
      ],
      naoLidas: const [
        NaoLida(
          onde: 3,
          motivo: MotivoDaNaoLida.saldo,
          texto: 'SALDO ANTERIOR',
        ),
      ],
    );
    final lido = await n.lerArquivo(espaco, planilha);
    expect(lido.formato, FormatoDoArquivo.planilha);
    expect(lido.planilha?.origem, OrigemDoMolde.palpite);
    expect(lido.planilha?.assinatura, 'data|lancamento|valor');
    final feita = await n.importarArquivo(espaco, planilha, null, [
      _destino(0, corrente),
    ]);
    expect((feita.single.novas, feita.single.naoLidas.length), (1, 1));
    final deNovo = await n.lerArquivo(espaco, planilha);
    expect(deNovo.planilha?.origem, OrigemDoMolde.lembrado);
    expect(deNovo.contas.single.contaLembrada, isNull);

    final invertido = MoldeDaPlanilha(
      separador: ';',
      decimalVirgula: true,
      dataAnoPrimeiro: false,
      colunaData: 0,
      colunasDescricao: Uint32List.fromList([1]),
      colunaValor: 2,
      inverter: true,
    );
    final escolhido = await n.lerArquivo(espaco, planilha, molde: invertido);
    expect(escolhido.planilha?.origem, OrigemDoMolde.escolhido);
    for (final ruim in [
      MoldeDaPlanilha(
        separador: ';;',
        decimalVirgula: true,
        dataAnoPrimeiro: false,
        colunaData: 0,
        colunasDescricao: Uint32List.fromList([1]),
        colunaValor: 2,
        inverter: false,
      ),
      MoldeDaPlanilha(
        separador: ';',
        decimalVirgula: true,
        dataAnoPrimeiro: false,
        colunaData: 0,
        colunasDescricao: Uint32List.fromList([1]),
        colunaValor: 2,
        colunaDebito: 3,
        inverter: false,
      ),
      MoldeDaPlanilha(
        separador: ';',
        decimalVirgula: true,
        dataAnoPrimeiro: false,
        colunaData: 0,
        colunasDescricao: Uint32List(0),
        colunaValor: 2,
        inverter: false,
      ),
    ]) {
      expect(
        await _codigo(n.lerArquivo(espaco, planilha, molde: ruim)),
        'importar.molde',
      );
    }
    expect(
      await _codigo(
        n.lerArquivo(espaco, Uint8List.fromList('ola, mundo'.codeUnits)),
      ),
      'importar.nao_e_extrato',
    );
  });
}
