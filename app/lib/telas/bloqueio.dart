// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../nucleo.dart';
import '../pecas.dart';
import '../sessao.dart';
import '../textos.dart';
import '../uma_vez.dart';
import 'segredo.dart';

/// Quantas palavras tem a frase de recuperacao.
const int palavrasDaFrase = 24;

/// O aplicativo fechado: pede o PIN (ou a senha), oferece a biometria e, para quem esqueceu, a frase.
class TelaBloqueio extends StatefulWidget {
  const TelaBloqueio({super.key, required this.sessao});

  final Sessao sessao;

  @override
  State<TelaBloqueio> createState() => _EstadoDoBloqueio();
}

class _EstadoDoBloqueio extends State<TelaBloqueio> with UmaDeCadaVez {
  String _digitado = '';
  String? _erro;
  bool _comBiometria = false;
  bool _recuperando = false;
  int _espera = 0;
  Timer? _relogio;
  final _senha = TextEditingController();

  Sessao get _sessao => widget.sessao;
  TipoDeSegredo get _tipo => _sessao.guarda?.tipo ?? .pin;

  /// Os digitos do PIN desta guarda: o criado antes do minimo de 8 tem 6.
  int get _digitos {
    // CALADO-OK: sem guarda lida o teclado pede os digitos do PIN novo; a guarda lida corrige na releitura
    final anotados = _sessao.guarda?.digitos ?? 0;
    return anotados > 0 ? anotados : digitosDoPin;
  }

  @override
  void initState() {
    super.initState();
    _esperar(_sessao.guarda?.esperaS ?? 0);
    _oferecerBiometria();
  }

  @override
  void dispose() {
    _relogio?.cancel();
    _senha.dispose();
    super.dispose();
  }

  /// Conta a espera segundo a segundo; no fim, a tentativa volta a valer.
  void _esperar(int segundos) {
    _relogio?.cancel();
    _espera = segundos;
    if (segundos <= 0) return;
    _relogio = Timer.periodic(const Duration(seconds: 1), (relogio) {
      if (!mounted) return relogio.cancel();
      setState(() {
        _espera--;
        // a espera acabou: o aviso do erro de antes nao volta para a tela
        if (_espera <= 0) _erro = null;
      });
      if (_espera <= 0) relogio.cancel();
    });
  }

  Future<void> _oferecerBiometria() async {
    final bool pode;
    try {
      pode = await _sessao.podeAbrirComBiometria();
    } on Object catch (erro, pilha) {
      // CALADO-OK: sem resposta do cofre a biometria nao e' oferecida e o PIN continua valendo; o erro e' relatado
      relatarSeNaoFalha(erro, pilha);
      return;
    }
    if (!mounted || !pode) return;
    setState(() => _comBiometria = true);
    await _abrirComBiometria();
  }

  Future<void> _abrirComBiometria() => umaVez(
    _sessao.abrirComBiometria,
    aoFalhar: (erro) => setState(() {
      // quem cancelou sabe que cancelou: so' as outras falhas viram aviso
      final codigo = erro is Falha ? erro.codigo : null;
      _erro = codigo == 'cofre.cancelado' ? null : textoDaFalha(erro);
      if (codigo == 'cofre.invalidado' || codigo == 'banco.chave_errada') {
        _comBiometria = false;
      }
    }),
  );

  Future<void> _abrir(String segredo) => umaVez(
    () async {
      setState(() => _erro = null);
      await _sessao.abrir(segredo);
    },
    aoFalhar: (erro) {
      final guarda = _sessao.guarda;
      setState(() {
        _digitado = '';
        _senha.clear();
        if (erro is Falha) {
          _esperar(guarda?.esperaS ?? erro.esperaS);
          _erro = erro.codigo == 'guarda.aguarde' ? null : textoDaFalha(erro);
        } else {
          _erro = textoDaFalha(erro);
        }
      });
    },
  );

  void _digito(String digito) {
    if (ocupado || _espera > 0 || _digitado.length >= _digitos) return;
    setState(() {
      _digitado += digito;
      _erro = null;
    });
    if (_digitado.length == _digitos) _abrir(_digitado);
  }

  void _apagar() {
    if (ocupado || _digitado.isEmpty) return;
    setState(() => _digitado = _digitado.substring(0, _digitado.length - 1));
  }

  @override
  Widget build(BuildContext context) {
    if (_recuperando) {
      return _Recuperar(
        sessao: _sessao,
        aoVoltar: () => setState(() => _recuperando = false),
      );
    }
    final tema = Theme.of(context);
    final pin = _tipo == .pin;
    final travado = ocupado || _espera > 0;
    return Scaffold(
      body: SafeArea(
        child: Coluna(
          rolavel: true,
          largura: 420,
          child: Padding(
            padding: const .fromLTRB(24, 32, 24, 16),
            child: Column(
              children: [
                Icon(
                  Icons.lock_outline,
                  size: 36,
                  color: tema.colorScheme.primary,
                ),
                const SizedBox(height: 12),
                Text(
                  pin ? 'Digite o seu PIN' : 'Digite a sua senha',
                  style: tema.textTheme.headlineSmall,
                ),
                const SizedBox(height: 24),
                if (pin)
                  PontosDoPin(digitados: _digitado.length, total: _digitos)
                else
                  TextField(
                    key: const Key('senha'),
                    controller: _senha,
                    obscureText: true,
                    enabled: !travado,
                    autofocus: true,
                    autocorrect: false,
                    enableSuggestions: false,
                    decoration: const InputDecoration(labelText: 'Senha'),
                    onSubmitted: travado ? null : _abrir,
                  ),
                SizedBox(
                  height: 72,
                  child: Center(
                    child: ocupado
                        ? const SizedBox(
                            width: 24,
                            height: 24,
                            child: CircularProgressIndicator(strokeWidth: 3),
                          )
                        : Text(
                            _aviso(),
                            key: const Key('aviso_do_bloqueio'),
                            textAlign: .center,
                            style: tema.textTheme.bodyMedium?.copyWith(
                              color: tema.colorScheme.error,
                            ),
                          ),
                  ),
                ),
                const Spacer(),
                if (pin)
                  TecladoNumerico(
                    aoDigitar: _digito,
                    aoApagar: _apagar,
                    ligado: !travado,
                    extra: _comBiometria
                        ? IconButton(
                            key: const Key('biometria'),
                            tooltip: 'Abrir com a biometria',
                            iconSize: 32,
                            icon: const Icon(Icons.fingerprint),
                            onPressed: ocupado ? null : _abrirComBiometria,
                          )
                        : null,
                  )
                else ...[
                  SizedBox(
                    width: double.infinity,
                    child: FilledButton(
                      onPressed: travado ? null : () => _abrir(_senha.text),
                      child: const Text('Entrar'),
                    ),
                  ),
                  if (_comBiometria)
                    TextButton.icon(
                      key: const Key('biometria'),
                      onPressed: ocupado ? null : _abrirComBiometria,
                      icon: const Icon(Icons.fingerprint),
                      label: const Text('Abrir com a biometria'),
                    ),
                ],
                const SizedBox(height: 8),
                TextButton(
                  onPressed: ocupado
                      ? null
                      : () => setState(() => _recuperando = true),
                  child: Text(pin ? 'Esqueci o PIN' : 'Esqueci a senha'),
                ),
              ],
            ),
          ),
        ),
      ),
    );
  }

  String _aviso() {
    if (_espera > 0) {
      return 'Muitas tentativas. Tente de novo em ${textoDaEspera(_espera)}.';
    }
    final erro = _erro;
    if (erro == null) return '';
    // os primeiros erros nao esperam; avisa quando a espera esta' perto
    final faltam = 5 - (_sessao.guarda?.erros ?? 0);
    return faltam > 0 && faltam <= 2
        ? '$erro\nMais $faltam e será preciso esperar.'
        : erro;
  }
}

/// Abrir pela frase de recuperacao: digitar as palavras e, em seguida, escolher um segredo novo.
class _Recuperar extends StatefulWidget {
  const _Recuperar({required this.sessao, required this.aoVoltar});

  final Sessao sessao;
  final VoidCallback aoVoltar;

  @override
  State<_Recuperar> createState() => _EstadoDeRecuperar();
}

class _EstadoDeRecuperar extends State<_Recuperar> {
  final _frase = TextEditingController();
  bool _escolhendo = false;
  String? _erro;

  /// A frase escondida, para quem digita perto de outros. Comeca a' mostra: digitar 24 palavras sem ver erra
  /// facil, e a captura de tela ja' fica de fora no Android.
  bool _oculta = false;

  List<String> get _palavras => _frase.text
      .trim()
      .split(RegExp(r'\s+'))
      .where((p) => p.isNotEmpty)
      .toList();

  @override
  void dispose() {
    _frase.clear();
    _frase.dispose();
    super.dispose();
  }

  /// As palavras da lista que completam a que esta' sendo digitada.
  List<String> _sugestoes() {
    final texto = _frase.text;
    if (texto.isEmpty || texto.endsWith(' ') || texto.endsWith('\n')) {
      return const [];
    }
    final palavras = _palavras;
    if (palavras.isEmpty || palavras.last.length < 2) return const [];
    final achadas = widget.sessao.nucleo.completarPalavra(palavras.last, 4);
    return achadas.length == 1 && achadas.first == palavras.last.toLowerCase()
        ? const []
        : achadas;
  }

  void _completar(String palavra) {
    final palavras = _palavras..removeLast();
    final texto = '${[...palavras, palavra].join(' ')} ';
    _frase.value = TextEditingValue(
      text: texto,
      selection: TextSelection.collapsed(offset: texto.length),
    );
    setState(() => _erro = null);
  }

  Future<void> _recuperar(String segredo, TipoDeSegredo tipo) async {
    try {
      // uma vez: EscolherSegredo._entregar
      await widget.sessao.recuperar(_frase.text, segredo, tipo);
    } on Falha catch (falha) {
      if (falha.codigo != 'guarda.frase_errada') rethrow;
      if (!mounted) return;
      // a frase nao abriu: volta para ela, com o que foi digitado, para corrigir
      setState(() {
        _escolhendo = false;
        _erro = textoDaFalha(falha);
      });
    }
  }

  @override
  Widget build(BuildContext context) {
    final tema = Theme.of(context);
    final quantas = _palavras.length;
    return PopScope(
      canPop: false,
      onPopInvokedWithResult: (saiu, _) {
        if (saiu) return;
        _escolhendo ? setState(() => _escolhendo = false) : widget.aoVoltar();
      },
      child: Scaffold(
        appBar: AppBar(
          leading: IconButton(
            tooltip: 'Voltar',
            icon: const Icon(Icons.arrow_back),
            onPressed: _escolhendo
                ? () => setState(() => _escolhendo = false)
                : widget.aoVoltar,
          ),
          title: const Text('Recuperar o acesso'),
        ),
        body: SafeArea(
          child: _escolhendo
              ? EscolherSegredo(
                  nucleo: widget.sessao.nucleo,
                  titulo: 'Crie um PIN novo',
                  aoEscolher: _recuperar,
                )
              : Coluna(
                  child: ListView(
                    padding: const .fromLTRB(24, 8, 24, 24),
                    children: [
                      Text(
                        'Digite a frase de recuperação',
                        style: tema.textTheme.headlineSmall,
                      ),
                      const SizedBox(height: 8),
                      Text(
                        'As $palavrasDaFrase palavras que você anotou, na ordem, separadas por espaço.',
                        style: tema.textTheme.bodyMedium?.copyWith(
                          color: tema.colorScheme.onSurfaceVariant,
                        ),
                      ),
                      const SizedBox(height: 16),
                      TextField(
                        key: const Key('frase'),
                        controller: _frase,
                        // escondido, o texto e' de uma linha so' (o campo de senha nao quebra linha)
                        obscureText: _oculta,
                        minLines: _oculta ? 1 : 4,
                        maxLines: _oculta ? 1 : 8,
                        autofocus: true,
                        autocorrect: false,
                        enableSuggestions: false,
                        keyboardType: TextInputType.visiblePassword,
                        decoration: InputDecoration(
                          hintText: 'primeira segunda terceira…',
                          helperText: '$quantas de $palavrasDaFrase palavras',
                          errorText: _erro,
                          errorMaxLines: 3,
                          suffixIcon: IconButton(
                            key: const Key('ocultar_frase'),
                            tooltip: _oculta
                                ? 'Mostrar a frase'
                                : 'Esconder a frase',
                            icon: Icon(
                              _oculta ? Icons.visibility : Icons.visibility_off,
                            ),
                            onPressed: () => setState(() => _oculta = !_oculta),
                          ),
                        ),
                        onChanged: (_) => setState(() => _erro = null),
                      ),
                      const SizedBox(height: 8),
                      Wrap(
                        spacing: 8,
                        children: [
                          // as sugestoes mostram a palavra digitada: com a frase escondida, somem
                          if (!_oculta)
                            for (final palavra in _sugestoes())
                              ActionChip(
                                label: Text(palavra),
                                onPressed: () => _completar(palavra),
                              ),
                        ],
                      ),
                      const SizedBox(height: 16),
                      FilledButton(
                        onPressed: quantas == palavrasDaFrase
                            ? () => setState(() => _escolhendo = true)
                            : null,
                        child: const Text('Continuar'),
                      ),
                    ],
                  ),
                ),
        ),
      ),
    );
  }
}
