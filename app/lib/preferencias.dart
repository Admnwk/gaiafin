// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

import 'dart:convert';
import 'dart:io';

import 'package:material_ui/material_ui.dart';

/// Onde as preferencias ficam gravadas.
abstract class ArmazemDePreferencias {
  Future<Map<String, Object?>> ler();
  Future<void> gravar(Map<String, Object?> valores);
}

/// Um arquivo de texto na pasta do aplicativo. So' guarda gosto (tema, valores a' mostra): nada que precise de cifra.
class ArquivoDePreferencias implements ArmazemDePreferencias {
  const ArquivoDePreferencias(this.caminho);

  final String caminho;

  @override
  Future<Map<String, Object?>> ler() async {
    try {
      final lido = jsonDecode(await File(caminho).readAsString());
      return lido is Map<String, Object?> ? lido : {};
    } on IOException {
      return {};
    } on FormatException {
      return {};
    }
  }

  /// Grava num temporario e troca de nome: o arquivo nunca fica pela metade (pela metade, ele voltava aos padroes,
  /// com a biometria desligada e a chave ainda no cofre). O rename substitui o que existe
  /// (`dart-sdk/lib/io/file.dart:281`).
  @override
  Future<void> gravar(Map<String, Object?> valores) async {
    final temporario = File('$caminho.tmp');
    try {
      await temporario.writeAsString(jsonEncode(valores), flush: true);
      await temporario.rename(caminho);
    } on IOException {
      // preferencia que nao gravou volta ao padrao na proxima abertura; nao e' motivo para parar o aplicativo
    }
  }
}

/// O gosto de quem usa: tema, valores a' mostra e biometria.
class Preferencias extends ChangeNotifier {
  Preferencias(this._armazem);

  final ArmazemDePreferencias _armazem;

  ThemeMode _modo = ThemeMode.system;
  bool _ocultarValores = false;
  bool _biometria = false;
  bool _fraseConferida = false;
  Set<String> _dispensadas = {};

  /// As gravacoes, uma de cada vez e na ordem: duas juntas podiam terminar ao contrario e deixar a velha valendo.
  Future<void> _gravacao = Future<void>.value();

  ThemeMode get modo => _modo;

  /// Os valores aparecem como bolinhas ate' quem usa pedir para ver.
  bool get ocultarValores => _ocultarValores;

  /// Quem usa ligou a abertura por biometria.
  bool get biometria => _biometria;

  /// Quem usa ja' mostrou que anotou a frase de recuperacao que esta' valendo.
  bool get fraseConferida => _fraseConferida;

  /// As sugestoes de conta fixa que quem usa dispensou (conta e descricao). Ficam so' neste aparelho.
  Set<String> get dispensadas => Set.unmodifiable(_dispensadas);

  Future<void> carregar() async {
    final v = await _armazem.ler();
    _modo = ThemeMode.values.firstWhere(
      (m) => m.name == v['modo'],
      orElse: () => ThemeMode.system,
    );
    _ocultarValores = v['ocultar_valores'] == true;
    _biometria = v['biometria'] == true;
    _fraseConferida = v['frase_conferida'] == true;
    final dispensadas = v['sugestoes_dispensadas'];
    _dispensadas = dispensadas is List
        ? {
            for (final d in dispensadas)
              if (d is String) d,
          }
        : {};
    notifyListeners();
  }

  Future<void> _mudar(VoidCallback mudanca) {
    mudanca();
    notifyListeners();
    final valores = {
      'modo': _modo.name,
      'ocultar_valores': _ocultarValores,
      'biometria': _biometria,
      'frase_conferida': _fraseConferida,
      'sugestoes_dispensadas': _dispensadas.toList(),
    };
    final feita = _gravacao.then((_) => _armazem.gravar(valores));
    _gravacao = feita.then<void>((_) {}, onError: (Object _) {});
    return feita;
  }

  Future<void> escolherModo(ThemeMode modo) => _mudar(() => _modo = modo);

  Future<void> ocultar(bool ocultar) => _mudar(() => _ocultarValores = ocultar);

  Future<void> usarBiometria(bool usar) => _mudar(() => _biometria = usar);

  Future<void> dispensar(String sugestao) =>
      _mudar(() => _dispensadas = {..._dispensadas, sugestao});

  Future<void> marcarFrase({required bool conferida}) =>
      _mudar(() => _fraseConferida = conferida);
}
