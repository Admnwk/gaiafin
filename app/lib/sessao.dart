// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

import 'package:flutter/foundation.dart';

import 'cofre.dart';
import 'demonstracao.dart';
import 'formatos.dart';
import 'nucleo.dart';
import 'preferencias.dart';
import 'textos.dart';

/// Em que ponto o aplicativo esta'.
enum Fase {
  /// Ainda lendo a situacao do aparelho.
  carregando,

  /// Nao ha' banco: e' a primeira abertura.
  primeiraVez,

  /// Ha' banco, e ele esta' fechado.
  bloqueada,

  /// O banco esta' aberto.
  aberta,
}

/// O estado que as telas compartilham: a fase, o espaco em uso e as listas que quase toda tela mostra.
class Sessao extends ChangeNotifier {
  Sessao({
    required this.nucleo,
    required this.cofre,
    required this.preferencias,
    DateTime Function()? agora,
  }) : agora = agora ?? DateTime.now;

  final Nucleo nucleo;
  final CofreDoAparelho cofre;
  final Preferencias preferencias;

  /// O relogio do aparelho: quem diz que dia e' hoje e' o aplicativo, nao o nucleo.
  final DateTime Function() agora;

  Fase _fase = Fase.carregando;
  bool _demonstracao = false;
  SituacaoDaGuarda? _guarda;
  Espaco? _espaco;
  List<Conta> _contas = const [];
  List<Categoria> _categorias = const [];
  Posicao? _posicao;
  Totais? _totaisDoMes;
  bool _biometriaDisponivel = false;
  int _versao = 0;

  Fase get fase => _fase;

  /// O banco aberto e' o dos dados de exemplo.
  bool get demonstracao => _demonstracao;

  /// Como a guarda estava na ultima leitura; vazio na primeira abertura.
  SituacaoDaGuarda? get guarda => _guarda;

  String get espaco => _espaco!.id;
  List<Conta> get contas => _contas;
  List<Categoria> get categorias => _categorias;
  Posicao? get posicao => _posicao;

  /// As entradas e as saidas do mes de hoje.
  Totais? get totaisDoMes => _totaisDoMes;

  /// O aparelho tem biometria pronta para usar.
  bool get biometriaDisponivel => _biometriaDisponivel;

  /// Muda a cada gravacao: as listas que dependem do banco releem quando ela muda.
  int get versao => _versao;

  /// O dia de hoje, como o nucleo recebe.
  String get hoje => paraIso(agora());

  Conta? conta(String? id) {
    for (final conta in _contas) {
      if (conta.id == id) return conta;
    }
    return null;
  }

  Categoria? categoria(String? id) {
    for (final categoria in _categorias) {
      if (categoria.id == id) return categoria;
    }
    return null;
  }

  /// As contas que aparecem para escolher: as que nao estao arquivadas.
  List<Conta> get contasEmUso =>
      _contas.where((c) => !c.dados.arquivada).toList();

  /// As categorias que aparecem para escolher: as que nao estao arquivadas.
  List<Categoria> get categoriasEmUso =>
      _categorias.where((c) => !c.dados.arquivada).toList();

  /// Le a situacao do aparelho e decide a primeira tela.
  Future<void> iniciar() async {
    _biometriaDisponivel = await cofre.disponivel();
    await _lerGuarda();
    _fase = _guarda == null ? Fase.primeiraVez : Fase.bloqueada;
    notifyListeners();
  }

  Future<void> _lerGuarda() async {
    _guarda = await nucleo.situacaoDaGuarda();
  }

  /// A biometria esta' ligada e ha' uma chave guardada para ela abrir.
  Future<bool> podeAbrirComBiometria() async =>
      preferencias.biometria && _biometriaDisponivel && await cofre.temChave();

  /// Primeira abertura: cria a guarda e o banco, o espaco pessoal, uma carteira e as categorias de comeco.
  /// Devolve a frase de recuperacao. A fase so' muda em [concluirPrimeiraVez], depois de a frase ser mostrada.
  Future<String> criar(String segredo, TipoDeSegredo tipo) async {
    final frase = await nucleo.criarGuarda(segredo, tipo);
    await preferencias.marcarFrase(conferida: false);
    await _garantirEspaco();
    return frase;
  }

  /// O banco de quem usa tem pelo menos um espaco. Banco novo (ou cuja primeira abertura foi interrompida) ganha
  /// o espaco pessoal, uma carteira e as categorias de comeco.
  Future<List<Espaco>> _garantirEspaco() async {
    final espacos = await nucleo.espacos();
    if (espacos.isNotEmpty) return espacos;
    final espaco = await nucleo.criarEspaco('Pessoal', TipoDeEspaco.pessoal);
    await nucleo.salvarConta(
      espaco.id,
      null,
      const DadosDaConta(
        nome: 'Carteira',
        tipo: TipoDeConta.dinheiro,
        saldoInicial: 0,
        arquivada: false,
        cor: 'verde',
        icone: 'carteira',
      ),
    );
    await criarCategoriasPadrao(nucleo, espaco.id);
    return [espaco];
  }

  /// A frase foi mostrada e conferida: o aplicativo abre.
  Future<void> concluirPrimeiraVez() => _abrirListas(demonstracao: false);

  /// Abre com o PIN ou a senha.
  Future<void> abrir(String segredo) async {
    try {
      await nucleo.abrirComSegredo(segredo);
    } on Falha {
      await _lerGuarda();
      notifyListeners();
      rethrow;
    }
    await _abrirListas(demonstracao: false);
  }

  /// Abre com a chave que o cofre do aparelho devolve depois da biometria.
  Future<void> abrirComBiometria() async {
    final chave = await cofre.ler();
    try {
      await nucleo.abrirComChave(chave);
    } finally {
      chave.fillRange(0, chave.length, 0);
    }
    await _abrirListas(demonstracao: false);
  }

  /// Abre pela frase de recuperacao, gravando o segredo novo.
  Future<void> recuperar(
    String frase,
    String segredo,
    TipoDeSegredo tipo,
  ) async {
    await nucleo.recuperarComFrase(frase, segredo, tipo);
    await preferencias.marcarFrase(conferida: true);
    await _abrirListas(demonstracao: false);
  }

  /// Entra nos dados de exemplo: um banco a' parte, que some ao sair.
  Future<void> entrarNaDemonstracao() async {
    await nucleo.abrirDemonstracao();
    await montarDemonstracao(nucleo, agora());
    await _abrirListas(demonstracao: true);
  }

  /// Fecha o banco. Dos dados de exemplo, volta para onde o aparelho estava (primeira abertura ou bloqueio).
  Future<void> bloquear() async {
    await nucleo.fechar();
    _espaco = null;
    _contas = const [];
    _categorias = const [];
    _posicao = null;
    _totaisDoMes = null;
    _demonstracao = false;
    await _lerGuarda();
    _fase = _guarda == null ? Fase.primeiraVez : Fase.bloqueada;
    notifyListeners();
  }

  /// Troca o PIN ou a senha. A chave do banco e a frase de recuperacao continuam as mesmas.
  Future<void> trocarSegredo(
    String atual,
    String novo,
    TipoDeSegredo tipo,
  ) async {
    try {
      await nucleo.trocarSegredo(atual, novo, tipo);
    } finally {
      await _lerGuarda();
      notifyListeners();
    }
  }

  /// Gera uma frase de recuperacao nova. A antiga deixa de valer na hora, e a nova fica por conferir.
  Future<String> novaFrase(String segredo) async {
    final frase = await nucleo.novaFrase(segredo);
    await preferencias.marcarFrase(conferida: false);
    return frase;
  }

  /// Liga a biometria: entrega a chave do banco aberto ao cofre do aparelho.
  Future<void> ligarBiometria() async {
    final chave = await nucleo.chaveParaOAparelho();
    try {
      await cofre.guardar(chave);
    } finally {
      chave.fillRange(0, chave.length, 0);
    }
    await preferencias.usarBiometria(true);
  }

  Future<void> desligarBiometria() async {
    await cofre.apagar();
    await preferencias.usarBiometria(false);
  }

  Future<void> _abrirListas({required bool demonstracao}) async {
    final espacos = await _garantirEspaco();
    _espaco = espacos.first;
    _demonstracao = demonstracao;
    _fase = Fase.aberta;
    await recarregar();
  }

  /// Rele as listas e as somas depois de uma gravacao.
  Future<void> recarregar() async {
    final espaco = _espaco;
    if (espaco == null) return;
    final hoje = agora();
    final ultimoDia = DateTime(hoje.year, hoje.month + 1, 0);
    _contas = await nucleo.contas(espaco.id);
    _categorias = await nucleo.categorias(espaco.id);
    // o saldo de hoje: parcela e lancamento de data futura ainda nao sairam da conta
    _posicao = await nucleo.posicao(espaco.id, ate: paraIso(hoje));
    _totaisDoMes = await nucleo.totais(
      espaco.id,
      paraIso(DateTime(hoje.year, hoje.month)),
      paraIso(ultimoDia),
    );
    _versao++;
    notifyListeners();
  }
}

/// Cria no espaco as categorias de comeco, com as partes de cada uma.
Future<void> criarCategoriasPadrao(Nucleo nucleo, String espaco) async {
  for (final padrao in categoriasPadrao) {
    final natureza = padrao.receita
        ? NaturezaDaCategoria.receita
        : NaturezaDaCategoria.despesa;
    final mae = await nucleo.salvarCategoria(
      espaco,
      null,
      DadosDaCategoria(
        nome: padrao.nome,
        natureza: natureza,
        arquivada: false,
        cor: padrao.cor,
        icone: padrao.icone,
      ),
    );
    for (final parte in padrao.partes) {
      await nucleo.salvarCategoria(
        espaco,
        null,
        DadosDaCategoria(
          nome: parte,
          natureza: natureza,
          pai: mae.id,
          arquivada: false,
          cor: padrao.cor,
          icone: padrao.icone,
        ),
      );
    }
  }
}
