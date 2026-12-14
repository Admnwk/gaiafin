// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

import 'dart:typed_data';

import 'package:gaiafin/cofre.dart';
import 'package:gaiafin/nucleo.dart';
import 'package:gaiafin/preferencias.dart';

/// A frase que o nucleo de mentira entrega: 24 palavras diferentes.
const String fraseDeMentira =
    'abacate bala cadeira dado escada faca gato hotel ilha janela lago mala '
    'navio olho pato queijo rede sapo tigre uva vela xale zebra amora';

const Falha _fechada = Falha(codigo: 'sessao.fechada', esperaS: 0);

class _Dados {
  final espacos = <Espaco>[];
  final contas = <Conta>[];
  final categorias = <Categoria>[];
  final movimentos = <Movimento>[];
  final excluidos = <String>{};
}

String _dobra(String texto) {
  const de = 'áàâãäéèêëíìîïóòôõöúùûüç';
  const para = 'aaaaaeeeeiiiiooooouuuuc';
  final saida = StringBuffer();
  for (final letra in texto.toLowerCase().split('')) {
    final i = de.indexOf(letra);
    saida.write(i < 0 ? letra : para[i]);
  }
  return saida.toString();
}

/// Um nucleo que mora na memoria, para os testes de tela. Segue as regras do nucleo de verdade no que as telas
/// enxergam: a guarda com atraso, as listas, a busca, as somas e o lancar numa linha.
class NucleoDeMentira implements Nucleo {
  String? segredo;
  TipoDeSegredo tipo = TipoDeSegredo.pin;
  String frase = fraseDeMentira;
  int erros = 0;

  /// A espera em vigor; o teste zera para fazer o tempo passar.
  int esperaS = 0;
  bool aberto = false;
  bool exemplo = false;

  /// O codigo da falha que a proxima gravacao lanca.
  String? falhaAoGravar;
  int _serie = 0;
  final _meus = _Dados();
  var _deExemplo = _Dados();

  _Dados get _dados {
    if (!aberto) throw _fechada;
    return exemplo ? _deExemplo : _meus;
  }

  String _novoId() => 'id${(++_serie).toString().padLeft(6, '0')}';

  void _gravar() {
    final falha = falhaAoGravar;
    if (falha != null) {
      falhaAoGravar = null;
      throw Falha(codigo: falha, esperaS: 0);
    }
  }

  /// Os movimentos gravados que nao foram excluidos, do banco de quem usa.
  List<Movimento> get lancados =>
      _meus.movimentos.where((m) => !_meus.excluidos.contains(m.id)).toList();

  @override
  Future<SituacaoDaGuarda?> situacaoDaGuarda() async => segredo == null
      ? null
      : SituacaoDaGuarda(tipo: tipo, erros: erros, esperaS: esperaS);

  @override
  bool segredoAceito(String segredo, TipoDeSegredo tipo) {
    if (tipo == TipoDeSegredo.senha) return segredo.length >= 8;
    if (!RegExp(r'^[0-9]{6,12}$').hasMatch(segredo)) return false;
    final d = segredo.codeUnits;
    bool passo(int p) {
      for (var i = 1; i < d.length; i++) {
        if (d[i] - d[i - 1] != p) return false;
      }
      return true;
    }

    return !passo(0) && !passo(1) && !passo(-1);
  }

  @override
  Future<String> criarGuarda(String segredo, TipoDeSegredo tipo) async {
    if (this.segredo != null) {
      throw const Falha(codigo: 'guarda.ja_existe', esperaS: 0);
    }
    this.segredo = segredo;
    this.tipo = tipo;
    aberto = true;
    exemplo = false;
    return frase;
  }

  void _conferir(String segredo) {
    if (this.segredo == null) {
      throw const Falha(codigo: 'guarda.ausente', esperaS: 0);
    }
    if (esperaS > 0) throw Falha(codigo: 'guarda.aguarde', esperaS: esperaS);
    if (segredo != this.segredo) {
      erros++;
      if (erros >= 5) esperaS = 30 << (erros - 5);
      throw const Falha(codigo: 'guarda.segredo_errado', esperaS: 0);
    }
    erros = 0;
  }

  @override
  Future<void> abrirComSegredo(String segredo) async {
    _conferir(segredo);
    aberto = true;
    exemplo = false;
  }

  @override
  Future<void> recuperarComFrase(
    String frase,
    String segredo,
    TipoDeSegredo tipo,
  ) async {
    final dada = frase.trim().toLowerCase().split(RegExp(r'\s+')).join(' ');
    if (dada != this.frase) {
      throw const Falha(codigo: 'guarda.frase_errada', esperaS: 0);
    }
    this.segredo = segredo;
    this.tipo = tipo;
    erros = 0;
    esperaS = 0;
    aberto = true;
    exemplo = false;
  }

  @override
  Future<void> trocarSegredo(
    String atual,
    String novo,
    TipoDeSegredo tipo,
  ) async {
    _conferir(atual);
    segredo = novo;
    this.tipo = tipo;
  }

  @override
  Future<String> novaFrase(String segredo) async {
    _conferir(segredo);
    final palavras = frase.split(' ');
    frase = [...palavras.skip(1), palavras.first].join(' ');
    return frase;
  }

  @override
  List<String> completarPalavra(String inicio, int limite) => fraseDeMentira
      .split(' ')
      .where((p) => p.startsWith(inicio.toLowerCase()))
      .take(limite)
      .toList();

  @override
  Future<Uint8List> chaveParaOAparelho() async {
    if (!aberto) throw _fechada;
    if (exemplo) throw const Falha(codigo: 'sessao.demonstracao', esperaS: 0);
    return Uint8List.fromList(List.filled(32, 7));
  }

  @override
  Future<void> abrirComChave(List<int> chave) async {
    if (chave.length != 32 || chave.any((b) => b != 7)) {
      throw const Falha(codigo: 'banco.chave_errada', esperaS: 0);
    }
    aberto = true;
    exemplo = false;
  }

  @override
  Future<void> abrirDemonstracao() async {
    _deExemplo = _Dados();
    aberto = true;
    exemplo = true;
  }

  @override
  Future<void> fechar() async {
    aberto = false;
    exemplo = false;
  }

  @override
  Future<List<Espaco>> espacos() async => List.of(_dados.espacos);

  @override
  Future<Espaco> criarEspaco(String nome, TipoDeEspaco tipo) async {
    final espaco = Espaco(id: _novoId(), nome: nome, tipo: tipo);
    _dados.espacos.add(espaco);
    return espaco;
  }

  @override
  Future<List<Conta>> contas(String espaco) async => _dados.contas
      .where((c) => c.espaco == espaco && !_dados.excluidos.contains(c.id))
      .toList();

  @override
  Future<Conta> salvarConta(
    String espaco,
    String? id,
    DadosDaConta dados,
  ) async {
    _gravar();
    if (dados.nome.trim().isEmpty) {
      throw const Falha(codigo: 'texto.invalido', esperaS: 0);
    }
    final conta = Conta(id: id ?? _novoId(), espaco: espaco, dados: dados);
    final i = _dados.contas.indexWhere((c) => c.id == id);
    i < 0 ? _dados.contas.add(conta) : _dados.contas[i] = conta;
    return conta;
  }

  @override
  Future<List<Categoria>> categorias(String espaco) async => _dados.categorias
      .where((c) => c.espaco == espaco && !_dados.excluidos.contains(c.id))
      .toList();

  @override
  Future<Categoria> salvarCategoria(
    String espaco,
    String? id,
    DadosDaCategoria dados,
  ) async {
    _gravar();
    if (dados.nome.trim().isEmpty) {
      throw const Falha(codigo: 'texto.invalido', esperaS: 0);
    }
    final categoria = Categoria(
      id: id ?? _novoId(),
      espaco: espaco,
      dados: dados,
    );
    final i = _dados.categorias.indexWhere((c) => c.id == id);
    i < 0 ? _dados.categorias.add(categoria) : _dados.categorias[i] = categoria;
    return categoria;
  }

  Movimento _guardar(Movimento movimento) {
    final i = _dados.movimentos.indexWhere((m) => m.id == movimento.id);
    i < 0 ? _dados.movimentos.add(movimento) : _dados.movimentos[i] = movimento;
    return movimento;
  }

  @override
  Future<Movimento> salvarLancamento(
    String espaco,
    String? id,
    DadosDoLancamento dados,
  ) async {
    _gravar();
    if (dados.valor == 0) {
      throw const Falha(codigo: 'lancamento.valor_zero', esperaS: 0);
    }
    return _guardar(
      Movimento(
        id: id ?? _novoId(),
        transferencia: false,
        data: dados.data,
        valor: dados.valor,
        descricao: dados.descricao,
        conta: dados.conta,
        categoria: dados.categoria,
      ),
    );
  }

  @override
  Future<Movimento> salvarTransferencia(
    String espaco,
    String? id,
    DadosDaTransferencia dados,
  ) async {
    _gravar();
    if (dados.origem == dados.destino) {
      throw const Falha(codigo: 'transferencia.mesma_conta', esperaS: 0);
    }
    return _guardar(
      Movimento(
        id: id ?? _novoId(),
        transferencia: true,
        data: dados.data,
        valor: dados.valor,
        descricao: dados.descricao,
        conta: dados.origem,
        destino: dados.destino,
      ),
    );
  }

  @override
  Future<void> excluir(TipoDeRegistro tipo, String id) async {
    _gravar();
    final emUso = _dados.movimentos.any(
      (m) =>
          !_dados.excluidos.contains(m.id) &&
          (m.conta == id || m.destino == id || m.categoria == id),
    );
    if (emUso) throw const Falha(codigo: 'registro.em_uso', esperaS: 0);
    _dados.excluidos.add(id);
  }

  @override
  Future<void> restaurar(TipoDeRegistro tipo, String id) async {
    _dados.excluidos.remove(id);
  }

  bool _daCategoria(String? categoria, String filtro) {
    if (categoria == null) return false;
    if (categoria == filtro) return true;
    return _dados.categorias.any(
      (c) => c.id == categoria && c.dados.pai == filtro,
    );
  }

  String _palheiro(Movimento m) {
    String conta(String? id) =>
        _dados.contas.where((c) => c.id == id).firstOrNull?.dados.nome ?? '';
    final categoria = _dados.categorias
        .where((c) => c.id == m.categoria)
        .firstOrNull;
    final mae = _dados.categorias
        .where((c) => c.id == categoria?.dados.pai)
        .firstOrNull;
    return _dobra(
      [
        m.descricao,
        conta(m.conta),
        conta(m.destino),
        categoria?.dados.nome ?? '',
        mae?.dados.nome ?? '',
      ].join(' '),
    );
  }

  @override
  Future<List<Movimento>> movimentos(
    String espaco,
    FiltroDeMovimentos filtro,
  ) async {
    final palavras = _dobra(filtro.texto ?? '')
        .split(RegExp(r'\s+'))
        .where((p) => p.isNotEmpty)
        .toList();
    bool passa(Movimento m) {
      if (_dados.excluidos.contains(m.id)) return false;
      if (filtro.de != null && m.data.compareTo(filtro.de!) < 0) return false;
      if (filtro.ate != null && m.data.compareTo(filtro.ate!) > 0) return false;
      if (filtro.conta != null &&
          m.conta != filtro.conta &&
          m.destino != filtro.conta) {
        return false;
      }
      if (filtro.categoria != null &&
          !_daCategoria(m.categoria, filtro.categoria!)) {
        return false;
      }
      final sentido = m.transferencia
          ? SentidoDoMovimento.transferencia
          : (m.valor > 0
                ? SentidoDoMovimento.entrada
                : SentidoDoMovimento.saida);
      if (filtro.sentido != null && filtro.sentido != sentido) return false;
      final palheiro = _palheiro(m);
      if (!palavras.every(palheiro.contains)) return false;
      final data = filtro.depoisDaData;
      final id = filtro.depoisDoId;
      if (data != null && id != null) {
        final c = m.data.compareTo(data);
        if (c > 0 || (c == 0 && m.id.compareTo(id) >= 0)) return false;
      }
      return true;
    }

    final achados = _dados.movimentos.where(passa).toList()
      ..sort((a, b) {
        final c = b.data.compareTo(a.data);
        return c != 0 ? c : b.id.compareTo(a.id);
      });
    return achados.take(filtro.limite == 0 ? 500 : filtro.limite).toList();
  }

  @override
  Future<Posicao> posicao(String espaco, {String? ate}) async {
    final vivos = _dados.movimentos.where(
      (m) => !_dados.excluidos.contains(m.id),
    );
    final saldos = [
      for (final conta in await contas(espaco))
        SaldoDaConta(
          conta: conta,
          saldo:
              conta.dados.saldoInicial +
              vivos.fold(0, (soma, m) {
                if (!m.transferencia) {
                  return soma + (m.conta == conta.id ? m.valor : 0);
                }
                if (m.conta == conta.id) return soma - m.valor;
                if (m.destino == conta.id) return soma + m.valor;
                return soma;
              }),
        ),
    ];
    return Posicao(
      contas: saldos,
      total: saldos.fold(0, (soma, s) => soma + s.saldo),
    );
  }

  @override
  Future<Totais> totais(String espaco, String de, String ate) async {
    var entradas = 0;
    var saidas = 0;
    for (final m in _dados.movimentos) {
      if (m.transferencia || _dados.excluidos.contains(m.id)) continue;
      if (m.data.compareTo(de) < 0 || m.data.compareTo(ate) > 0) continue;
      m.valor > 0 ? entradas += m.valor : saidas += m.valor;
    }
    return Totais(entradas: entradas, saidas: saidas);
  }

  @override
  Future<Habitos> habitos(String espaco) async {
    final lancamentos = _dados.movimentos
        .where((m) => !m.transferencia && !_dados.excluidos.contains(m.id))
        .toList();
    List<String> maisUsadas(NaturezaDaCategoria natureza) {
      final vezes = <String, int>{};
      for (final m in lancamentos) {
        final categoria = _dados.categorias
            .where((c) => c.id == m.categoria)
            .firstOrNull;
        if (categoria == null || categoria.dados.natureza != natureza) continue;
        vezes[categoria.id] = (vezes[categoria.id] ?? 0) + 1;
      }
      return (vezes.keys.toList()
        ..sort((a, b) => vezes[b]!.compareTo(vezes[a]!)));
    }

    return Habitos(
      conta: lancamentos.lastOrNull?.conta,
      despesas: maisUsadas(NaturezaDaCategoria.despesa),
      receitas: maisUsadas(NaturezaDaCategoria.receita),
    );
  }

  @override
  Future<Rascunho> interpretar(String espaco, String linha) async {
    final palavras = linha.trim().split(RegExp(r'\s+'))
      ..removeWhere((p) => p.isEmpty);
    final valor = RegExp(r'^\+?[0-9]+([.,][0-9]{1,2})?$');
    final i = palavras.lastIndexWhere(valor.hasMatch);
    int? centavos;
    var entrada = false;
    if (i >= 0) {
      final texto = palavras.removeAt(i);
      entrada = texto.startsWith('+');
      final partes = texto.replaceAll('+', '').split(RegExp('[.,]'));
      centavos =
          int.parse(partes[0]) * 100 +
          (partes.length > 1 ? int.parse(partes[1].padRight(2, '0')) : 0);
    }
    String? conta;
    String? categoria;
    for (final palavra in List.of(palavras)) {
      final achada = _dados.contas
          .where((c) => _dobra(c.dados.nome) == _dobra(palavra))
          .firstOrNull;
      if (achada != null) {
        conta = achada.id;
        palavras.remove(palavra);
        continue;
      }
      categoria ??= _dados.categorias
          .where((c) => _dobra(c.dados.nome) == _dobra(palavra))
          .firstOrNull
          ?.id;
    }
    final receita = _dados.categorias.any(
      (c) =>
          c.id == categoria && c.dados.natureza == NaturezaDaCategoria.receita,
    );
    return Rascunho(
      valor: centavos == null || centavos == 0
          ? null
          : (entrada || receita ? centavos : -centavos),
      conta: conta,
      categoria: categoria,
      descricao: palavras.join(' '),
    );
  }

  @override
  Future<Autoteste> autoteste() async => const Autoteste(
    versao: '0.0.1',
    cifra: '4.20.0 community',
    esquema: 3,
    linha: 'gravado e lido pelo núcleo',
    arquivoIlegivel: true,
    outraChaveRecusada: true,
    passou: true,
  );
}

/// Um cofre do aparelho que mora na memoria.
class CofreDeMentira implements CofreDoAparelho {
  CofreDeMentira({this.pronto = false});

  /// O aparelho tem biometria.
  bool pronto;
  Uint8List? chave;

  /// O codigo da falha que a proxima leitura lanca (quem usa cancelou, por exemplo).
  String? falhaAoLer;

  @override
  Future<bool> disponivel() async => pronto;

  @override
  Future<bool> temChave() async => chave != null;

  @override
  Future<void> guardar(Uint8List chave) async {
    this.chave = Uint8List.fromList(chave);
  }

  @override
  Future<Uint8List> ler() async {
    final falha = falhaAoLer;
    if (falha != null) {
      falhaAoLer = null;
      throw Falha(codigo: falha, esperaS: 0);
    }
    return Uint8List.fromList(chave!);
  }

  @override
  Future<void> apagar() async => chave = null;
}

/// As preferencias na memoria.
class ArmazemDeMentira implements ArmazemDePreferencias {
  Map<String, Object?> valores = {};

  @override
  Future<Map<String, Object?>> ler() async => Map.of(valores);

  @override
  Future<void> gravar(Map<String, Object?> valores) async {
    this.valores = Map.of(valores);
  }
}
