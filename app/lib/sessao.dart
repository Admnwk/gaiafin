// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

import 'dart:async';
import 'dart:io' show Platform;

import 'package:flutter/foundation.dart';
import 'package:url_launcher/url_launcher.dart';

import 'arquivo.dart';
import 'avisos.dart';
import 'backup.dart';
import 'cofre.dart';
import 'demonstracao.dart';
import 'formatos.dart';
import 'janela.dart';
import 'nucleo.dart';
import 'preferencias.dart';
import 'qr.dart';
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

/// O que aconteceu na ultima entrega da fila de avisos do aparelho ao banco, para a faixa da casca contar.
class EntregaDosAvisos {
  const EntregaDosAvisos({
    required this.resumo,
    required this.perdidos,
    required this.recomecada,
  });

  /// O que o nucleo fez com o lote.
  final ResumoDosAvisos resumo;

  /// Avisos que o aparelho nao conseguiu guardar.
  final int perdidos;

  /// A fila do aparelho nao abriu e foi recomecada.
  final bool recomecada;
}

/// Quanto o bloqueio e o fechar da janela esperam por uma resposta da pasta com o backup no meio. A pasta pode ser de um servico na nuvem
/// que nao responde: passado isso a tela tranca, e o que ficou no meio se resolve no proximo backup.
const Duration esperaDoBackupAoSair = Duration(seconds: 10);

/// O estado que as telas compartilham: a fase, o espaco em uso e as listas que quase toda tela mostra.
class Sessao extends ChangeNotifier {
  Sessao({
    required this.nucleo,
    required this.cofre,
    required this.preferencias,
    this.arquivos = const SeletorDoSistema(),
    this.abrirFoto = luminanciaDaFoto,
    bool? comCamera,
    Future<bool> Function(Uri endereco)? abrirEndereco,
    DestinoDoBackup? destino,
    AvisosDoAparelho? avisos,
    Janela? janela,
    DateTime Function()? agora,
  }) : janela = janela ?? Janela(existe: false),
       comCamera = comCamera ?? Platform.isAndroid,
       abrirEndereco = abrirEndereco ?? _abrirNoNavegador,
       agora = agora ?? DateTime.now,
       destino = DestinoComPrazo(destino ?? _destinoDoSistema),
       avisos = avisos ?? _avisosDoSistema;

  /// O destino do backup de cada sistema, quando quem cria a sessao nao da' outro.
  static DestinoDoBackup get _destinoDoSistema => destinoDoSistema();

  static AvisosDoAparelho get _avisosDoSistema => avisosDoSistema();

  final Nucleo nucleo;
  final CofreDoAparelho cofre;
  final Preferencias preferencias;

  /// De onde vem o arquivo do extrato a importar (e a imagem com o QR Code).
  final EscolherArquivo arquivos;

  /// Abre a foto com o QR Code e devolve a luminancia (o teste troca para nao depender do decodificador).
  final Future<Luminancia> Function(Uint8List foto) abrirFoto;

  /// O QR Code se le pela camera (Android); sem ela (Windows), so' pela imagem.
  final bool comCamera;

  /// Abre o endereco no navegador do aparelho (a consulta da nota). `false` se nao abriu.
  final Future<bool> Function(Uri endereco) abrirEndereco;

  static Future<bool> _abrirNoNavegador(Uri endereco) =>
      launchUrl(endereco, mode: LaunchMode.externalApplication);

  /// Onde os backups sao gravados e de onde vem o backup a restaurar.
  final DestinoComPrazo destino;

  /// A fila dos avisos do banco que o aparelho guardou com o aplicativo trancado.
  final AvisosDoAparelho avisos;

  /// A janela do computador.
  final Janela janela;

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
  Object? _falhaQueFechou;
  Object? _falhaDoExemplo;

  /// Uma frase de recuperacao esta' na tela para ser anotada: escrever 24 palavras no papel leva minutos sem um toque,
  /// e o bloqueio por ociosidade espera mais.
  bool anotandoFrase = false;

  /// Conta as leituras de [recarregar]: so' a ultima entra, e o [bloquear] invalida a que estiver no meio.
  int _leitura = 0;

  /// Quantas vezes a tela saiu (bloqueou ou trocou de banco): quem comecou antes nao tem mais onde mostrar a falha.
  int _saidas = 0;

  /// Ligar e desligar a biometria, um passo de cada vez e na ordem em que foram pedidos.
  Future<void> _filaDaBiometria = Future<void>.value();

  /// Os backups, um de cada vez: o automatico ao sair da tela e o do bloqueio nao gravam dois juntos.
  Future<void> _filaDoBackup = Future<void>.value();

  /// O banco de quem usa tem pelo menos um lancamento (para o aviso de "sem backup").
  bool _temLancamento = false;

  /// As entregas da fila de avisos, uma de cada vez: a do destrancar e a da volta a' tela nao leem a mesma fila.
  Future<void> _filaDosAvisos = Future<void>.value();

  EntregaDosAvisos? _entregaDosAvisos;

  /// O banco aberto e' o de quem usa, e a fila do aparelho pode entrar nele. Toda troca do banco aberto (dados de
  /// exemplo, restaurar por cima) acontece DENTRO da fila dos avisos e desliga isto antes: a entrega que ja' leu a
  /// fila termina no banco em que comecou, e a que vem depois da troca nao entra nos dados de exemplo.
  bool _deQuemUsa = false;

  /// A ultima entrega que tinha algo a contar; some quando quem usa dispensa a faixa ou o banco fecha.
  EntregaDosAvisos? get entregaDosAvisos => _entregaDosAvisos;

  Object? _falhaDosAvisos;

  /// A ultima entrega automatica falhou (a fila ficou no aparelho): a faixa diz, ate' a proxima dar certo.
  Object? get falhaDosAvisos => _falhaDosAvisos;

  /// Quem usa leu a faixa da entrega (ou da falha).
  void dispensarEntregaDosAvisos() {
    if (_entregaDosAvisos == null && _falhaDosAvisos == null) return;
    _entregaDosAvisos = null;
    _falhaDosAvisos = null;
    notifyListeners();
  }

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

  /// O cartao do Inicio sobre o backup: o ultimo falhou, ou ha' lancamentos e nenhum backup ha' 7 dias ou mais
  /// (sem backup nenhum, 7 dias desde que o banco foi visto com lancamento). O salvo em outro lugar tambem conta.
  bool get backupPedeAtencao {
    if (_fase != Fase.aberta || _demonstracao) return false;
    if (preferencias.falhaDoBackup != null) return true;
    if (!_temLancamento) return false;
    final desde = ultimoBackupDeTodosMs ?? preferencias.semBackupDesdeMs;
    return desde != null &&
        agora().millisecondsSinceEpoch - desde >= semBackupAvisaMs;
  }

  /// Quando foi o backup mais novo destes dados, na pasta do automatico ou salvo em outro lugar.
  int? get ultimoBackupDeTodosMs {
    final (daPasta, avulso) = (
      preferencias.ultimoBackupMs,
      preferencias.backupAvulsoMs,
    );
    if (daPasta == null || avulso == null) return daPasta ?? avulso;
    return daPasta > avulso ? daPasta : avulso;
  }

  /// O banco de agora: troca com o banco (comecar vazio, restaurar). O backup salvo por um seletor que ficou aberto
  /// so' conta se o banco ainda e' o mesmo.
  Object _bancoDeAgora = Object();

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
  Future<bool> podeAbrirComBiometria() async {
    if (!preferencias.biometria || !_biometriaDisponivel) return false;
    if (await cofre.temChave()) return true;
    // ligada sem chave no cofre: nao abre nada, e nos Ajustes apareceria como ligada
    await preferencias.biometriaPerdida();
    return false;
  }

  /// Primeira abertura: cria a guarda e o banco. Devolve a frase de recuperacao, e nada depois dela pode falhar: a frase
  /// so' existe nesta resposta. A fase so' muda em [concluirPrimeiraVez], depois de a frase ser mostrada; e' la' que o
  /// banco ganha o espaco, a carteira e as categorias.
  Future<String> criar(String segredo, TipoDeSegredo tipo) =>
      _naTroca(() async {
        // antes da guarda: o disco que recusa para aqui, sem banco criado
        await preferencias.marcarFrase(conferida: false);
        return nucleo.criarGuarda(segredo, tipo);
      });

  /// O banco de quem usa tem pelo menos um espaco. Banco novo (ou cuja primeira abertura foi interrompida) ganha
  /// o espaco pessoal, uma carteira e as categorias de comeco, numa gravacao so' do nucleo.
  Future<List<Espaco>> _garantirEspaco() => nucleo.garantirComeco(
    'Pessoal',
    const DadosDaConta(
      nome: 'Carteira',
      tipo: TipoDeConta.dinheiro,
      saldoInicial: 0,
      arquivada: false,
      cor: 'verde',
      icone: 'carteira',
    ),
    categoriasDeComeco,
  );

  /// A frase foi mostrada e conferida: o aplicativo abre.
  Future<void> concluirPrimeiraVez() => _abrirListas(demonstracao: false);

  /// Abre com o PIN ou a senha.
  Future<void> abrir(String segredo) async {
    try {
      await nucleo.abrirComSegredo(segredo);
    } on Falha catch (falha) {
      final antes = _guarda;
      await _relerGuardaRecusada(
        antes == null
            ? null
            : SituacaoDaGuarda(
                tipo: antes.tipo,
                erros: antes.erros,
                esperaS: falha.esperaS,
                digitos: antes.digitos,
              ),
      );
      rethrow;
    }
    await _abrirListas(demonstracao: false);
  }

  /// Depois de o nucleo recusar uma abertura: a tela mostra a espera e o tipo do segredo de agora. A noticia e' a
  /// recusa, que quem chamou repassa; se a guarda nao se deixar ler, vale [oQueSeSabe] pela propria recusa.
  Future<void> _relerGuardaRecusada(SituacaoDaGuarda? oQueSeSabe) async {
    try {
      await _lerGuarda();
    } on Object catch (erro, pilha) {
      // CALADO-OK: a recusa da abertura sobe e a tela a mostra, com a espera e o tipo que ela mesma diz
      _relatar(erro, pilha, 'ao reler a guarda depois da recusa');
      _guarda = oQueSeSabe;
    }
    notifyListeners();
  }

  /// O arquivo dos dados sumiu (`banco.sumiu`) e quem usa escolheu comecar com o banco vazio. A pasta do backup
  /// automatico e' esquecida ANTES (recusado, nada e' criado): os backups do banco vazio iriam tirando dela os bons.
  /// Com ela sai a data do ultimo backup, que era dos dados sumidos. Isso so' volta com a certeza de que nenhum banco vazio nasceu: o segredo recusado, ou o arquivo que voltou. Na
  /// fila do backup: dois pedidos juntos passam um de cada vez.
  Future<void> comecarVazio(String segredo) =>
      _naTroca(() => _comecarVazio(segredo));

  Future<void> _comecarVazio(String segredo) async {
    await _naFilaDoBackup(() async {
      // o banco muda de nome antes da espera: o seletor que responder durante a gravacao ja' nao conta
      final bancoDeAntes = _bancoDeAgora;
      _bancoDeAgora = Object();
      final BackupDeAntes largado;
      try {
        largado = await preferencias.largarBackup();
      } on Object {
        _bancoDeAgora = bancoDeAntes;
        rethrow;
      }
      final antes = (largado, bancoDeAntes);
      try {
        await nucleo.comecarVazio(segredo);
      } on Object catch (erro) {
        if (_recusadoAoConferir(erro)) await _devolverBackup(antes);
        rethrow;
      }
      if ((await nucleo.espacos()).isNotEmpty) await _devolverBackup(antes);
    });
    await _abrirListas(demonstracao: false);
  }

  Future<void> _devolverBackup((BackupDeAntes, Object) antes) async {
    _bancoDeAgora = antes.$2;
    try {
      await preferencias.devolverBackup(antes.$1);
    } on Object catch (erro, pilha) {
      // CALADO-OK: a memoria ja' voltou; se nenhuma gravacao seguinte der certo, os Ajustes mostram o backup
      // automatico desligado na proxima abertura, e o Inicio avisa que falta backup
      _relatar(erro, pilha, 'ao devolver a pasta do backup');
    }
  }

  /// Abre com a chave que o cofre do aparelho devolve depois da biometria.
  Future<void> abrirComBiometria() async {
    try {
      final chave = await cofre.ler();
      try {
        await nucleo.abrirComChave(chave);
      } finally {
        chave.fillRange(0, chave.length, 0);
      }
    } on Falha catch (falha) {
      // a biometria do aparelho mudou (a chave saiu do cofre) ou a chave de la' e' de outro banco: nenhuma volta a
      // abrir, e a biometria fica desligada ate' quem usa ligar de novo
      if (falha.codigo case 'cofre.invalidado' || 'banco.chave_errada') {
        await preferencias.biometriaPerdida();
      }
      rethrow;
    }
    await _abrirListas(demonstracao: false);
  }

  /// Abre pela frase de recuperacao, gravando o segredo novo.
  Future<void> recuperar(String frase, String segredo, TipoDeSegredo tipo) =>
      _naTroca(() => _recuperar(frase, segredo, tipo));

  Future<void> _recuperar(
    String frase,
    String segredo,
    TipoDeSegredo tipo,
  ) async {
    try {
      await nucleo.recuperarComFrase(frase, segredo, tipo);
    } on Falha catch (falha) {
      if (falha.codigo == 'banco.sumiu') {
        // a frase conferiu e o segredo novo ja' vale: so' falta o arquivo dos dados
        await preferencias.marcarFrase(conferida: true);
        await _relerGuardaRecusada(
          SituacaoDaGuarda(
            tipo: tipo,
            erros: 0,
            esperaS: 0,
            digitos: tipo == TipoDeSegredo.pin ? segredo.length : 0,
          ),
        );
      }
      rethrow;
    }
    await preferencias.marcarFrase(conferida: true);
    await _abrirListas(demonstracao: false);
  }

  /// Entra nos dados de exemplo: um banco a' parte, que some ao sair. So' da primeira abertura, do bloqueio ou dos
  /// dados de quem usa (Ajustes); carregando ou ja' nos exemplos, recusa sem tocar no banco. Dos dados de quem usa, a
  /// tela sai antes de o banco trocar: o que se gravasse nela iria para o banco de exemplo, que e' apagado. Se os
  /// exemplos nao abrem, o banco deles fecha e o aplicativo volta para onde estava (dos dados de quem usa, ao bloqueio,
  /// que diz o que houve).
  Future<void> entrarNaDemonstracao() async {
    if (_fase == Fase.carregando || _demonstracao || _entrada != null) {
      throw StateError('dados de exemplo pedidos na fase $_fase');
    }
    final entrada = _entrada = Completer<void>();
    final dosDados = _fase == Fase.aberta;
    _deQuemUsa = false;
    _falhaDoExemplo = null;
    if (dosDados) _sairDaTela();
    try {
      // o backup e a entrega que ja' comecaram terminam antes, no banco de quem usa
      await _filaDoBackup;
      await _naFilaDosAvisos(nucleo.abrirDemonstracao);
      await montarDemonstracao(nucleo, agora());
      await _abrirListas(demonstracao: true);
    } on Object catch (erro) {
      if (dosDados || _fase == Fase.aberta) {
        _falhaDoExemplo = erro;
        _sairDaTela();
        await _fecharOBanco();
      } else {
        await _soFechar();
      }
      rethrow;
    } finally {
      _entrada = null;
      entrada.complete();
    }
  }

  /// A entrada nos dados de exemplo que esta' no meio; o [bloquear] espera por ela. Da primeira abertura e do bloqueio a
  /// fase so' muda no fim: uma segunda entrada fecharia o banco da primeira.
  Completer<void>? _entrada;

  /// Os dados de exemplo nao abriram a partir dos dados de quem usa: o bloqueio diz. Sai na proxima abertura.
  Object? get falhaDoExemplo => _falhaDoExemplo;

  /// A restauracao que falhou com o aplicativo indo ao bloqueio: ele diz o que houve. Sai na proxima abertura.
  Object? get falhaQueFechou => _falhaQueFechou;

  /// A restauracao falhou: se a tela que pediu ja' saiu (bloqueou com o seletor do backup de antes aberto) ou o banco
  /// nao reabriu, quem conta e' o bloqueio.
  Future<void> _dizerQueNaoRestaurou(Object erro) async {
    // a fase se olha tambem depois da espera: a tela pode ter bloqueado enquanto o banco respondia
    if (_fase == Fase.aberta &&
        await _bancoResponde() &&
        _fase == Fase.aberta) {
      return;
    }
    _falhaQueFechou = erro;
    if (_fase == Fase.aberta) {
      await bloquear();
    } else {
      notifyListeners();
    }
  }

  /// O nucleo tem banco aberto e ele responde (a restauracao que falhou pode nao ter reaberto o de antes).
  Future<bool> _bancoResponde() async {
    try {
      await nucleo.marca();
      return true;
    } on Object catch (erro, pilha) {
      // CALADO-OK: sem resposta a tela vai ao bloqueio, que diz o motivo; o PIN ou a senha abrem de novo
      if (erro is! Falha) _relatar(erro, pilha, 'ao conferir o banco');
      return false;
    }
  }

  /// As trocas do banco, da frase ou da senha que estao em curso: cada uma completa quando termina, bem ou mal.
  final _trocas = <Future<void>>{};

  Future<T> _naTroca<T>(Future<T> Function() trocar) async {
    final fim = Completer<void>();
    _trocas.add(fim.future);
    try {
      return await trocar();
    } finally {
      _trocas.remove(fim.future);
      fim.complete();
    }
  }

  /// Espera a troca do banco, da frase ou da senha que esta' em curso, ate' o ultimo passo dela: o programa que sai no
  /// meio deixa a chave velha no cofre, ou o backup de um banco valendo para outro. Nao lanca.
  Future<void> terminarTrocas() async {
    while (_trocas.isNotEmpty) {
      await Future.wait(_trocas.toList());
    }
  }

  /// Espera o [backup] enquanto a pasta responde. `false` se um pedido a ela passou [esperaDoBackupAoSair] sem resposta (e
  /// ele segue por conta propria). O tempo do nucleo, que gera e confere o arquivo, nao e' silencio da pasta.
  Future<bool> _enquantoResponde(Future<void> backup) async {
    const passo = Duration(seconds: 1);
    final feito = backup.then((_) => true);
    var calada = Duration.zero;
    while (calada < esperaDoBackupAoSair) {
      final antes = destino.respostas;
      if (await feito.timeout(passo, onTimeout: () => false)) return true;
      final esperando = destino.pedidos > destino.respostas;
      calada = esperando && destino.respostas == antes
          ? calada + passo
          : Duration.zero;
    }
    return false;
  }

  /// Fecha o banco. Dos dados de exemplo, volta para onde o aparelho estava (primeira abertura ou bloqueio). O backup que
  /// a pasta nao responde nao segura a tela: passada a [esperaDoBackupAoSair], ela tranca e o aviso do backup conta.
  /// Nao lanca: quem chama e' o ciclo de vida e o botao Sair, que nao esperam a resposta.
  Future<void> bloquear() async {
    // fechar o banco no meio da entrada nos exemplos deixaria ela abrir depois do bloqueio. So' espera se ha' uma: a tela
    // sai na mesma volta em que o bloqueio foi pedido
    final entrada = _entrada;
    if (entrada != null) await entrada.future;
    final deQuemUsa = _fase == Fase.aberta && !_demonstracao;
    _fechouSemResposta = false;
    _sairDaTela();
    // com a tela ja' fechada, o automatico grava antes de o banco fechar (e o que estava gravando termina)
    final backup = deQuemUsa
        ? _backupAutomatico().then((_) => _filaDoBackup)
        : _filaDoBackup;
    // a restauracao e a troca da frase usam a mesma fila: fechar o banco no meio delas deixaria quem usa sem saber qual
    // vale. Essas terminam (cada pedido a' pasta ja' tem prazo)
    if (_trocas.isNotEmpty) {
      await backup;
    } else if (!await _enquantoResponde(backup)) {
      _fechouSemResposta = true;
      if (!_soFaltaLimpar) await _anotarSemResposta();
    }
    await _fecharOBanco(esperarOBackup: false);
  }

  /// O bloqueio desistiu de esperar a pasta: o backup que ficou no meio acha o banco fechado, e o motivo e' ela.
  bool _fechouSemResposta = false;

  /// O backup ja' esta' gravado, conferido e anotado: a pasta que se cala agora so' deixa de tirar os velhos.
  bool _soFaltaLimpar = false;

  Future<void> _anotarSemResposta() async {
    try {
      await preferencias.backupFalhou(
        codigo: 'backup.sem_resposta',
        ms: agora().millisecondsSinceEpoch,
      );
    } on Object catch (erro, pilha) {
      // CALADO-OK: a memoria ja' guarda o motivo, e o Inicio e os Ajustes o mostram; o disco volta a ser tentado
      _relatar(erro, pilha, 'ao anotar o backup sem resposta');
    }
  }

  /// A tela sai ANTES de fechar ou trocar o banco: nada fica tocavel enquanto isso, e a leitura no meio nao volta.
  void _sairDaTela() {
    _saidas++;
    _leitura++;
    _deQuemUsa = false;
    _espaco = null;
    _contas = const [];
    _categorias = const [];
    _posicao = null;
    _totaisDoMes = null;
    _plano = null;
    _metas = const [];
    _falhaNoPlano = null;
    _temLancamento = false;
    _entregaDosAvisos = null;
    _falhaDosAvisos = null;
    _dia = null;
    _demonstracao = false;
    _fase = Fase.carregando;
    notifyListeners();
  }

  Future<void> _soFechar() async {
    try {
      await nucleo.fechar();
    } on Object catch (erro, pilha) {
      _relatar(erro, pilha, 'ao fechar o banco');
    }
  }

  /// Fecha o banco e mostra a tela que a guarda pede. Nao lanca.
  Future<void> _fecharOBanco({bool esperarOBackup = true}) async {
    if (esperarOBackup) await _filaDoBackup;
    await _soFechar();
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

  /// O nucleo recusou ao CONFERIR, antes de gravar qualquer coisa: o segredo (`guarda.rs` `abrir_lido`), o backup
  /// (`copia.rs` `abrir`) ou a sessao. Depois da troca so' saem `arquivo.*` e `banco.*`.
  static bool _recusadoAoConferir(Object erro) =>
      erro is Falha &&
      const {
        'guarda.segredo_errado',
        'guarda.aguarde',
        'guarda.frase_errada',
        'backup.senha_errada',
        'backup.sem_senha',
        'backup.nao_e_backup',
        'backup.ilegivel',
        'backup.grande',
        'banco.versao_mais_nova',
        'sessao.fechada',
        'sessao.demonstracao',
      }.contains(erro.codigo);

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
  Future<void> trocarSegredo(String atual, String novo, TipoDeSegredo tipo) =>
      _naTroca(() async {
        try {
          await nucleo.trocarSegredo(atual, novo, tipo);
        } finally {
          await _lerGuarda();
          notifyListeners();
        }
      });

  /// Sorteia uma frase de recuperacao para anotar. Nada muda ainda: a de antes vale ate' [trocarFrase], e quem parar no
  /// meio (voltou, bloqueou, o programa caiu) nao fica sem nenhuma.
  Future<String> sortearFrase(String segredo) => nucleo.sortearFrase(segredo);

  /// Troca o que abre um backup. Na fila dele: um que ja' comecou, com o de antes, termina e so' entao a marca sai. E a
  /// marca sai antes da troca: se o programa morrer no meio, o automatico ainda grava um que abre com o novo.
  Future<void> _mudarAbertura(Future<void> Function() mudar) {
    return _naTroca(
      () => _naFilaDoBackup(() async {
        final marca = preferencias.marcaDoUltimoBackup;
        await preferencias.aberturaDoBackupMudou();
        try {
          await mudar();
        } on Object catch (erro) {
          if (_recusadoAoConferir(erro)) {
            await preferencias.aberturaDoBackupMudou(voltar: marca);
          }
          rethrow;
        }
      }),
    );
  }

  /// A frase anotada e conferida passa a valer, e a de antes deixa de abrir.
  /// Com pasta do backup, ja' grava um backup que abre com a frase nova (os antigos seguem com a antiga); a falha
  /// desse backup fica no aviso do backup, nao impede a frase.
  /// [aoValer]: a frase nova passou a valer (o backup que vem depois ainda pode demorar).
  Future<void> trocarFrase(
    String segredo,
    String frase, {
    void Function()? aoValer,
  }) async {
    await _mudarAbertura(() => nucleo.trocarFrase(segredo, frase));
    aoValer?.call();
    // conferida nao lanca (`Preferencias.marcarFrase`)
    await preferencias.marcarFrase(conferida: true);
    if (preferencias.pastaDoBackup != null) {
      try {
        // sem conferir a fase: se a tela bloqueou agora, a falha tem de ficar anotada para o aviso
        await _naFilaDoBackup(_fazerBackup);
      } on Object catch (erro, pilha) {
        // CALADO-OK: a falha fica em preferencias.falhaDoBackup, e o Inicio e os Ajustes mostram o motivo
        if (erro is! Falha) {
          _relatar(erro, pilha, 'ao gravar o backup da frase nova');
        }
      }
    }
  }

  /// Liga a biometria: entrega a chave do banco aberto ao cofre do aparelho. Se a preferencia nao grava, a chave
  /// sai do cofre e a falha volta a quem pediu: na proxima abertura a biometria estaria desligada com a chave la'.
  Future<void> ligarBiometria() => _naFilaDaBiometria(() async {
    final chave = await nucleo.chaveParaOAparelho();
    try {
      await cofre.guardar(chave);
    } finally {
      chave.fillRange(0, chave.length, 0);
    }
    try {
      await preferencias.usarBiometria(true);
    } on Object {
      try {
        await cofre.apagar();
      } on Object catch (erro, pilha) {
        // CALADO-OK: a chave pode ter ficado no cofre, mas com a biometria desligada (abaixo) ninguem a le; o
        // proximo ligar escreve por cima e o desligar tenta apagar de novo
        _relatar(
          erro,
          pilha,
          'ao tirar do cofre a chave da biometria que nao gravou',
        );
      }
      try {
        await preferencias.usarBiometria(false);
      } on Object catch (erro, pilha) {
        // CALADO-OK: a memoria ja' mudou (desligada nos Ajustes) e o disco nao guardou o "ligada"; a falha que
        // quem tocou ve e' a de cima
        _relatar(erro, pilha, 'ao desfazer a biometria que nao gravou');
      }
      rethrow;
    }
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
    _falhaQueFechou = null;
    _falhaDoExemplo = null;
    _fase = Fase.aberta;
    _deQuemUsa = !demonstracao;
    await recarregar();
    // os avisos que chegaram com o banco trancado entram agora, sem segurar a tela
    if (!demonstracao) unawaited(entregarAvisos());
  }

  /// Entrega a' caixa os avisos que o aparelho guardou. Nao lanca: quem chama e' o destrancar e a volta a' tela,
  /// que nao esperam. A falha fica relatada e a fila do aparelho fica como estava (tenta de novo na proxima).
  Future<void> entregarAvisos() async {
    try {
      await buscarAvisos();
    } on Object catch (erro, pilha) {
      _relatar(erro, pilha, 'ao entregar os avisos do banco');
      // quem usa ve na faixa que os avisos nao entraram agora (e que ficaram guardados no aparelho)
      if (_deQuemUsa) {
        // a noticia agora e' a falha: o resumo de uma entrega anterior nao fica por cima dela
        _entregaDosAvisos = null;
        _falhaDosAvisos = erro;
        notifyListeners();
      }
    }
  }

  /// Entrega a' caixa os avisos que o aparelho guardou e devolve o que aconteceu (`null`: nada na fila, ou nao e'
  /// o banco de quem usa). A fila do aparelho so' se apaga depois de o banco aceitar o lote inteiro.
  Future<EntregaDosAvisos?> buscarAvisos() => _naFilaDosAvisos(_buscarAvisos);

  /// Repete ao leitor do aparelho a lista dos aplicativos ligados, lida do banco agora. Na mesma fila da entrega:
  /// a lista lida antes de uma gravacao nunca chega ao aparelho depois da lista nova.
  Future<void> repetirLigados() => _naFilaDosAvisos(_repetirLigados);

  Future<T> _naFilaDosAvisos<T>(Future<T> Function() passo) {
    final feito = _filaDosAvisos.then((_) => passo());
    _filaDosAvisos = feito.then<void>((_) {}, onError: (Object _) {});
    return feito;
  }

  Future<void> _repetirLigados() async {
    // o leitor do aparelho consulta esta lista sem abrir o banco: o banco e' a fonte, a lista se refaz daqui
    final fontes = await nucleo.fontesDeCaptura();
    await avisos.ligar([
      for (final f in fontes)
        if (f.ligada) f.pacote,
    ]);
  }

  void _limparFalhaDosAvisos() {
    if (_falhaDosAvisos == null) return;
    _falhaDosAvisos = null;
    notifyListeners();
  }

  Future<EntregaDosAvisos?> _buscarAvisos() async {
    if (!avisos.existe || !_deQuemUsa) return null;
    await _repetirLigados();
    final fila = await avisos.ler();
    if (!fila.temAlgo) {
      _limparFalhaDosAvisos();
      return null;
    }
    final resumo = fila.avisos.isEmpty
        ? const ResumoDosAvisos(
            novos: 0,
            repetidos: 0,
            semFonte: 0,
            naoLidos: 0,
            comDiaIlegivel: [],
          )
        : await nucleo.receberAvisos(fila.avisos);
    final recibo = fila.recibo;
    if (recibo != null) {
      try {
        await avisos.apagar(recibo);
      } on Object catch (erro, pilha) {
        // CALADO-OK: quem usa ve o resumo (o lote ja' entrou no banco); a fila que ficou no aparelho volta na
        // proxima entrega e o banco conta cada aviso como repetido
        _relatar(erro, pilha, 'ao apagar a fila do aparelho depois da entrega');
      }
    }
    if (resumo.comDiaIlegivel.isNotEmpty) {
      // vai ao registro do aplicativo (nao e' erro do aplicativo: a faixa ja' conta quantos), so' a conta: a chave que o
      // aparelho da' ao aviso leva o que o outro aplicativo quis por nela
      debugPrint(
        'gaiafin: avisos com o dia ilegivel: ${resumo.comDiaIlegivel.length}',
      );
    }
    final entrega = EntregaDosAvisos(
      resumo: resumo,
      perdidos: fila.perdidos,
      recomecada: fila.recomecada,
    );
    // o banco fechou depois de aceitar o lote: a faixa nao aparece na tela trancada
    if (!_deQuemUsa) return entrega;
    _entregaDosAvisos = entrega;
    _falhaDosAvisos = null;
    if (resumo.novos > 0) {
      await depoisDeGravar();
    } else {
      notifyListeners();
    }
    return entrega;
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
    var temLancamento = _temLancamento;
    // so' a leitura que deu certo anota "sem backup desde" no disco
    var viuLancamento = false;
    try {
      temLancamento = (await nucleo.movimentos(
        espaco.id,
        const FiltroDeMovimentos(limite: 1),
      )).isNotEmpty;
      viuLancamento = temLancamento;
    } on Object catch (erro, pilha) {
      // CALADO-OK: o saldo e as listas abrem; o aviso do backup segue a data ja' anotada (sem anotar data nova sem
      // ter visto lancamento). A mesma leitura falhando aparece na lista do Inicio, que mostra o erro.
      temLancamento = true;
      if (erro is! Falha) _relatar(erro, pilha, 'ao ver se ha lancamento');
    }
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
    _temLancamento = temLancamento;
    if (!_demonstracao) {
      // muda na memoria na hora e nao lanca: a leitura nao espera o disco
      unawaited(
        preferencias.trazerDatasFuturas(agora().millisecondsSinceEpoch),
      );
    }
    if (viuLancamento &&
        !_demonstracao &&
        preferencias.ultimoBackupMs == null &&
        preferencias.semBackupDesdeMs == null) {
      // CALADO-OK: preferencia que nao gravou volta a ser anotada na proxima leitura (a falha vai ao registro)
      unawaited(
        preferencias
            .semBackupDesde(agora().millisecondsSinceEpoch)
            .catchError(
              (Object erro, StackTrace pilha) =>
                  _relatar(erro, pilha, 'ao anotar desde quando falta backup'),
            ),
      );
    }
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

  // ---------------------------------------------------------------- backup

  /// O banco aberto e' o de quem usa (nao os dados de exemplo).
  void _exigirDadosDeQuemUsa() {
    if (_fase != Fase.aberta) {
      throw const Falha(codigo: 'sessao.fechada', esperaS: 0);
    }
    if (_demonstracao) {
      throw const Falha(codigo: 'sessao.demonstracao', esperaS: 0);
    }
  }

  Future<T> _naFilaDoBackup<T>(Future<T> Function() passo) {
    final feito = _filaDoBackup.then((_) => passo());
    _filaDoBackup = feito.then<void>((_) {}, onError: (Object _) {});
    return feito;
  }

  /// Escolhe a pasta do backup automatico no seletor do sistema e ja' grava o primeiro backup nela. `false` se
  /// quem usa desistiu; a falha do primeiro backup volta para a tela (e a pasta fica escolhida).
  Future<bool> escolherPastaDoBackup() async {
    _exigirDadosDeQuemUsa();
    final pasta = await destino.escolherPasta();
    if (pasta == null) return false;
    await preferencias.usarPastaDoBackup(pasta);
    await fazerBackup();
    return true;
  }

  /// Desliga o backup automatico (os backups que ja' estao na pasta ficam la').
  Future<void> esquecerPastaDoBackup() => preferencias.usarPastaDoBackup(null);

  /// A pasta escolhida ainda existe e aceita gravar.
  Future<bool> pastaDoBackupValida() async {
    final pasta = preferencias.pastaDoBackup;
    if (pasta == null) return false;
    try {
      return await destino.pastaValida(pasta);
    } on Falha catch (falha) {
      // so' a pasta perdida e' "pasta invalida"; outra falha sobe (a tela nao afirma o que nao leu)
      if (falha.codigo == 'backup.pasta_perdida') return false;
      rethrow;
    }
  }

  /// Grava um backup na pasta do automatico, rele do destino, confere ate' o fim e so' entao conta como feito;
  /// depois apaga os mais velhos alem de [backupsGuardados]. A falha volta para quem pediu e fica guardada para o
  /// aviso do Inicio e dos Ajustes.
  Future<void> fazerBackup() {
    _exigirDadosDeQuemUsa();
    return _naFilaDoBackup(_fazerBackup);
  }

  /// Sem conferir a fase: o bloqueio chama com a tela ja' fechada e o banco ainda aberto. O de [antesDeRestaurar] leva
  /// outro nome e fica fora da conta dos [backupsGuardados]: nao tira nenhum da pasta, e nenhum o tira.
  Future<void> _fazerBackup({bool antesDeRestaurar = false}) async {
    final pasta = preferencias.pastaDoBackup;
    if (pasta == null) {
      throw const Falha(codigo: 'backup.sem_pasta', esperaS: 0);
    }
    final semConta = await _tirarInacabados(pasta);
    final String feito;
    try {
      // a marca antes dos bytes: uma escrita no meio deixa a marca velha, e o proximo automatico grava de novo
      final marca = await nucleo.marca();
      final bytes = await nucleo.fazerBackup();
      final pedido = await preferencias.comecarBackup(
        pasta,
        (aparelho) => antesDeRestaurar
            ? nomeDoBackupDeAntes(aparelho, agora())
            : nomeDoBackup(aparelho, agora()),
      );
      final nome = await destino.gravar(pasta, pedido, bytes);
      feito = nome;
      try {
        await nucleo.conferirBackup(await destino.ler(pasta, nome));
      } on Object catch (erro) {
        // o que foi lido e nao e' um backup inteiro sai da pasta. O que nao se conseguiu ler ou conferir (a pasta nao
        // respondeu, o banco fechou) pode estar inteiro: fica anotado como inacabado, e o proximo backup o confere
        if (_naoEBackupInteiro(erro)) {
          await destino
              .apagar(pasta, nome)
              .then((_) {}, onError: (Object _) {});
        }
        rethrow;
      }
      // gravado e conferido: e' backup feito, mesmo que a preferencia nao grave (fica fora do catch abaixo)
      try {
        await preferencias.backupFeito(
          ms: agora().millisecondsSinceEpoch,
          marca: marca,
          nome: nome,
          pedido: pedido,
        );
      } on Object catch (erro, pilha) {
        // CALADO-OK: o backup esta' na pasta; a memoria ja' conta com ele nesta sessao e, se o disco nao guardar,
        // o automatico da proxima abertura so' grava mais um
        _relatar(erro, pilha, 'ao anotar o backup feito');
      }
    } on Object catch (erro, pilha) {
      final codigo = switch (erro) {
        Falha(codigo: 'sessao.fechada') when _fechouSemResposta =>
          'backup.sem_resposta',
        Falha(:final codigo) => codigo,
        _ => 'arquivo.falha',
      };
      if (erro is! Falha) _relatar(erro, pilha, 'ao fazer o backup');
      try {
        await preferencias.backupFalhou(
          codigo: codigo,
          ms: agora().millisecondsSinceEpoch,
        );
      } on Object catch (erroAoAnotar, pilhaAoAnotar) {
        // CALADO-OK: a falha do backup e' a que sobe (a tela a mostra); a memoria ja' guarda o motivo para o aviso
        _relatar(erroAoAnotar, pilhaAoAnotar, 'ao anotar a falha do backup');
      }
      rethrow;
    }
    if (antesDeRestaurar) return;
    _soFaltaLimpar = true;
    try {
      await _apagarOsVelhos(pasta, feito, semConta);
    } finally {
      _soFaltaLimpar = false;
    }
  }

  /// O backup que o programa nao terminou de gravar (morreu no meio) fica na pasta com nome de backup e contaria entre os
  /// [backupsGuardados], no lugar de um bom: sai o que nao confere. Nao lanca. Devolve os pedidos que nao se resolveram
  /// nesta pasta: o arquivo deles nao entra na conta, mesmo que so' apareca depois.
  Future<Set<String>> _tirarInacabados(String pasta) async {
    final inacabados = preferencias.inacabados;
    // os de um banco que ja' saiu (sem pasta) nao se conferem mais
    final pedidos = {
      for (final MapEntry(key: pedido, value: onde) in inacabados.entries)
        if (onde.isNotEmpty) pedido,
    };
    if (pedidos.isEmpty) return inacabados.keys.toSet();
    final resolvidos = <String>{};
    final semResposta = <String>{};
    try {
      for (final backup in await destino.listar(pasta)) {
        // o de outra pasta tambem se procura: a pasta que mudou de lugar tem outro endereco e os mesmos arquivos
        final deste = pedidos.where((p) => ehOPedido(backup.nome, p)).toSet();
        if (deste.isEmpty) continue;
        final resolveu = await _tirarSeNaoConfere(pasta, backup.nome);
        (resolveu ? resolvidos : semResposta).addAll(deste);
      }
    } on Object catch (erro, pilha) {
      // CALADO-OK: os pedidos seguem anotados e o proximo backup tenta de novo; o de agora se faz do mesmo jeito
      if (erro is! Falha) _relatar(erro, pilha, 'ao tirar o backup inacabado');
      return inacabados.keys.toSet();
    }
    resolvidos.removeAll(semResposta);
    // so' se esquece o que foi achado na pasta em que ficou: o que nao aparece ainda pode chegar (a pasta na nuvem que
    // demora), e o achado em outra nao diz nada do original
    await preferencias.esquecerInacabados({
      for (final pedido in resolvidos)
        if (inacabados[pedido] == pasta) pedido,
    });
    return inacabados.keys.toSet().difference(resolvidos);
  }

  /// A conferencia leu o arquivo e ele nao e' um backup inteiro. Outra falha (a pasta, o banco) nao diz isso.
  static bool _naoEBackupInteiro(Object erro) =>
      erro is Falha &&
      const {'backup.ilegivel', 'backup.nao_e_backup'}.contains(erro.codigo);

  /// O arquivo confere e fica, ou nao e' um backup inteiro e sai. `false` se nao deu para saber ou para tirar.
  Future<bool> _tirarSeNaoConfere(String pasta, String nome) async {
    try {
      final bytes = await destino.ler(pasta, nome);
      try {
        await nucleo.conferirBackup(bytes);
      } on Falha catch (falha) {
        if (!_naoEBackupInteiro(falha)) rethrow;
        await destino.apagar(pasta, nome);
      }
      return true;
    } on Object catch (erro, pilha) {
      // CALADO-OK: segue anotado, fora da conta dos guardados, e o proximo backup tenta de novo
      if (erro is! Falha) _relatar(erro, pilha, 'ao tirar o backup inacabado');
      return false;
    }
  }

  /// Mantem na pasta os [backupsGuardados] automaticos mais novos DESTE aparelho, contando o [feito] agora, que nunca sai:
  /// outro aparelho pode gravar na mesma pasta, e os dele sao ele quem tira. O de data futura nao conta nem sai: ou o
  /// relogio ja' esteve adiantado, ou esta' atrasado agora e ele e' o mais recente, e daqui nao da' para saber qual. So'
  /// apaga o que tem nome de backup deste aparelho E comeca como um backup. O inacabado que nao deu para conferir
  /// ([semConta]) nao toma o lugar de um bom.
  Future<void> _apagarOsVelhos(
    String pasta,
    String feito,
    Set<String> semConta,
  ) async {
    final aparelho = preferencias.aparelho;
    if (aparelho == null) return;
    try {
      final agoraMs = agora().millisecondsSinceEpoch;
      final achados = [
        for (final backup in await destino.listar(pasta))
          if (backup.nome != feito &&
              nomeDoAparelho(backup.nome, aparelho) &&
              !semConta.any((p) => ehOPedido(backup.nome, p)) &&
              backup.modificadoMs <= agoraMs)
            backup,
      ];
      achados.sort((a, b) {
        final porData = b.modificadoMs.compareTo(a.modificadoMs);
        return porData != 0 ? porData : b.nome.compareTo(a.nome);
      });
      for (final velho in achados.skip(backupsGuardados - 1)) {
        final bytes = await destino.ler(pasta, velho.nome);
        if (!comecaComoBackup(bytes)) continue;
        await destino.apagar(pasta, velho.nome);
      }
    } on Object catch (erro, pilha) {
      // CALADO-OK: o backup novo ja' conferiu e conta; a pasta so' fica com mais de 7 ate' a proxima limpeza
      if (erro is! Falha) _relatar(erro, pilha, 'ao apagar os backups antigos');
    }
  }

  /// O backup automatico: com pasta, fora dos dados de exemplo, se o ultimo tem [intervaloDoAutomaticoMs] ou mais
  /// e o banco mudou desde ele. Nao lanca: quem chama e' o ciclo de vida; a falha fica para o aviso.
  /// Antes, a preferencia que o disco recusou e' gravada de novo (o aplicativo pode ser encerrado daqui em diante).
  Future<void> backupAutomatico() async {
    await preferencias.regravarSeFaltou();
    if (_fase != Fase.aberta || _demonstracao) return;
    await _backupAutomatico();
  }

  Future<void> _backupAutomatico() async {
    if (preferencias.pastaDoBackup == null) return;
    try {
      await _naFilaDoBackup(() async {
        // na fila: o backup ou a troca da frase que esta' no meio termina antes de se olhar o ultimo
        final ultimoMs = preferencias.ultimoBackupMs;
        if (ultimoMs != null &&
            // sem a marca, o ultimo abre com a frase ou a senha de antes ([Preferencias.aberturaDoBackupMudou])
            preferencias.marcaDoUltimoBackup != null &&
            agora().millisecondsSinceEpoch - ultimoMs <
                intervaloDoAutomaticoMs &&
            // relogio do aparelho recuado: grava (melhor um a mais que nenhum)
            agora().millisecondsSinceEpoch >= ultimoMs) {
          return;
        }
        if (await nucleo.marca() == preferencias.marcaDoUltimoBackup) {
          final agoraMs = agora().millisecondsSinceEpoch;
          final ultimo = preferencias.ultimoBackupMs;
          if (ultimo != null && ultimo <= agoraMs) return;
          // a data foi esquecida, ou e' do relogio adiantado: o arquivo desta marca, se confere, e' igual ao banco
          if (await _oUltimoDaPastaConfere()) {
            await preferencias.backupDaPastaAindaVale(agoraMs);
            return;
          }
        }
        await _fazerBackup();
      });
    } on Object catch (erro, pilha) {
      // CALADO-OK: a falha fica em preferencias.falhaDoBackup; o Inicio e os Ajustes mostram o motivo
      if (erro is! Falha) _relatar(erro, pilha, 'no backup automatico');
    }
  }

  /// O arquivo do ultimo backup, o da marca guardada, ainda esta' na pasta e confere ate' o fim.
  Future<bool> _oUltimoDaPastaConfere() async {
    final (pasta, nome) = (
      preferencias.pastaDoBackup,
      preferencias.nomeDoUltimoBackup,
    );
    if (pasta == null || nome == null) return false;
    try {
      await nucleo.conferirBackup(await destino.ler(pasta, nome));
      return true;
    } on Object catch (erro, pilha) {
      // CALADO-OK: sem ele, o automatico faz outro agora; se a pasta falhar, e' esse outro que diz o motivo
      if (erro is! Falha) _relatar(erro, pilha, 'ao conferir o da pasta');
      return false;
    }
  }

  /// Faz um backup e salva onde quem usa escolher. `false` se desistiu. O backup e' conferido antes de sair.
  Future<bool> exportarBackup() async {
    _exigirDadosDeQuemUsa();
    // a hora dos dados, nao a de quando quem usa terminou de escolher o lugar
    final quando = agora().millisecondsSinceEpoch;
    final banco = _bancoDeAgora;
    final saidas = _saidas;
    try {
      final bytes = await nucleo.fazerBackup();
      await nucleo.conferirBackup(bytes);
      if (!await destino.exportar(nomeDoBackupAvulso(agora()), bytes)) {
        return false;
      }
    } on Object catch (erro) {
      // a tela que pediu ja' saiu (bloqueou no meio, mesmo que ja' tenha aberto de novo): quem conta e' o aviso do Inicio
      if (saidas != _saidas) {
        await _naFilaDoBackup(() async {
          if (!identical(banco, _bancoDeAgora)) return;
          await preferencias.backupAvulsoFalhou(
            codigo: erro is Falha ? erro.codigo : 'arquivo.falha',
            ms: quando,
          );
        });
      }
      rethrow;
    }
    // na fila: o comecar vazio que esta' no meio termina (ou se desfaz) antes de se saber de que banco e' o arquivo
    await _naFilaDoBackup(() async {
      if (identical(banco, _bancoDeAgora)) {
        await preferencias.backupAvulso(quando);
      }
    });
    return true;
  }

  /// Escolhe o arquivo do backup a restaurar; `null` se desistiu.
  Future<Uint8List?> escolherBackup() => destino.escolherBackup();

  /// O que o cabecalho do backup diz, para quem escolheu confirmar.
  Future<ResumoDoBackup> resumoDoBackup(Uint8List bytes) =>
      nucleo.resumoDoBackup(bytes);

  /// Primeira abertura pelo backup: os dados do backup, o PIN ou a senha novos.
  Future<void> restaurarNaPrimeiraVez(
    Uint8List bytes,
    AberturaDoBackup abertura,
    String texto,
    String segredo,
    TipoDeSegredo tipo,
  ) => _naTroca(
    () => _restaurarNaPrimeiraVez(bytes, abertura, texto, segredo, tipo),
  );

  Future<void> _restaurarNaPrimeiraVez(
    Uint8List bytes,
    AberturaDoBackup abertura,
    String texto,
    String segredo,
    TipoDeSegredo tipo,
  ) async {
    // quem abriu pela frase sabe a frase; pela senha do backup, a frase de quem fez o backup segue por conferir, e
    // isso se grava ANTES de restaurar (recusado, nada foi restaurado)
    final pelaFrase = abertura == AberturaDoBackup.frase;
    if (!pelaFrase) await preferencias.marcarFrase(conferida: false);
    await nucleo.restaurarNaPrimeiraVez(bytes, abertura, texto, segredo, tipo);
    // o banco ja' e' o do backup: o que vem depois nao pode fazer a tela dizer que a restauracao falhou
    await _esquecerBackupDoBancoQueSaiu();
    if (pelaFrase) await preferencias.marcarFrase(conferida: true);
    await _abrirListas(demonstracao: false);
  }

  /// O backup dos dados de agora, antes de uma restauracao ja' conferida. O que uma tentativa de ha' pouco deixou na pasta
  /// serve, se o banco nao mudou e o arquivo confere: a restauracao que falha e se repete nao enche a pasta.
  Future<void> _guardarOsDeAgora() async {
    final ultimo = preferencias.nomeDoUltimoBackup;
    if (ultimo != null &&
        nomeDeAntesDeRestaurar(ultimo) &&
        await nucleo.marca() == preferencias.marcaDoUltimoBackup &&
        await _oUltimoDaPastaConfere()) {
      return;
    }
    await _fazerBackup(antesDeRestaurar: true);
  }

  /// Troca o banco aberto pelo do backup. O segredo e o backup sao conferidos primeiro: a tentativa recusada nao grava nem
  /// apaga nada na pasta. Depois, o banco atual vira um backup: na pasta do automatico ou, sem
  /// pasta, exportado onde quem usa escolher (desistir de exportar cancela a restauracao). O PIN ou a senha atuais
  /// confirmam e continuam abrindo. A chave do cofre era a do banco que saiu: e' apagada e, com a biometria
  /// ligada, guardada de novo (pede o dedo; recusada, a biometria desliga).
  ///
  /// Devolve se a frase de recuperacao e a senha do backup passaram a ser as do backup (ele era de outro banco); no do
  /// mesmo banco seguem as de agora.
  Future<bool> restaurarPorCima(
    Uint8List bytes,
    AberturaDoBackup abertura,
    String texto,
    String segredo,
  ) async {
    _exigirDadosDeQuemUsa();
    if (_restaurando) throw StateError('restauracao pedida no meio de outra');
    _restaurando = true;
    try {
      return await _naTroca(
        () => _restaurarPorCima(bytes, abertura, texto, segredo),
      );
    } finally {
      _restaurando = false;
    }
  }

  /// O que se confere no comeco vale para o banco de agora: outra restauracao no meio o trocaria.
  bool _restaurando = false;

  Future<bool> _restaurarPorCima(
    Uint8List bytes,
    AberturaDoBackup abertura,
    String texto,
    String segredo,
  ) async {
    final pelaFrase = abertura == AberturaDoBackup.frase;
    // lida logo antes de mudar: a frase pode ter sido conferida com o seletor do backup de antes aberto
    var conferidaAntes = false;
    final bool fraseDoBackup;
    var trocando = false;
    try {
      fraseDoBackup = await nucleo.conferirRestauracao(
        bytes,
        abertura,
        texto,
        segredo,
      );
      _exigirDadosDeQuemUsa();
      // sem pasta, quem usa escolhe o lugar, e isso demora: a marca diz depois se o banco ainda e' o que foi salvo
      int? marcaSalva;
      if (preferencias.pastaDoBackup == null) {
        marcaSalva = await nucleo.marca();
        if (!await exportarBackup()) {
          throw const Falha(codigo: 'backup.sem_copia_do_atual', esperaS: 0);
        }
      }
      await _naFilaDoBackup(
        // dentro da fila dos avisos: nenhuma entrega grava entre o backup dos dados de agora e a troca do banco
        () => _naFilaDosAvisos(() async {
          var salva = marcaSalva;
          if (salva == null) {
            await _guardarOsDeAgora();
            salva = preferencias.marcaDoUltimoBackup;
          }
          // pela senha do backup, a frase dele fica por conferir: gravado ANTES de trocar o banco (recusado, nada muda)
          if (fraseDoBackup && !pelaFrase) {
            conferidaAntes = preferencias.fraseConferida;
            await preferencias.marcarFrase(conferida: false);
          }
          // a ultima coisa antes da troca: o que entrou no banco depois do backup se perderia
          if (await nucleo.marca() != salva) {
            throw const Falha(codigo: 'backup.mudou_no_meio', esperaS: 0);
          }
          trocando = true;
          try {
            await nucleo.restaurarPorCima(bytes, abertura, texto, segredo);
          } on Object catch (erro) {
            // recusado ao conferir, o banco nao trocou: a fila continua podendo entrar nele
            if (!_recusadoAoConferir(erro)) _deQuemUsa = false;
            rethrow;
          }
          _deQuemUsa = false;
        }),
      );
    } on Object catch (erro) {
      if (!trocando || _recusadoAoConferir(erro)) {
        // o banco nao trocou e a frase dele segue como estava; outra falha pode vir depois da troca (a ponte diz "a
        // troca chegou a acontecer"): fica por conferir
        if (conferidaAntes && !preferencias.fraseConferida) {
          await preferencias.marcarFrase(conferida: true);
        }
      } else {
        // sem saber se o banco trocou, o backup de antes nao pode passar por backup do que ficou no lugar. A marca
        // fica: por ela o automatico, sem esperar as 20 h, so' grava outro se o banco trocou mesmo
        await _esquecerBackupDoBancoQueSaiu(manterAMarca: true);
      }
      await _dizerQueNaoRestaurou(erro);
      rethrow;
    }
    // o banco ja' e' o do backup: o que vem depois nao pode impedir as listas dele de abrir, nem fazer a tela dizer
    // que a restauracao falhou. A chave velha sai do cofre primeiro; a nova espera o dedo e fica por ultimo.
    var comBiometria = false;
    try {
      comBiometria = await _apagarChaveVelha();
    } on Object catch (erro, pilha) {
      // CALADO-OK: a biometria aparece desligada nos Ajustes; o PIN ou a senha abrem
      _relatar(erro, pilha, 'ao refazer a biometria depois de restaurar');
    }
    await _esquecerBackupDoBancoQueSaiu();
    if (comBiometria) await _guardarChaveNova();
    // conferida nao lanca (`Preferencias.marcarFrase`). No backup do mesmo banco a frase digitada pode ser a antiga: a que
    // vale segue como estava
    if (fraseDoBackup && pelaFrase) {
      await preferencias.marcarFrase(conferida: true);
    }
    await _abrirListas(demonstracao: false);
    return fraseDoBackup;
  }

  /// O "ultimo backup" era dos dados que sairam, e o seletor que ficou aberto tambem. Nao lanca. Muda na memoria antes
  /// de gravar (`Preferencias._mudar`): o automatico desta sessao ja' ve o ultimo esquecido.
  Future<void> _esquecerBackupDoBancoQueSaiu({
    bool manterAMarca = false,
  }) async {
    _bancoDeAgora = Object();
    try {
      await preferencias.esquecerUltimoBackup(manterAMarca: manterAMarca);
    } on Object catch (erro, pilha) {
      // CALADO-OK: a memoria ja' mudou; no disco, a proxima gravacao das preferencias leva o mapa inteiro
      _relatar(erro, pilha, 'ao esquecer o ultimo backup depois de restaurar');
    }
  }

  /// A chave do cofre era a do banco que saiu: sai do cofre, e a biometria fica desligada ate' a nova entrar. Devolve
  /// se ela estava ligada e a chave nova pode ser guardada; se a velha nao saiu, a biometria segue desligada.
  Future<bool> _apagarChaveVelha() async {
    final comBiometria = preferencias.biometria;
    try {
      await desligarBiometria();
      return comBiometria;
    } on Object catch (erro, pilha) {
      // CALADO-OK: a biometria aparece desligada nos Ajustes; o PIN ou a senha abrem
      _relatar(erro, pilha, 'ao apagar a chave velha do cofre');
      await preferencias.usarBiometria(false);
      return false;
    }
  }

  /// Com a biometria que estava ligada, a chave do banco novo entra no cofre (pede o dedo). Nao lanca.
  Future<void> _guardarChaveNova() async {
    try {
      await ligarBiometria();
    } on Object catch (erro, pilha) {
      // CALADO-OK: recusada ou cancelada, a biometria fica desligada nos Ajustes; o PIN ou a senha abrem
      if (erro is! Falha) {
        _relatar(erro, pilha, 'ao guardar a chave nova no cofre');
      }
    }
  }

  Future<bool> temSenhaDoBackup() => nucleo.temSenhaDoBackup();

  /// Define, troca ou (com `null`) tira a senha do backup. Os backups feitos antes seguem com a senha de antes.
  /// O proximo automatico ja' sai com a de agora.
  Future<void> definirSenhaDoBackup(String segredo, String? senha) =>
      _mudarAbertura(() => nucleo.definirSenhaDoBackup(segredo, senha));
}

/// Sem backup ha' este tempo, com lancamentos, o Inicio avisa.
const int semBackupAvisaMs = 7 * 24 * 60 * 60 * 1000;

/// O automatico so' grava se o ultimo backup tem pelo menos isto.
const int intervaloDoAutomaticoMs = 20 * 60 * 60 * 1000;

/// As [categoriasPadrao] como o nucleo recebe, para o comeco do banco.
final List<CategoriaDeComeco> categoriasDeComeco = [
  for (final padrao in categoriasPadrao)
    CategoriaDeComeco(
      dados: DadosDaCategoria(
        nome: padrao.nome,
        natureza: padrao.receita
            ? NaturezaDaCategoria.receita
            : NaturezaDaCategoria.despesa,
        arquivada: false,
        cor: padrao.cor,
        icone: padrao.icone,
      ),
      partes: padrao.partes,
    ),
];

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
