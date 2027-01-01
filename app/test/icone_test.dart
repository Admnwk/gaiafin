// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

/// O icone e a cor da partida moram fora do Dart: aqui se confere que eles existem em cada tamanho e seguem o tema.
library;

import 'dart:io';
import 'dart:typed_data';
import 'dart:ui';

import 'package:flutter_test/flutter_test.dart';
import 'package:gaiafin/tema.dart';

const _res = 'android/app/src/main/res';

/// Os lados das imagens de um `.ico`: o cabecalho tem a conta, e cada entrada de 16 bytes comeca pela largura (0 = 256).
List<int> _lados(Uint8List ico) {
  final dados = ByteData.sublistView(ico);
  return [
    for (var i = 0; i < dados.getUint16(4, Endian.little); i++)
      dados.getUint8(6 + 16 * i) == 0 ? 256 : dados.getUint8(6 + 16 * i),
  ]..sort();
}

Color _corDaPartida(String pasta) {
  final texto = File('$_res/$pasta/cores.xml').readAsStringSync();
  final cor = RegExp('<color name="fundo">#([0-9A-F]{6})</color>')
      .firstMatch(texto)!
      .group(1)!;
  return Color(0xFF000000 | int.parse(cor, radix: 16));
}

void main() {
  test('o icone do Windows tem cada tamanho que o sistema pede', () {
    final ico = File('windows/runner/resources/app_icon.ico').readAsBytesSync();
    expect(_lados(ico), [16, 20, 24, 32, 40, 48, 64, 256]);
  });

  test('o icone do Android tem fundo, frente e a forma de uma cor so', () {
    final icone = File('$_res/mipmap-anydpi-v26/ic_launcher.xml')
        .readAsStringSync();
    for (final parte in ['background', 'foreground', 'monochrome']) {
      final desenho = RegExp('<$parte android:drawable="@drawable/([a-z_]+)"')
          .firstMatch(icone)
          ?.group(1);
      expect(desenho, isNotNull, reason: parte);
      expect(File('$_res/drawable/$desenho.xml').existsSync(), isTrue);
    }
  });

  test('a partida do Android tem o fundo do tema', () {
    expect(
      _corDaPartida('values'),
      temaDe(Brightness.light).scaffoldBackgroundColor,
    );
    expect(
      _corDaPartida('values-night'),
      temaDe(Brightness.dark).scaffoldBackgroundColor,
    );
    for (final pasta in ['values', 'values-night']) {
      final estilos = File('$_res/$pasta/styles.xml').readAsStringSync();
      expect('@color/fundo<'.allMatches(estilos).length, 2, reason: pasta);
    }
  });
}
