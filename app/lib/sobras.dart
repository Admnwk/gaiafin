// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

/// O que o programa morto no meio deixa para tras, e que mais ninguem apagaria.
library;

import 'dart:io';

import 'package:flutter/foundation.dart';

import 'backup.dart' show nomeDeBackup;

/// O arquivo de passagem parado ha' este tempo nao e' de ninguem que esteja gravando agora (outra janela, ou outro
/// computador na mesma pasta).
const Duration sobraDepoisDe = Duration(hours: 1);

const String _parcial = '.parcial';

/// O banco (cifrado) que a conferencia do backup abre na pasta temporaria (`fin-core/src/copia.rs`, `conferir`), com os
/// arquivos que o banco deixa ao lado.
final RegExp _deConferir = RegExp(
  r'^gaiafin-conferir-[0-9a-f]{16}\.db(-wal|-shm|-journal)?$',
);

/// A pasta em que os plugins de arquivo e de foto do Android deixavam a copia do que se escolhia, em claro: um UUID.
final RegExp _deCopia = RegExp(
  r'^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$',
);

String _nome(FileSystemEntity item) =>
    item.path.split(Platform.pathSeparator).last;

/// O relogio que ja' esteve adiantado deixa data no futuro: tambem e' velho.
Future<bool> _parado(File arquivo, DateTime agora) async =>
    agora.difference(await arquivo.lastModified()).abs() > sobraDepoisDe;

Future<void> _varrer(
  Directory pasta,
  Future<bool> Function(FileSystemEntity item) sobrou,
) async {
  try {
    await for (final item in pasta.list(followLinks: false)) {
      try {
        if (await sobrou(item)) await item.delete(recursive: true);
      } on FileSystemException {
        // CALADO-OK: em uso ou sem permissao agora; a proxima abertura tenta de novo
      }
    }
  } on FileSystemException catch (erro, pilha) {
    // CALADO-OK: a pasta que nao se deixa ler nao impede o aplicativo de abrir nem o backup de sair; vai ao registro
    FlutterError.reportError(
      FlutterErrorDetails(
        exception: erro,
        stack: pilha,
        library: 'gaiafin',
        context: ErrorDescription('ao tirar as sobras'),
      ),
    );
  }
}

/// Tira da pasta temporaria o que ficou de uma vez anterior. Com [comCopias] (o Android, onde a pasta e' so' do
/// aplicativo), tambem as copias do que se escolheu para ler: uma versao anterior as deixava. Nao lanca.
Future<void> varrerTemporaria(
  Directory pasta,
  DateTime agora, {
  required bool comCopias,
}) => _varrer(pasta, (item) async {
  final nome = _nome(item);
  if (item is Directory) return comCopias && _deCopia.hasMatch(nome);
  return item is File &&
      _deConferir.hasMatch(nome) &&
      await _parado(item, agora);
});

/// Tira da pasta dos backups o pedaco (`.parcial`) de um backup que o programa nao terminou de gravar. Nao lanca.
Future<void> varrerParciais(Directory pasta, DateTime agora) =>
    _varrer(pasta, (item) async {
      final nome = _nome(item);
      return item is File &&
          nome.endsWith(_parcial) &&
          nomeDeBackup(nome.substring(0, nome.length - _parcial.length)) &&
          await _parado(item, agora);
    });
