// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

/// A conta do plano do mes para o nucleo de mentira: a mesma de `fin-tipos::PlanoDoMes::calcular`, conferida
/// pelos mesmos vetores (`crates/fin-tipos/tests/vetores/plano.json`, em `plano_test.dart`).
library;

import 'package:gaiafin/ponte/api.dart';

/// O gasto do mes de uma categoria (mae), em centavos positivos.
class GastoDeCategoria {
  const GastoDeCategoria({
    required this.categoria,
    required this.teto,
    required this.lancado,
    required this.previsto,
  });

  final String? categoria;
  final int? teto;
  final int lancado;
  final int previsto;
}

/// Uma meta, com o saldo da conta dela no fim do mes anterior e hoje.
class MetaDePlano {
  const MetaDePlano({
    required this.meta,
    required this.alvo,
    required this.inicio,
    required this.prazo,
    required this.saldoAnterior,
    required this.saldoHoje,
  });

  final String meta;
  final int alvo;
  final String inicio;
  final String prazo;
  final int saldoAnterior;
  final int saldoHoje;
}

/// O que entra na conta: o dia de hoje e as somas do mes dele.
class EntradaDePlano {
  const EntradaDePlano({
    required this.hoje,
    required this.teto,
    required this.entradasLancadas,
    required this.entradasPrevistas,
    required this.categorias,
    required this.metas,
  });

  final String hoje;
  final int? teto;
  final int entradasLancadas;
  final int entradasPrevistas;
  final List<GastoDeCategoria> categorias;
  final List<MetaDePlano> metas;
}

int _meses(String mes) =>
    int.parse(mes.substring(0, 4)) * 12 + int.parse(mes.substring(5, 7)) - 1;

/// `valor * numerador / denominador`, com o meio arredondado para o par (como `Dinheiro::fracao`).
int _fracao(int valor, int numerador, int denominador) {
  final produto = valor * numerador;
  final piso = produto ~/ denominador;
  final dobroDoResto = (produto % denominador) * 2;
  final sobe =
      dobroDoResto > denominador || (dobroDoResto == denominador && piso.isOdd);
  return sobe ? piso + 1 : piso;
}

SituacaoDaCategoria _situacaoDaCategoria(int gasto, int? teto) {
  if (teto == null) return SituacaoDaCategoria.semTeto;
  if (gasto * 100 >= teto * 100) return SituacaoDaCategoria.estourou;
  if (gasto * 100 >= teto * 80) return SituacaoDaCategoria.perto;
  return SituacaoDaCategoria.folga;
}

MetaNoPlano _metaNoMes(MetaDePlano m, String mes) {
  final feito = (m.saldoHoje - m.saldoAnterior).clamp(0, 1 << 62);
  if (m.saldoHoje >= m.alvo) {
    return MetaNoPlano(
      meta: m.meta,
      guardado: m.saldoHoje,
      sugerido: 0,
      feito: feito,
      falta: 0,
      situacao: SituacaoDaMeta.concluida,
    );
  }
  final faltava = (m.alvo - m.saldoAnterior).clamp(0, 1 << 62);
  final mesesQueFaltam = _meses(m.prazo) - _meses(mes) + 1;
  final sugerido = mesesQueFaltam <= 0
      ? faltava
      : (faltava + mesesQueFaltam - 1) ~/ mesesQueFaltam;
  final falta = (sugerido - feito).clamp(0, 1 << 62);
  final SituacaoDaMeta situacao;
  if (mesesQueFaltam <= 0) {
    situacao = SituacaoDaMeta.atrasada;
  } else {
    final total = _meses(m.prazo) - _meses(m.inicio) + 1;
    final decorridos = (_meses(mes) - _meses(m.inicio) + 1).clamp(0, total);
    final esperadoNeste = _fracao(m.alvo, decorridos, total);
    final esperadoNoAnterior = _fracao(
      m.alvo,
      (decorridos - 1).clamp(0, total),
      total,
    );
    situacao = m.saldoHoje > esperadoNeste
        ? SituacaoDaMeta.adiantada
        : m.saldoHoje >= esperadoNoAnterior
        ? SituacaoDaMeta.emDia
        : SituacaoDaMeta.atrasada;
  }
  return MetaNoPlano(
    meta: m.meta,
    guardado: m.saldoHoje,
    sugerido: sugerido,
    feito: feito,
    falta: falta,
    situacao: situacao,
  );
}

/// A conta do plano.
PlanoDoMes calcularPlano(EntradaDePlano e) {
  final ano = int.parse(e.hoje.substring(0, 4));
  final mesDoAno = int.parse(e.hoje.substring(5, 7));
  final dia = int.parse(e.hoje.substring(8, 10));
  final dias = DateTime.utc(ano, mesDoAno + 1, 0).day - dia + 1;
  final mes = e.hoje.substring(0, 7);

  final categorias = [
    for (final c in e.categorias)
      CategoriaNoPlano(
        categoria: c.categoria,
        teto: c.teto,
        gasto: c.lancado + c.previsto,
        situacao: _situacaoDaCategoria(c.lancado + c.previsto, c.teto),
      ),
  ];
  final metas = [for (final m in e.metas) _metaNoMes(m, mes)];
  final renda = e.entradasLancadas + e.entradasPrevistas;
  final teto = e.teto;
  final int? base;
  final Origem? origem;
  if (teto != null) {
    (base, origem) = (teto, Origem.teto);
  } else if (renda > 0) {
    (base, origem) = (renda, Origem.renda);
  } else {
    (base, origem) = (null, null);
  }
  final gasto = categorias.fold(0, (s, c) => s + c.gasto);
  final faltaNasMetas = metas.fold(0, (s, m) => s + m.falta);
  final sobra = base == null ? null : base - gasto - faltaNasMetas;
  return PlanoDoMes(
    base: base,
    origem: origem,
    rendaPrevista: renda,
    sobra: sobra,
    dias: dias,
    porDia: sobra != null && sobra > 0 ? sobra ~/ dias : null,
    tetoAcimaDaRenda: teto != null && renda > 0 && teto > renda,
    categorias: categorias,
    metas: metas,
  );
}
