// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

import 'dart:io';

import 'package:flutter/services.dart';

import 'ponte/api.dart' show Falha;

/// O cofre do aparelho: guarda a chave do banco e so' a devolve depois da biometria de quem usa. E' o que deixa
/// abrir o aplicativo com o dedo ou o rosto, sem digitar o segredo.
abstract class CofreDoAparelho {
  /// O aparelho tem biometria pronta para usar.
  Future<bool> disponivel();

  /// Ha' uma chave guardada.
  Future<bool> temChave();

  /// Guarda a chave. Pede a biometria.
  Future<void> guardar(Uint8List chave);

  /// Devolve a chave guardada. Pede a biometria.
  Future<Uint8List> ler();

  /// Apaga a chave guardada. Apagar sem chave nao faz nada.
  Future<void> apagar();
}

/// O cofre pelo canal do aparelho. No Android a chave fica cifrada por uma chave do cofre de chaves do sistema que
/// so' funciona depois da biometria. Onde o canal nao existe, o cofre se declara indisponivel.
class CofreDoCanal implements CofreDoAparelho {
  const CofreDoCanal();

  /// Quanto se espera a biometria. Sem resposta (a atividade que a mostrava morreu), a tela do bloqueio ficaria com o
  /// teclado do PIN apagado para sempre. O sistema desiste sozinho antes disto (o leitor, em uns 30 s).
  static const prazoDaBiometria = Duration(seconds: 90);

  static Never _semResposta() =>
      throw const Falha(codigo: 'cofre.falha', esperaS: 0);

  static const MethodChannel _canal = MethodChannel('gaiafin/cofre');

  Future<T> _chamar<T>(String metodo, T seFaltar, [Object? argumento]) async {
    if (!Platform.isAndroid) return seFaltar;
    try {
      return await _canal.invokeMethod<T>(metodo, argumento) ?? seFaltar;
    } on MissingPluginException {
      return seFaltar;
    } on PlatformException catch (e) {
      // o canal devolve so' o codigo, como o nucleo
      throw Falha(codigo: e.code, esperaS: 0);
    }
  }

  @override
  Future<bool> disponivel() => _chamar('disponivel', false);

  @override
  Future<bool> temChave() => _chamar('temChave', false);

  @override
  Future<void> guardar(Uint8List chave) => _chamar<void>(
    'guardar',
    null,
    chave,
  ).timeout(prazoDaBiometria, onTimeout: _semResposta);

  @override
  Future<Uint8List> ler() async {
    final chave = await _chamar<Uint8List?>(
      'ler',
      null,
    ).timeout(prazoDaBiometria, onTimeout: _semResposta);
    if (chave == null) throw const Falha(codigo: 'cofre.falha', esperaS: 0);
    return chave;
  }

  @override
  Future<void> apagar() => _chamar<void>('apagar', null);
}
