// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

/// Toda gravacao que sai de uma tela passa por aqui: uma de cada vez, travada antes do primeiro await.
///
/// Dois toques no mesmo quadro chegam antes de o botao se apagar; sem a trava, cada um grava. O teste
/// `test/varredura_test.dart` reprova a tela que chama uma escrita do nucleo ou da sessao fora de [UmaDeCadaVez.umaVez],
/// [UmaDeCadaVez.umaVezPor] ou [Trava.umaVez].
library;

import 'package:material_ui/material_ui.dart';

import 'pecas.dart';

/// Trava por chave: para a funcao solta (sem tela) e para o item de uma lista (cada um tem a sua).
class Trava {
  final _emCurso = <Object>{};

  bool ocupada(Object chave) => _emCurso.contains(chave);

  /// Roda [acao] se a [chave] estiver livre. Devolve `false` se ja' estava rodando (e nao roda de novo).
  /// A falha volta para quem chamou, com a chave ja' solta.
  Future<bool> umaVez(Object chave, Future<void> Function() acao) async {
    if (!_emCurso.add(chave)) return false;
    try {
      await acao();
    } finally {
      _emCurso.remove(chave);
    }
    return true;
  }
}

/// Uma acao de cada vez na tela: o botao le [ocupado] para se apagar.
mixin UmaDeCadaVez<T extends StatefulWidget> on State<T> {
  bool _ocupado = false;
  bool _saindo = false;
  final _porItem = Trava();

  /// Alguma acao desta tela esta' rodando (ou a tela esta' saindo depois de uma que deu certo).
  bool get ocupado => _ocupado;

  /// Roda [acao] se nenhuma outra desta tela estiver rodando; a trava entra antes do primeiro await.
  ///
  /// A falha solta a trava e vai para [aoFalhar] (sem ele, o aviso no pe' da tela). O fim sem erro tambem solta,
  /// a nao ser que a [acao] tenha chamado [sair]: ai' a trava fica ate' a tela sumir (soltar durante a animacao de
  /// saida deixava tocar de novo). Devolve se a acao rodou ate' o fim sem erro.
  Future<bool> umaVez(
    Future<void> Function() acao, {
    void Function(Object erro)? aoFalhar,
  }) async {
    if (_ocupado || _saindo) return false;
    setState(() => _ocupado = true);
    var feito = false;
    try {
      await acao();
      feito = true;
    } on Object catch (erro) {
      _saindo = false;
      if (mounted) (aoFalhar ?? _avisar)(erro);
    } finally {
      if (mounted && !_saindo) setState(() => _ocupado = false);
    }
    return feito;
  }

  /// Fecha a tela com o [resultado], de dentro de [umaVez]: a trava fica ate' ela sumir.
  void sair([Object? resultado]) {
    if (!mounted) return;
    _saindo = true;
    Navigator.pop(context, resultado);
  }

  /// Como [umaVez], mas a trava e' da [chave] (um item da lista): os outros itens continuam tocaveis.
  Future<bool> umaVezPor(
    Object chave,
    Future<void> Function() acao, {
    void Function(Object erro)? aoFalhar,
  }) async {
    try {
      return await _porItem.umaVez(chave, acao);
    } on Object catch (erro) {
      if (mounted) (aoFalhar ?? _avisar)(erro);
      return false;
    }
  }

  void _avisar(Object erro) => mostrarFalha(context, erro);
}
