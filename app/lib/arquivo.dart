// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

import 'dart:io';

import 'package:file_selector/file_selector.dart';
import 'package:flutter/services.dart';
import 'package:image_picker/image_picker.dart';

import 'ponte/api.dart' show Falha;

/// O maior extrato que se le (o teto do leitor do nucleo, `fin-importa/src/lib.rs`).
const int extratoMaximo = 20 * 1024 * 1024;

/// A maior foto que se le: a de celular tem de 3 a 15 MB.
const int imagemMaxima = 64 * 1024 * 1024;

/// O maior arquivo de backup que se le: o maior banco que o nucleo poe num (`fin-core/src/copia.rs`), com o cabecalho.
const int backupMaximo = 513 * 1024 * 1024;

/// Escolhe um arquivo do aparelho e devolve o conteudo dele. O aplicativo guarda so' os bytes, nunca o caminho.
abstract class EscolherArquivo {
  /// O conteudo do arquivo escolhido, ou `null` se quem usa desistiu.
  Future<Uint8List?> extrato();

  /// O conteudo do extrato solto na janela (do computador).
  Future<Uint8List> extratoSolto(String caminho);

  /// Os bytes de uma imagem (foto, print) com um QR Code, ou `null` se quem usa desistiu.
  Future<Uint8List?> imagem();
}

/// O canal do Android para os arquivos.
const MethodChannel canalDosArquivos = MethodChannel('gaiafin/arquivos');

/// No Android, pelo seletor do sistema e sem copia: o conteudo vem direto de onde o arquivo mora. (O plugin dos
/// arquivos e o das fotos deixam uma copia na pasta temporaria, e o extrato ficava la' em claro.) Passou do [teto], a
/// falha e' [seGrande].
Future<Uint8List?> lerPeloCanal(
  String metodo, {
  required int teto,
  required String seGrande,
}) async {
  try {
    return await canalDosArquivos.invokeMethod<Uint8List>(metodo, {
      'teto': teto,
    });
  } on PlatformException catch (e) {
    // o canal devolve so' o codigo, como o nucleo
    throw Falha(
      codigo: e.code == 'arquivo.grande' ? seGrande : e.code,
      esperaS: 0,
    );
  }
}

/// No computador, o arquivo escolhido na janela do sistema. O tamanho se olha antes: o enorme nao entra na memoria.
Future<Uint8List?> lerDoDisco(
  XFile? arquivo, {
  required int teto,
  required String seGrande,
}) async {
  if (arquivo == null) return null;
  try {
    if (await arquivo.length() > teto) {
      throw Falha(codigo: seGrande, esperaS: 0);
    }
    return await arquivo.readAsBytes();
  } on FileSystemException {
    throw const Falha(codigo: 'arquivo.falha', esperaS: 0);
  }
}

/// O seletor de arquivos do sistema, sem pedir acesso aos arquivos. No Android nao ha' filtro: o `.ofx` nao tem tipo
/// conhecido la' e sairia apagado na lista; o nucleo reconhece o extrato pelo conteudo.
class SeletorDoSistema implements EscolherArquivo {
  const SeletorDoSistema();

  @override
  Future<Uint8List?> extrato() async {
    const grande = 'importar.grande';
    if (Platform.isAndroid) {
      return lerPeloCanal(
        'escolherArquivo',
        teto: extratoMaximo,
        seGrande: grande,
      );
    }
    final arquivo = await openFile(
      acceptedTypeGroups: const [
        XTypeGroup(
          label: 'Extrato (OFX, CSV)',
          extensions: ['ofx', 'csv', 'txt'],
        ),
      ],
    );
    return lerDoDisco(arquivo, teto: extratoMaximo, seGrande: grande);
  }

  @override
  Future<Uint8List> extratoSolto(String caminho) async => (await lerDoDisco(
    XFile(caminho),
    teto: extratoMaximo,
    seGrande: 'importar.grande',
  ))!;

  /// No Android, o seletor de fotos do sistema; no Windows, o de arquivos.
  @override
  Future<Uint8List?> imagem() async {
    const grande = 'qr.imagem_grande';
    if (Platform.isAndroid) {
      return lerPeloCanal(
        'escolherImagem',
        teto: imagemMaxima,
        seGrande: grande,
      );
    }
    final foto = await ImagePicker().pickImage(source: ImageSource.gallery);
    return lerDoDisco(foto, teto: imagemMaxima, seGrande: grande);
  }
}
