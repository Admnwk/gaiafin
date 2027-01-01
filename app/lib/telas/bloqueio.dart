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
import 'frase.dart';
import 'segredo.dart';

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

  /// A restauracao que nao terminou, se houve uma: fica na tela ate' abrir, por baixo dos erros da abertura.
  String? get _porQueFechou {
    final falha = _sessao.falhaQueFechou;
    return switch (falha) {
      null when _sessao.falhaDoExemplo != null =>
        'Os dados de exemplo não abriram. Os seus dados continuam guardados.',
      null => null,
      Falha(codigo: 'sessao.fechada') =>
        'A restauração não terminou: o aplicativo bloqueou antes. Nada mudou.',
      _ => 'A restauração não terminou. ${textoDaFalha(falha)}',
    };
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
    // com um motivo na tela, quem usa le e toca: aberta sozinha, a biometria o levaria embora
    if (_porQueFechou == null) await _abrirComBiometria();
  }

  Future<void> _abrirComBiometria() => umaVez(
    _sessao.abrirComBiometria,
    aoFalhar: (erro) => setState(() {
      // quem cancelou sabe que cancelou: so' as outras falhas viram aviso
      final codigo = erro is Falha ? erro.codigo : null;
      _erro = switch (codigo) {
        'cofre.cancelado' => null,
        // comecar vazio pede o segredo
        'banco.sumiu' =>
          '${textoDaFalha(erro)} Entre com o PIN ou a senha para continuar.',
        // a chave e' de outro banco ou o arquivo se estragou, e o codigo nao diz qual: nao promete que o PIN abre
        'banco.chave_errada' => 'A biometria não abriu estes dados. Tente o PIN ou a senha: se abrir, ligue a biometria de novo nos Ajustes.',
        _ => textoDaFalha(erro),
      };
      if (codigo == 'cofre.invalidado' || codigo == 'banco.chave_errada') {
        _comBiometria = false;
      }
    }),
  );

  Future<void> _abrir(String segredo) async {
    // o Enter no campo vazio nao e' uma tentativa: contaria um erro, e cinco fazem esperar
    if (segredo.isEmpty) return;
    await umaVez(() async {
      setState(() => _erro = null);
      await _sessao.abrir(segredo);
    }, aoFalhar: (erro) => _naoAbriu(segredo, erro));
  }

  void _naoAbriu(String segredo, Object erro) {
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
    if (erro is Falha && erro.codigo == 'banco.sumiu') {
      unawaited(_oferecerVazio(segredo));
    }
  }

  /// O segredo esta' certo e o arquivo dos dados nao esta' no lugar: quem usa decide se comeca de novo. Nada e'
  /// criado sem essa escolha.
  Future<void> _oferecerVazio(
    String segredo, {
    bool segredoNovo = false,
  }) async {
    final comecar = await _querComecarVazio(context, segredoNovo: segredoNovo);
    if (!comecar || !mounted) return;
    await umaVez(
      () => _sessao.comecarVazio(segredo),
      aoFalhar: (erro) => setState(() => _erro = textoDaFalha(erro)),
    );
  }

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
        aoSumir: (segredo) {
          // o erro e a espera eram do segredo esquecido: o novo comeca do zero
          setState(() {
            _recuperando = false;
            _erro = null;
            _digitado = '';
            _esperar(0);
          });
          unawaited(_oferecerVazio(segredo, segredoNovo: true));
        },
      );
    }
    final tema = Theme.of(context);
    final pin = _tipo == .pin;
    final travado = ocupado || _espera > 0;
    // so' o teclado do aplicativo vai ao lado: a senha usa o do sistema
    final deitada = pin && telaDeitada(context);
    final pedido = <Widget>[
      Icon(Icons.lock_outline, size: 36, color: tema.colorScheme.primary),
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
    ];
    final entrada = <Widget>[
      if (pin)
        TecladoNumerico(
          aoDigitar: _digito,
          aoApagar: _apagar,
          ligado: !travado,
          alturaDaTecla: deitada ? teclaDeitada : 54,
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
        onPressed: ocupado ? null : () => setState(() => _recuperando = true),
        child: Text(pin ? 'Esqueci o PIN' : 'Esqueci a senha'),
      ),
    ];
    return Scaffold(
      body: SafeArea(
        child: Coluna(
          rolavel: true,
          largura: deitada ? 760 : 420,
          child: Padding(
            padding: deitada
                ? const .symmetric(horizontal: 24, vertical: 8)
                : const .fromLTRB(24, 32, 24, 16),
            child: deitada
                ? Row(
                    children: [
                      Expanded(
                        child: Column(
                          mainAxisAlignment: .center,
                          children: pedido,
                        ),
                      ),
                      const SizedBox(width: 24),
                      Expanded(
                        child: Column(
                          mainAxisAlignment: .center,
                          children: entrada,
                        ),
                      ),
                    ],
                  )
                : Column(children: [...pedido, const Spacer(), ...entrada]),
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
    // CALADO-OK: sem erro e sem motivo nao ha' o que avisar, a tela so' pede o PIN ou a senha
    if (erro == null) return _porQueFechou ?? '';
    // os primeiros erros nao esperam; avisa quando a espera esta' perto
    final faltam = 5 - (_sessao.guarda?.erros ?? 0);
    return faltam > 0 && faltam <= 2
        ? '$erro\nMais $faltam e será preciso esperar.'
        : erro;
  }
}

/// O arquivo dos dados nao esta' no lugar: pergunta se quem usa quer comecar vazio. [segredoNovo]: acabou de criar
/// outro PIN ou senha pela frase.
Future<bool> _querComecarVazio(
  BuildContext context, {
  bool segredoNovo = false,
}) async {
  final comecar = await showDialog<bool>(
    context: context,
    builder: (context) => AlertDialog(
      scrollable: true,
      title: const Text('Os seus dados não estão aqui'),
      content: Text(
        '${segredoNovo ? 'O PIN ou a senha que você acabou de criar já vale.\n\n' : ''}'
        'O arquivo com os seus dados foi apagado ou mudou de lugar. Se você sabe onde ele está, devolva-o e abra de '
        'novo.\n\nSe você tem um backup, comece com o aplicativo vazio e restaure em Ajustes > Backup. O backup '
        'automático fica desligado até você escolher a pasta de novo, para não apagar os backups que já existem.',
      ),
      actions: [
        TextButton(
          key: const Key('comecar_vazio'),
          onPressed: () => Navigator.pop(context, true),
          child: const Text('Começar vazio'),
        ),
        FilledButton(
          key: const Key('agora_nao'),
          onPressed: () => Navigator.pop(context, false),
          child: const Text('Agora não'),
        ),
      ],
    ),
  );
  // CALADO-OK: dialogo fechado sem escolha (toque fora, voltar) = nada e' criado, e a tela segue trancada
  return comecar ?? false;
}

/// Abrir pela frase de recuperacao: digitar as palavras e, em seguida, escolher um segredo novo.
class _Recuperar extends StatefulWidget {
  const _Recuperar({
    required this.sessao,
    required this.aoVoltar,
    required this.aoSumir,
  });

  final Sessao sessao;
  final VoidCallback aoVoltar;

  /// A frase abriu, o segredo novo vale e o arquivo dos dados nao esta' no lugar.
  final ValueChanged<String> aoSumir;

  @override
  State<_Recuperar> createState() => _EstadoDeRecuperar();
}

class _EstadoDeRecuperar extends State<_Recuperar> with SemVoltar {
  final _frase = TextEditingController();
  bool _escolhendo = false;
  String? _erro;

  @override
  void initState() {
    super.initState();
    // recuperado, o aplicativo ja' abriu, e esta tela so' espera sair
    NaoPerdeODigitado.vigiar(
      this,
      () => widget.sessao.fase == .bloqueada && _temFrase,
    );
  }

  @override
  void dispose() {
    NaoPerdeODigitado.largar(this);
    _frase.clear();
    _frase.dispose();
    super.dispose();
  }

  bool get _temFrase => _frase.text.trim().isNotEmpty;

  /// Volta um passo; da frase para o bloqueio, pergunta antes de jogar fora o que foi digitado.
  final _passoAtras = PassoAtras();

  Future<void> _voltar() async {
    if (preso) return;
    if (_escolhendo) {
      if (_passoAtras.tentar()) return;
      return setState(() => _escolhendo = false);
    }
    if (_temFrase && !await querDescartar(context)) return;
    if (mounted) widget.aoVoltar();
  }

  Future<void> _recuperar(String segredo, TipoDeSegredo tipo) async {
    try {
      await semVoltar(
        // uma vez: EscolherSegredo._entregar
        () => widget.sessao.recuperar(_frase.text, segredo, tipo),
      );
    } on Falha catch (falha) {
      if (falha.codigo == 'banco.sumiu') return widget.aoSumir(segredo);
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
    final quantas = palavrasDe(_frase.text).length;
    return PopScope(
      canPop: false,
      onPopInvokedWithResult: (saiu, _) {
        if (!saiu) unawaited(_voltar());
      },
      child: Scaffold(
        appBar: AppBar(
          leading: IconButton(
            tooltip: 'Voltar',
            icon: const Icon(Icons.arrow_back),
            onPressed: preso ? null : _voltar,
          ),
          title: const Text('Recuperar o acesso'),
        ),
        body: SafeArea(
          child: _escolhendo
              ? EscolherSegredo(
                  nucleo: widget.sessao.nucleo,
                  novo: true,
                  passoAtras: _passoAtras,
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
                      CampoDaFrase(
                        controle: _frase,
                        nucleo: widget.sessao.nucleo,
                        erro: _erro,
                        aoMudar: () => setState(() => _erro = null),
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
