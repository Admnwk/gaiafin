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

import 'nucleo.dart';
import 'pecas.dart';

/// O erro que nao e' [Falha] e' defeito (do app ou da ponte): alem do aviso na tela, vai para o registro.
void relatarSeNaoFalha(Object erro, StackTrace pilha) {
  if (erro is Falha) return;
  FlutterError.reportError(
    FlutterErrorDetails(exception: erro, stack: pilha, library: 'gaiafin'),
  );
}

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
  /// A falha solta a trava e vai para [aoFalhar] (sem ele, o aviso no pe' da tela); a que nao e' [Falha] tambem vai
  /// para o registro. O fim sem erro tambem solta, a nao ser que a [acao] tenha chamado [sair] ou [segurar]: ai' a
  /// trava fica, porque a tela esta' de saida. (O toque na rota que sai o framework ja' ignora,
  /// `flutter/lib/src/widgets/routes.dart:1154-1157,1220-1222`; a trava cobre o resto, como o Enter.)
  /// Devolve se a acao rodou ate' o fim sem erro.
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
    } on Object catch (erro, pilha) {
      _saindo = false;
      relatarSeNaoFalha(erro, pilha);
      if (mounted) (aoFalhar ?? _avisar)(erro);
    } finally {
      if (mounted && !_saindo) setState(() => _ocupado = false);
    }
    return feito;
  }

  /// Fecha a tela com o [resultado], de dentro de [umaVez]: a trava fica ate' ela sumir.
  void sair([Object? resultado]) {
    if (!mounted) return;
    segurar();
    Navigator.pop(context, resultado);
  }

  /// De dentro de [umaVez]: quem chamou leva esta tela embora (troca de passo, de fase, fecha a rota de cima); a
  /// trava nao solta no fim.
  void segurar() => _saindo = true;

  /// Como [umaVez], mas a trava e' da [chave] (um item da lista): os outros itens continuam tocaveis.
  Future<bool> umaVezPor(
    Object chave,
    Future<void> Function() acao, {
    void Function(Object erro)? aoFalhar,
  }) async {
    try {
      return await _porItem.umaVez(chave, acao);
    } on Object catch (erro, pilha) {
      relatarSeNaoFalha(erro, pilha);
      if (mounted) (aoFalhar ?? _avisar)(erro);
      return false;
    }
  }

  void _avisar(Object erro) => mostrarFalha(context, erro);
}

/// A tela que nao se deixa fechar nem voltar um passo enquanto grava: o Voltar no meio tirava da vista o que so' a tela
/// ia mostrar (a frase, o "PIN trocado", o erro).
mixin SemVoltar<T extends StatefulWidget> on State<T> {
  int _presos = 0;

  /// Uma gravacao esta' em curso: o Voltar (do sistema e da barra) nao faz nada.
  bool get preso => _presos > 0;

  /// Roda [acao] com o Voltar preso. A falha volta para quem chamou, com ele ja' solto.
  Future<R> semVoltar<R>(Future<R> Function() acao) async {
    setState(() => _presos++);
    try {
      return await acao();
    } finally {
      _presos--;
      if (mounted) setState(() {});
    }
  }
}
