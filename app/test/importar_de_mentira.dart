// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

/// A conta da importacao para o nucleo de mentira: a mesma de `fin-tipos::importar` (`planejar`,
/// `ja_lancados`, `categoria_sugerida`, `mais_perto`), conferida pelos mesmos vetores (`crates/fin-tipos/tests/vetores/importar.json`, em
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

enum Destino { nova, repetida, instavel }

class Planejada {
  const Planejada({
    required this.fitid,
    required this.chave,
    required this.destino,
  });

  final String? fitid;
  final String chave;
  final Destino destino;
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

/// O caractere sem desenho que o texto colado traz sem ninguem ver.
final invisivel = RegExp(
  '[\u00AD\u200B\u200E\u200F\u202A-\u202E\u2060-\u2064\u2066-\u2069\uFEFF]',
);

/// Como `fin-tipos::texto::para_busca`: dobrado, sem os caracteres invisiveis.
String paraBusca(String texto) => dobrar(texto.replaceAll(invisivel, ''));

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

/// A identidade sem o `#N` do fim.
String semAOrdem(String identidade) {
  final i = identidade.lastIndexOf('#');
  if (i < 0) return identidade;
  return RegExp(r'^[0-9]+$').hasMatch(identidade.substring(i + 1))
      ? identidade.substring(0, i)
      : identidade;
}

bool mesmaBase(String identidade, String base) =>
    identidade == base || semAOrdem(identidade) == base;

/// A data, os centavos e a descricao de uma chave gravada; `null` se nao for uma (a do aviso do banco).
(String, int, String)? partesDaChave(String chave) {
  final partes = RegExp(
    r'^(\d{4}-\d{2}-\d{2})\|(-?\d+)\|(.*)$',
    dotAll: true,
  ).firstMatch(chave);
  if (partes == null) return null;
  return (partes[1]!, int.parse(partes[2]!), partes[3]!);
}

int diasEntre(String a, String b) => _dia(a).difference(_dia(b)).inDays.abs();

String _proximaLivre(String base, Set<String> tomadas) {
  var n = 2;
  while (!tomadas.add('$base#$n')) {
    n++;
  }
  return '$base#$n';
}

/// As linhas que a conta ja' viu com o mesmo FITID (as regras estao em `fin-tipos::importar::ja_mandadas`).
List<bool> _jaMandadas(
  List<LinhaDoExtrato> linhas,
  List<String> bases,
  List<JaVista> vistas,
) {
  final unicas = <(String, String)>{};
  final porNumero = <String, List<int>>{};
  for (final (i, v) in vistas.indexed) {
    final fitid = v.fitid;
    if (fitid == null || !unicas.add((fitid, v.chave))) continue;
    for (final numero in {fitid, semAOrdem(fitid)}) {
      porNumero.putIfAbsent(numero, () => []).add(i);
    }
  }
  bool igual(int l, JaVista v) => mesmaBase(v.chave, bases[l]);
  bool reescrita(int l, JaVista v) {
    final partes = partesDaChave(v.chave);
    if (partes == null) return false;
    final (data, centavos, _) = partes;
    return data == linhas[l].data && centavos == linhas[l].valor;
  }

  final gasta = List.filled(vistas.length, false);
  final achada = List.filled(linhas.length, false);
  for (final serve in [igual, reescrita]) {
    for (var l = 0; l < linhas.length; l++) {
      if (achada[l]) continue;
      for (final v in porNumero[linhas[l].fitid] ?? const <int>[]) {
        if (gasta[v] || !serve(l, vistas[v])) continue;
        gasta[v] = true;
        achada[l] = true;
        break;
      }
    }
  }
  return achada;
}

/// O destino de cada linha, na ordem do arquivo (as regras estao em `fin-tipos::importar::planejar`).
List<Planejada> planejar(List<LinhaDoExtrato> linhas, List<JaVista> vistas) {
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

  final jaMandadas = _jaMandadas(linhas, bases, vistas);
  final destinos = <Destino>[];
  for (var i = 0; i < linhas.length; i++) {
    final daChave = porChave[chaves[i]];
    if (jaMandadas[i]) {
      destinos.add(Destino.repetida);
    } else if (daChave == null) {
      destinos.add(Destino.nova);
    } else if (fitids[i] == null || daChave.any((f) => f == null)) {
      destinos.add(Destino.repetida);
    } else if (daChave.whereType<String>().any(fitidsDoArquivo.contains)) {
      destinos.add(Destino.nova);
    } else {
      destinos.add(Destino.instavel);
    }
  }

  final chavesTomadas = {...vistas.map((v) => v.chave), ...chaves};
  final fitidsTomados = {...fitidsVistos, ...fitidsDoArquivo};
  for (var i = 0; i < linhas.length; i++) {
    if (destinos[i] != Destino.nova) continue;
    if (porChave.containsKey(chaves[i])) {
      chaves[i] = _proximaLivre(bases[i], chavesTomadas);
    }
    if (fitidsVistos.contains(fitids[i])) {
      fitids[i] = _proximaLivre(linhas[i].fitid!, fitidsTomados);
    }
  }
  return [
    for (var i = 0; i < linhas.length; i++)
      Planejada(fitid: fitids[i], chave: chaves[i], destino: destinos[i]),
  ];
}

class _Par {
  const _Par(this.dias, this.linha, this.data, this.id, this.registro);

  final int dias;
  final int linha;
  final String data;
  final String id;
  final int registro;
}

/// "Ja' lancado?": para cada linha (data, valor), os registros que podem ser ela, o oferecido primeiro (as regras
/// estao em `fin-tipos::importar::ja_lancados`).
List<List<String>> jaLancados(
  List<(String, int)> linhas,
  List<Opcao> registros,
) {
  final pares = <_Par>[
    for (final (i, (data, valor)) in linhas.indexed)
      for (final (j, r) in registros.indexed)
        if (r.valor == valor && diasEntre(r.data, data) <= janelaDoJaLancado)
          _Par(diasEntre(r.data, data), i, r.data, r.id, j),
  ];
  pares.sort((a, b) {
    for (final c in [
      a.dias.compareTo(b.dias),
      a.linha.compareTo(b.linha),
      a.data.compareTo(b.data),
      a.id.compareTo(b.id),
      a.registro.compareTo(b.registro),
    ]) {
      if (c != 0) return c;
    }
    return 0;
  });

  final porLinha = [for (final _ in linhas) <String>[]];
  final tomado = List.filled(registros.length, false);
  for (final p in pares) {
    if (porLinha[p.linha].isEmpty && !tomado[p.registro]) {
      porLinha[p.linha].add(p.id);
      tomado[p.registro] = true;
    }
  }
  for (final p in pares) {
    if (porLinha[p.linha].isNotEmpty && !tomado[p.registro]) {
      porLinha[p.linha].add(p.id);
    }
  }
  return porLinha;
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
