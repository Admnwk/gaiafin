// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

import 'package:material_ui/material_ui.dart';

import '../falhas.dart';
import '../nucleo.dart';
import '../pecas.dart';
import '../sessao.dart';
import '../textos.dart';
import '../uma_vez.dart';
import 'avisos.dart';
import 'backup.dart';
import 'categorias.dart';
import 'falhas.dart';
import 'frase.dart';
import 'regras.dart';
import 'segredo.dart';
import 'tela_autoteste.dart';

/// Os ajustes: aparencia, privacidade, seguranca, dados de exemplo e diagnostico.
class TelaAjustes extends StatelessWidget {
  const TelaAjustes({super.key, required this.sessao});

  final Sessao sessao;

  /// As acoes em curso desta tela (que nao guarda estado), por nome: o segundo toque nao repete a primeira. Entrar
  /// nos dados de exemplo e sair deles mudam a fase: a mesma chave, uma de cada vez.
  static final _acoes = Trava();

  Future<void> _tentar(
    BuildContext context,
    String chave,
    Future<void> Function() acao,
  ) async {
    try {
      await _acoes.umaVez(chave, acao);
    } on Object catch (erro, pilha) {
      relatarSeNaoFalha(erro, pilha);
      if (context.mounted) mostrarFalha(context, erro);
    }
  }

  @override
  Widget build(BuildContext context) {
    final tema = Theme.of(context);
    final preferencias = sessao.preferencias;
    final exemplo = sessao.demonstracao;
    final segredo = oSegredo(sessao.guarda?.tipo ?? .pin);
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
          titulo('Organizar'),
          ListTile(
            key: const Key('abrir_categorias'),
            contentPadding: const .symmetric(horizontal: 20),
            leading: const Icon(Icons.label_outline),
            title: const Text('Categorias'),
            subtitle: const Text('Para onde o dinheiro vai e de onde vem.'),
            onTap: () => _abrir(
              context,
              Scaffold(
                appBar: AppBar(),
                // a rota nao e' reconstruida pela casca: escuta a sessao para ver a categoria nova
                body: SafeArea(
                  child: ListenableBuilder(
                    listenable: sessao,
                    builder: (_, _) => TelaCategorias(sessao: sessao),
                  ),
                ),
              ),
            ),
          ),
          ListTile(
            key: const Key('abrir_regras'),
            contentPadding: const .symmetric(horizontal: 20),
            leading: const Icon(Icons.rule),
            title: const Text('Regras de categoria'),
            subtitle: const Text(
              'A categoria que o extrato importado já traz.',
            ),
            onTap: () => _abrir(context, TelaRegras(sessao: sessao)),
          ),
          // so' no Android, e so' nos dados de quem usa: a fila do aparelho e' dos avisos de verdade
          if (!exemplo && sessao.avisos.existe)
            ListTile(
              key: const Key('abrir_avisos'),
              contentPadding: const .symmetric(horizontal: 20),
              leading: const Icon(Icons.notifications_outlined),
              title: const Text('Ler notificações do banco'),
              subtitle: const Text(
                'Compras e Pix do aplicativo do banco viram sugestões na caixa.',
              ),
              onTap: () => _abrir(context, TelaDosAvisos(sessao: sessao)),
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
          if (sessao.janela.existe)
            SwitchListTile(
              key: const Key('proteger_da_captura'),
              contentPadding: const .symmetric(horizontal: 20),
              title: const Text('Proteger da captura de tela'),
              subtitle: ValueListenableBuilder(
                valueListenable: sessao.janela.semProtecao,
                builder: (_, recusou, _) => Text(
                  recusou
                      ? 'O Windows não deixou: a janela aparece na foto da tela.'
                      : 'Foto da tela, gravação e acesso remoto veem a janela preta.',
                ),
              ),
              value: preferencias.protegerDaCaptura,
              onChanged: preferencias.escolherProtecao,
            ),
          if (!exemplo) ...[
            titulo('Backup'),
            ListTile(
              key: const Key('abrir_backup'),
              contentPadding: const .symmetric(horizontal: 20),
              leading: const Icon(Icons.backup_outlined),
              title: const Text('Backup dos dados'),
              subtitle: Text(situacaoDoBackup(sessao)),
              onTap: () => abrirTelaDoBackup(context, sessao),
            ),
            titulo('Segurança'),
            if (sessao.biometriaDisponivel)
              SwitchListTile(
                key: const Key('biometria'),
                contentPadding: const .symmetric(horizontal: 20),
                title: const Text('Abrir com a biometria'),
                subtitle: Text('${comMaiuscula(segredo)} continua valendo.'),
                value: preferencias.biometria,
                onChanged: (ligar) => _tentar(
                  context,
                  'biometria',
                  ligar ? sessao.ligarBiometria : sessao.desligarBiometria,
                ),
              ),
            ListTile(
              key: const Key('trocar_segredo'),
              contentPadding: const .symmetric(horizontal: 20),
              leading: const Icon(Icons.password),
              title: Text('Trocar $segredo'),
              onTap: () => _abrir(context, _TrocarSegredo(sessao: sessao)),
            ),
            ListTile(
              key: const Key('nova_frase'),
              contentPadding: const .symmetric(horizontal: 20),
              leading: const Icon(Icons.key_outlined),
              title: const Text('Gerar uma frase de recuperação nova'),
              subtitle: const Text(
                'Depois de anotada e conferida, a antiga deixa de valer.',
              ),
              onTap: () => _abrir(context, TelaNovaFrase(sessao: sessao)),
            ),
            ListTile(
              key: const Key('bloquear'),
              contentPadding: const .symmetric(horizontal: 20),
              leading: const Icon(Icons.lock_outline),
              title: const Text('Bloquear agora'),
              onTap: () => _tentar(context, 'fase', sessao.bloquear),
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
              onTap: () => _tentar(context, 'fase', sessao.bloquear),
            )
          else
            ListTile(
              key: const Key('ver_exemplo'),
              contentPadding: const .symmetric(horizontal: 20),
              leading: const Icon(Icons.science_outlined),
              title: const Text('Ver com dados de exemplo'),
              subtitle: Text(
                'Fecha os seus dados e abre uma casa inventada. Para voltar, $segredo.',
              ),
              onTap: () =>
                  _tentar(context, 'fase', sessao.entrarNaDemonstracao),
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
          ListTile(
            key: const Key('abrir_falhas'),
            contentPadding: const .symmetric(horizontal: 20),
            leading: const Icon(Icons.bug_report_outlined),
            title: const Text('Registro de falhas'),
            subtitle: const Text(
              'O que deu errado neste aparelho. Nada é enviado.',
            ),
            onTap: () =>
                _abrir(context, TelaDeFalhas(registro: registroDeFalhas)),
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
      // uma vez: EscolherSegredo._entregar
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
        SnackBar(
          content: Text(tipo == .pin ? 'PIN trocado.' : 'Senha trocada.'),
        ),
      );
  }

  @override
  Widget build(BuildContext context) {
    final tipo = _sessao.guarda?.tipo ?? TipoDeSegredo.pin;
    return Scaffold(
      appBar: AppBar(title: Text('Trocar ${oSegredo(tipo)}')),
      body: SafeArea(
        child: _atual == null
            ? PedirSegredo(
                tipo: tipo,
                explicacao: 'Antes de trocar, confirme que é você.',
                aoConfirmar: (segredo) async =>
                    setState(() => _atual = segredo),
              )
            : EscolherSegredo(
                nucleo: _sessao.nucleo,
                novo: true,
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
  /// O segredo que abriu esta tela: a troca, depois da anotacao conferida, pede ele de novo ao nucleo.
  String _segredo = '';
  String? _frase;
  bool _conferindo = false;

  Sessao get _sessao => widget.sessao;

  @override
  void dispose() {
    _sessao.anotandoFrase = false;
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final frase = _frase;
    return PopScope(
      canPop: frase == null,
      onPopInvokedWithResult: (saiu, _) async {
        // com o sorteio ou a troca em curso quem segura o Voltar e' o `PedirSegredo` ou a `ConferirFrase`
        if (saiu || _trocando || _frase == null) return;
        final sair = await querSairSemAnotar(
          context,
          'A frase antiga continua valendo. Esta, que ainda não foi conferida, se perde.',
        );
        if (sair && context.mounted) Navigator.pop(context);
      },
      child: _tela(context, frase),
    );
  }

  bool _trocando = false;

  Future<void> _trocar(String frase) async {
    _trocando = true;
    try {
      // uma vez: ConferirFrase._conferir
      await _sessao.trocarFrase(_segredo, frase);
    } finally {
      _trocando = false;
    }
    if (!mounted) return;
    final avisos = ScaffoldMessenger.of(context);
    Navigator.pop(context);
    avisos
      ..hideCurrentSnackBar()
      ..showSnackBar(
        const SnackBar(
          content: Text('Frase nova valendo. A antiga não abre mais.'),
        ),
      );
  }

  Widget _tela(BuildContext context, String? frase) {
    return Scaffold(
      appBar: AppBar(title: const Text('Frase de recuperação nova')),
      body: SafeArea(
        child: frase == null
            ? PedirSegredo(
                tipo: _sessao.guarda?.tipo ?? .pin,
                explicacao:
                    'Tenha papel e caneta por perto. A frase nova só passa a valer depois de anotada e conferida; '
                    'até lá, a antiga continua. Os backups já feitos abrem só com a frase da época deles (ou com a '
                    'senha do backup); com a pasta do backup escolhida, um backup que abre com a frase nova é gravado '
                    'na hora.',
                aoConfirmar: (segredo) async {
                  // uma vez: PedirSegredo._confirmar
                  final nova = await _sessao.sortearFrase(segredo);
                  if (!mounted) return;
                  _sessao.anotandoFrase = true;
                  setState(() {
                    _segredo = segredo;
                    _frase = nova;
                  });
                },
              )
            : _conferindo
            ? ConferirFrase(
                frase: frase,
                aoConferir: () => _trocar(frase),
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
