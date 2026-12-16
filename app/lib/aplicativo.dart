// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

import 'dart:async';

import 'package:material_ui/material_ui.dart';

import 'sessao.dart';
import 'telas/bloqueio.dart';
import 'telas/casca.dart';
import 'telas/primeira_vez.dart';
import 'tema.dart';
import 'textos.dart';

/// Quanto tempo fora da tela faz o aplicativo fechar o banco sozinho.
const Duration tempoParaBloquear = Duration(seconds: 60);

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
  late Fase _fase = widget.sessao.fase;
  DateTime? _saiuDaTela;

  Sessao get _sessao => widget.sessao;

  @override
  void initState() {
    super.initState();
    WidgetsBinding.instance.addObserver(this);
    _sessao.addListener(_aoMudarASessao);
  }

  @override
  void dispose() {
    _sessao.removeListener(_aoMudarASessao);
    WidgetsBinding.instance.removeObserver(this);
    super.dispose();
  }

  /// Mudou a fase: as telas abertas por cima (um formulario, a tela de lancar) pertencem a' fase antiga e saem.
  void _aoMudarASessao() {
    if (_sessao.fase == _fase) return;
    _fase = _sessao.fase;
    _navegador.currentState?.popUntil((rota) => rota.isFirst);
  }

  @override
  void didChangeAppLifecycleState(AppLifecycleState estado) {
    switch (estado) {
      case .hidden || .paused:
        _saiuDaTela ??= _sessao.agora();
      case .resumed:
        final saiu = _saiuDaTela;
        _saiuDaTela = null;
        if (saiu != null &&
            _sessao.fase == .aberta &&
            !_sessao.demonstracao &&
            _sessao.agora().difference(saiu) >= tempoParaBloquear) {
          unawaited(_sessao.bloquear());
        }
      case .inactive || .detached:
        break;
    }
  }

  @override
  Widget build(BuildContext context) {
    return ListenableBuilder(
      listenable: _sessao.preferencias,
      builder: (context, _) {
        return MaterialApp(
          title: 'gaiafin',
          debugShowCheckedModeBanner: false,
          navigatorKey: _navegador,
          locale: const Locale('pt', 'BR'),
          supportedLocales: const [Locale('pt', 'BR')],
          localizationsDelegates: GlobalMaterialLocalizations.delegates,
          theme: temaDe(.light),
          darkTheme: temaDe(.dark),
          themeMode: _sessao.preferencias.modo,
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
