// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

import 'dart:io';
import 'dart:math';

import 'package:file_selector/file_selector.dart';
import 'package:flutter/foundation.dart' show listEquals;
import 'package:flutter/services.dart';

import 'arquivo.dart';
import 'ponte/api.dart' show Falha;
import 'sobras.dart';

/// Quantos backups automaticos de cada aparelho ficam na pasta: os mais novos; os mais velhos que estes saem.
const int backupsGuardados = 7;

/// Quantos backups inacabados ficam anotados para conferir depois (`Preferencias.inacabados`).
const int inacabadosGuardados = 200;

/// O comeco e a extensao dos backups que o aplicativo grava. O traco baixo separa estes dos de antes, que comecam por
/// [_prefixoSemAparelho]: a versao que gravava aqueles apaga os de qualquer aparelho, e nao enxerga estes.
const String prefixoDoBackup = 'gaiafin_';
const String extensaoDoBackup = '.gfbak';

/// Os backups das versoes que nao diziam de que aparelho eram (`gaiafin-AAAA-MM-DD-HHMM.gfbak`). Na pasta que dois
/// aparelhos dividem nao da' para saber de quem sao: ficam todos, quem usa apaga quando quiser.
const String _prefixoSemAparelho = 'gaiafin-';

/// Um nome sorteado para este aparelho, que vai no nome dos backups automaticos dele (8 digitos hexadecimais).
String sortearAparelho() {
  final sorteio = Random.secure();
  return [
    for (var i = 0; i < 4; i++)
      sorteio.nextInt(256).toRadixString(16).padLeft(2, '0'),
  ].join();
}

/// `gaiafin_<de quem>_AAAA-MM-DD-HHMM.gfbak`, na hora do aparelho.
String _nome(String deQuem, DateTime instante) {
  String dois(int n) => n.toString().padLeft(2, '0');
  return '$prefixoDoBackup${deQuem}_${instante.year.toString().padLeft(4, '0')}-'
      '${dois(instante.month)}-${dois(instante.day)}-'
      '${dois(instante.hour)}${dois(instante.minute)}$extensaoDoBackup';
}

/// O nome do backup automatico do [aparelho] feito no instante.
String nomeDoBackup(String aparelho, DateTime instante) =>
    _nome(aparelho, instante);

/// O nome do backup que quem usa salva em outro lugar.
String nomeDoBackupAvulso(DateTime instante) => _nome('avulso', instante);

const String _antesDeRestaurar = '-antes-de-restaurar_';

/// O nome do backup dos dados que uma restauracao vai trocar. Nao entra na conta dos [backupsGuardados]: o aplicativo
/// nunca apaga um destes que esteja inteiro.
String nomeDoBackupDeAntes(String aparelho, DateTime instante) =>
    _nome('$aparelho-antes-de-restaurar', instante);

/// O nome e' de um backup gravado pelo aplicativo (o seletor pode ter acrescentado " (1)" antes da extensao).
bool nomeDeBackup(String nome) =>
    (nome.startsWith(prefixoDoBackup) ||
        nome.startsWith(_prefixoSemAparelho)) &&
    nome.endsWith(extensaoDoBackup);

/// O nome e' de um backup automatico deste aparelho: os unicos que ele apaga quando passam dos [backupsGuardados].
bool nomeDoAparelho(String nome, String aparelho) =>
    nome.startsWith('$prefixoDoBackup${aparelho}_') &&
    nome.endsWith(extensaoDoBackup);

/// O nome e' de um backup feito antes de uma restauracao.
bool nomeDeAntesDeRestaurar(String nome) =>
    nome.startsWith(prefixoDoBackup) &&
    nome.contains(_antesDeRestaurar) &&
    nome.endsWith(extensaoDoBackup);

/// O [nome] achado na pasta e' o [pedido] ao destino, com ou sem o " (1)" que o sistema acrescenta.
bool ehOPedido(String nome, String pedido) =>
    nome.startsWith(
      pedido.substring(0, pedido.length - extensaoDoBackup.length),
    ) &&
    nome.endsWith(extensaoDoBackup);

/// Como todo backup comeca (o mesmo prefixo de `fin-core/src/copia.rs`).
final Uint8List _inicioDoBackup = Uint8List.fromList(
  'GAIAFIN-BACKUP\n'.codeUnits,
);

/// Os bytes comecam como um backup do aplicativo (so' o prefixo; quem confere o resto e' o nucleo).
bool comecaComoBackup(Uint8List bytes) {
  if (bytes.length < _inicioDoBackup.length) return false;
  for (var i = 0; i < _inicioDoBackup.length; i++) {
    if (bytes[i] != _inicioDoBackup[i]) return false;
  }
  return true;
}

/// Um backup encontrado na pasta.
class BackupNaPasta {
  const BackupNaPasta(this.nome, this.modificadoMs);

  final String nome;

  /// Quando o arquivo foi gravado, em milissegundos desde 1970 (o que o sistema de arquivos diz).
  final int modificadoMs;
}

/// Onde os backups sao gravados e de onde vem o backup a restaurar. A pasta e' uma ficha que so' o destino
/// entende (no Android, a permissao da pasta escolhida no seletor do sistema; no computador, o caminho).
///
/// Falhas: `backup.pasta_perdida` (a pasta sumiu ou a permissao caiu: escolher de novo) e `arquivo.falha`.
abstract class DestinoDoBackup {
  /// Abre o seletor de pastas; `null` se quem usa desistiu.
  Future<String?> escolherPasta();

  /// A pasta ainda existe e o aplicativo pode gravar nela.
  Future<bool> pastaValida(String pasta);

  /// Grava o arquivo novo na pasta e devolve o nome com que ele ficou (o sistema pode mudar o nome para nao
  /// apagar um que ja' exista).
  Future<String> gravar(String pasta, String nome, Uint8List bytes);

  /// Le de volta um arquivo da pasta.
  Future<Uint8List> ler(String pasta, String nome);

  /// Os backups do aplicativo que estao na pasta ([nomeDeBackup]), deste aparelho ou de outro.
  Future<List<BackupNaPasta>> listar(String pasta);

  /// Apaga um arquivo da pasta. Apagar o que ja' nao existe nao falha.
  Future<void> apagar(String pasta, String nome);

  /// Salva o arquivo onde quem usa escolher, rele e compara; `false` se desistiu. So' volta sem falha com o arquivo
  /// inteiro no lugar.
  Future<bool> exportar(String nomeSugerido, Uint8List bytes);

  /// Escolhe o arquivo de backup a restaurar e devolve o conteudo; `null` se desistiu.
  Future<Uint8List?> escolherBackup();
}

/// Quanto se espera por uma resposta da pasta do backup. Passa do prazo que o lado Android ja' da' a cada pedido: la' quem
/// desiste primeiro e' ele, que ainda desfaz o que chegar tarde.
const Duration prazoDaPasta = Duration(seconds: 150);

/// O [destino] com hora para responder: a pasta que nao responde vira a falha `backup.sem_resposta`, em vez de prender
/// quem espera. O que quem usa escolhe num seletor nao tem prazo.
class DestinoComPrazo implements DestinoDoBackup {
  DestinoComPrazo(this.destino);

  final DestinoDoBackup destino;

  /// Quantos pedidos a pasta recebeu e quantas respostas deu, bem ou mal: quem espera distingue a lenta da que parou.
  int pedidos = 0;
  int respostas = 0;

  Future<T> _comPrazo<T>(Future<T> pedido) {
    pedidos++;
    return pedido
        .timeout(
          prazoDaPasta,
          onTimeout: () =>
              throw const Falha(codigo: 'backup.sem_resposta', esperaS: 0),
        )
        .whenComplete(() => respostas++);
  }

  @override
  Future<String?> escolherPasta() => destino.escolherPasta();

  @override
  Future<bool> pastaValida(String pasta) =>
      _comPrazo(destino.pastaValida(pasta));

  @override
  Future<String> gravar(String pasta, String nome, Uint8List bytes) =>
      _comPrazo(destino.gravar(pasta, nome, bytes));

  @override
  Future<Uint8List> ler(String pasta, String nome) =>
      _comPrazo(destino.ler(pasta, nome));

  @override
  Future<List<BackupNaPasta>> listar(String pasta) =>
      _comPrazo(destino.listar(pasta));

  @override
  Future<void> apagar(String pasta, String nome) =>
      _comPrazo(destino.apagar(pasta, nome));

  @override
  Future<bool> exportar(String nomeSugerido, Uint8List bytes) =>
      destino.exportar(nomeSugerido, bytes);

  @override
  Future<Uint8List?> escolherBackup() => destino.escolherBackup();
}

/// O destino de cada sistema.
DestinoDoBackup destinoDoSistema() =>
    Platform.isAndroid ? const DestinoDoCanal() : const DestinoEmDisco();

/// No Android, pelo canal do aparelho: a pasta escolhida no seletor do sistema fica com permissao guardada, sem
/// pedir acesso aos arquivos.
class DestinoDoCanal implements DestinoDoBackup {
  const DestinoDoCanal();

  Future<T?> _chamar<T>(
    String metodo, [
    Map<String, Object?>? argumentos,
  ]) async {
    try {
      return await canalDosArquivos.invokeMethod<T>(metodo, argumentos);
    } on PlatformException catch (e) {
      // o canal devolve so' o codigo, como o nucleo
      throw Falha(codigo: e.code, esperaS: 0);
    }
  }

  @override
  Future<String?> escolherPasta() => _chamar<String>('escolherPasta');

  /// Resposta vazia do canal nao e' "nao": e' falha do canal, e a tela diz que nao conseguiu.
  Future<bool> _sim(String metodo, Map<String, Object?> argumentos) async {
    final resposta = await _chamar<bool>(metodo, argumentos);
    if (resposta == null) {
      throw const Falha(codigo: 'arquivo.falha', esperaS: 0);
    }
    return resposta;
  }

  @override
  Future<bool> pastaValida(String pasta) =>
      _sim('pastaValida', {'pasta': pasta});

  @override
  Future<String> gravar(String pasta, String nome, Uint8List bytes) async {
    final gravado = await _chamar<String>('gravar', {
      'pasta': pasta,
      'nome': nome,
      'bytes': bytes,
    });
    if (gravado == null) throw const Falha(codigo: 'arquivo.falha', esperaS: 0);
    return gravado;
  }

  @override
  Future<Uint8List> ler(String pasta, String nome) async {
    final bytes = await _chamar<Uint8List>('ler', {
      'pasta': pasta,
      'nome': nome,
    });
    if (bytes == null) throw const Falha(codigo: 'arquivo.falha', esperaS: 0);
    return bytes;
  }

  @override
  Future<List<BackupNaPasta>> listar(String pasta) async {
    final lidos =
        await _chamar<List<Object?>>('listar', {'pasta': pasta}) ??
        (throw const Falha(codigo: 'arquivo.falha', esperaS: 0));
    return [
      for (final lido in lidos)
        if (lido is Map && lido['nome'] is String && lido['ms'] is int)
          if (nomeDeBackup(lido['nome'] as String))
            BackupNaPasta(lido['nome'] as String, lido['ms'] as int),
    ];
  }

  @override
  Future<void> apagar(String pasta, String nome) =>
      _chamar<void>('apagar', {'pasta': pasta, 'nome': nome});

  @override
  Future<bool> exportar(String nomeSugerido, Uint8List bytes) =>
      _sim('exportar', {'nome': nomeSugerido, 'bytes': bytes});

  @override
  Future<Uint8List?> escolherBackup() => lerPeloCanal(
    'escolherArquivo',
    teto: backupMaximo,
    seGrande: 'backup.grande',
  );
}

/// No computador, direto no disco: a pasta e' o caminho escolhido.
class DestinoEmDisco implements DestinoDoBackup {
  const DestinoEmDisco();

  static const _tipo = XTypeGroup(
    label: 'Backup do gaiafin',
    extensions: ['gfbak'],
  );

  String _caminho(String pasta, String nome) =>
      '$pasta${Platform.pathSeparator}$nome';

  Future<T> _noDisco<T>(Future<T> Function() fazer, {String? pasta}) async {
    if (pasta != null && !await Directory(pasta).exists()) {
      throw const Falha(codigo: 'backup.pasta_perdida', esperaS: 0);
    }
    try {
      return await fazer();
    } on FileSystemException {
      throw const Falha(codigo: 'arquivo.falha', esperaS: 0);
    }
  }

  @override
  Future<String?> escolherPasta() =>
      getDirectoryPath(confirmButtonText: 'Usar esta pasta');

  @override
  Future<bool> pastaValida(String pasta) => Directory(pasta).exists();

  /// Grava num temporario e troca de nome: o backup nunca fica pela metade com o nome de backup.
  @override
  Future<String> gravar(String pasta, String nome, Uint8List bytes) =>
      _noDisco(pasta: pasta, () async {
        await varrerParciais(Directory(pasta), DateTime.now());
        var livre = nome;
        for (var n = 1; await File(_caminho(pasta, livre)).exists(); n++) {
          livre = nome.replaceFirst(extensaoDoBackup, ' ($n)$extensaoDoBackup');
        }
        final temporario = File(_caminho(pasta, '$livre.parcial'));
        try {
          await temporario.writeAsBytes(bytes, flush: true);
          await temporario.rename(_caminho(pasta, livre));
        } on FileSystemException {
          // CALADO-OK: a falha da gravacao sobe logo abaixo; aqui so' sai o pedaco que ficou
          await temporario.delete().then((_) {}, onError: (Object _) {});
          rethrow;
        }
        return livre;
      });

  @override
  Future<Uint8List> ler(String pasta, String nome) =>
      _noDisco(pasta: pasta, () => File(_caminho(pasta, nome)).readAsBytes());

  @override
  Future<List<BackupNaPasta>> listar(String pasta) =>
      _noDisco(pasta: pasta, () async {
        final achados = <BackupNaPasta>[];
        await for (final item in Directory(pasta).list(followLinks: false)) {
          if (item is! File) continue;
          final nome = item.path.split(Platform.pathSeparator).last;
          if (!nomeDeBackup(nome)) continue;
          final modificado = await item.lastModified();
          achados.add(BackupNaPasta(nome, modificado.millisecondsSinceEpoch));
        }
        return achados;
      });

  @override
  Future<void> apagar(String pasta, String nome) =>
      _noDisco(pasta: pasta, () async {
        final arquivo = File(_caminho(pasta, nome));
        if (await arquivo.exists()) await arquivo.delete();
      });

  @override
  Future<bool> exportar(String nomeSugerido, Uint8List bytes) async {
    final local = await getSaveLocation(
      acceptedTypeGroups: const [_tipo],
      suggestedName: nomeSugerido,
      confirmButtonText: 'Salvar',
    );
    if (local == null) return false;
    await gravarConferido(local.path, bytes);
    return true;
  }

  /// Grava ao lado, rele, compara e so' entao troca de nome: o arquivo que ja' existia com este nome so' sai quando o
  /// novo esta' inteiro.
  Future<void> gravarConferido(String caminho, Uint8List bytes) =>
      _noDisco(() async {
        final temporario = File('$caminho.parcial');
        await varrerParciais(temporario.parent, DateTime.now());
        try {
          await temporario.writeAsBytes(bytes, flush: true);
          if (!listEquals(await temporario.readAsBytes(), bytes)) {
            throw const Falha(codigo: 'arquivo.falha', esperaS: 0);
          }
          await temporario.rename(caminho);
        } on Object {
          // CALADO-OK: a falha da gravacao sobe logo abaixo; aqui so' sai o pedaco que ficou
          await temporario.delete().then((_) {}, onError: (Object _) {});
          rethrow;
        }
      });

  @override
  Future<Uint8List?> escolherBackup() async {
    final arquivo = await openFile(acceptedTypeGroups: const [_tipo]);
    return lerDoDisco(arquivo, teto: backupMaximo, seGrande: 'backup.grande');
  }
}
