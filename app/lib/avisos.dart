// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

import 'dart:io';

import 'package:flutter/services.dart';

import 'nucleo.dart';

/// Um aplicativo que ja' mostrou aviso no aparelho: so' o nome, para quem usa escolher quais ler.
class AplicativoVisto {
  const AplicativoVisto({required this.pacote, required this.rotulo});

  final String pacote;
  final String rotulo;
}

/// O que estava na fila do aparelho quando o aplicativo leu.
class FilaDosAvisos {
  const FilaDosAvisos({
    required this.avisos,
    required this.perdidos,
    required this.recomecada,
    required this.recibo,
  });

  /// Nada na fila.
  static const vazia = FilaDosAvisos(
    avisos: [],
    perdidos: 0,
    recomecada: false,
    recibo: null,
  );

  final List<AvisoDoAparelho> avisos;

  /// Avisos que o aparelho nao conseguiu guardar (fila cheia, falha ao gravar).
  final int perdidos;

  /// A fila anterior nao abriu (a chave dela se perdeu) e foi recomecada: o que estava nela nao volta.
  final bool recomecada;

  /// Entregue de volta ao [AvisosDoAparelho.apagar]: apaga so' o que foi lido aqui.
  final Object? recibo;

  /// Ha' o que entregar ao banco ou o que contar a quem usa.
  bool get temAlgo => avisos.isNotEmpty || perdidos > 0 || recomecada;
}

/// Os avisos dos aplicativos do banco, guardados pelo aparelho enquanto o aplicativo estava trancado.
abstract class AvisosDoAparelho {
  /// O aparelho le avisos (so' o Android).
  bool get existe;

  /// Quem usa deu o acesso as notificacoes nos ajustes do sistema.
  Future<bool> acesso();

  /// Leva aos ajustes do sistema; `false` se o aparelho nao tem a tela.
  Future<bool> abrirAjuste();

  /// Os aplicativos lidos: repete a lista do banco, que o leitor consulta sem abrir o banco.
  Future<void> ligar(List<String> pacotes);

  /// Os aplicativos que ja' avisaram, para a tela oferecer.
  Future<List<AplicativoVisto>> vistos();

  /// A fila como esta' agora.
  Future<FilaDosAvisos> ler();

  /// Apaga o que [ler] devolveu com este recibo; o que chegou depois fica.
  Future<void> apagar(Object recibo);
}

/// O aparelho que nao le avisos (Windows, testes).
class SemAvisos implements AvisosDoAparelho {
  const SemAvisos();

  @override
  bool get existe => false;

  @override
  Future<bool> acesso() async => false;

  @override
  Future<bool> abrirAjuste() async => false;

  @override
  Future<void> ligar(List<String> pacotes) async {}

  @override
  Future<List<AplicativoVisto>> vistos() async => const [];

  @override
  Future<FilaDosAvisos> ler() async => FilaDosAvisos.vazia;

  @override
  Future<void> apagar(Object recibo) async {}
}

/// Os avisos de cada sistema.
AvisosDoAparelho avisosDoSistema() =>
    Platform.isAndroid ? const AvisosDoCanal() : const SemAvisos();

/// No Android, pelo canal do aparelho (`Avisos.kt`, `Leitor.kt`, `Fila.kt`).
class AvisosDoCanal implements AvisosDoAparelho {
  const AvisosDoCanal();

  static const MethodChannel _canal = MethodChannel('gaiafin/avisos');

  Future<T?> _chamar<T>(
    String metodo, [
    Map<String, Object?>? argumentos,
  ]) async {
    try {
      return await _canal.invokeMethod<T>(metodo, argumentos);
    } on PlatformException catch (e) {
      // o canal devolve so' o codigo, como o nucleo
      throw Falha(codigo: e.code, esperaS: 0);
    }
  }

  /// Resposta vazia do canal e' falha do canal, nao "nao".
  Future<T> _exigir<T>(
    String metodo, [
    Map<String, Object?>? argumentos,
  ]) async =>
      await _chamar<T>(metodo, argumentos) ??
      (throw const Falha(codigo: 'avisos.falha', esperaS: 0));

  @override
  bool get existe => true;

  @override
  Future<bool> acesso() => _exigir<bool>('acesso');

  @override
  Future<bool> abrirAjuste() => _exigir<bool>('abrirAjuste');

  @override
  Future<void> ligar(List<String> pacotes) =>
      _chamar<void>('ligar', {'pacotes': pacotes});

  /// O canal respondeu fora da forma combinada (versao do aplicativo trocada no meio): falha do canal.
  static T _naForma<T>(T Function() ler) {
    try {
      return ler();
    } on TypeError {
      throw const Falha(codigo: 'avisos.falha', esperaS: 0);
    }
  }

  @override
  Future<List<AplicativoVisto>> vistos() async {
    final lista = await _exigir<List<Object?>>('vistos');
    return _naForma(
      () => [
        for (final item in lista.cast<Map<Object?, Object?>>())
          AplicativoVisto(
            pacote: item['pacote']! as String,
            rotulo: item['rotulo']! as String,
          ),
      ],
    );
  }

  @override
  Future<FilaDosAvisos> ler() async {
    final fila = await _exigir<Map<Object?, Object?>>('ler');
    return _naForma(
      () => FilaDosAvisos(
        avisos: [
          for (final a
              in (fila['avisos']! as List<Object?>)
                  .cast<Map<Object?, Object?>>())
            AvisoDoAparelho(
              pacote: a['pacote']! as String,
              chave: a['chave']! as String,
              quandoMs: a['quandoMs']! as int,
              data: a['data']! as String,
              titulo: a['titulo']! as String,
              texto: a['texto']! as String,
            ),
        ],
        perdidos: fila['perdidos']! as int,
        recomecada: fila['recomecada']! as bool,
        recibo: fila['recibo'],
      ),
    );
  }

  @override
  Future<void> apagar(Object recibo) =>
      _chamar<void>('apagar', {'recibo': recibo});
}
