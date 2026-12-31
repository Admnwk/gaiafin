// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

/// A conta da importacao do nucleo de mentira contra os vetores do nucleo de verdade: as duas nao podem divergir.
library;

import 'dart:convert';
import 'dart:io';

import 'package:flutter_test/flutter_test.dart';

import 'importar_de_mentira.dart';

/// Os nomes dos vetores viram identificadores crescentes na ordem em que aparecem, como no teste do nucleo.
class _Nomes {
  final _ids = <String, String>{};

  String id(String nome) => _ids.putIfAbsent(
    nome,
    () => 'id${(_ids.length + 1).toString().padLeft(3, '0')}',
  );

  String nome(String id) => _ids.entries.firstWhere((e) => e.value == id).key;
}

void main() {
  final vetores = jsonDecode(
    File('../crates/fin-tipos/tests/vetores/importar.json').readAsStringSync(),
  ) as Map<String, dynamic>;
  List<Map<String, dynamic>> lista(Object? v) =>
      (v as List).cast<Map<String, dynamic>>();

  test('o planejamento bate com todos os vetores', () {
    final casos = lista(vetores['planejar']);
    expect(casos.length, greaterThanOrEqualTo(12));
    for (final v in casos) {
      final nomes = _Nomes();
      final plano = planejar(
        [
          for (final l in lista(v['linhas']))
            LinhaDoExtrato(
              data: l['data'] as String,
              valor: l['valor'] as int,
              descricao: l['descricao'] as String,
              fitid: l['fitid'] as String?,
            ),
        ],
        [
          for (final j in lista(v['vistas']))
            JaVista(fitid: j['fitid'] as String?, chave: j['chave'] as String),
        ],
      );
      final manuais = [
        for (final m in lista(v['manuais']))
          Opcao(
            id: nomes.id(m['id'] as String),
            data: m['data'] as String,
            valor: m['valor'] as int,
          ),
      ];
      // so' a linha nova pergunta se ja' foi lancada, como na caixa
      final oferecidos = jaLancados([
        for (final (i, l) in lista(v['linhas']).indexed)
          if (plano[i].destino == Destino.nova)
            (l['data'] as String, l['valor'] as int),
      ], manuais).iterator;
      List<String> candidatos(Planejada p) {
        if (p.destino != Destino.nova) return const [];
        oferecidos.moveNext();
        return [for (final c in oferecidos.current) nomes.nome(c)];
      }

      final obtido = [
        for (final p in plano)
          {
            'fitid': p.fitid,
            'chave': p.chave,
            'destino': p.destino.name,
            'candidatos': candidatos(p),
          },
      ];
      expect(obtido, v['espera'], reason: v['nome'] as String);
    }
  });

  test('o mais perto bate com todos os vetores', () {
    final casos = lista(vetores['perto']);
    expect(casos.length, greaterThanOrEqualTo(4));
    for (final v in casos) {
      final nomes = _Nomes();
      final opcoes = [
        for (final o in lista(v['opcoes']))
          Opcao(
            id: nomes.id(o['id'] as String),
            data: o['data'] as String,
            valor: o['valor'] as int,
          ),
      ];
      // a ordem de entrada nao muda a saida
      for (final entrada in [opcoes, opcoes.reversed]) {
        final obtido = [
          for (final id in maisPerto(
            v['data'] as String,
            v['valor'] as int,
            entrada,
          ))
            nomes.nome(id),
        ];
        expect(obtido, v['espera'], reason: v['nome'] as String);
      }
    }
  });

  test('a categoria sugerida bate com todos os vetores', () {
    final casos = lista(vetores['regras']);
    expect(casos.length, greaterThanOrEqualTo(6));
    for (final v in casos) {
      final nomes = _Nomes();
      final regras = [
        for (final r in lista(v['regras']))
          RegraDeMentira(
            id: nomes.id(r['id'] as String),
            contem: r['contem'] as String,
            categoria: r['categoria'] as String,
            alteradoEm: r['alterado_em'] as int,
          ),
      ];
      expect(
        categoriaSugerida(v['descricao'] as String, regras),
        v['espera'],
        reason: v['nome'] as String,
      );
    }
  });

  test('regra excluida nao sugere', () {
    const viva = RegraDeMentira(
      id: 'id001',
      contem: 'padaria',
      categoria: 'comida',
      alteradoEm: 1,
    );
    const excluida = RegraDeMentira(
      id: 'id002',
      contem: 'padaria sao',
      categoria: 'outra',
      alteradoEm: 2,
      excluida: true,
    );
    expect(categoriaSugerida('PADARIA SÃO JOÃO', [viva, excluida]), 'comida');
    expect(categoriaSugerida('PADARIA', [excluida]), isNull);
  });
}
