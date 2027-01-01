// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

part of 'nucleo_de_mentira.dart';

/// O quanto uma palavra se parece com um nome: o comeco de uma palavra dele, uma palavra dele, ele inteiro.
enum _Parecido { comeco, palavra, nome }

/// Os habitos e o lancar numa linha, nas regras de `fin-core` (`consultas.rs` e `rascunho.rs`, onde estao explicadas).
mixin _Rascunhos on _Regras {
  static const _rotulos = {
    'andar', 'ap', 'apto', 'bloco', 'box', 'dia', 'km', 'linha', 'loja', //
    'lote', 'mesa', 'n', 'n.', 'num', 'numero', 'nº', 'n°', 'parcela', //
    'quadra', 'sala', 'senha', 'tam', 'tamanho', 'vaga',
  };
  static const _ligacoes = {
    'a', 'as', 'com', 'da', 'das', 'de', 'do', 'dos', 'e', 'em', 'na', //
    'nas', 'no', 'nos', 'o', 'os', 'para', 'por', 'pra', 'um',
  };

  Habitos _habitos(String espaco) {
    final lancamentos =
        _movimentosDe(espaco)
            .where((m) => !m.transferencia && _estaVivo(m.id))
            .toList()
          ..sort((a, b) => b.id.compareTo(a.id));
    final contas = _contasEmUso(espaco).map((c) => c.id).toSet();
    final categorias = _categoriasEmUso(espaco).map((c) => c.id).toSet();
    List<String> maisUsadas(bool Function(int valor) doSinal) {
      final ultimos = lancamentos
          .where((m) => doSinal(m.valor) && m.categoria != null)
          .take(60)
          .map((m) => m.categoria!)
          .where(categorias.contains)
          .toList();
      int vezes(String id) => ultimos.where((c) => c == id).length;
      // no empate, a usada por ultimo vem antes: e' a que aparece primeiro na lista
      return (ultimos.toSet().toList()..sort((a, b) {
            final c = vezes(b).compareTo(vezes(a));
            return c != 0
                ? c
                : ultimos.indexOf(a).compareTo(ultimos.indexOf(b));
          }))
          .take(8)
          .toList();
    }

    return Habitos(
      conta: lancamentos
          .where((m) => contas.contains(m.conta))
          .firstOrNull
          ?.conta,
      despesas: maisUsadas((v) => v < 0),
      receitas: maisUsadas((v) => v > 0),
    );
  }

  List<Conta> _contasEmUso(String espaco) => [
    for (final c in _dados.contas)
      if (c.espaco == espaco && _estaVivo(c.id) && !c.dados.arquivada) c,
  ];

  List<Categoria> _categoriasEmUso(String espaco) => [
    for (final c in _dados.categorias)
      if (c.espaco == espaco && _estaVivo(c.id) && !c.dados.arquivada) c,
  ];

  static _Parecido? _parecido(String palavra, String nome) {
    final dobrado = paraBusca(nome).split(RegExp(r'\s+')).join(' ');
    if (palavra == dobrado) return _Parecido.nome;
    if (_ligacoes.contains(palavra)) return null;
    final partes = dobrado.split(RegExp(r'\s+'));
    if (partes.contains(palavra)) return _Parecido.palavra;
    return palavra.runes.length >= 4 && partes.any((p) => p.startsWith(palavra))
        ? _Parecido.comeco
        : null;
  }

  /// Os centavos escritos na palavra (`fin-tipos::Dinheiro::de_texto`); `null` se ela nao for um valor.
  static int? _valorDa(String palavra) {
    final partes = RegExp(
      r'^([+-]?)(?:[Rr]\$)?([+-]?)(\d+|[1-9]\d{0,2}(?:\.\d{3})+|\d+(?=\.\d{1,2}$))(?:([.,])(\d{1,2}))?$',
    ).firstMatch(palavra);
    if (partes == null || (partes[1]! != '' && partes[2]! != '')) return null;
    final inteiro = partes[3]!;
    if (partes[4] == '.' && inteiro.contains('.')) return null;
    final digitos = inteiro.replaceAll('.', '');
    // o que nao cabe num valor nao e' lido como valor
    if (digitos.length > 15) return null;
    final valor =
        int.parse(digitos) * 100 +
        int.parse((partes[5] ?? '').padRight(2, '0'));
    if (valor > _limiteDoValor) return null;
    return '${partes[1]}${partes[2]}' == '-' ? -valor : valor;
  }

  static bool _eCifrao(String palavra) => palavra.toLowerCase() == r'r$';

  static bool _escritoComoDinheiro(List<String> palavras, int i) =>
      palavras[i].contains(RegExp(r'[,.+\-$]')) ||
      (i > 0 && _eCifrao(palavras[i - 1]));

  static int _posicaoDoValor(List<String> palavras) {
    final deValor = [
      for (var i = palavras.length - 1; i >= 0; i--)
        if (_valorDa(palavras[i]) != null) i,
    ];
    return deValor
            .where((i) => palavras[i].contains(RegExp('[,.]')))
            .firstOrNull ??
        deValor.where((i) => _escritoComoDinheiro(palavras, i)).firstOrNull ??
        deValor.firstOrNull ??
        -1;
  }

  static bool _eDinheiro(
    List<String> palavras,
    int i,
    bool Function(String) eNome,
  ) {
    if (_escritoComoDinheiro(palavras, i)) return true;
    if (i > 0 && _rotulos.contains(paraBusca(palavras[i - 1]))) return false;
    for (final (j, p) in palavras.indexed) {
      if (j != i && _valorDa(p) != null) return false;
    }
    final reais = _valorDa(palavras[i])! ~/ 100;
    if (reais >= 2020 && reais <= 2039) return false;
    return palavras
        .skip(i + 1)
        .map(paraBusca)
        .every((p) => _ligacoes.contains(p) || eNome(p));
  }

  /// O registro cujo nome mais se parece com a palavra; empate, o usado por ultimo; nenhum usado, o mais antigo.
  (_Parecido, String)? _maisParecida(
    String palavra,
    Iterable<(String, String)> idsENomes,
    String? Function(Movimento) coluna,
  ) {
    String ultimoUso(String id) => _dados.movimentos
        .where((m) => !m.transferencia && _estaVivo(m.id) && coluna(m) == id)
        .fold('', (maior, m) => m.id.compareTo(maior) > 0 ? m.id : maior);
    (_Parecido, String)? melhor;
    for (final (id, nome) in idsENomes) {
      final quanto = _parecido(palavra, nome);
      if (quanto == null) continue;
      final ganha =
          melhor == null ||
          quanto.index > melhor.$1.index ||
          (quanto == melhor.$1 &&
              ultimoUso(id).compareTo(ultimoUso(melhor.$2)) > 0);
      if (ganha) melhor = (quanto, id);
    }
    return melhor;
  }

  /// Onde esta' inteiro na linha o nome de varias palavras de uma conta: o mais longo; no empate, o primeiro.
  static (int, int)? _nomeDeVariasPalavras(
    List<String> dobradas,
    List<Conta> contas,
  ) {
    (int, int)? achado;
    for (final c in contas) {
      final partes = paraBusca(c.dados.nome).split(RegExp(r'\s+'));
      final n = partes.length;
      if (n < 2) continue;
      for (var i = 0; i + n <= dobradas.length; i++) {
        if (dobradas.sublist(i, i + n).join(' ') != partes.join(' ')) continue;
        final tamanho = achado == null ? 0 : achado.$2 - achado.$1;
        if (n > tamanho || (n == tamanho && i < achado!.$1)) {
          achado = (i, i + n);
        }
        break;
      }
    }
    return achado;
  }

  Rascunho _interpretar(
    String espaco,
    String linha, {
    required bool comValor,
    required bool comConta,
  }) {
    final palavras = linha
        .split(RegExp(r'\s+'))
        .where((p) => p.isNotEmpty)
        .toList();
    final contas = _contasEmUso(espaco);
    final categorias = _categoriasEmUso(espaco);

    int? valor;
    int? emDuvida;
    var comMais = false;
    // a partir de onde as palavras vem depois do valor; sem valor, nenhuma vem
    var depoisDoValor = palavras.length;
    final i = _posicaoDoValor(palavras);
    if (i >= 0) {
      final certo = _eDinheiro(
        palavras,
        i,
        (p) =>
            contas.any((c) => _parecido(p, c.dados.nome) != null) ||
            categorias.any((c) => _parecido(p, c.dados.nome) != null),
      );
      if (comValor) {
        if (certo) depoisDoValor = i;
      } else if (certo) {
        final texto = palavras.removeAt(i);
        valor = _valorDa(texto);
        comMais = texto.startsWith('+');
        depoisDoValor = i;
        if (i > 0 && _eCifrao(palavras[i - 1])) {
          palavras.removeAt(i - 1);
          depoisDoValor = i - 1;
        }
      } else {
        emDuvida = _valorDa(palavras[i]);
      }
    }

    final dobradas = palavras.map(paraBusca).toList();
    // a faixa das palavras da conta: do primeiro numero ate' antes do segundo
    (_Parecido, (int, int), String)? daConta;
    (_Parecido, String)? daCategoria;
    final inteiro = comConta ? null : _nomeDeVariasPalavras(dobradas, contas);
    if (inteiro != null) {
      final achada = _maisParecida(
        dobradas.sublist(inteiro.$1, inteiro.$2).join(' '),
        contas.map((c) => (c.id, c.dados.nome)),
        (m) => m.conta,
      )!;
      daConta = (achada.$1, inteiro, achada.$2);
    }
    for (final (n, palavra) in dobradas.indexed) {
      if (inteiro != null && n >= inteiro.$1 && n < inteiro.$2) continue;
      var conta = comConta
          ? null
          : _maisParecida(
              palavra,
              contas.map((c) => (c.id, c.dados.nome)),
              (m) => m.conta,
            );
      // antes do valor a palavra so' escolhe a conta se for o nome inteiro dela
      if (n < depoisDoValor && conta?.$1 != _Parecido.nome) conta = null;
      final categoria = _maisParecida(
        palavra,
        categorias.map((c) => (c.id, c.dados.nome)),
        (m) => m.categoria,
      );
      // no empate, e' categoria
      if (conta != null &&
          (categoria == null || conta.$1.index > categoria.$1.index)) {
        if (daConta == null || conta.$1.index > daConta.$1.index) {
          daConta = (conta.$1, (n, n + 1), conta.$2);
        }
      } else if (categoria != null &&
          (daCategoria == null || categoria.$1.index > daCategoria.$1.index)) {
        daCategoria = categoria;
      }
    }

    var conta = daConta?.$3;
    var categoria = daCategoria?.$2;
    var (de, ate) = daConta?.$2 ?? (0, 0);
    // a palavra de ligacao colada antes da conta sai com ela
    while (de > 0 && _ligacoes.contains(dobradas[de - 1])) {
      de--;
    }
    final inteira = [...palavras.take(de), ...palavras.skip(ate)].join(' ');
    final descricao = String.fromCharCodes(inteira.runes.take(200));
    if (categoria == null && descricao.isNotEmpty) {
      final dobrada = paraBusca(descricao);
      final ultimo =
          (_movimentosDe(espaco)
                  .where(
                    (m) =>
                        !m.transferencia &&
                        _estaVivo(m.id) &&
                        paraBusca(m.descricao) == dobrada,
                  )
                  .toList()
                ..sort((a, b) => b.id.compareTo(a.id)))
              .firstOrNull;
      if (categorias.any((c) => c.id == ultimo?.categoria)) {
        categoria = ultimo?.categoria;
      }
      if (contas.any((c) => c.id == ultimo?.conta)) conta ??= ultimo?.conta;
    }
    conta ??= _habitos(espaco).conta;

    final receita = categorias.any(
      (c) =>
          c.id == categoria && c.dados.natureza == NaturezaDaCategoria.receita,
    );
    int comSinal(int v) => comMais || (receita && v > 0) ? v.abs() : -v.abs();
    return Rascunho(
      valor: valor == null || valor == 0 ? null : comSinal(valor),
      duvida: emDuvida == null || emDuvida == 0
          ? null
          : ValorEmDuvida(
              valor: comSinal(emDuvida),
              linha: (List.of(palavras)..[i] = '${palavras[i]},00').join(' '),
            ),
      conta: conta,
      categoria: categoria,
      descricao: descricao,
    );
  }
}
