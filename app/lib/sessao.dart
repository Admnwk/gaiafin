// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

import 'package:flutter/foundation.dart';

import 'arquivo.dart';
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
    this.arquivos = const SeletorDoSistema(),
    DateTime Function()? agora,
  }) : agora = agora ?? DateTime.now;

  final Nucleo nucleo;
  final CofreDoAparelho cofre;
  final Preferencias preferencias;

  /// De onde vem o arquivo do extrato a importar.
  final EscolherArquivo arquivos;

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
  PlanoDoMes? _plano;
  List<Meta> _metas = const [];
  Object? _falhaNoPlano;
  bool _biometriaDisponivel = false;
  int _versao = 0;
  Object? _falhaAoIniciar;

  /// Conta as leituras de [recarregar]: so' a ultima entra, e o [bloquear] invalida a que estiver no meio.
  int _leitura = 0;

  /// Ligar e desligar a biometria, um passo de cada vez e na ordem em que foram pedidos.
  Future<void> _filaDaBiometria = Future<void>.value();

  Fase get fase => _fase;

  /// A leitura da situacao do aparelho falhou: a tela de carregando mostra o erro e deixa tentar de novo.
  Object? get falhaAoIniciar => _falhaAoIniciar;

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

  /// O plano do mes de hoje: o que da' para gastar, os tetos e as metas.
  PlanoDoMes? get plano => _plano;

  /// As metas vivas, com o nome e a conta de cada uma.
  List<Meta> get metas => _metas;

  /// A ultima leitura do plano falhou: o cartao do plano diz que nao leu, em vez de sumir.
  Object? get falhaNoPlano => _falhaNoPlano;

  /// O aparelho tem biometria pronta para usar.
  bool get biometriaDisponivel => _biometriaDisponivel;

  /// Muda a cada gravacao: as listas que dependem do banco releem quando ela muda.
  int get versao => _versao;

  /// O dia das listas abertas: o de [agora] na ultima releitura. Toda tela conta "hoje" por ele, para nao haver
  /// dois dias na mesma tela perto da meia-noite; a virada do dia rele tudo ([conferirODia]).
  DateTime get dia => _dia ?? _soODia(agora());
  DateTime? _dia;

  static DateTime _soODia(DateTime instante) =>
      DateTime(instante.year, instante.month, instante.day);

  /// O dia de hoje, como o nucleo recebe.
  String get hoje => paraIso(dia);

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
  /// Nao lanca: a falha fica em [falhaAoIniciar] (ela vem depois do runApp, e ninguem mais a veria).
  Future<void> iniciar() async {
    _falhaAoIniciar = null;
    _fase = Fase.carregando;
    notifyListeners();
    try {
      _biometriaDisponivel = await cofre.disponivel();
      await _lerGuarda();
    } on Object catch (erro, pilha) {
      _relatar(erro, pilha, 'ao ler a situacao do aparelho');
      _falhaAoIniciar = erro;
      notifyListeners();
      return;
    }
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

  /// Entra nos dados de exemplo: um banco a' parte, que some ao sair. So' da primeira abertura, do bloqueio ou dos
  /// dados de quem usa (Ajustes); carregando ou ja' nos exemplos, recusa sem tocar no banco.
  Future<void> entrarNaDemonstracao() async {
    if (_fase == Fase.carregando || _demonstracao) {
      throw StateError('dados de exemplo pedidos na fase $_fase');
    }
    await nucleo.abrirDemonstracao();
    await montarDemonstracao(nucleo, agora());
    await _abrirListas(demonstracao: true);
  }

  /// Fecha o banco. Dos dados de exemplo, volta para onde o aparelho estava (primeira abertura ou bloqueio).
  /// Nao lanca: quem chama e' o ciclo de vida e o botao Sair, que nao esperam a resposta.
  Future<void> bloquear() async {
    // a tela sai ANTES de fechar o banco: nada fica tocavel enquanto ele fecha, e a leitura no meio nao volta
    _leitura++;
    _espaco = null;
    _contas = const [];
    _categorias = const [];
    _posicao = null;
    _totaisDoMes = null;
    _plano = null;
    _metas = const [];
    _falhaNoPlano = null;
    _dia = null;
    _demonstracao = false;
    _fase = Fase.carregando;
    notifyListeners();
    try {
      await nucleo.fechar();
    } on Object catch (erro, pilha) {
      _relatar(erro, pilha, 'ao fechar o banco');
    }
    try {
      await _lerGuarda();
    } on Object catch (erro, pilha) {
      // sem a guarda lida nao se sabe se e' a primeira vez: a tela mostra a falha e o "Tentar de novo"
      _relatar(erro, pilha, 'ao ler a guarda depois de fechar');
      _falhaAoIniciar = erro;
      notifyListeners();
      return;
    }
    _fase = _guarda == null ? Fase.primeiraVez : Fase.bloqueada;
    notifyListeners();
  }

  void _relatar(Object erro, StackTrace pilha, String quando) {
    FlutterError.reportError(
      FlutterErrorDetails(
        exception: erro,
        stack: pilha,
        library: 'gaiafin',
        context: ErrorDescription(quando),
      ),
    );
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
  Future<void> ligarBiometria() => _naFilaDaBiometria(() async {
    final chave = await nucleo.chaveParaOAparelho();
    try {
      await cofre.guardar(chave);
    } finally {
      chave.fillRange(0, chave.length, 0);
    }
    await preferencias.usarBiometria(true);
  });

  Future<void> desligarBiometria() => _naFilaDaBiometria(() async {
    await cofre.apagar();
    await preferencias.usarBiometria(false);
  });

  /// Ligar e desligar mexem no cofre e na preferencia: juntos, o guardar de um chegava depois do apagar do
  /// outro, e a chave ficava no cofre com a chave desligada na tela.
  Future<void> _naFilaDaBiometria(Future<void> Function() passo) {
    final feito = _filaDaBiometria.then((_) => passo());
    // a falha volta para quem pediu; a fila segue para o proximo
    _filaDaBiometria = feito.then<void>((_) {}, onError: (Object _) {});
    return feito;
  }

  Future<void> _abrirListas({required bool demonstracao}) async {
    final espacos = await _garantirEspaco();
    _espaco = espacos.first;
    _demonstracao = demonstracao;
    _fase = Fase.aberta;
    await recarregar();
  }

  /// Rele as listas depois de uma gravacao que JA' deu certo. Nao lanca: devolvida a' tela, a falha da releitura
  /// soltava o botao e o toque seguinte gravava de novo. A falha e' relatada e a versao muda mesmo assim, para cada
  /// tela reler (e mostrar o proprio erro, se o banco continuar sem responder).
  Future<void> depoisDeGravar() async {
    try {
      await recarregar();
    } on Object catch (erro, pilha) {
      _relatar(erro, pilha, 'ao reler depois de gravar');
      _versao++;
      notifyListeners();
    }
  }

  /// O dia virou desde a ultima releitura (meia-noite com o aplicativo aberto, ou a volta de outro dia): rele
  /// tudo, e as telas recontam "hoje", o saldo e o mes. Nao lanca, como [depoisDeGravar].
  Future<void> conferirODia() async {
    if (_fase != Fase.aberta || _soODia(agora()) == dia) return;
    await depoisDeGravar();
  }

  /// Rele as listas e as somas depois de uma gravacao.
  Future<void> recarregar() async {
    final espaco = _espaco;
    if (espaco == null) return;
    final leitura = ++_leitura;
    final hoje = _soODia(agora());
    final ultimoDia = DateTime(hoje.year, hoje.month + 1, 0);
    final contas = await nucleo.contas(espaco.id);
    final categorias = await nucleo.categorias(espaco.id);
    // o saldo de hoje: parcela e lancamento de data futura ainda nao sairam da conta
    final posicao = await nucleo.posicao(espaco.id, ate: paraIso(hoje));
    final totais = await nucleo.totais(
      espaco.id,
      paraIso(DateTime(hoje.year, hoje.month)),
      paraIso(ultimoDia),
    );
    // o plano que nao leu nao tranca o resto: o saldo e as listas abrem, e o cartao do plano avisa
    PlanoDoMes? plano;
    var metas = const <Meta>[];
    Object? falhaNoPlano;
    try {
      plano = await nucleo.plano(espaco.id, paraIso(hoje));
      metas = await nucleo.metas(espaco.id);
    } on Object catch (erro, pilha) {
      // CALADO-OK: o cartao "Posso gastar hoje" mostra que o plano nao foi lido e deixa tentar de novo
      plano = null;
      falhaNoPlano = erro;
      if (erro is! Falha) _relatar(erro, pilha, 'ao ler o plano do mes');
    }
    // bloqueou no meio, ou uma leitura mais nova comecou: esta resposta e' velha e nao entra
    if (leitura != _leitura) return;
    _dia = hoje;
    _contas = contas;
    _categorias = categorias;
    _posicao = posicao;
    _totaisDoMes = totais;
    _plano = plano;
    _metas = metas;
    _falhaNoPlano = falhaNoPlano;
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
