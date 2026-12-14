// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

import 'package:material_ui/material_ui.dart';

import '../nucleo.dart';
import '../pecas.dart';
import '../sessao.dart';
import '../tema.dart';
import '../textos.dart';
import 'frase.dart';
import 'segredo.dart';
import 'tela_autoteste.dart';

/// Os ajustes: aparencia, privacidade, seguranca, dados de exemplo e diagnostico.
class TelaAjustes extends StatelessWidget {
  const TelaAjustes({super.key, required this.sessao});

  final Sessao sessao;

  Future<void> _tentar(
    BuildContext context,
    Future<void> Function() acao,
  ) async {
    try {
      await acao();
    } on Object catch (erro) {
      if (context.mounted) mostrarFalha(context, erro);
    }
  }

  @override
  Widget build(BuildContext context) {
    final tema = Theme.of(context);
    final preferencias = sessao.preferencias;
    final exemplo = sessao.demonstracao;
    final segredo = nomeDoSegredo(sessao.guarda?.tipo ?? .pin);
    Widget titulo(String texto) => Padding(
      padding: const .fromLTRB(20, 24, 20, 8),
      child: Text(
        texto,
        style: tema.textTheme.labelLarge?.copyWith(
          color: tema.colorScheme.primary,
        ),
      ),
    );
    return Coluna(
      largura: 720,
      child: ListView(
        padding: const .only(top: 8, bottom: 32),
        children: [
          Padding(
            padding: const .fromLTRB(20, 8, 20, 0),
            child: Text('Ajustes', style: tema.textTheme.headlineSmall),
          ),
          titulo('Aparência'),
          Padding(
            padding: const .symmetric(horizontal: 20),
            child: SegmentedButton<ThemeMode>(
              showSelectedIcon: false,
              segments: const [
                ButtonSegment(value: .system, label: Text('Do aparelho')),
                ButtonSegment(value: .light, label: Text('Claro')),
                ButtonSegment(value: .dark, label: Text('Escuro')),
              ],
              selected: {preferencias.modo},
              onSelectionChanged: (e) => preferencias.escolherModo(e.first),
            ),
          ),
          const SizedBox(height: 12),
          Padding(
            padding: const .symmetric(horizontal: 20),
            child: Row(
              children: [
                for (final identidade in Identidade.values)
                  Expanded(
                    child: Padding(
                      padding: .only(
                        right: identidade == Identidade.values.last ? 0 : 12,
                      ),
                      child: _Amostra(
                        identidade: identidade,
                        escolhida: preferencias.identidade == identidade,
                        aoEscolher: () =>
                            preferencias.escolherIdentidade(identidade),
                      ),
                    ),
                  ),
              ],
            ),
          ),
          titulo('Privacidade'),
          SwitchListTile(
            key: const Key('ocultar_valores'),
            contentPadding: const .symmetric(horizontal: 20),
            title: const Text('Esconder os valores'),
            subtitle: const Text('Mostra bolinhas no lugar do dinheiro.'),
            value: preferencias.ocultarValores,
            onChanged: preferencias.ocultar,
          ),
          if (!exemplo) ...[
            titulo('Segurança'),
            if (sessao.biometriaDisponivel)
              SwitchListTile(
                key: const Key('biometria'),
                contentPadding: const .symmetric(horizontal: 20),
                title: const Text('Abrir com a biometria'),
                subtitle: Text('O $segredo continua valendo.'),
                value: preferencias.biometria,
                onChanged: (ligar) => _tentar(
                  context,
                  ligar ? sessao.ligarBiometria : sessao.desligarBiometria,
                ),
              ),
            ListTile(
              key: const Key('trocar_segredo'),
              contentPadding: const .symmetric(horizontal: 20),
              leading: const Icon(Icons.password),
              title: Text('Trocar o $segredo'),
              onTap: () => _abrir(context, _TrocarSegredo(sessao: sessao)),
            ),
            ListTile(
              key: const Key('nova_frase'),
              contentPadding: const .symmetric(horizontal: 20),
              leading: const Icon(Icons.key_outlined),
              title: const Text('Gerar uma frase de recuperação nova'),
              subtitle: const Text('A frase antiga deixa de valer.'),
              onTap: () => _abrir(context, TelaNovaFrase(sessao: sessao)),
            ),
            ListTile(
              key: const Key('bloquear'),
              contentPadding: const .symmetric(horizontal: 20),
              leading: const Icon(Icons.lock_outline),
              title: const Text('Bloquear agora'),
              onTap: () => _tentar(context, sessao.bloquear),
            ),
          ],
          titulo('Dados de exemplo'),
          if (exemplo)
            ListTile(
              key: const Key('sair_do_exemplo'),
              contentPadding: const .symmetric(horizontal: 20),
              leading: const Icon(Icons.logout),
              title: const Text('Sair dos dados de exemplo'),
              subtitle: const Text('O que foi feito aqui é apagado.'),
              onTap: () => _tentar(context, sessao.bloquear),
            )
          else
            ListTile(
              key: const Key('ver_exemplo'),
              contentPadding: const .symmetric(horizontal: 20),
              leading: const Icon(Icons.science_outlined),
              title: const Text('Ver com dados de exemplo'),
              subtitle: Text(
                'Fecha os seus dados e abre uma casa inventada. Para voltar, o $segredo.',
              ),
              onTap: () => _tentar(context, sessao.entrarNaDemonstracao),
            ),
          titulo('Sobre'),
          ListTile(
            key: const Key('diagnostico'),
            contentPadding: const .symmetric(horizontal: 20),
            leading: const Icon(Icons.health_and_safety_outlined),
            title: const Text('Diagnóstico'),
            subtitle: const Text(
              'Confere, neste aparelho, se o banco está mesmo cifrado.',
            ),
            onTap: () => _abrir(
              context,
              TelaAutoteste(executar: sessao.nucleo.autoteste),
            ),
          ),
          const ListTile(
            contentPadding: .symmetric(horizontal: 20),
            leading: Icon(Icons.balance_outlined),
            title: Text('Software livre'),
            subtitle: Text(
              'Licença MPL 2.0. Sem anúncio, sem cadastro, sem coleta de dados.',
            ),
          ),
        ],
      ),
    );
  }

  Future<void> _abrir(BuildContext context, Widget tela) {
    return Navigator.of(context)
        .push<void>(MaterialPageRoute(builder: (_) => tela));
  }
}

/// Uma amostra da identidade, com as cores dela no brilho em uso.
class _Amostra extends StatelessWidget {
  const _Amostra({
    required this.identidade,
    required this.escolhida,
    required this.aoEscolher,
  });

  final Identidade identidade;
  final bool escolhida;
  final VoidCallback aoEscolher;

  @override
  Widget build(BuildContext context) {
    final tema = Theme.of(context);
    final p = paletaDe(identidade, tema.brightness);
    final raio = identidade == .folha ? 20.0 : 10.0;
    return Semantics(
      button: true,
      selected: escolhida,
      label: 'Identidade ${identidade.nome}',
      child: InkWell(
        key: Key('identidade_${identidade.name}'),
        borderRadius: .circular(raio),
        onTap: aoEscolher,
        child: Container(
          padding: const .all(14),
          decoration: BoxDecoration(
            color: p.fundo,
            borderRadius: .circular(raio),
            border: Border.all(
              color: escolhida ? tema.colorScheme.primary : p.contornoSuave,
              width: escolhida ? 3 : 1,
            ),
          ),
          child: Column(
            crossAxisAlignment: .start,
            children: [
              Row(
                children: [
                  for (final cor in [p.primaria, p.destaque, p.recipiente])
                    Container(
                      width: 22,
                      height: 22,
                      margin: const .only(right: 6),
                      decoration: BoxDecoration(
                        color: cor,
                        borderRadius: .circular(raio / 3),
                      ),
                    ),
                ],
              ),
              const SizedBox(height: 12),
              Text(
                identidade.nome,
                style: tema.textTheme.titleMedium?.copyWith(color: p.texto),
              ),
              Text(
                identidade == .folha ? 'Verde e papel' : 'Anil e coral',
                style: tema.textTheme.bodySmall?.copyWith(color: p.textoSuave),
              ),
            ],
          ),
        ),
      ),
    );
  }
}

/// Pede o segredo atual num campo so'. Serve a troca de segredo e a frase nova.
class _PedirSegredo extends StatefulWidget {
  const _PedirSegredo({
    required this.tipo,
    required this.explicacao,
    required this.aoConfirmar,
  });

  final TipoDeSegredo tipo;
  final String explicacao;

  /// Recebe o segredo digitado; a falha que ela lancar aparece embaixo do campo.
  final Future<void> Function(String segredo) aoConfirmar;

  @override
  State<_PedirSegredo> createState() => _EstadoDePedirSegredo();
}

class _EstadoDePedirSegredo extends State<_PedirSegredo> {
  final _campo = TextEditingController();
  bool _ocupado = false;
  String? _erro;

  @override
  void dispose() {
    _campo.clear();
    _campo.dispose();
    super.dispose();
  }

  Future<void> _confirmar() async {
    if (_ocupado || _campo.text.isEmpty) return;
    setState(() {
      _ocupado = true;
      _erro = null;
    });
    try {
      await widget.aoConfirmar(_campo.text);
    } on Object catch (erro) {
      if (!mounted) return;
      setState(() {
        _erro = textoDaFalha(erro);
        _campo.clear();
      });
    } finally {
      if (mounted) setState(() => _ocupado = false);
    }
  }

  @override
  Widget build(BuildContext context) {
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
            enabled: !_ocupado,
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
            onPressed: _ocupado ? null : _confirmar,
            child: _ocupado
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

/// Trocar o PIN ou a senha: o atual, depois o novo duas vezes.
class _TrocarSegredo extends StatefulWidget {
  const _TrocarSegredo({required this.sessao});

  final Sessao sessao;

  @override
  State<_TrocarSegredo> createState() => _EstadoDeTrocarSegredo();
}

class _EstadoDeTrocarSegredo extends State<_TrocarSegredo> {
  String? _atual;

  Sessao get _sessao => widget.sessao;

  Future<void> _trocar(String novo, TipoDeSegredo tipo) async {
    try {
      await _sessao.trocarSegredo(_atual!, novo, tipo);
    } on Falha catch (falha) {
      // o atual estava errado: volta para ele, com o aviso do nucleo
      if (falha.codigo == 'guarda.segredo_errado' ||
          falha.codigo == 'guarda.aguarde') {
        if (mounted) {
          setState(() => _atual = null);
          mostrarFalha(context, falha);
        }
        return;
      }
      rethrow;
    }
    if (!mounted) return;
    final avisos = ScaffoldMessenger.of(context);
    Navigator.pop(context);
    avisos
      ..hideCurrentSnackBar()
      ..showSnackBar(
        SnackBar(content: Text('${nomeDoSegredo(tipo)} trocado.')),
      );
  }

  @override
  Widget build(BuildContext context) {
    final tipo = _sessao.guarda?.tipo ?? TipoDeSegredo.pin;
    return Scaffold(
      appBar: AppBar(title: Text('Trocar o ${nomeDoSegredo(tipo)}')),
      body: SafeArea(
        child: _atual == null
            ? _PedirSegredo(
                tipo: tipo,
                explicacao: 'Antes de trocar, confirme que é você.',
                aoConfirmar: (segredo) async =>
                    setState(() => _atual = segredo),
              )
            : EscolherSegredo(
                nucleo: _sessao.nucleo,
                titulo: 'Crie um PIN novo',
                aoEscolher: _trocar,
              ),
      ),
    );
  }
}

/// Gerar uma frase de recuperacao nova: o segredo, a frase na tela e a conferencia.
class TelaNovaFrase extends StatefulWidget {
  const TelaNovaFrase({super.key, required this.sessao});

  final Sessao sessao;

  @override
  State<TelaNovaFrase> createState() => _EstadoDeNovaFrase();
}

class _EstadoDeNovaFrase extends State<TelaNovaFrase> {
  String? _frase;
  bool _conferindo = false;

  @override
  Widget build(BuildContext context) {
    final sessao = widget.sessao;
    final frase = _frase;
    return Scaffold(
      appBar: AppBar(title: const Text('Frase de recuperação nova')),
      body: SafeArea(
        child: frase == null
            ? _PedirSegredo(
                tipo: sessao.guarda?.tipo ?? .pin,
                explicacao: 'A frase nova substitui a antiga na hora: tenha papel e caneta por perto.',
                aoConfirmar: (segredo) async {
                  final nova = await sessao.novaFrase(segredo);
                  if (mounted) setState(() => _frase = nova);
                },
              )
            : _conferindo
            ? ConferirFrase(
                frase: frase,
                aoConferir: () async {
                  await sessao.preferencias.marcarFrase(conferida: true);
                  if (context.mounted) Navigator.pop(context);
                },
                aoVerDeNovo: () => setState(() => _conferindo = false),
              )
            : MostrarFrase(
                frase: frase,
                aoAnotar: () => setState(() => _conferindo = true),
              ),
      ),
    );
  }
}
