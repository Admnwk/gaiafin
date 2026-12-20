// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

/// A conta da importacao para o nucleo de mentira: a mesma de `fin-tipos::importar` (`planejar`,
/// `categoria_sugerida`, `mais_perto`), conferida pelos mesmos vetores (`crates/fin-tipos/tests/vetores/importar.json`, em
/// `importar_test.dart`).
library;

/// Quantos dias para cada lado o "ja' lancado?" procura.
const janelaDoJaLancado = 3;

/// Uma linha do extrato, na ordem do arquivo.
class LinhaDoExtrato {
  const LinhaDoExtrato({
    required this.data,
    required this.valor,
    required this.descricao,
    this.fitid,
  });

  final String data;
  final int valor;
  final String descricao;
  final String? fitid;
}

/// A identidade de uma linha que a conta ja' viu (lancamento vivo ou excluido, item da caixa em qualquer situacao).
class JaVista {
  const JaVista({required this.fitid, required this.chave});

  final String? fitid;
  final String chave;
}

/// Um lancamento digitado sem identidade de banco.
class Manual {
  const Manual({required this.id, required this.data, required this.valor});

  final String id;
  final String data;
  final int valor;
}

enum Destino { nova, repetida, instavel }

class Planejada {
  const Planejada({
    required this.fitid,
    required this.chave,
    required this.destino,
    required this.candidatos,
  });

  final String? fitid;
  final String chave;
  final Destino destino;
  final List<String> candidatos;
}

/// Uma regra de categoria como a conta a ve.
class RegraDeMentira {
  const RegraDeMentira({
    required this.id,
    required this.contem,
    required this.categoria,
    required this.alteradoEm,
    this.excluida = false,
  });

  final String id;
  final String contem;
  final String categoria;
  final int alteradoEm;
  final bool excluida;
}

const _comAcento = 'áàâãäåéèêëíìîïóòôõöúùûüçñ';
const _semAcento = 'aaaaaaeeeeiiiiooooouuuucn';

/// Como `fin-tipos::texto::dobrar`: minusculas, sem acento, sem a marca de acento escrita separada.
String dobrar(String texto) {
  final saida = StringBuffer();
  for (final r in texto.toLowerCase().runes) {
    if (r >= 0x300 && r <= 0x36F) continue;
    final letra = String.fromCharCode(r);
    final i = _comAcento.indexOf(letra);
    saida.write(i < 0 ? letra : _semAcento[i]);
  }
  return saida.toString();
}

/// `AAAA-MM-DD|centavos|descricao dobrada`.
String chave(String data, int valor, String descricao) =>
    '$data|$valor|${dobrar(descricao)}';

String _naOrdem(String base, Map<String, int> vezes) {
  final vez = (vezes[base] ?? 0) + 1;
  vezes[base] = vez;
  return vez == 1 ? base : '$base#$vez';
}

DateTime _dia(String iso) => DateTime.utc(
  int.parse(iso.substring(0, 4)),
  int.parse(iso.substring(5, 7)),
  int.parse(iso.substring(8, 10)),
);

/// O destino de cada linha, na ordem do arquivo (as regras estao em `fin-tipos::importar::planejar`).
List<Planejada> planejar(
  List<LinhaDoExtrato> linhas,
  List<JaVista> vistas,
  List<Manual> manuais,
) {
  final vezesDoFitid = <String, int>{};
  final vezesDaChave = <String, int>{};
  final bases = [for (final l in linhas) chave(l.data, l.valor, l.descricao)];
  final fitids = <String?>[];
  final chaves = <String>[];
  for (var i = 0; i < linhas.length; i++) {
    final f = linhas[i].fitid;
    fitids.add(f == null ? null : _naOrdem(f, vezesDoFitid));
    chaves.add(_naOrdem(bases[i], vezesDaChave));
  }
  final fitidsDoArquivo = fitids.whereType<String>().toSet();
  final fitidsVistos = vistas.map((v) => v.fitid).whereType<String>().toSet();
  final porChave = <String, List<String?>>{};
  for (final v in vistas) {
    porChave.putIfAbsent(v.chave, () => []).add(v.fitid);
  }

  final destinos = <Destino>[];
  for (var i = 0; i < linhas.length; i++) {
    final fitid = fitids[i];
    final daChave = porChave[chaves[i]];
    if (fitid != null && fitidsVistos.contains(fitid)) {
      destinos.add(Destino.repetida);
    } else if (daChave == null) {
      destinos.add(Destino.nova);
    } else if (fitid == null || daChave.any((f) => f == null)) {
      destinos.add(Destino.repetida);
    } else if (daChave.whereType<String>().any(fitidsDoArquivo.contains)) {
      destinos.add(Destino.nova);
    } else {
      destinos.add(Destino.instavel);
    }
  }

  final tomadas = {...vistas.map((v) => v.chave), ...chaves};
  for (var i = 0; i < linhas.length; i++) {
    if (destinos[i] == Destino.nova && porChave.containsKey(chaves[i])) {
      var n = 2;
      while (tomadas.contains('${bases[i]}#$n')) {
        n++;
      }
      chaves[i] = '${bases[i]}#$n';
      tomadas.add(chaves[i]);
    }
  }

  final candidatos = _candidatos(linhas, destinos, manuais);
  return [
    for (var i = 0; i < linhas.length; i++)
      Planejada(
        fitid: fitids[i],
        chave: chaves[i],
        destino: destinos[i],
        candidatos: candidatos[i],
      ),
  ];
}

class _Par {
  const _Par(this.dias, this.linha, this.data, this.id, this.manual);

  final int dias;
  final int linha;
  final String data;
  final String id;
  final int manual;
}

List<List<String>> _candidatos(
  List<LinhaDoExtrato> linhas,
  List<Destino> destinos,
  List<Manual> manuais,
) {
  final pares = <_Par>[];
  for (var i = 0; i < linhas.length; i++) {
    if (destinos[i] != Destino.nova) continue;
    for (var j = 0; j < manuais.length; j++) {
      final m = manuais[j];
      final dias = _dia(m.data).difference(_dia(linhas[i].data)).inDays.abs();
      if (m.valor == linhas[i].valor && dias <= janelaDoJaLancado) {
        pares.add(_Par(dias, i, m.data, m.id, j));
      }
    }
  }
  pares.sort((a, b) {
    for (final c in [
      a.dias.compareTo(b.dias),
      a.linha.compareTo(b.linha),
      a.data.compareTo(b.data),
      a.id.compareTo(b.id),
      a.manual.compareTo(b.manual),
    ]) {
      if (c != 0) return c;
    }
    return 0;
  });

  final oferecido = List<int?>.filled(linhas.length, null);
  final tomadoPor = List<int?>.filled(manuais.length, null);
  for (final p in pares) {
    if (oferecido[p.linha] == null && tomadoPor[p.manual] == null) {
      oferecido[p.linha] = p.manual;
      tomadoPor[p.manual] = p.linha;
    }
  }
  return [
    for (var i = 0; i < linhas.length; i++)
      if (oferecido[i] case final primeiro?)
        [
          manuais[primeiro].id,
          for (final p in pares)
            if (p.linha == i && tomadoPor[p.manual] == null) p.id,
        ]
      else
        <String>[],
  ];
}

/// A categoria que a regra viva de texto mais longo (em letras) sugere; empate, a alterada por ultimo; empate, o
/// maior id.
String? categoriaSugerida(String descricao, Iterable<RegraDeMentira> regras) {
  final texto = dobrar(descricao);
  RegraDeMentira? melhor;
  int letras(RegraDeMentira r) => dobrar(r.contem).runes.length;
  for (final r in regras) {
    final contem = dobrar(r.contem);
    if (r.excluida || contem.isEmpty || !texto.contains(contem)) continue;
    final m = melhor;
    if (m == null) {
      melhor = r;
      continue;
    }
    final c = [
      letras(r).compareTo(letras(m)),
      r.alteradoEm.compareTo(m.alteradoEm),
      r.id.compareTo(m.id),
    ].firstWhere((c) => c != 0, orElse: () => 0);
    if (c > 0) melhor = r;
  }
  return melhor?.categoria;
}

/// Uma transferencia (pelo lado da conta) ou um item de outra conta que pode ser a linha.
class Opcao {
  const Opcao({required this.id, required this.data, required this.valor});

  final String id;
  final String data;
  final int valor;
}

/// As opcoes com exatamente [valor] a ate' [janelaDoJaLancado] dias de [data], da mais perto para a mais longe;
/// empate, a de data anterior; empate, o menor id (as regras estao em `fin-tipos::importar::mais_perto`).
List<String> maisPerto(String data, int valor, Iterable<Opcao> opcoes) {
  final dia = _dia(data);
  final servem =
      [
        for (final o in opcoes)
          if (o.valor == valor)
            if (_dia(o.data).difference(dia).inDays.abs() case final dias
                when dias <= janelaDoJaLancado)
              (dias, o.data, o.id),
      ]..sort((a, b) {
        final porDias = a.$1.compareTo(b.$1);
        if (porDias != 0) return porDias;
        final porData = a.$2.compareTo(b.$2);
        return porData != 0 ? porData : a.$3.compareTo(b.$3);
      });
  return [for (final s in servem) s.$3];
}
