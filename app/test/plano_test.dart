// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

/// O plano do nucleo de mentira contra os vetores do nucleo de verdade: as duas contas nao podem divergir.
library;

import 'dart:convert';
import 'dart:io';

import 'package:flutter_test/flutter_test.dart';
import 'package:gaiafin/ponte/api.dart';

import 'nucleo_de_mentira.dart';
import 'plano_de_mentira.dart';

const _situacaoDaCategoria = {
  SituacaoDaCategoria.semTeto: 'sem_teto',
  SituacaoDaCategoria.folga: 'folga',
  SituacaoDaCategoria.perto: 'perto',
  SituacaoDaCategoria.estourou: 'estourou',
};

const _situacaoDaMeta = {
  SituacaoDaMeta.concluida: 'concluida',
  SituacaoDaMeta.adiantada: 'adiantada',
  SituacaoDaMeta.emDia: 'em_dia',
  SituacaoDaMeta.atrasada: 'atrasada',
};

EntradaDePlano _entrada(Map<String, dynamic> v) => EntradaDePlano(
  hoje: v['hoje'] as String,
  teto: v['teto'] as int?,
  entradasLancadas: v['entradas_lancadas'] as int,
  entradasPrevistas: v['entradas_previstas'] as int,
  categorias: [
    for (final c in (v['categorias'] as List).cast<Map<String, dynamic>>())
      GastoDeCategoria(
        categoria: c['categoria'] as String?,
        teto: c['teto'] as int?,
        lancado: c['lancado'] as int,
        previsto: c['previsto'] as int,
      ),
  ],
  metas: [
    for (final m in (v['metas'] as List).cast<Map<String, dynamic>>())
      MetaDePlano(
        meta: m['meta'] as String,
        alvo: m['alvo'] as int,
        inicio: m['inicio'] as String,
        prazo: m['prazo'] as String,
        saldoAnterior: m['saldo_anterior'] as int,
        saldoHoje: m['saldo_hoje'] as int,
      ),
  ],
);

Map<String, dynamic> _comoNoVetor(PlanoDoMes p) => {
  'base': p.base,
  'origem': switch (p.origem) {
    null => null,
    Origem.teto => 'teto',
    Origem.renda => 'renda',
  },
  'sobra': p.sobra,
  'dias': p.dias,
  'por_dia': p.porDia,
  'teto_acima_da_renda': p.tetoAcimaDaRenda,
  'categorias': [
    for (final c in p.categorias)
      {
        'categoria': c.categoria,
        'gasto': c.gasto,
        'situacao': _situacaoDaCategoria[c.situacao],
      },
  ],
  'metas': [
    for (final m in p.metas)
      {
        'meta': m.meta,
        'sugerido': m.sugerido,
        'feito': m.feito,
        'falta': m.falta,
        'situacao': _situacaoDaMeta[m.situacao],
      },
  ],
};

void main() {
  // o teste roda a partir de app/; os vetores moram no nucleo
  final arquivo = File('../crates/fin-tipos/tests/vetores/plano.json');
  final vetores = (jsonDecode(arquivo.readAsStringSync()) as List)
      .cast<Map<String, dynamic>>();

  test('ha vetores para conferir', () {
    expect(vetores.length, greaterThanOrEqualTo(11));
  });

  test('o nucleo de mentira junta o mes como o de verdade (mesmo caso do ffi_smoke)', () async {
    final n = NucleoDeMentira();
    await n.criarGuarda('13579024', TipoDeSegredo.pin);
    final casa = (await n.criarEspaco('Casa', TipoDeEspaco.pessoal)).id;
    DadosDaConta conta(String nome, TipoDeConta tipo) =>
        DadosDaConta(nome: nome, tipo: tipo, saldoInicial: 0, arquivada: false);
    final corrente = await n.salvarConta(
      casa,
      null,
      conta('Corrente', TipoDeConta.corrente),
    );
    final reserva = await n.salvarConta(
      casa,
      null,
      conta('Reserva', TipoDeConta.poupanca),
    );
    final mercado = await n.salvarCategoria(
      casa,
      null,
      const DadosDaCategoria(
        nome: 'Mercado',
        natureza: NaturezaDaCategoria.despesa,
        arquivada: false,
      ),
    );
    await n.salvarLancamento(
      casa,
      null,
      DadosDoLancamento(
        conta: corrente.id,
        categoria: mercado.id,
        valor: -90000,
        data: '2026-12-02',
        descricao: 'feira',
      ),
    );
    final global = await n.definirTeto(casa, null, 300000, '2026-12');
    final trocado = await n.definirTeto(casa, null, 400000, '2026-12');
    expect(trocado.id, global.id);
    await expectLater(
      n.definirTeto(casa, mercado.id, 0, '2026-12'),
      throwsA(isA<Falha>().having((f) => f.codigo, 'codigo', 'teto.valor')),
    );
    await n.definirTeto(casa, mercado.id, 100000, '2026-12');
    final dados = DadosDaMeta(
      nome: 'Viagem',
      alvo: 120000,
      inicio: '2026-12',
      prazo: '2027-11',
      conta: reserva.id,
    );
    await n.salvarMeta(casa, null, dados);
    await expectLater(
      n.salvarMeta(casa, null, dados),
      throwsA(
        isA<Falha>().having((f) => f.codigo, 'codigo', 'registro.em_uso'),
      ),
    );

    final p = await n.plano(casa, '2026-12-17');
    expect(p.origem, Origem.teto);
    expect(p.base, 400000);
    expect(p.categorias.single.gasto, 90000);
    expect(p.categorias.single.situacao, SituacaoDaCategoria.perto);
    expect(p.metas.single.sugerido, 10000);
    expect(p.sobra, 300000);
    expect(p.porDia, 20000);
  });

  for (final v in vetores) {
    test('vetor: ${v['nome']}', () {
      expect(_comoNoVetor(calcularPlano(_entrada(v))), v['espera']);
    });
  }
}
