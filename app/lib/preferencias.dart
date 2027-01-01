// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

import 'dart:convert';
import 'dart:io';
import 'dart:math';

import 'package:material_ui/material_ui.dart';

import 'backup.dart' show inacabadosGuardados, sortearAparelho;

/// Onde as preferencias ficam gravadas.
abstract class ArmazemDePreferencias {
  Future<Map<String, Object?>> ler();
  Future<void> gravar(Map<String, Object?> valores);
}

/// Um arquivo de texto na pasta do aplicativo. So' guarda gosto (tema, valores a' mostra): nada que precise de cifra.
class ArquivoDePreferencias implements ArmazemDePreferencias {
  const ArquivoDePreferencias(this.caminho);

  final String caminho;

  /// So' o arquivo que nao existe vale como "sem preferencias". O que existe e o sistema nao deixa ler sobe: a partida mostra
  /// e deixa tentar de novo, em vez de abrir com os padroes e gravar por cima dele.
  @override
  Future<Map<String, Object?>> ler() async {
    final List<int> bytes;
    try {
      bytes = await File(caminho).readAsBytes();
    } on PathNotFoundException {
      // CALADO-OK: a primeira abertura, com os padroes
      return {};
    }
    try {
      final lido = jsonDecode(utf8.decode(bytes));
      if (lido is Map<String, Object?>) return lido;
    } on FormatException {
      // CALADO-OK: segue para o arquivo estragado, que o Inicio e os Ajustes contam
    }
    return _estragado();
  }

  /// O conteudo nao se le: uma copia fica ao lado (para quem quiser olhar) e o aplicativo abre com os padroes. O backup
  /// automatico ficaria desligado sem ninguem saber: a falha dele, gravada aqui, diz o que fazer.
  Future<Map<String, Object?>> _estragado() async {
    // uma copia, e nao o rename: se a gravacao dos padroes falhar, o estragado continua no lugar e a proxima abertura passa
    // por aqui de novo; sem ele, ela acharia que nunca houve preferencias e calaria o aviso
    await File(caminho).copy('$caminho.estragado');
    final padroes = <String, Object?>{
      'falha_do_backup': 'backup.preferencias',
      'falha_do_backup_ms': DateTime.now().millisecondsSinceEpoch,
    };
    await gravar(padroes);
    return padroes;
  }

  /// Grava num temporario e troca de nome: o arquivo nunca fica pela metade (pela metade, ele voltava aos padroes,
  /// com a biometria desligada e a chave ainda no cofre). O rename substitui o que existe
  /// (`dart-sdk/lib/io/file.dart:281`). O disco que recusa volta a quem pediu: a biometria precisa saber que a
  /// preferencia nao ficou, senao a chave ficava no cofre com a biometria desligada na proxima abertura.
  @override
  Future<void> gravar(Map<String, Object?> valores) async {
    final temporario = File('$caminho.tmp');
    try {
      await temporario.writeAsString(jsonEncode(valores), flush: true);
      await temporario.rename(caminho);
    } on IOException {
      try {
        await temporario.delete();
      } on IOException {
        // CALADO-OK: a sobra .tmp nao e' lida por ninguem e a proxima gravacao escreve por cima; a falha que
        // importa e' a de cima, relancada aqui
      }
      rethrow;
    }
  }
}

/// O que o aparelho sabia do backup do banco que saiu ([Preferencias.largarBackup]).
typedef BackupDeAntes = ({
  String? pasta,
  int? ultimoMs,
  int? marca,
  String? falha,
  int? falhaMs,
  int? semDesdeMs,
  int? avulsoMs,
  Map<String, String> inacabados,
});

/// O gosto de quem usa: tema, valores a' mostra e biometria.
class Preferencias extends ChangeNotifier {
  Preferencias(this._armazem);

  final ArmazemDePreferencias _armazem;

  ThemeMode _modo = ThemeMode.system;
  bool _ocultarValores = false;
  bool _protegerDaCaptura = true;
  bool _biometria = false;
  bool _fraseConferida = false;
  Set<String> _dispensadas = {};
  String? _pastaDoBackup;
  int? _ultimoBackupMs;
  int? _marcaDoUltimoBackup;
  String? _nomeDoUltimoBackup;
  String? _falhaDoBackup;
  int? _falhaDoBackupMs;

  /// A falha guardada e' de um backup salvo em outro lugar, nao do da pasta.
  bool _falhaDoAvulso = false;
  int? _semBackupDesdeMs;
  int? _backupAvulsoMs;
  String? _aparelho;
  Map<String, String> _inacabados = {};

  /// As gravacoes, uma de cada vez e na ordem: duas juntas podiam terminar ao contrario e deixar a velha valendo.
  Future<void> _gravacao = Future<void>.value();

  ThemeMode get modo => _modo;

  /// Os valores aparecem como bolinhas ate' quem usa pedir para ver.
  bool get ocultarValores => _ocultarValores;

  /// No computador, a foto da tela e o compartilhamento veem a janela preta. Ligado ate' quem usa desligar.
  bool get protegerDaCaptura => _protegerDaCaptura;

  /// Quem usa ligou a abertura por biometria.
  bool get biometria => _biometria;

  /// Quem usa ja' mostrou que anotou a frase de recuperacao que esta' valendo.
  bool get fraseConferida => _fraseConferida;

  /// As sugestoes de conta fixa que quem usa dispensou (conta e descricao). Ficam so' neste aparelho.
  Set<String> get dispensadas => Set.unmodifiable(_dispensadas);

  /// A pasta do backup automatico (a ficha que o destino entende); `null` sem pasta escolhida.
  String? get pastaDoBackup => _pastaDoBackup;

  /// Quando o ultimo backup conferido foi gravado (por este aparelho), em milissegundos desde 1970.
  int? get ultimoBackupMs => _ultimoBackupMs;

  /// A marca do banco no ultimo backup: o automatico so' grava de novo se ela mudou.
  int? get marcaDoUltimoBackup => _marcaDoUltimoBackup;

  /// O arquivo do backup dessa marca, na pasta do automatico. So' vale com ela: quem esquece a marca nao o apaga.
  String? get nomeDoUltimoBackup => _nomeDoUltimoBackup;

  /// O codigo da falha do ultimo backup tentado (`null` se o ultimo deu certo) e quando foi.
  String? get falhaDoBackup => _falhaDoBackup;
  int? get falhaDoBackupMs => _falhaDoBackupMs;

  /// Desde quando o banco tem lancamento e nenhum backup feito por este aparelho (o aviso do Inicio conta daqui).
  int? get semBackupDesdeMs => _semBackupDesdeMs;

  /// Quando quem usa salvou um backup destes dados em outro lugar. Nao conta para o automatico: o aplicativo nao
  /// alcanca aquele arquivo de novo, e a pasta do automatico continua precisando do dela.
  int? get backupAvulsoMs => _backupAvulsoMs;

  /// O nome sorteado deste aparelho nos backups dele; `null` antes do primeiro ([comecarBackup]).
  String? get aparelho => _aparelho;

  /// Os backups pedidos a' pasta que ainda nao se sabe se ficaram inteiros: o programa pode ter morrido no meio da
  /// escrita, e o pedaco ficaria com nome de backup bom. Do nome pedido para a pasta; pasta vazia: era de um banco que ja'
  /// saiu, nao da' mais para conferir, e o arquivo so' nao conta entre os guardados.
  Map<String, String> get inacabados => Map.unmodifiable(_inacabados);

  Future<void> carregar() async {
    final v = await _armazem.ler();
    _modo = ThemeMode.values.firstWhere(
      (m) => m.name == v['modo'],
      orElse: () => ThemeMode.system,
    );
    _ocultarValores = v['ocultar_valores'] == true;
    _protegerDaCaptura = v['proteger_da_captura'] != false;
    _biometria = v['biometria'] == true;
    _fraseConferida = v['frase_conferida'] == true;
    final dispensadas = v['sugestoes_dispensadas'];
    _dispensadas = _textos(dispensadas);
    final pasta = v['pasta_do_backup'];
    _pastaDoBackup = pasta is String && pasta.isNotEmpty ? pasta : null;
    _ultimoBackupMs = _inteiro(v['ultimo_backup_ms']);
    _marcaDoUltimoBackup = _inteiro(v['marca_do_ultimo_backup']);
    final nome = v['nome_do_ultimo_backup'];
    _nomeDoUltimoBackup = nome is String && nome.isNotEmpty ? nome : null;
    final falha = v['falha_do_backup'];
    _falhaDoBackup = falha is String && falha.isNotEmpty ? falha : null;
    _falhaDoBackupMs = _inteiro(v['falha_do_backup_ms']);
    _falhaDoAvulso = v['falha_do_avulso'] == true;
    _semBackupDesdeMs = _inteiro(v['sem_backup_desde_ms']);
    _backupAvulsoMs = _inteiro(v['backup_avulso_ms']);
    final aparelho = v['aparelho'];
    _aparelho = aparelho is String && aparelho.isNotEmpty ? aparelho : null;
    final inacabados = v['backups_inacabados'];
    _inacabados = {
      if (inacabados is Map)
        for (final MapEntry(:key, :value) in inacabados.entries)
          if (key is String && value is String) key: value,
    };
    notifyListeners();
  }

  static Set<String> _textos(Object? lista) => lista is List
      ? {
          for (final item in lista)
            if (item is String) item,
        }
      : {};

  static int? _inteiro(Object? valor) => valor is int ? valor : null;

  /// Quantas mudancas ja' entraram na memoria (a volta de uma gravacao recusada so' vale se nenhuma veio depois).
  int _mudancas = 0;

  /// Muda e grava; a falha do disco volta a quem pediu e a memoria volta ao de antes ([voltar] so' desfaz o campo
  /// que ainda tem o valor que esta mudanca pos). Se outra mudanca entrou depois, a gravacao dela levou o mapa com
  /// esta mudanca: o mapa desfeito e' gravado de novo, para o disco nao ficar com o que a tela disse ter falhado.
  Future<void> _mudarOuVoltar(
    VoidCallback mudanca,
    void Function({required bool outraDepois}) voltar,
  ) async {
    final gravacao = _mudar(mudanca);
    final esta = _mudancas;
    try {
      await gravacao;
    } on Object {
      final outraDepois = _mudancas != esta;
      voltar(outraDepois: outraDepois);
      notifyListeners();
      if (outraDepois) {
        try {
          await _mudar(() {});
        } on Object catch (erro, pilha) {
          // CALADO-OK: a falha de cima e' a que sobe (a tela a mostra); o disco segue atras e o
          // `regravarSeFaltou` ao sair da tela grava o mapa desfeito
          FlutterError.reportError(
            FlutterErrorDetails(
              exception: erro,
              stack: pilha,
              library: 'gaiafin',
              context: ErrorDescription('ao regravar a preferencia desfeita'),
            ),
          );
        }
      }
      rethrow;
    }
  }

  Future<void> _mudar(VoidCallback mudanca) {
    _mudancas++;
    mudanca();
    notifyListeners();
    final valores = {
      'modo': _modo.name,
      'ocultar_valores': _ocultarValores,
      'proteger_da_captura': _protegerDaCaptura,
      'biometria': _biometria,
      'frase_conferida': _fraseConferida,
      'sugestoes_dispensadas': _dispensadas.toList(),
      'pasta_do_backup': _pastaDoBackup,
      'ultimo_backup_ms': _ultimoBackupMs,
      'marca_do_ultimo_backup': _marcaDoUltimoBackup,
      'nome_do_ultimo_backup': _nomeDoUltimoBackup,
      'falha_do_backup': _falhaDoBackup,
      'falha_do_backup_ms': _falhaDoBackupMs,
      'falha_do_avulso': _falhaDoAvulso,
      'sem_backup_desde_ms': _semBackupDesdeMs,
      'backup_avulso_ms': _backupAvulsoMs,
      'aparelho': _aparelho,
      'backups_inacabados': _inacabados,
    };
    final feita = _gravacao.then((_) => _armazem.gravar(valores));
    // a gravacao leva o mapa inteiro: a ultima que deu certo deixa o disco igual a' memoria
    _gravacao = feita.then<void>(
      (_) => _faltouGravar = false,
      onError: (Object _) => _faltouGravar = true,
    );
    return feita;
  }

  /// A ultima gravacao foi recusada: o disco esta' atras da memoria.
  bool _faltouGravar = false;

  /// Grava de novo o mapa inteiro se a ultima gravacao foi recusada (a frase nova por conferir, por exemplo, nao
  /// pode voltar como conferida na proxima abertura). Nao lanca: a falha vai ao registro de erros.
  Future<void> regravarSeFaltou() async {
    await _gravacao;
    if (_faltouGravar) await _mudarGosto(() {}, 'que tinha ficado para tras');
  }

  /// Gosto tocado na tela (tema, valores a' mostra, sugestao dispensada): vale na hora, mesmo que o disco recuse.
  /// A tela chama sem esperar; a falha vai ao registro de erros e nao derruba quem tocou.
  Future<void> _mudarGosto(VoidCallback mudanca, String oQue) async {
    try {
      await _mudar(mudanca);
    } on Object catch (erro, pilha) {
      // CALADO-OK: a escolha vale na tela ate' fechar; a proxima gravacao (ou o `regravarSeFaltou` ao sair da
      // tela) leva o mapa inteiro; se nenhuma der certo, a proxima abertura volta a' gravada
      FlutterError.reportError(
        FlutterErrorDetails(
          exception: erro,
          stack: pilha,
          library: 'gaiafin',
          context: ErrorDescription('ao gravar a preferencia $oQue'),
        ),
      );
    }
  }

  Future<void> escolherModo(ThemeMode modo) =>
      _mudarGosto(() => _modo = modo, 'do tema');

  Future<void> ocultar(bool ocultar) =>
      _mudarGosto(() => _ocultarValores = ocultar, 'dos valores a mostra');

  Future<void> escolherProtecao(bool proteger) =>
      _mudarGosto(() => _protegerDaCaptura = proteger, 'da captura de tela');

  /// A falha ao gravar volta a quem pediu: a `Sessao` desfaz o cofre.
  Future<void> usarBiometria(bool usar) => _mudar(() => _biometria = usar);

  /// O cofre nao tem mais a chave. Nao lanca: o aviso de quem usa e' o da biometria, e nao o do disco.
  Future<void> biometriaPerdida() =>
      _mudarGosto(() => _biometria = false, 'da biometria perdida');

  Future<void> dispensar(String sugestao) => _mudarGosto(
    () => _dispensadas = {..._dispensadas, sugestao},
    'da sugestao dispensada',
  );

  /// Conferida: nao lanca (a tela de conferir chama sem esperar; o pior e' pedir para conferir de novo).
  /// Por conferir: a falha do disco volta a quem pediu, que marca ANTES de trocar a frase: recusado, a frase velha
  /// segue valendo e o disco nunca guarda "conferida" para uma frase que ninguem conferiu.
  Future<void> marcarFrase({required bool conferida}) {
    _marcasDaFrase++;
    return conferida
        ? _mudarGosto(() => _fraseConferida = true, 'da frase conferida')
        : _porConferir();
  }

  /// Quantas vezes a frase foi marcada: a volta de um "por conferir" recusado so' vale se nenhuma marca veio depois
  /// (outra troca de frase em voo deixa a dela valendo).
  int _marcasDaFrase = 0;

  Future<void> _porConferir() {
    final antes = _fraseConferida;
    final esta = _marcasDaFrase;
    // a frase nao trocou: a memoria volta a' que o disco guarda
    return _mudarOuVoltar(() => _fraseConferida = false, ({
      required outraDepois,
    }) {
      if (_marcasDaFrase == esta) _fraseConferida = antes;
    });
  }

  /// Troca a pasta do backup automatico (`null` desliga). A falha antiga era da pasta antiga: sai. Numa pasta nova,
  /// o ultimo backup (que ficou na outra) deixa de contar: o automatico grava nela sem esperar as 20 h.
  /// O disco que recusa volta a quem pediu e a memoria volta a' pasta de antes ([_mudarOuVoltar]): a tela diz que a
  /// escolha falhou, e nada grava depois a escolha que falhou.
  Future<void> usarPastaDoBackup(String? pasta) {
    final antes = (
      _pastaDoBackup,
      _ultimoBackupMs,
      _marcaDoUltimoBackup,
      _falhaDoBackup,
      _falhaDoBackupMs,
    );
    var esqueceuOUltimo = false;
    return _mudarOuVoltar(
      () {
        if (pasta != null && pasta != _pastaDoBackup) {
          esqueceuOUltimo = true;
          _ultimoBackupMs = null;
          _marcaDoUltimoBackup = null;
        }
        _pastaDoBackup = pasta;
        _falhaDoBackup = null;
        _falhaDoBackupMs = null;
      },
      ({required outraDepois}) {
        // a pasta, so' se ainda e' a que esta mudanca pos; o ultimo backup e a falha, so' sem outra mudanca depois
        // (um backup anotado depois tambem os deixa nulos, e a falha antiga nao pode voltar por cima dele)
        if (_pastaDoBackup == pasta) _pastaDoBackup = antes.$1;
        if (outraDepois) return;
        if (esqueceuOUltimo) {
          _ultimoBackupMs = antes.$2;
          _marcaDoUltimoBackup = antes.$3;
        }
        _falhaDoBackup = antes.$4;
        _falhaDoBackupMs = antes.$5;
      },
    );
  }

  /// Antes de um banco vazio nascer no lugar do que sumiu: a pasta do automatico e tudo o que se sabia dos backups
  /// saem numa gravacao so', porque eram dos dados de antes. O disco que recusa volta a quem pediu, com a memoria
  /// como estava. Devolve o que saiu, para [devolverBackup].
  Future<BackupDeAntes> largarBackup() async {
    final antes = (
      pasta: _pastaDoBackup,
      ultimoMs: _ultimoBackupMs,
      marca: _marcaDoUltimoBackup,
      falha: _falhaDoBackup,
      falhaMs: _falhaDoBackupMs,
      semDesdeMs: _semBackupDesdeMs,
      avulsoMs: _backupAvulsoMs,
      inacabados: _inacabados,
    );
    await _mudarOuVoltar(
      () => _porBackup((
        pasta: null,
        ultimoMs: null,
        marca: null,
        falha: null,
        falhaMs: null,
        semDesdeMs: null,
        avulsoMs: null,
        inacabados: _semPasta(antes.inacabados),
      )),
      ({required outraDepois}) => _porBackup(antes),
    );
    return antes;
  }

  /// Nenhum banco novo nasceu: o que [largarBackup] tirou volta a valer.
  Future<void> devolverBackup(BackupDeAntes antes) =>
      _mudar(() => _porBackup(antes));

  void _porBackup(BackupDeAntes backup) {
    _pastaDoBackup = backup.pasta;
    _ultimoBackupMs = backup.ultimoMs;
    _marcaDoUltimoBackup = backup.marca;
    _falhaDoBackup = backup.falha;
    _falhaDoBackupMs = backup.falhaMs;
    _semBackupDesdeMs = backup.semDesdeMs;
    _backupAvulsoMs = backup.avulsoMs;
    _inacabados = backup.inacabados;
  }

  /// Vai pedir a' pasta um backup com o nome que [nomear] da' para este aparelho: anota antes de gravar, para o pedaco
  /// que ficar se o programa morrer no meio sair depois. Nao lanca: sem a anotacao no disco o backup se faz do mesmo
  /// jeito.
  Future<String> comecarBackup(
    String pasta,
    String Function(String aparelho) nomear,
  ) async {
    final aparelho = _aparelho ?? sortearAparelho();
    final pedido = nomear(aparelho);
    await _mudarGosto(() {
      _aparelho = aparelho;
      // do mais velho para o mais novo; o que falha sempre nao faz a lista crescer sem fim
      final todos = [
        ..._semEstes({pedido}).entries,
        MapEntry(pedido, pasta),
      ];
      _inacabados = Map.fromEntries(
        todos.skip(max(0, todos.length - inacabadosGuardados)),
      );
    }, 'do backup que vai comecar');
    return pedido;
  }

  /// O que sobrou destes pedidos ja' saiu da pasta (ou nada sobrou). Nao lanca.
  Future<void> esquecerInacabados(Set<String> pedidos) => _mudarGosto(
    () => _inacabados = _semEstes(pedidos),
    'dos backups inacabados',
  );

  Map<String, String> _semEstes(Set<String> pedidos) => {
    for (final MapEntry(:key, :value) in _inacabados.entries)
      if (!pedidos.contains(key)) key: value,
  };

  static Map<String, String> _semPasta(Map<String, String> inacabados) => {
    for (final pedido in inacabados.keys) pedido: '',
  };

  /// Um backup foi gravado e conferido, com este nome na pasta ([pedido]: o nome que se pediu a ela).
  Future<void> backupFeito({
    required int ms,
    required int marca,
    required String nome,
    required String pedido,
  }) => _mudar(() {
    _inacabados = _semEstes({pedido});
    _ultimoBackupMs = ms;
    _marcaDoUltimoBackup = marca;
    _nomeDoUltimoBackup = nome;
    _falhaDoBackup = null;
    _falhaDoBackupMs = null;
  });

  /// O que abre um backup (a frase ou a senha dele) mudou: o ultimo da pasta abre com o de antes. Sem a marca dele, o
  /// proximo automatico grava outro sem esperar as 20 h nem o banco mudar. Nao lanca.
  /// Com [voltar], a troca foi recusada: a marca de antes ([marcaDoUltimoBackup]) segue valendo.
  Future<void> aberturaDoBackupMudou({int? voltar}) => _mudarGosto(
    () => _marcaDoUltimoBackup = voltar,
    'do backup que abre com a frase ou a senha de antes',
  );

  /// O backup tentado falhou: o Inicio e os Ajustes mostram o motivo ate' o proximo dar certo.
  Future<void> backupFalhou({required String codigo, required int ms}) =>
      _mudar(() {
        _falhaDoBackup = codigo;
        _falhaDoBackupMs = ms;
        _falhaDoAvulso = false;
      });

  /// O banco foi trocado por um restaurado: o "ultimo backup" era do banco que saiu. Com [manterAMarca] (nao se
  /// sabe se ele trocou mesmo), a marca fica para o automatico comparar.
  Future<void> esquecerUltimoBackup({bool manterAMarca = false}) => _mudar(() {
    _backupAvulsoMs = null;
    // com o banco trocado, um backup bom do que saiu nao confere mais: nao se decide depois que ele e' um pedaco
    _inacabados = _semPasta(_inacabados);
    _ultimoBackupMs = null;
    if (!manterAMarca) _marcaDoUltimoBackup = null;
    _semBackupDesdeMs = null;
  });

  /// Um backup foi salvo em outro lugar. Nao lanca: o arquivo ja' esta' salvo; sem a anotacao no disco, a proxima
  /// abertura so' volta a lembrar do backup antes da hora.
  Future<void> backupAvulso(int ms) => _mudarGosto(() {
    _backupAvulsoMs = ms;
    // a do automatico so' sai quando ele der certo
    if (!_falhaDoAvulso) return;
    _falhaDoAvulso = false;
    _falhaDoBackup = null;
    _falhaDoBackupMs = null;
  }, 'do backup salvo em outro lugar');

  /// O backup salvo em outro lugar falhou sem tela para dizer. A falha do automatico que ja' esta' no aviso continua: so'
  /// ele dando certo a tira. Nao lanca: a falha dele e' a que sobe.
  Future<void> backupAvulsoFalhou({required String codigo, required int ms}) =>
      _mudarGosto(() {
        if (_falhaDoBackup != null && !_falhaDoAvulso) return;
        // outro, pedido depois deste, ja' deu certo
        final certo = _backupAvulsoMs;
        if (certo != null && certo > ms) return;
        _falhaDoBackup = codigo;
        _falhaDoBackupMs = ms;
        _falhaDoAvulso = true;
      }, 'do backup em outro lugar que falhou');

  /// O ultimo backup da pasta e' igual ao banco de agora: a data que foi esquecida, ou que esta' no futuro, vira a de
  /// agora (menos com o relogio zerado, como em [trazerDatasFuturas]). Nao lanca.
  Future<void> backupDaPastaAindaVale(int agoraMs) async {
    if (agoraMs < _relogioZeradoAntesDe.millisecondsSinceEpoch) return;
    final ultimo = _ultimoBackupMs;
    if (ultimo != null && ultimo <= agoraMs) return;
    await _mudarGosto(() => _ultimoBackupMs = agoraMs, 'do ultimo backup');
  }

  /// O aplicativo com esta anotacao nao existia antes disto: hora menor e' relogio que perdeu a data.
  static final _relogioZeradoAntesDe = DateTime.utc(2026, 12);

  /// A data anotada com o relogio adiantado vira a de agora: o que ja' aconteceu foi, no mais tardar, agora. Deixada no
  /// futuro, ela calaria o aviso do Inicio ate' 7 dias depois de o relogio chegar la'. Com a pasta do automatico, o
  /// ultimo backup fica como esta': por ele o automatico ja' grava outro, sem esperar as 20 h. Relogio
  /// antes de [_relogioZeradoAntesDe] e' que esta' errado: as datas ficam. Nao lanca.
  Future<void> trazerDatasFuturas(int agoraMs) async {
    if (agoraMs < _relogioZeradoAntesDe.millisecondsSinceEpoch) return;
    bool futura(int? ms) => ms != null && ms > agoraMs;
    final ultimo = _pastaDoBackup == null && futura(_ultimoBackupMs);
    final avulso = futura(_backupAvulsoMs);
    final semDesde = futura(_semBackupDesdeMs);
    if (!ultimo && !avulso && !semDesde) return;
    await _mudarGosto(() {
      if (ultimo) _ultimoBackupMs = agoraMs;
      if (avulso) _backupAvulsoMs = agoraMs;
      if (semDesde) _semBackupDesdeMs = agoraMs;
    }, 'da data que estava no futuro');
  }

  /// Anota a primeira vez que o banco foi visto com lancamento e sem backup.
  Future<void> semBackupDesde(int ms) => _mudar(() => _semBackupDesdeMs = ms);
}
