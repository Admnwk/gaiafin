// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

/// Toda gravacao que sai de uma tela passa por aqui: uma de cada vez, travada antes do primeiro await.
///
/// Dois toques no mesmo quadro chegam antes de o botao se apagar; sem a trava, cada um grava. O teste
/// `test/varredura_test.dart` reprova a tela que chama uma escrita do nucleo ou da sessao fora de [UmaDeCadaVez.umaVez],
/// [UmaDeCadaVez.umaVezPor] ou [Trava.umaVez].
library;

import 'dart:async';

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

  /// As acoes em curso de todas as telas: cada uma completa quando termina, bem ou mal.
  /// A que nao e' de tela nenhuma (o Desfazer de um aviso) tem a tela vazia.
  static final _acoes = <Future<void>, UmaDeCadaVez<StatefulWidget>?>{};

  /// Roda [acao] contando-a entre as que o fechar da janela espera.
  static Future<R> contar<R>(
    Future<R> Function() acao, [
    UmaDeCadaVez<StatefulWidget>? tela,
  ]) async {
    final fim = Completer<void>();
    _acoes[fim.future] = tela;
    try {
      return await acao();
    } finally {
      _acoes.remove(fim.future);
      fim.complete();
    }
  }

  Future<R> _emCurso<R>(Future<R> Function() acao) => contar(acao, this);

  /// Uma pergunta aberta por cima, de dentro da acao, espera por quem usa: essa nao se espera.
  bool get _esperandoResposta =>
      mounted && !(ModalRoute.of(context)?.isCurrent ?? true);

  /// Espera o que as telas estao gravando (para o fechar da janela), ate' o [limite]: um lote sai inteiro, e so' depois
  /// se sabe se o digitado ficou salvo. Passado o limite, sai assim mesmo: o X nao pode ficar preso, cada gravacao e'
  /// inteira, e o que faltou do lote continua na lista ao abrir de novo.
  static Future<void> terminarAcoes(Duration limite) async {
    final passou = Completer<void>();
    final relogio = Timer(limite, passou.complete);
    while (!passou.isCompleted) {
      final emCurso = [
        for (final MapEntry(key: acao, value: tela) in _acoes.entries)
          if (tela == null || !tela._esperandoResposta) acao,
      ];
      if (emCurso.isEmpty) break;
      await Future.any([Future.wait(emCurso), passou.future]);
    }
    relogio.cancel();
  }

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
      await _emCurso(acao);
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

  /// Fecha a tela com o [resultado], de dentro de [umaVez]: a trava fica ate' ela sumir. So' ela: se ja' saiu da pilha (a
  /// animacao da saida ainda corre), nada fecha, porque o pop levaria a de baixo; o que abriu por cima sai junto.
  void sair([Object? resultado]) {
    if (!mounted) return;
    segurar();
    final rota = ModalRoute.of(context);
    if (rota == null || !rota.isActive) return;
    final navegador = Navigator.of(context);
    if (!rota.isCurrent) navegador.popUntil((r) => identical(r, rota));
    navegador.pop(resultado);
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
      return await _porItem.umaVez(chave, () => _emCurso(acao));
    } on Object catch (erro, pilha) {
      relatarSeNaoFalha(erro, pilha);
      if (mounted) (aoFalhar ?? _avisar)(erro);
      return false;
    }
  }

  void _avisar(Object erro) => mostrarFalha(context, erro);
}

/// Pergunta antes de jogar fora o que foi digitado. Fechada sem escolha, fica como estava.
Future<bool> querDescartar(BuildContext context) async {
  final descartar = await showDialog<bool>(
    context: context,
    builder: (context) => AlertDialog(
      scrollable: true,
      title: const Text('Descartar o que você digitou?'),
      content: const Text('Nada disso foi salvo ainda.'),
      actions: [
        TextButton(
          key: const Key('descartar_digitado'),
          onPressed: () => Navigator.pop(context, true),
          child: const Text('Descartar'),
        ),
        FilledButton(
          key: const Key('continuar_digitando'),
          onPressed: () => Navigator.pop(context, false),
          child: const Text('Continuar aqui'),
        ),
      ],
    ),
  );
  // CALADO-OK: dialogo fechado sem escolha (toque fora, voltar) = o formulario continua na tela, com tudo
  return descartar ?? false;
}

/// O formulario: o Voltar (do sistema, da barra, o toque fora da folha) espera a gravacao que esta' em curso e pergunta
/// antes de jogar fora o que mudou.
mixin NaoPerdeODigitado<T extends StatefulWidget> on UmaDeCadaVez<T> {
  static final _abertos = <State, bool Function()>{};

  /// Algum formulario aberto tem o que perder (para o fechar da janela).
  static bool get haDigitado => _abertos.values.any((mudou) => mudou());

  /// A [tela] que tem o proprio Voltar (sem este mixin) tambem conta para o fechar da janela, ate' [largar].
  static void vigiar(State tela, bool Function() mudou) =>
      _abertos[tela] = mudou;

  static void largar(State tela) => _abertos.remove(tela);

  Object? _aoAbrir;
  bool _abriu = false;

  /// O que quem usa pode mudar nesta tela, num valor que se compara (um record dos campos).
  Object? get digitado;

  /// Ha' o que perder: algo esta' diferente de quando a tela abriu.
  bool get mudou => digitado != _aoAbrir;

  /// O que a tela devolve a quem a abriu quando se desiste dela: o que ja' ficou gravado antes de uma falha.
  Object? get aoDesistir => null;

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    if (_abriu) return;
    _abriu = true;
    _aoAbrir = digitado;
    // a que gravou e esta' saindo ja' nao tem o que perder
    vigiar(this, () => mudou && !_saindo);
  }

  @override
  void dispose() {
    largar(this);
    super.dispose();
  }

  Future<void> tentarSair() async {
    if (ocupado) return;
    if (mudou && !await querDescartar(context)) return;
    // a gravacao pode ter comecado (o Enter) ou a tela ter saido (o bloqueio) enquanto a pergunta estava aberta
    if (mounted && !ocupado) sair(aoDesistir);
  }

  /// Envolve a tela: quem fecha com resposta e' o [sair]. Arrastar a folha para baixo tambem passa por aqui: o
  /// `material_ui` a fecha com `Navigator.maybePop` (`lib/src/bottom_sheet.dart`, `_handleClosing`), e nao com `pop`;
  /// `test/futuro_test.dart` e `test/telas_sem_perder_test.dart` arrastam e conferem.
  Widget guardado(Widget tela) => PopScope(
    canPop: false,
    onPopInvokedWithResult: (saiu, _) {
      if (!saiu) unawaited(tentarSair());
    },
    child: tela,
  );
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
