// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

import 'dart:io';
import 'dart:async';
import 'dart:typed_data';

import 'package:material_ui/material_ui.dart';

import '../backup.dart' show backupsGuardados;
import '../formatos.dart';
import '../nucleo.dart';
import '../pecas.dart';
import '../sessao.dart';
import '../textos.dart';
import '../uma_vez.dart';
import 'frase.dart';
import 'segredo.dart';

/// A situacao do backup numa linha: a falha do ultimo, quando foi o ultimo ou que ainda nao ha'.
String situacaoDoBackup(Sessao sessao) {
  final preferencias = sessao.preferencias;
  final falha = preferencias.falhaDoBackup;
  if (falha != null) return 'O último backup falhou: ${textoDoErro(falha)}';
  final ultimo = sessao.ultimoBackupDeTodosMs;
  // depois de restaurar por cima, os backups de antes sao dos dados que sairam
  if (ultimo == null) return 'Nenhum backup destes dados neste aparelho.';
  final quando = dataEHora(DateTime.fromMillisecondsSinceEpoch(ultimo));
  return ultimo == preferencias.ultimoBackupMs
      ? 'Último backup: $quando.'
      : 'Último backup: $quando, salvo em outro lugar.';
}

Future<void> abrirTelaDoBackup(BuildContext context, Sessao sessao) =>
    Navigator.of(context).push<void>(
      MaterialPageRoute(builder: (_) => TelaDoBackup(sessao: sessao)),
    );

/// O backup: a pasta do automatico, fazer agora, salvar em outro lugar, a senha do backup e restaurar.
class TelaDoBackup extends StatefulWidget {
  const TelaDoBackup({super.key, required this.sessao});

  final Sessao sessao;

  @override
  State<TelaDoBackup> createState() => _EstadoDaTelaDoBackup();
}

class _EstadoDaTelaDoBackup extends State<TelaDoBackup>
    with UmaDeCadaVez, SemVoltar {
  bool? _temSenha;
  bool? _pastaValida;

  Sessao get _sessao => widget.sessao;

  @override
  void initState() {
    super.initState();
    _ler();
  }

  /// Le se ha' senha do backup e se a pasta ainda serve. A falha da leitura deixa a linha sem a informacao.
  Future<void> _ler() async {
    bool? temSenha;
    bool? pastaValida;
    try {
      temSenha = await _sessao.temSenhaDoBackup();
      pastaValida = await _sessao.pastaDoBackupValida();
    } on Object catch (erro, pilha) {
      // CALADO-OK: a linha da senha diz "nao foi possivel ler"; a pasta mostra o que as preferencias guardam
      relatarSeNaoFalha(erro, pilha);
    }
    if (!mounted) return;
    setState(() {
      _temSenha = temSenha;
      _pastaValida = pastaValida;
    });
  }

  void _avisar(String texto) {
    ScaffoldMessenger.of(context)
      ..hideCurrentSnackBar()
      ..showSnackBar(SnackBar(content: Text(texto)));
  }

  Future<void> _escolherPasta() => umaVez(() async {
    final escolhida = await _sessao.escolherPastaDoBackup();
    await _ler();
    if (escolhida && mounted) {
      _avisar('Pasta escolhida. O primeiro backup já está nela.');
    }
  }, aoFalhar: _falhou);

  Future<void> _fazerAgora() => umaVez(() async {
    await _sessao.fazerBackup();
    if (mounted) _avisar('Backup gravado e conferido.');
  }, aoFalhar: _falhou);

  Future<void> _exportar() => umaVez(() async {
    // uma vez: aqui. Quem saisse com a gravacao no meio nao veria a falha dela
    if (await semVoltar(_sessao.exportarBackup) && mounted) {
      _avisar('Backup salvo.');
    }
  });

  Future<void> _pararAutomatico() => umaVez(() async {
    await _sessao.esquecerPastaDoBackup();
    await _ler();
  });

  /// A falha do backup ja' ficou nas preferencias (e aparece na linha da situacao); a pasta pode ter caido.
  void _falhou(Object erro) {
    mostrarFalha(context, erro);
    _ler();
  }

  Future<void> _abrir(Widget tela) async {
    await Navigator.of(context)
        .push<void>(MaterialPageRoute(builder: (_) => tela));
    if (mounted) await _ler();
  }

  @override
  Widget build(BuildContext context) {
    return PopScope(
      canPop: !preso,
      child: Scaffold(
        appBar: AppBar(title: const Text('Backup')),
        body: SafeArea(
          child: ListenableBuilder(
            listenable: _sessao.preferencias,
            builder: (context, _) => _lista(context),
          ),
        ),
      ),
    );
  }

  Widget _lista(BuildContext context) {
    final tema = Theme.of(context);
    final preferencias = _sessao.preferencias;
    final pasta = preferencias.pastaDoBackup;
    final falhou = preferencias.falhaDoBackup != null;
    const margem = EdgeInsets.symmetric(horizontal: 20);
    final textoDaPasta = switch ((pasta, _pastaValida)) {
      (null, _) =>
        'Nenhuma. Escolha uma pasta (pode ser uma pasta que a sua nuvem sincroniza): o backup é gravado nela uma '
            'vez por dia, e ficam os $backupsGuardados últimos deste aparelho.',
      (_, false) =>
        'A pasta sumiu ou não aceita mais gravar. Toque para escolher de novo.',
      // no Android a pasta e' um endereco do seletor do sistema, que nao diz nada a quem usa
      (final p?, _) when !Platform.isAndroid =>
        '$p\nUma vez por dia; ficam os $backupsGuardados últimos deste aparelho.',
      _ =>
        'Escolhida. Uma vez por dia; ficam os $backupsGuardados últimos deste aparelho.',
    };
    return Coluna(
      largura: 720,
      child: ListView(
        padding: const .only(top: 8, bottom: 32),
        children: [
          Padding(
            padding: const .fromLTRB(20, 8, 20, 8),
            child: Text(
              'O backup sai cifrado: só a sua frase de recuperação (ou a senha do backup) abre. O PIN do dia a dia '
              'não abre o backup.',
              style: tema.textTheme.bodyMedium?.copyWith(
                color: tema.colorScheme.onSurfaceVariant,
              ),
            ),
          ),
          ListTile(
            key: const Key('situacao_do_backup'),
            contentPadding: margem,
            leading: Icon(
              falhou ? Icons.error_outline : Icons.history,
              color: falhou ? tema.colorScheme.error : null,
            ),
            title: Text(
              situacaoDoBackup(_sessao),
              style: falhou ? TextStyle(color: tema.colorScheme.error) : null,
            ),
          ),
          ListTile(
            key: const Key('pasta_do_backup'),
            contentPadding: margem,
            leading: const Icon(Icons.folder_outlined),
            title: const Text('Pasta do backup automático'),
            subtitle: Text(textoDaPasta),
            enabled: !ocupado,
            onTap: _escolherPasta,
          ),
          ListTile(
            key: const Key('fazer_backup'),
            contentPadding: margem,
            leading: const Icon(Icons.backup_outlined),
            title: const Text('Fazer um backup agora'),
            subtitle: pasta == null
                ? const Text('Escolha antes a pasta.')
                : null,
            enabled: pasta != null && !ocupado,
            onTap: _fazerAgora,
          ),
          ListTile(
            key: const Key('exportar_backup'),
            contentPadding: margem,
            leading: const Icon(Icons.save_alt),
            title: const Text('Salvar um backup em outro lugar'),
            subtitle: const Text(
              'Para levar os dados a outro aparelho ou guardar à parte.',
            ),
            enabled: !ocupado,
            onTap: _exportar,
          ),
          ListTile(
            key: const Key('senha_do_backup'),
            contentPadding: margem,
            leading: const Icon(Icons.password),
            title: const Text('Senha do backup'),
            subtitle: Text(switch (_temSenha) {
              true => 'Definida: abre os backups sem a frase de recuperação.',
              false => 'Opcional: uma senha longa (12 caracteres ou mais) que abre o backup sem a frase.',
              null => 'Não foi possível ler agora.',
            }),
            enabled: !ocupado,
            onTap: () =>
                _abrir(TelaSenhaDoBackup(sessao: _sessao, temSenha: _temSenha)),
          ),
          ListTile(
            key: const Key('restaurar_backup'),
            contentPadding: margem,
            leading: const Icon(Icons.settings_backup_restore),
            title: const Text('Restaurar um backup'),
            subtitle: const Text(
              'Troca todos os dados deste aparelho pelos do backup.',
            ),
            enabled: !ocupado,
            onTap: () => _abrir(TelaRestaurar(sessao: _sessao, porCima: true)),
          ),
          if (pasta != null)
            ListTile(
              key: const Key('parar_automatico'),
              contentPadding: margem,
              leading: const Icon(Icons.folder_off_outlined),
              title: const Text('Parar o backup automático'),
              subtitle: const Text(
                'Os backups que já estão na pasta ficam lá.',
              ),
              enabled: !ocupado,
              onTap: _pararAutomatico,
            ),
        ],
      ),
    );
  }
}

/// Definir, trocar ou tirar a senha do backup: o PIN ou a senha atuais, depois a senha do backup duas vezes.
class TelaSenhaDoBackup extends StatefulWidget {
  const TelaSenhaDoBackup({
    super.key,
    required this.sessao,
    required this.temSenha,
  });

  final Sessao sessao;

  /// `null` quando nao deu para ler: o botao de tirar aparece (tirar sem senha nao faz mal).
  final bool? temSenha;

  @override
  State<TelaSenhaDoBackup> createState() => _EstadoDaSenhaDoBackup();
}

class _EstadoDaSenhaDoBackup extends State<TelaSenhaDoBackup>
    with UmaDeCadaVez, SemVoltar {
  String? _atual;
  final _senha = TextEditingController();
  final _repetida = TextEditingController();
  String? _erro;

  Sessao get _sessao => widget.sessao;

  @override
  void initState() {
    super.initState();
    NaoPerdeODigitado.vigiar(
      this,
      () => _senha.text.isNotEmpty || _repetida.text.isNotEmpty,
    );
  }

  @override
  void dispose() {
    NaoPerdeODigitado.largar(this);
    _senha.clear();
    _repetida.clear();
    _senha.dispose();
    _repetida.dispose();
    super.dispose();
  }

  Future<void> _definir(String? senha) => umaVez(() async {
    try {
      // espera na fila o backup que estiver no meio: quem saisse nao saberia se a senha valeu
      await semVoltar(
        // uma vez: aqui
        () => _sessao.definirSenhaDoBackup(_atual!, senha),
      );
    } on Falha catch (falha) {
      if (falha.codigo == 'guarda.segredo_errado' ||
          falha.codigo == 'guarda.aguarde') {
        // o atual estava errado: volta para ele, com o aviso do nucleo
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
    // ja' vale: nao ha' mais o que perder
    _senha.clear();
    _repetida.clear();
    sair();
    avisos
      ..hideCurrentSnackBar()
      ..showSnackBar(
        SnackBar(
          content: Text(
            senha == null
                ? 'Senha do backup tirada. Os próximos backups abrem só com a frase.'
                : 'Senha do backup definida. Vale para os próximos backups.',
          ),
        ),
      );
  }, aoFalhar: (erro) => setState(() => _erro = textoDaFalha(erro)));

  void _confirmar() {
    final senha = _senha.text;
    if (!_sessao.nucleo.senhaDoBackupAceita(senha)) {
      setState(() => _erro = 'Use 12 caracteres ou mais.');
      return;
    }
    if (senha != _repetida.text) {
      setState(() => _erro = 'As duas não são iguais.');
      return;
    }
    _definir(senha);
  }

  @override
  Widget build(BuildContext context) {
    return PopScope(canPop: !preso, child: _tela(context));
  }

  Widget _tela(BuildContext context) {
    final tipo = _sessao.guarda?.tipo ?? TipoDeSegredo.pin;
    return Scaffold(
      appBar: AppBar(title: const Text('Senha do backup')),
      body: SafeArea(
        child: _atual == null
            ? PedirSegredo(
                tipo: tipo,
                explicacao: 'Antes, confirme que é você.',
                aoConfirmar: (segredo) async =>
                    setState(() => _atual = segredo),
              )
            : _formulario(context),
      ),
    );
  }

  Widget _formulario(BuildContext context) {
    final tema = Theme.of(context);
    return Coluna(
      largura: 420,
      child: ListView(
        padding: const .fromLTRB(24, 8, 24, 24),
        children: [
          Text('Senha do backup', style: tema.textTheme.headlineSmall),
          const SizedBox(height: 8),
          Text(
            'Abre o backup sem a frase de recuperação, em qualquer aparelho. Não é o PIN: o arquivo sai daqui, e '
            'só uma senha longa resiste a quem tentar adivinhar. Os backups feitos antes continuam com a senha de '
            'antes.',
            style: tema.textTheme.bodyMedium?.copyWith(
              color: tema.colorScheme.onSurfaceVariant,
            ),
          ),
          const SizedBox(height: 20),
          TextField(
            key: const Key('senha_nova_do_backup'),
            controller: _senha,
            obscureText: true,
            autofocus: true,
            enabled: !ocupado,
            autocorrect: false,
            enableSuggestions: false,
            decoration: const InputDecoration(
              labelText: 'Senha do backup (12 ou mais)',
            ),
            onChanged: (_) => setState(() => _erro = null),
          ),
          const SizedBox(height: 12),
          TextField(
            key: const Key('senha_repetida_do_backup'),
            controller: _repetida,
            obscureText: true,
            enabled: !ocupado,
            autocorrect: false,
            enableSuggestions: false,
            decoration: InputDecoration(
              labelText: 'Repita a senha',
              errorText: _erro,
              errorMaxLines: 3,
            ),
            onChanged: (_) => setState(() => _erro = null),
            onSubmitted: (_) => _confirmar(),
          ),
          const SizedBox(height: 20),
          FilledButton(
            key: const Key('definir_senha_do_backup'),
            onPressed: ocupado ? null : _confirmar,
            child: const Text('Definir'),
          ),
          if (widget.temSenha ?? true) ...[
            const SizedBox(height: 8),
            TextButton(
              key: const Key('tirar_senha_do_backup'),
              onPressed: ocupado ? null : () => _definir(null),
              child: const Text('Tirar a senha do backup'),
            ),
          ],
        ],
      ),
    );
  }
}

enum _PassoDaRestauracao { arquivo, abertura, segredo }

/// Restaurar um backup: escolher o arquivo, ver de quando e', abrir pela frase ou pela senha do backup e, por fim,
/// o PIN. Na primeira abertura ([porCima] falso) o PIN e' novo; por cima dos dados do aparelho, e' o atual, e o
/// aviso de que tudo e' trocado vem antes.
class TelaRestaurar extends StatefulWidget {
  const TelaRestaurar({super.key, required this.sessao, required this.porCima});

  final Sessao sessao;
  final bool porCima;

  @override
  State<TelaRestaurar> createState() => _EstadoDeRestaurar();
}

class _EstadoDeRestaurar extends State<TelaRestaurar>
    with UmaDeCadaVez, SemVoltar, NaoPerdeODigitado {
  _PassoDaRestauracao _passo = .arquivo;
  Uint8List? _bytes;
  ResumoDoBackup? _resumo;
  AberturaDoBackup _abertura = .frase;
  final _frase = TextEditingController();
  final _senha = TextEditingController();
  final _atual = TextEditingController();
  String? _erroDoArquivo;
  String? _erroDaAbertura;
  String? _erroDoSegredo;

  Sessao get _sessao => widget.sessao;

  /// A frase, de 24 palavras; a senha se digita de novo num instante.
  @override
  Object? get digitado => _frase.text;

  /// Restaurado, o aplicativo ja' esta' em outra fase, e esta tela so' espera sair.
  @override
  bool get mudou => _sessao.fase == _faseAoAbrir && super.mudou;

  late final Fase _faseAoAbrir;

  @override
  void initState() {
    super.initState();
    _faseAoAbrir = _sessao.fase;
  }

  @override
  void dispose() {
    for (final campo in [_frase, _senha, _atual]) {
      campo
        ..clear()
        ..dispose();
    }
    super.dispose();
  }

  Future<void> _escolher() => umaVez(() async {
    final bytes = await _sessao.escolherBackup();
    if (bytes == null) return;
    final resumo = await _sessao.resumoDoBackup(bytes);
    if (!mounted) return;
    setState(() {
      _bytes = bytes;
      _resumo = resumo;
      _abertura = .frase;
      _erroDoArquivo = null;
      _passo = .abertura;
    });
  }, aoFalhar: (erro) => setState(() => _erroDoArquivo = textoDaFalha(erro)));

  String get _texto => _abertura == .frase ? _frase.text : _senha.text;

  bool get _podeSeguir => _abertura == .frase
      ? palavrasDe(_frase.text).length == palavrasDaFrase
      : _senha.text.isNotEmpty;

  /// O erro que e' da frase ou da senha do backup leva de volta a elas; o resto fica no passo do PIN.
  bool _volta(Falha falha) => const {
    'guarda.frase_errada',
    'backup.senha_errada',
    'backup.sem_senha',
  }.contains(falha.codigo);

  Future<void> _naPrimeiraVez(String segredo, TipoDeSegredo tipo) async {
    try {
      await semVoltar(
        // uma vez: EscolherSegredo._entregar
        () => _sessao.restaurarNaPrimeiraVez(
          _bytes!,
          _abertura,
          _texto,
          segredo,
          tipo,
        ),
      );
    } on Falha catch (falha) {
      if (!_volta(falha)) rethrow;
      if (!mounted) return;
      setState(() {
        _passo = .abertura;
        _erroDaAbertura = textoDaFalha(falha);
      });
      return;
    }
    // a fase mudou: o aplicativo abre nos dados restaurados e esta rota sai
  }

  Future<void> _porCima() async {
    // o Enter no campo vazio nao e' uma tentativa: contaria um erro
    if (_atual.text.isEmpty) return;
    await umaVez(_restaurarPorCima);
  }

  Future<void> _restaurarPorCima() async {
    final bool fraseDoBackup;
    try {
      fraseDoBackup = await semVoltar(
        // uma vez: _porCima
        () => _sessao.restaurarPorCima(_bytes!, _abertura, _texto, _atual.text),
      );
    } on Falha catch (falha) {
      if (!mounted) return;
      if (_volta(falha)) {
        setState(() {
          _passo = .abertura;
          _erroDaAbertura = textoDaFalha(falha);
        });
        return;
      }
      setState(() {
        _erroDoSegredo = textoDaFalha(falha);
        _atual.clear();
      });
      return;
    }
    if (!mounted) return;
    final avisos = ScaffoldMessenger.of(context);
    segurar();
    Navigator.of(context).popUntil((rota) => rota.isFirst);
    avisos
      ..hideCurrentSnackBar()
      ..showSnackBar(
        SnackBar(
          content: Text(
            fraseDoBackup
                ? 'Backup restaurado. A frase de recuperação e a senha do backup agora são as dele.'
                : 'Backup restaurado.',
          ),
        ),
      );
  }

  final _passoAtras = PassoAtras();

  void _voltar() {
    if (preso || _passoAtras.tentar()) return;
    setState(() {
      _passo = switch (_passo) {
        .segredo => .abertura,
        _ => .arquivo,
      };
    });
  }

  @override
  Widget build(BuildContext context) {
    final noComeco = _passo == .arquivo;
    return PopScope(
      canPop: false,
      onPopInvokedWithResult: (saiu, _) {
        if (saiu) return;
        noComeco ? unawaited(tentarSair()) : _voltar();
      },
      child: Scaffold(
        appBar: AppBar(
          leading: noComeco
              ? null
              : IconButton(
                  tooltip: 'Voltar',
                  icon: const Icon(Icons.arrow_back),
                  onPressed: preso ? null : _voltar,
                ),
          title: const Text('Restaurar um backup'),
        ),
        body: SafeArea(
          child: switch (_passo) {
            .arquivo => _arquivo(context),
            .abertura => _telaDaAbertura(context),
            .segredo when !widget.porCima => EscolherSegredo(
              nucleo: _sessao.nucleo,
              paraEsteAparelho: true,
              passoAtras: _passoAtras,
              aoEscolher: _naPrimeiraVez,
            ),
            .segredo => _confirmarPorCima(context),
          },
        ),
      ),
    );
  }

  TextStyle? _apagado(ThemeData tema) => tema.textTheme.bodyMedium?.copyWith(
    color: tema.colorScheme.onSurfaceVariant,
  );

  Widget _arquivo(BuildContext context) {
    final tema = Theme.of(context);
    final erro = _erroDoArquivo;
    return Coluna(
      largura: 480,
      child: ListView(
        padding: const .fromLTRB(24, 8, 24, 24),
        children: [
          Text(
            'Escolha o arquivo do backup',
            style: tema.textTheme.headlineSmall,
          ),
          const SizedBox(height: 8),
          Text(
            widget.porCima
                ? 'Os dados deste aparelho serão trocados pelos do backup. Antes, os de agora viram um backup.'
                : 'O arquivo que termina em .gfbak, gravado pelo gaiafin em outro aparelho ou numa pasta sua.',
            style: _apagado(tema),
          ),
          if (erro != null) ...[
            const SizedBox(height: 16),
            Text(
              erro,
              key: const Key('erro_do_arquivo'),
              style: TextStyle(color: tema.colorScheme.error),
            ),
          ],
          const SizedBox(height: 24),
          FilledButton.icon(
            key: const Key('escolher_backup'),
            onPressed: ocupado ? null : _escolher,
            icon: const Icon(Icons.file_open_outlined),
            label: const Text('Escolher o arquivo'),
          ),
        ],
      ),
    );
  }

  Widget _telaDaAbertura(BuildContext context) {
    final tema = Theme.of(context);
    final resumo = _resumo!;
    final feito = dataEHora(
      DateTime.fromMillisecondsSinceEpoch(resumo.criadoMs),
    );
    return Coluna(
      largura: 480,
      child: ListView(
        padding: const .fromLTRB(24, 8, 24, 24),
        children: [
          Text(
            'Backup de $feito',
            key: const Key('resumo_do_backup'),
            style: tema.textTheme.headlineSmall,
          ),
          const SizedBox(height: 8),
          Text(
            resumo.temSenha
                ? 'Abra com a frase de recuperação de quem fez o backup ou com a senha do backup.'
                : 'Abra com a frase de recuperação de quem fez o backup.',
            style: _apagado(tema),
          ),
          if (resumo.temSenha) ...[
            const SizedBox(height: 16),
            SegmentedButton<AberturaDoBackup>(
              key: const Key('abrir_com'),
              showSelectedIcon: false,
              segments: const [
                ButtonSegment(value: .frase, label: Text('Frase')),
                ButtonSegment(value: .senha, label: Text('Senha do backup')),
              ],
              selected: {_abertura},
              onSelectionChanged: (e) => setState(() {
                _abertura = e.first;
                _erroDaAbertura = null;
              }),
            ),
          ],
          const SizedBox(height: 16),
          if (_abertura == .frase)
            CampoDaFrase(
              controle: _frase,
              nucleo: _sessao.nucleo,
              erro: _erroDaAbertura,
              aoMudar: () => setState(() => _erroDaAbertura = null),
            )
          else
            TextField(
              key: const Key('senha_do_backup_campo'),
              controller: _senha,
              obscureText: true,
              autofocus: true,
              autocorrect: false,
              enableSuggestions: false,
              decoration: InputDecoration(
                labelText: 'Senha do backup',
                errorText: _erroDaAbertura,
                errorMaxLines: 3,
              ),
              onChanged: (_) => setState(() => _erroDaAbertura = null),
            ),
          const SizedBox(height: 16),
          FilledButton(
            key: const Key('continuar_restaurar'),
            onPressed: _podeSeguir
                ? () => setState(() => _passo = .segredo)
                : null,
            child: const Text('Continuar'),
          ),
        ],
      ),
    );
  }

  Widget _confirmarPorCima(BuildContext context) {
    final tema = Theme.of(context);
    final pin = (_sessao.guarda?.tipo ?? TipoDeSegredo.pin) == .pin;
    final destino = _sessao.preferencias.pastaDoBackup == null
        ? 'você escolhe onde salvar um backup dos dados de agora'
        : 'os dados de agora viram um backup na pasta do backup automático';
    return Coluna(
      largura: 480,
      child: ListView(
        padding: const .fromLTRB(24, 8, 24, 24),
        children: [
          Text('Trocar tudo pelo backup?', style: tema.textTheme.headlineSmall),
          const SizedBox(height: 12),
          Card(
            color: tema.colorScheme.errorContainer,
            child: Padding(
              padding: const .all(16),
              child: Text(
                'Todos os dados deste aparelho serão trocados pelos do backup. Antes, $destino. '
                '${pin ? 'O seu PIN continua o mesmo' : 'A sua senha continua a mesma'}. Se o backup é de outro '
                'aparelho, a frase de recuperação e a senha do backup passam a ser as dele.',
                key: const Key('aviso_substitui_tudo'),
                style: TextStyle(color: tema.colorScheme.onErrorContainer),
              ),
            ),
          ),
          const SizedBox(height: 20),
          TextField(
            key: const Key('segredo_atual'),
            controller: _atual,
            obscureText: true,
            autofocus: true,
            enabled: !ocupado,
            autocorrect: false,
            enableSuggestions: false,
            keyboardType: pin ? TextInputType.number : TextInputType.text,
            decoration: InputDecoration(
              labelText: pin ? 'PIN atual' : 'Senha atual',
              errorText: _erroDoSegredo,
              errorMaxLines: 3,
            ),
            onChanged: (_) => setState(() => _erroDoSegredo = null),
            onSubmitted: (_) => _porCima(),
          ),
          const SizedBox(height: 20),
          FilledButton(
            key: const Key('confirmar_restaurar'),
            style: FilledButton.styleFrom(
              backgroundColor: tema.colorScheme.error,
            ),
            onPressed: ocupado || _atual.text.isEmpty ? null : _porCima,
            child: ocupado
                ? const SizedBox(
                    width: 20,
                    height: 20,
                    child: CircularProgressIndicator(strokeWidth: 3),
                  )
                : const Text('Restaurar'),
          ),
        ],
      ),
    );
  }
}

/// O cartao do Inicio quando o backup pede atencao: o ultimo falhou, ou ha' lancamentos e nenhum backup recente.
/// Fora disso, nao ocupa lugar. Escuta a sessao e as preferencias (a falha do automatico chega por elas).
class CartaoDoBackup extends StatelessWidget {
  const CartaoDoBackup({super.key, required this.sessao, required this.margem});

  final Sessao sessao;
  final EdgeInsetsGeometry margem;

  @override
  Widget build(BuildContext context) {
    return ListenableBuilder(
      listenable: Listenable.merge([sessao, sessao.preferencias]),
      builder: (context, _) {
        if (!sessao.backupPedeAtencao) return const SizedBox.shrink();
        final tema = Theme.of(context);
        final preferencias = sessao.preferencias;
        final falhou = preferencias.falhaDoBackup != null;
        final texto = falhou
            ? situacaoDoBackup(sessao)
            : sessao.ultimoBackupDeTodosMs == null
            ? 'Os seus dados ainda não têm backup. Se o aparelho se perder, eles se perdem junto.'
            : 'O último backup tem mais de 7 dias.';
        return Padding(
          padding: margem,
          child: Card(
            key: const Key('cartao_do_backup'),
            margin: EdgeInsets.zero,
            color: falhou
                ? tema.colorScheme.errorContainer
                : tema.colorScheme.secondaryContainer,
            child: ListTile(
              leading: Icon(
                falhou ? Icons.error_outline : Icons.backup_outlined,
              ),
              title: Text(texto),
              trailing: TextButton(
                key: const Key('abrir_backup_do_inicio'),
                onPressed: () => abrirTelaDoBackup(context, sessao),
                child: const Text('Backup'),
              ),
            ),
          ),
        );
      },
    );
  }
}
