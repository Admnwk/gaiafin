// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

/// A janela do computador: o lugar dela, a cor da barra de titulo, a protecao da captura de tela e o arquivo arrastado
/// do Explorador. O outro lado e' `windows/runner/janela.cpp`. No telefone nada disto existe.
library;

import 'dart:convert';
import 'dart:io';

import 'package:flutter/foundation.dart';
import 'package:flutter/services.dart';

/// Quem aceita um arquivo solto na janela: devolve `false` se agora nao pode (nao esta' na frente, esta' ocupado).
typedef RecebeArquivo = bool Function(String caminho);

class Janela {
  Janela({required this.existe, this.pasta});

  /// O canal com a janela.
  static const MethodChannel canal = MethodChannel('gaiafin/janela');

  /// Ha' janela (o computador). Sem ela, todo pedido daqui nao faz nada.
  final bool existe;

  /// A pasta dos dados: o lugar da janela fica nela, e nao no registro do sistema, para ir junto no pen drive.
  final Future<String> Function()? pasta;

  /// Quantos arquivos estao sendo arrastados por cima da janela agora.
  final ValueNotifier<int> noAr = ValueNotifier(0);

  /// Soltaram arquivos na janela (os caminhos).
  void Function(List<String> caminhos)? aoSoltar;

  final _recebedores = <Object, RecebeArquivo>{};

  /// A tela que sabe o que fazer com um arquivo solto se apresenta, ate' [largar].
  void receber(Object tela, RecebeArquivo como) => _recebedores[tela] = como;

  void largar(Object tela) => _recebedores.remove(tela);

  /// Oferece o arquivo as telas abertas, da mais nova para a mais antiga. `false` se nenhuma ficou com ele.
  bool oferecer(String caminho) =>
      _recebedores.values.toList().reversed.any((recebe) => recebe(caminho));

  /// Passa a ouvir o que a janela conta.
  void ouvir() {
    if (!existe) return;
    canal.setMethodCallHandler((chamada) async {
      switch (chamada.method) {
        case 'arquivo.sobre':
          noAr.value = chamada.arguments as int;
        case 'arquivo.saiu':
          noAr.value = 0;
        case 'arquivo.solto':
          noAr.value = 0;
          aoSoltar?.call((chamada.arguments as List).cast<String>());
      }
    });
  }

  /// A foto da tela, a gravacao e o acesso remoto veem a janela preta. A janela ja' nasce assim. Devolve se o sistema
  /// atendeu.
  Future<bool> proteger({required bool ligada}) async {
    if (!existe) return true;
    // CALADO-OK: sem resposta vale como recusa, e o aplicativo avisa quem usa
    return await canal.invokeMethod<bool>('proteger', ligada) ?? false;
  }

  /// A barra de titulo nas cores da tela.
  Future<void> pintarBarra({
    required bool escura,
    required Color fundo,
    required Color texto,
  }) async {
    if (!existe) return;
    int rgb(Color cor) => cor.toARGB32() & 0xFFFFFF;
    await canal.invokeMethod<void>('barra', {
      'escura': escura,
      'fundo': rgb(fundo),
      'texto': rgb(texto),
    });
  }

  /// Soltar um arquivo na janela vale ou nao (trancado, nao vale: o cursor mostra que nao pode).
  Future<void> aceitarArquivos({required bool aceita}) async {
    if (!aceita) noAr.value = 0;
    if (existe) await canal.invokeMethod<void>('aceitarArquivos', aceita);
  }

  Future<File?> _arquivo() async {
    final onde = pasta;
    if (!existe || onde == null) return null;
    return File('${await onde()}${Platform.pathSeparator}janela.json');
  }

  /// Poe a janela onde ela estava da ultima vez. Nao lanca: sem o lugar guardado (ou com ele fora das telas de agora) ela
  /// abre no lugar de sempre.
  Future<void> voltarAoLugar() async {
    try {
      final arquivo = await _arquivo();
      if (arquivo == null || !await arquivo.exists()) return;
      final lugar = jsonDecode(await arquivo.readAsString());
      if (lugar case [int _, int _, int _, int _, int _]) {
        await canal.invokeMethod<bool>('posicionar', lugar);
      }
    } on FormatException {
      // CALADO-OK: o arquivo estragado vale como nenhum, e o fechar da janela grava outro por cima
    } on Object catch (erro, pilha) {
      _relatar(erro, pilha, 'ao por a janela no lugar');
    }
  }

  /// Guarda onde a janela esta'. Nao lanca: o fechar da janela nao pode parar por causa disto.
  Future<void> guardarLugar() async {
    try {
      final arquivo = await _arquivo();
      if (arquivo == null) return;
      final lugar = await canal.invokeListMethod<int>('posicao');
      if (lugar != null) await arquivo.writeAsString(jsonEncode(lugar));
    } on Object catch (erro, pilha) {
      _relatar(erro, pilha, 'ao guardar o lugar da janela');
    }
  }

  static void _relatar(Object erro, StackTrace pilha, String oQue) =>
      FlutterError.reportError(
        FlutterErrorDetails(
          exception: erro,
          stack: pilha,
          library: 'gaiafin',
          context: ErrorDescription(oQue),
        ),
      );
}
