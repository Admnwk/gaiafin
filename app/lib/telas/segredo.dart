// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

import 'package:material_ui/material_ui.dart';

import '../nucleo.dart';
import '../pecas.dart';
import '../textos.dart';
import '../uma_vez.dart';

/// Quantos digitos tem o PIN que o aplicativo cria (o minimo do nucleo). O PIN ja' criado e' pedido com os digitos
/// que a guarda anotou: o de antes desse minimo tem 6.
const int digitosDoPin = 8;

/// Liga o Voltar de quem hospeda o [EscolherSegredo] ao passo de dentro dele: no "Repita o PIN", o Voltar volta a' escolha do
/// PIN, e nao para fora.
class PassoAtras {
  bool Function()? _passo;

  /// Voltou um passo la' dentro; `false`: nao ha' passo, quem hospeda volta o seu.
  // CALADO-OK: sem a tela do segredo aberta nao ha' passo de dentro, e o Voltar e' o de quem hospeda
  bool tentar() => _passo?.call() ?? false;
}

/// Escolher o PIN (ou a senha) e repetir para conferir. Serve a primeira abertura, a recuperacao pela frase e a
/// troca de segredo.
class EscolherSegredo extends StatefulWidget {
  const EscolherSegredo({
    super.key,
    required this.nucleo,
    required this.aoEscolher,
    this.novo = false,
    this.paraEsteAparelho = false,
    this.passoAtras,
  });

  final Nucleo nucleo;

  /// Troca um que ja' existia: o titulo diz "novo".
  final bool novo;

  /// Os dados vieram de outro lugar: o titulo diz que o segredo e' deste aparelho.
  final bool paraEsteAparelho;

  /// Quem tem o proprio Voltar passa este; sem ele, a tela cuida do Voltar sozinha.
  final PassoAtras? passoAtras;

  /// Recebe o segredo conferido. Enquanto ela trabalha a tela mostra a espera; se ela falhar, o erro aparece.
  final Future<void> Function(String segredo, TipoDeSegredo tipo) aoEscolher;

  @override
  State<EscolherSegredo> createState() => _EstadoDeEscolherSegredo();
}

class _EstadoDeEscolherSegredo extends State<EscolherSegredo>
    with UmaDeCadaVez {
  TipoDeSegredo _tipo = .pin;
  String _primeiro = '';
  String _digitado = '';
  String? _erro;
  bool _aMostra = false;
  final _senha = TextEditingController();
  final _repetida = TextEditingController();

  bool get _repetindo => _primeiro.isNotEmpty;

  @override
  void initState() {
    super.initState();
    widget.passoAtras?._passo = _umPassoAtras;
  }

  @override
  void dispose() {
    widget.passoAtras?._passo = null;
    _senha.dispose();
    _repetida.dispose();
    super.dispose();
  }

  bool _umPassoAtras() {
    if (!_repetindo) return false;
    if (!ocupado) {
      setState(() {
        _primeiro = '';
        _digitado = '';
        _erro = null;
      });
    }
    return true;
  }

  String get _titulo {
    final pin = _tipo == .pin;
    final novo = widget.novo ? (pin ? ' novo' : ' nova') : '';
    return 'Crie ${pin ? 'um PIN' : 'uma senha'}$novo${widget.paraEsteAparelho ? ' para este aparelho' : ''}';
  }

  Future<void> _entregar(String segredo) => umaVez(
    () async {
      await widget.aoEscolher(segredo, _tipo);
      // deu certo: quem recebeu tira esta tela (passo seguinte, rota fechada, fase nova)
      segurar();
    },
    aoFalhar: (erro) => setState(() {
      _erro = textoDaFalha(erro);
      _primeiro = '';
      _digitado = '';
    }),
  );

  void _digito(String digito) {
    if (ocupado || _digitado.length >= digitosDoPin) return;
    setState(() {
      _digitado += digito;
      _erro = null;
    });
    if (_digitado.length < digitosDoPin) return;
    final completo = _digitado;
    if (!_repetindo) {
      setState(() {
        if (widget.nucleo.segredoAceito(completo, .pin)) {
          _primeiro = completo;
        } else {
          _erro =
              'Esse PIN é fácil de adivinhar. Evite repetidos e sequências.';
        }
        _digitado = '';
      });
    } else if (completo == _primeiro) {
      _entregar(completo);
    } else {
      setState(() {
        _erro = 'Os dois não são iguais. Comece de novo.';
        _primeiro = '';
        _digitado = '';
      });
    }
  }

  void _apagar() {
    if (ocupado || _digitado.isEmpty) return;
    setState(() => _digitado = _digitado.substring(0, _digitado.length - 1));
  }

  void _conferirSenha() {
    final senha = _senha.text;
    if (senha != _repetida.text) {
      setState(() => _erro = 'As duas senhas não são iguais.');
    } else if (!widget.nucleo.segredoAceito(senha, .senha)) {
      setState(() => _erro = 'A senha precisa de pelo menos 8 caracteres.');
    } else {
      _entregar(senha);
    }
  }

  void _trocarTipo() {
    setState(() {
      _tipo = _tipo == .pin ? .senha : .pin;
      _primeiro = '';
      _digitado = '';
      _erro = null;
      _senha.clear();
      _repetida.clear();
    });
  }

  @override
  Widget build(BuildContext context) {
    // o Voltar no meio da troca tirava daqui a resposta: trocou sem dizer nada, ou falhou sem dizer
    return PopScope(
      canPop: !ocupado && !_repetindo,
      onPopInvokedWithResult: (saiu, _) {
        // com quem hospeda cuidando do Voltar, e' ele que chama
        if (!saiu && widget.passoAtras == null) _umPassoAtras();
      },
      child: _conteudo(context),
    );
  }

  Widget _conteudo(BuildContext context) {
    final tema = Theme.of(context);
    final pin = _tipo == .pin;
    final deitada = pin && telaDeitada(context);
    final pedido = <Widget>[
      Text(
        pin && _repetindo ? 'Repita o PIN' : _titulo,
        style: tema.textTheme.headlineSmall,
        textAlign: .center,
      ),
      const SizedBox(height: 8),
      Text(
        pin
            ? '$digitosDoPin dígitos que só você sabe. Ele abre o aplicativo neste aparelho.'
            : 'Pelo menos 8 caracteres. Ela abre o aplicativo neste aparelho.',
        style: tema.textTheme.bodyMedium?.copyWith(
          color: tema.colorScheme.onSurfaceVariant,
        ),
        textAlign: .center,
      ),
      const SizedBox(height: 24),
    ];
    final trocar = <Widget>[
      const SizedBox(height: 8),
      TextButton(
        onPressed: ocupado ? null : _trocarTipo,
        child: Text(pin ? 'Prefiro uma senha' : 'Prefiro um PIN'),
      ),
    ];
    final pontos = PontosDoPin(
      digitados: _digitado.length,
      total: digitosDoPin,
    );
    final aviso = _Aviso(erro: _erro, ocupado: ocupado);
    final teclado = TecladoNumerico(
      aoDigitar: _digito,
      aoApagar: _apagar,
      ligado: !ocupado,
      alturaDaTecla: deitada ? teclaDeitada : 54,
    );
    return Coluna(
      rolavel: true,
      largura: deitada ? 760 : 420,
      child: Padding(
        padding: const .fromLTRB(24, 8, 24, 16),
        child: deitada
            ? Row(
                children: [
                  Expanded(
                    child: Column(
                      mainAxisAlignment: .center,
                      children: [...pedido, pontos, aviso, ...trocar],
                    ),
                  ),
                  const SizedBox(width: 24),
                  Expanded(child: teclado),
                ],
              )
            : Column(
                children: [
                  ...pedido,
                  if (pin) ...[
                    pontos,
                    aviso,
                    const Spacer(),
                    teclado,
                  ] else ...[
                    TextField(
                      key: const Key('senha'),
                      controller: _senha,
                      obscureText: !_aMostra,
                      enabled: !ocupado,
                      autofocus: true,
                      autocorrect: false,
                      enableSuggestions: false,
                      textInputAction: .next,
                      decoration: InputDecoration(
                        labelText: 'Senha',
                        suffixIcon: IconButton(
                          tooltip: _aMostra ? 'Esconder' : 'Mostrar',
                          icon: Icon(
                            _aMostra
                                ? Icons.visibility_off_outlined
                                : Icons.visibility_outlined,
                          ),
                          onPressed: () => setState(() => _aMostra = !_aMostra),
                        ),
                      ),
                      onChanged: (_) => setState(() => _erro = null),
                    ),
                    const SizedBox(height: 12),
                    TextField(
                      key: const Key('senha_repetida'),
                      controller: _repetida,
                      obscureText: !_aMostra,
                      enabled: !ocupado,
                      autocorrect: false,
                      enableSuggestions: false,
                      decoration: const InputDecoration(
                        labelText: 'Repita a senha',
                      ),
                      onChanged: (_) => setState(() => _erro = null),
                      onSubmitted: (_) => _conferirSenha(),
                    ),
                    aviso,
                    const Spacer(),
                    SizedBox(
                      width: double.infinity,
                      child: FilledButton(
                        onPressed: ocupado || _senha.text.isEmpty
                            ? null
                            : _conferirSenha,
                        child: const Text('Continuar'),
                      ),
                    ),
                  ],
                  ...trocar,
                ],
              ),
      ),
    );
  }
}

/// A linha de baixo do segredo: o erro, a espera ou nada, sempre com a mesma altura para a tela nao pular.
class _Aviso extends StatelessWidget {
  const _Aviso({required this.erro, required this.ocupado});

  final String? erro;
  final bool ocupado;

  @override
  Widget build(BuildContext context) {
    final tema = Theme.of(context);
    return SizedBox(
      height: 64,
      child: Center(
        child: ocupado
            ? const SizedBox(
                width: 24,
                height: 24,
                child: CircularProgressIndicator(strokeWidth: 3),
              )
            : Text(
                erro ?? '',
                key: const Key('aviso_do_segredo'),
                textAlign: .center,
                style: tema.textTheme.bodyMedium?.copyWith(
                  color: tema.colorScheme.error,
                ),
              ),
      ),
    );
  }
}

/// Pede o segredo atual num campo so'. Serve a troca de segredo, a frase nova e a
/// senha do backup.
class PedirSegredo extends StatefulWidget {
  const PedirSegredo({
    super.key,
    required this.tipo,
    required this.explicacao,
    required this.aoConfirmar,
  });

  final TipoDeSegredo tipo;
  final String explicacao;

  /// Recebe o segredo digitado; a falha que ela lancar aparece embaixo do campo.
  final Future<void> Function(String segredo) aoConfirmar;

  @override
  State<PedirSegredo> createState() => _EstadoDePedirSegredo();
}

class _EstadoDePedirSegredo extends State<PedirSegredo> with UmaDeCadaVez {
  final _campo = TextEditingController();
  String? _erro;

  @override
  void dispose() {
    _campo.clear();
    _campo.dispose();
    super.dispose();
  }

  Future<void> _confirmar() async {
    if (_campo.text.isEmpty) return;
    await umaVez(
      () async {
        setState(() => _erro = null);
        await widget.aoConfirmar(_campo.text);
      },
      aoFalhar: (erro) => setState(() {
        _erro = textoDaFalha(erro);
        _campo.clear();
      }),
    );
  }

  @override
  Widget build(BuildContext context) {
    return PopScope(canPop: !ocupado, child: _conteudo(context));
  }

  Widget _conteudo(BuildContext context) {
    final tema = Theme.of(context);
    final pin = widget.tipo == .pin;
    return Coluna(
      largura: 420,
      child: ListView(
        padding: const .fromLTRB(24, 8, 24, 24),
        children: [
          Text(
            pin ? 'Digite o PIN atual' : 'Digite a senha atual',
            style: tema.textTheme.headlineSmall,
          ),
          const SizedBox(height: 8),
          Text(
            widget.explicacao,
            style: tema.textTheme.bodyMedium?.copyWith(
              color: tema.colorScheme.onSurfaceVariant,
            ),
          ),
          const SizedBox(height: 20),
          TextField(
            key: const Key('segredo_atual'),
            controller: _campo,
            obscureText: true,
            autofocus: true,
            enabled: !ocupado,
            autocorrect: false,
            enableSuggestions: false,
            keyboardType: pin ? TextInputType.number : TextInputType.text,
            decoration: InputDecoration(
              labelText: pin ? 'PIN atual' : 'Senha atual',
              errorText: _erro,
              errorMaxLines: 3,
            ),
            onChanged: (_) => setState(() => _erro = null),
            onSubmitted: (_) => _confirmar(),
          ),
          const SizedBox(height: 20),
          FilledButton(
            key: const Key('confirmar_segredo'),
            onPressed: ocupado ? null : _confirmar,
            child: ocupado
                ? const SizedBox(
                    width: 20,
                    height: 20,
                    child: CircularProgressIndicator(strokeWidth: 3),
                  )
                : const Text('Continuar'),
          ),
        ],
      ),
    );
  }
}
