// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

import 'dart:async';
import 'dart:ui' show AppExitResponse;

import 'package:flutter/gestures.dart' show GestureBinding;
import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import 'sessao.dart';
import 'telas/bloqueio.dart';
import 'telas/casca.dart';
import 'telas/primeira_vez.dart';
import 'tema.dart';
import 'textos.dart';
import 'uma_vez.dart';

/// Quanto tempo fora da tela faz o aplicativo fechar o banco sozinho.
const Duration tempoParaBloquear = Duration(seconds: 60);

/// Quanto tempo aberto na tela sem um toque nem uma tecla faz o aplicativo fechar o banco sozinho.
const Duration tempoOcioso = Duration(minutes: 5);

/// Com uma frase de recuperacao na tela para anotar: 24 palavras no papel levam mais que o [tempoOcioso], sem um toque.
const Duration tempoOciosoAnotando = Duration(minutes: 15);

/// De quanto em quanto tempo a ociosidade e' contada: o bloqueio vem entre [tempoOcioso] e ele mais este passo.
const Duration passoOcioso = Duration(seconds: 15);

/// O aplicativo: o tema que quem usa escolheu e a tela da fase em que a sessao esta'.
class Aplicativo extends StatefulWidget {
  const Aplicativo({super.key, required this.sessao});

  final Sessao sessao;

  @override
  State<Aplicativo> createState() => _EstadoDoAplicativo();
}

class _EstadoDoAplicativo extends State<Aplicativo>
    with WidgetsBindingObserver {
  final _navegador = GlobalKey<NavigatorState>();
  final _avisos = GlobalKey<ScaffoldMessengerState>();
  late Fase _fase = widget.sessao.fase;
  DateTime? _saiuDaTela;

  /// O tempo fora da tela pelo relogio que nao volta: o do aparelho pode ser recuado por quem pega o celular.
  final _foraDaTela = Stopwatch();

  /// Na tela ou fora dela: fora, a ociosidade nao conta (quem conta e' o [tempoParaBloquear]).
  bool _naTela = true;

  /// Conta o tempo sem toque com o banco aberto; [_parado] volta a zero a cada toque ou tecla.
  Timer? _ocioso;
  Duration _parado = Duration.zero;

  /// A hora do ultimo toque, pelo relogio do aparelho: com o computador dormindo o temporizador nao bate, e so' ele conta.
  late DateTime _ultimoToque;

  /// O fechar da janela que esta' em curso: o segundo toque no X espera o mesmo.
  Future<AppExitResponse>? _fechando;

  /// Acorda na meia-noite para a sessao trocar o dia das telas.
  Timer? _virada;

  Sessao get _sessao => widget.sessao;

  @override
  void initState() {
    super.initState();
    WidgetsBinding.instance.addObserver(this);
    HardwareKeyboard.instance.addHandler(_aoTeclar);
    FocusManager.instance.addEarlyKeyEventHandler(_barrarATecla);
    _sessao.addListener(_aoMudarASessao);
    _acertarOsRelogios();
  }

  @override
  void dispose() {
    _ocioso?.cancel();
    _virada?.cancel();
    _sessao.removeListener(_aoMudarASessao);
    HardwareKeyboard.instance.removeHandler(_aoTeclar);
    FocusManager.instance.removeEarlyKeyEventHandler(_barrarATecla);
    WidgetsBinding.instance.removeObserver(this);
    super.dispose();
  }

  /// Mudou a fase: as telas abertas por cima (um formulario, a tela de lancar) pertencem a' fase antiga e saem.
  void _aoMudarASessao() {
    _acertarOsRelogios();
    if (_sessao.fase == _fase) return;
    _fase = _sessao.fase;
    _navegador.currentState?.popUntil((rota) => rota.isFirst);
    // o aviso do rodape (com o Desfazer) mora fora das telas: nao fica por cima do bloqueio
    if (_fase != .aberta) {
      _avisos.currentState
        ?..clearSnackBars()
        ..removeCurrentSnackBar();
    }
  }

  /// Com os dados de quem usa abertos e na tela, conta a ociosidade e espera a meia-noite; fora disso, nada conta.
  void _acertarOsRelogios() {
    final aberta = _sessao.fase == .aberta && _naTela;
    if (aberta && !_sessao.demonstracao) {
      if (_ocioso == null) {
        _ultimoToque = _sessao.agora();
        _ocioso = Timer.periodic(passoOcioso, (_) => _contarOcioso());
      }
    } else {
      _ocioso?.cancel();
      _ocioso = null;
      _parado = Duration.zero;
    }
    if (aberta) {
      if (_virada == null) _esperarAVirada();
    } else {
      _virada?.cancel();
      _virada = null;
    }
  }

  /// Parado tempo demais, pelas batidas ou pelo relogio do aparelho. O relogio recuado (acerto de hora) nao tranca: as
  /// batidas seguem contando.
  bool get _ociosoDemais {
    final limite = _sessao.anotandoFrase ? tempoOciosoAnotando : tempoOcioso;
    return _parado >= limite ||
        _sessao.agora().difference(_ultimoToque) >= limite;
  }

  void _contarOcioso() {
    _parado += passoOcioso;
    if (_ociosoDemais) _trancar();
  }

  void _trancar() {
    _parado = Duration.zero;
    unawaited(_sessao.bloquear());
  }

  /// Alguem usou o aplicativo. `false` se o prazo ja' tinha passado: ele tranca, e o toque nao pode valer.
  bool _mexeu() {
    if (_ocioso == null) return true;
    // quem acorda o computador toca antes da proxima batida: o toque nao pode valer como uso
    if (_ociosoDemais) {
      _trancar();
      return false;
    }
    _parado = Duration.zero;
    _ultimoToque = _sessao.agora();
    return true;
  }

  /// O toque que trancou nao chega ao botao: ate' o proximo quadro a tela de antes ainda esta' embaixo do dedo.
  void _aoTocar(PointerDownEvent toque) {
    if (!_mexeu()) GestureBinding.instance.cancelPointer(toque.pointer);
  }

  bool _aoTeclar(KeyEvent _) {
    _mexeu();
    // so' ouve: a tecla segue para quem a usa ([_barrarATecla] e' quem segura)
    return false;
  }

  /// Como em [_aoTocar]: a tecla que trancou (o Enter no botao com o foco) nao chega a' tela de antes. Vem depois de
  /// [_aoTeclar].
  KeyEventResult _barrarATecla(KeyEvent _) =>
      _sessao.fase == .carregando && _sessao.falhaAoIniciar == null
      ? .handled
      : .ignored;

  void _esperarAVirada() {
    final agora = _sessao.agora();
    final amanha = DateTime(agora.year, agora.month, agora.day + 1);
    // um segundo depois da meia-noite: o relogio do aparelho e o do timer nao andam exatamente juntos
    final falta = amanha.difference(agora) + const Duration(seconds: 1);
    _virada = Timer(falta.isNegative ? Duration.zero : falta, () {
      _virada = null;
      unawaited(_sessao.conferirODia());
      _acertarOsRelogios();
    });
  }

  @override
  void didChangeAppLifecycleState(AppLifecycleState estado) {
    switch (estado) {
      case .hidden || .paused:
        if (_saiuDaTela == null) {
          _saiuDaTela = _sessao.agora();
          _foraDaTela
            ..reset()
            ..start();
        }
        _naTela = false;
        _acertarOsRelogios();
        // saiu da tela: no Android o sistema pode encerrar o aplicativo a qualquer momento depois daqui
        unawaited(_sessao.backupAutomatico());
      case .resumed:
        final saiu = _saiuDaTela;
        _saiuDaTela = null;
        _foraDaTela.stop();
        _naTela = true;
        if (saiu != null &&
            _sessao.fase == .aberta &&
            !_sessao.demonstracao &&
            _passouDoTempo(_sessao.agora().difference(saiu))) {
          unawaited(_sessao.bloquear());
        } else {
          // voltou de outro dia: as telas recontam "hoje"
          unawaited(_sessao.conferirODia());
          // os avisos que chegaram enquanto o aplicativo estava fora da tela
          if (_sessao.fase == .aberta) unawaited(_sessao.entregarAvisos());
        }
        _acertarOsRelogios();
      case .inactive || .detached:
        break;
    }
  }

  /// O X da janela (no telefone o sistema nao pergunta). A gravacao e a troca do banco, da frase ou da senha que estao em
  /// curso terminam antes. Com um formulario aberto, pergunta antes de jogar fora o
  /// digitado; depois tranca, que e' quem faz o backup do dia, e so' entao deixa o programa sair.
  @override
  Future<AppExitResponse> didRequestAppExit() =>
      _fechando ??= _fechar().whenComplete(() => _fechando = null);

  Future<AppExitResponse> _fechar() async {
    await _sessao.terminarTrocas();
    await UmaDeCadaVez.terminarAcoes(esperaDoBackupAoSair);
    if (!await _podeDescartar()) return .cancel;
    // a troca pedida durante as esperas de cima
    await _sessao.terminarTrocas();
    await _sessao.preferencias.regravarSeFaltou();
    // no meio de um bloqueio (carregando), espera por ele: o backup do dia pode estar gravando
    if (_sessao.fase == .aberta || _sessao.fase == .carregando) {
      await _sessao.bloquear();
    }
    return .exit;
  }

  /// Nada digitado se perde, ou quem usa disse que pode.
  Future<bool> _podeDescartar() async {
    final tela = _navegador.currentContext;
    if (!NaoPerdeODigitado.haDigitado || tela == null) return true;
    return querDescartar(tela);
  }

  /// Fora da tela tempo demais, por qualquer dos dois relogios. O do aparelho para tras (diferenca negativa) foi
  /// recuado por alguem: bloqueia. O que nao volta nao conta o repouso do aparelho em todo sistema, por isso
  /// nao basta sozinho.
  bool _passouDoTempo(Duration peloAparelho) =>
      peloAparelho.isNegative ||
      peloAparelho >= tempoParaBloquear ||
      _foraDaTela.elapsed >= tempoParaBloquear;

  @override
  Widget build(BuildContext context) {
    return ListenableBuilder(
      listenable: _sessao.preferencias,
      builder: (context, _) {
        return MaterialApp(
          title: 'gaiafin',
          debugShowCheckedModeBanner: false,
          navigatorKey: _navegador,
          scaffoldMessengerKey: _avisos,
          locale: const Locale('pt', 'BR'),
          supportedLocales: const [Locale('pt', 'BR')],
          localizationsDelegates: GlobalMaterialLocalizations.delegates,
          theme: temaDe(.light),
          darkTheme: temaDe(.dark),
          themeMode: _sessao.preferencias.modo,
          // todo toque, em qualquer tela ou dialogo, zera a ociosidade; o toque segue para quem esta' embaixo
          builder: (context, filho) => Listener(
            behavior: HitTestBehavior.translucent,
            onPointerDown: _aoTocar,
            onPointerSignal: (_) => _mexeu(),
            child: filho,
          ),
          home: ListenableBuilder(
            listenable: _sessao,
            builder: (context, _) => switch (_sessao.fase) {
              Fase.carregando => _Carregando(sessao: _sessao),
              Fase.primeiraVez => PrimeiraVez(sessao: _sessao),
              Fase.bloqueada => TelaBloqueio(sessao: _sessao),
              Fase.aberta => Casca(sessao: _sessao),
            },
          ),
        );
      },
    );
  }
}

/// Lendo a situacao do aparelho. Se a leitura falhou, diz o que houve e deixa tentar de novo (antes, a roda girava
/// para sempre).
class _Carregando extends StatelessWidget {
  const _Carregando({required this.sessao});

  final Sessao sessao;

  @override
  Widget build(BuildContext context) {
    final falha = sessao.falhaAoIniciar;
    return Scaffold(
      body: Center(
        child: falha == null
            ? const CircularProgressIndicator()
            : Padding(
                padding: const .all(24),
                child: Column(
                  mainAxisSize: .min,
                  children: [
                    Text(
                      textoDaFalha(falha),
                      key: const Key('falha_ao_iniciar'),
                      textAlign: .center,
                    ),
                    const SizedBox(height: 12),
                    FilledButton(
                      key: const Key('iniciar_de_novo'),
                      onPressed: () => unawaited(sessao.iniciar()),
                      child: const Text('Tentar de novo'),
                    ),
                  ],
                ),
              ),
      ),
    );
  }
}
