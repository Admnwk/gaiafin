// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../nucleo.dart';
import '../pecas.dart';
import '../sessao.dart';
import '../textos.dart';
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

class _EstadoDoBloqueio extends State<TelaBloqueio> {
  String _digitado = '';
  String? _erro;
  bool _ocupado = false;
  bool _comBiometria = false;
  bool _recuperando = false;
  int _espera = 0;
  Timer? _relogio;
  final _senha = TextEditingController();

  Sessao get _sessao => widget.sessao;
  TipoDeSegredo get _tipo => _sessao.guarda?.tipo ?? .pin;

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
    } on Object {
      // sem resposta do cofre, a biometria so' nao e' oferecida: o PIN continua valendo
      return;
    }
    if (!mounted || !pode) return;
    setState(() => _comBiometria = true);
    await _abrirComBiometria();
  }

  Future<void> _abrirComBiometria() async {
    if (_ocupado) return;
    setState(() => _ocupado = true);
    try {
      await _sessao.abrirComBiometria();
    } on Falha catch (falha) {
      if (!mounted) return;
      setState(() {
        _ocupado = false;
        // quem cancelou sabe que cancelou: so' as outras falhas viram aviso
        _erro = falha.codigo == 'cofre.cancelado' ? null : textoDaFalha(falha);
        if (falha.codigo == 'cofre.invalidado' ||
            falha.codigo == 'banco.chave_errada') {
          _comBiometria = false;
        }
      });
    } on Object catch (erro) {
      // qualquer outro erro solta o teclado: preso em _ocupado, nao dava mais para digitar o PIN
      if (!mounted) return;
      setState(() {
        _ocupado = false;
        _erro = textoDaFalha(erro);
      });
    }
  }

  Future<void> _abrir(String segredo) async {
    // Enter duas vezes no mesmo quadro: a segunda tentativa contava como mais um erro
    if (_ocupado) return;
    setState(() {
      _ocupado = true;
      _erro = null;
    });
    try {
      await _sessao.abrir(segredo);
    } on Falha catch (falha) {
      if (!mounted) return;
      final guarda = _sessao.guarda;
      setState(() {
        _ocupado = false;
        _digitado = '';
        _senha.clear();
        _esperar(guarda?.esperaS ?? falha.esperaS);
        _erro = falha.codigo == 'guarda.aguarde' ? null : textoDaFalha(falha);
      });
    } on Object catch (erro) {
      if (!mounted) return;
      setState(() {
        _ocupado = false;
        _digitado = '';
        _senha.clear();
        _erro = textoDaFalha(erro);
      });
    }
  }

  void _digito(String digito) {
    if (_ocupado || _espera > 0 || _digitado.length >= digitosDoPin) return;
    setState(() {
      _digitado += digito;
      _erro = null;
    });
    if (_digitado.length == digitosDoPin) _abrir(_digitado);
  }

  void _apagar() {
    if (_ocupado || _digitado.isEmpty) return;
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
    final travado = _ocupado || _espera > 0;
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
                  PontosDoPin(digitados: _digitado.length)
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
                    child: _ocupado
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
                            onPressed: _ocupado ? null : _abrirComBiometria,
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
                      onPressed: _ocupado ? null : _abrirComBiometria,
                      icon: const Icon(Icons.fingerprint),
                      label: const Text('Abrir com a biometria'),
                    ),
                ],
                const SizedBox(height: 8),
                TextButton(
                  onPressed: _ocupado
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
                        minLines: 4,
                        maxLines: 8,
                        autofocus: true,
                        autocorrect: false,
                        enableSuggestions: false,
                        keyboardType: TextInputType.visiblePassword,
                        decoration: InputDecoration(
                          hintText: 'primeira segunda terceira…',
                          helperText: '$quantas de $palavrasDaFrase palavras',
                          errorText: _erro,
                          errorMaxLines: 3,
                        ),
                        onChanged: (_) => setState(() => _erro = null),
                      ),
                      const SizedBox(height: 8),
                      Wrap(
                        spacing: 8,
                        children: [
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
