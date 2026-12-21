// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

import 'dart:io';
import 'dart:typed_data';

import 'package:file_selector/file_selector.dart';
import 'package:image_picker/image_picker.dart';

/// Escolhe um arquivo do aparelho e devolve o conteudo dele. O aplicativo guarda so' os bytes, nunca o caminho.
abstract class EscolherArquivo {
  /// O conteudo do arquivo escolhido, ou `null` se quem usa desistiu.
  Future<Uint8List?> extrato();

  /// Os bytes de uma imagem (foto, print) com um QR Code, ou `null` se quem usa desistiu.
  Future<Uint8List?> imagem();
}

/// O seletor de arquivos do sistema. No Android, o do proprio sistema (sem pedir acesso aos arquivos); la' o
/// extrato `.ofx` nao tem tipo conhecido e sairia apagado na lista, por isso nao ha' filtro: o nucleo reconhece o
/// extrato pelo conteudo. Na janela do Windows, o filtro mostra os tipos de extrato.
class SeletorDoSistema implements EscolherArquivo {
  const SeletorDoSistema();

  @override
  Future<Uint8List?> extrato() async {
    final arquivo = await openFile(
      acceptedTypeGroups: Platform.isAndroid
          ? const []
          : const [
              XTypeGroup(
                label: 'Extrato (OFX, CSV)',
                extensions: ['ofx', 'csv', 'txt'],
              ),
            ],
    );
    return arquivo?.readAsBytes();
  }

  /// No Android, o seletor de fotos do sistema (sem pedir acesso aos arquivos); no Windows, o seletor de arquivos.
  @override
  Future<Uint8List?> imagem() async {
    final foto = await ImagePicker().pickImage(source: ImageSource.gallery);
    return foto?.readAsBytes();
  }
}
