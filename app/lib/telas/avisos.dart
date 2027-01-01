// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

import 'package:material_ui/material_ui.dart';

import '../avisos.dart';
import '../nucleo.dart';
import '../pecas.dart';
import '../sessao.dart';
import '../textos.dart';
import '../uma_vez.dart';
import 'escolhas.dart';

/// Cada coisa que a entrega da fila tem a contar, na ordem: o que entrou, o que ja' tinha entrado, o que ficou de
/// fora e por que. Toda parte do resumo do nucleo aparece aqui quando nao e' zero (o teste da tela confere uma a uma).
List<String> partesDaEntrega(EntregaDosAvisos entrega) {
  final r = entrega.resumo;
  String n(int quantos, String um, String varios) =>
      '$quantos ${quantos == 1 ? um : varios}';
  final ilegiveis = r.comDiaIlegivel.length;
  return [
    if (r.novos > 0) n(r.novos, 'novo na caixa', 'novos na caixa'),
    if (r.repetidos > 0)
      n(r.repetidos, 'já tinha entrado', 'já tinham entrado'),
    if (r.semFonte > 0)
      n(
        r.semFonte,
        'de aplicativo desligado ou sem conta',
        'de aplicativo desligado ou sem conta',
      ),
    if (r.naoLidos > 0)
      n(r.naoLidos, 'sem valor para lançar', 'sem valor para lançar'),
    if (ilegiveis > 0) n(ilegiveis, 'com o dia ilegível', 'com o dia ilegível'),
    if (entrega.perdidos > 0)
      n(entrega.perdidos, 'se perdeu no aparelho', 'se perderam no aparelho'),
    if (entrega.recomecada) 'a fila do aparelho não abriu e recomeçou vazia',
  ];
}

/// A faixa que conta a ultima entrega dos avisos do banco, ate' quem usa dispensar.
class FaixaDosAvisos extends StatelessWidget {
  const FaixaDosAvisos({super.key, required this.sessao});

  final Sessao sessao;

  @override
  Widget build(BuildContext context) {
    final entrega = sessao.entregaDosAvisos;
    final falha = sessao.falhaDosAvisos;
    if (entrega == null && falha == null) return const SizedBox.shrink();
    final tema = Theme.of(context);
    final texto = entrega != null
        ? 'Avisos do banco: ${partesDaEntrega(entrega).join('; ')}.'
        : 'Avisos do banco: não entraram agora (${textoDaFalha(falha!)}). Ficam guardados no aparelho e '
              'entram na próxima vez que você abrir.';
    return Material(
      color: tema.colorScheme.secondaryContainer,
      child: Padding(
        padding: const .fromLTRB(16, 6, 8, 6),
        child: Row(
          children: [
            Icon(
              Icons.notifications_outlined,
              size: 20,
              color: tema.colorScheme.onSecondaryContainer,
            ),
            const SizedBox(width: 12),
            Expanded(
              child: Text(
                texto,
                key: const Key('faixa_dos_avisos'),
                style: tema.textTheme.bodyMedium?.copyWith(
                  color: tema.colorScheme.onSecondaryContainer,
                ),
              ),
            ),
            TextButton(
              key: const Key('dispensar_avisos'),
              onPressed: sessao.dispensarEntregaDosAvisos,
              child: const Text('OK'),
            ),
          ],
        ),
      ),
    );
  }
}

/// Ajustes > Ler notificacoes do banco: o acesso do sistema, quais aplicativos sao lidos e em que conta, e a
/// entrega da fila na hora. Recusar o acesso nao muda nada no resto do aplicativo.
class TelaDosAvisos extends StatefulWidget {
  const TelaDosAvisos({super.key, required this.sessao});

  final Sessao sessao;

  @override
  State<TelaDosAvisos> createState() => _EstadoDosAvisos();
}

class _EstadoDosAvisos extends State<TelaDosAvisos>
    with UmaDeCadaVez, WidgetsBindingObserver {
  Sessao get _sessao => widget.sessao;
  AvisosDoAparelho get _avisos => _sessao.avisos;

  bool? _acesso;
  List<AplicativoVisto> _vistos = const [];
  List<FonteDeCaptura> _fontes = const [];
  Object? _falha;

  /// Conta as leituras: so' a ultima entra (a volta do ajuste do sistema e a gravacao podem se cruzar).
  int _leitura = 0;

  @override
  void initState() {
    super.initState();
    WidgetsBinding.instance.addObserver(this);
    _carregar();
  }

  @override
  void dispose() {
    WidgetsBinding.instance.removeObserver(this);
    super.dispose();
  }

  /// Quem usa volta do ajuste do sistema: o acesso pode ter mudado.
  @override
  void didChangeAppLifecycleState(AppLifecycleState estado) {
    if (estado == .resumed) _carregar();
  }

  Future<void> _carregar() async {
    final leitura = ++_leitura;
    try {
      final acesso = await _avisos.acesso();
      final vistos = await _avisos.vistos();
      final fontes = await _sessao.nucleo.fontesDeCaptura();
      if (!mounted || leitura != _leitura) return;
      setState(() {
        _acesso = acesso;
        _vistos = vistos;
        _fontes = fontes;
        _falha = null;
      });
    } on Object catch (erro, pilha) {
      relatarSeNaoFalha(erro, pilha);
      if (!mounted || leitura != _leitura) return;
      setState(() => _falha = erro);
    }
  }

  FonteDeCaptura? _fonte(String pacote) =>
      _fontes.where((f) => f.pacote == pacote).firstOrNull;

  /// Os aplicativos que a tela mostra: os que ja' tem conta (ligados ou nao) e os que ja' avisaram, sem repetir.
  List<AplicativoVisto> get _aplicativos {
    final lista = [
      for (final f in _fontes)
        AplicativoVisto(pacote: f.pacote, rotulo: f.rotulo),
      for (final v in _vistos)
        if (_fonte(v.pacote) == null) v,
    ];
    return lista;
  }

  /// Grava a escolha (um aplicativo de cada vez; os outros seguem tocaveis) e repete a lista ao leitor.
  Future<void> _guardar(AplicativoVisto app, String conta, bool ligada) async {
    await umaVezPor(app.pacote, () async {
      await _sessao.nucleo.guardarFonte(
        app.pacote,
        conta,
        app.rotulo,
        ligada: ligada,
      );
      // o leitor do aparelho passa a guardar (ou deixa de guardar) os avisos deste aplicativo ja'
      await _sessao.repetirLigados();
      // a releitura conta como a mais nova: uma leitura que comecou antes da gravacao nao volta por cima
      await _carregar();
    });
  }

  Future<String?> _perguntarConta(AplicativoVisto app) async {
    if (_sessao.contasEmUso.isEmpty) {
      mostrarFalha(
        context,
        const Falha(codigo: 'avisos.sem_conta', esperaS: 0),
      );
      return null;
    }
    return escolherConta(
      context,
      _sessao,
      titulo: 'Em que conta caem os avisos de ${app.rotulo}?',
    );
  }

  Future<void> _ligar(AplicativoVisto app, bool ligar) async {
    final fonte = _fonte(app.pacote);
    final conta = fonte?.conta ?? (ligar ? await _perguntarConta(app) : null);
    if (conta == null || !mounted) return;
    await _guardar(app, conta, ligar);
  }

  Future<void> _trocarConta(AplicativoVisto app) async {
    final conta = await _perguntarConta(app);
    if (conta == null || !mounted) return;
    final ligada = _fonte(app.pacote)?.ligada ?? true;
    await _guardar(app, conta, ligada);
  }

  Future<void> _abrirAjuste() async {
    var abriu = false;
    final correu = await umaVezPor('ajuste', () async {
      abriu = await _avisos.abrirAjuste();
    });
    // a falha ja' apareceu no aviso
    if (!correu || abriu || !mounted) return;
    ScaffoldMessenger.of(context)
      ..hideCurrentSnackBar()
      ..showSnackBar(
        const SnackBar(
          content: Text(
            'Este aparelho não abriu o ajuste. Procure em Configurações > Notificações > Acesso às notificações.',
          ),
        ),
      );
  }

  Future<void> _buscar() async {
    await umaVez(() async {
      final entrega = await _sessao.buscarAvisos();
      if (entrega != null || !mounted) return;
      ScaffoldMessenger.of(context)
        ..hideCurrentSnackBar()
        ..showSnackBar(
          const SnackBar(content: Text('Nenhum aviso esperando na fila.')),
        );
    });
  }

  String _nomeDaConta(String id) =>
      _sessao.contas.where((c) => c.id == id).firstOrNull?.dados.nome ??
      'conta excluída';

  @override
  Widget build(BuildContext context) {
    final tema = Theme.of(context);
    final acesso = _acesso;
    final aplicativos = _aplicativos;
    Widget titulo(String texto) => Padding(
      padding: const .fromLTRB(20, 24, 20, 8),
      child: Text(
        texto,
        style: tema.textTheme.labelLarge?.copyWith(
          color: tema.colorScheme.primary,
        ),
      ),
    );
    Widget paragrafo(String texto, {Key? key}) => Padding(
      padding: const .fromLTRB(20, 4, 20, 4),
      child: Text(texto, key: key, style: tema.textTheme.bodyMedium),
    );
    return Scaffold(
      appBar: AppBar(title: const Text('Avisos do banco')),
      body: SafeArea(
        child: Coluna(
          largura: 720,
          child: ListenableBuilder(
            listenable: _sessao,
            builder: (context, _) => ListView(
              padding: const .only(bottom: 32),
              children: [
                FaixaDosAvisos(sessao: _sessao),
                paragrafo(
                  'O gaiafin pode ler as notificações dos aplicativos do banco que você escolher: cada compra ou '
                  'Pix vira uma sugestão na caixa "A confirmar". Nada é lançado sozinho, e nada sai do aparelho.',
                ),
                if (_falha case final falha?)
                  paragrafo(
                    textoDaFalha(falha),
                    key: const Key('falha_dos_avisos'),
                  ),
                titulo('Acesso às notificações'),
                ListTile(
                  contentPadding: const .symmetric(horizontal: 20),
                  leading: Icon(
                    acesso == true
                        ? Icons.notifications_active_outlined
                        : Icons.notifications_off_outlined,
                  ),
                  title: Text(
                    key: const Key('acesso_aos_avisos'),
                    switch (acesso) {
                      true => 'Concedido',
                      false => 'Não concedido',
                      null => 'Conferindo...',
                    },
                  ),
                  trailing: TextButton(
                    key: const Key('abrir_ajuste_dos_avisos'),
                    onPressed: _abrirAjuste,
                    child: const Text('Abrir o ajuste'),
                  ),
                ),
                if (acesso == false)
                  paragrafo(
                    'Se o ajuste não deixar ligar (Android 13 ou mais novo, aplicativo instalado fora da loja): '
                    'Configurações > Apps > gaiafin > menu de três pontos > "Permitir configurações restritas", '
                    'e volte ao ajuste.',
                    key: const Key('configuracoes_restritas'),
                  ),
                titulo('Aplicativos'),
                if (aplicativos.isEmpty)
                  paragrafo(
                    'Nenhum aplicativo mostrou notificação desde que o acesso foi dado. Os que mostrarem '
                    'aparecem aqui, para você escolher quais ler.',
                    key: const Key('sem_aplicativos'),
                  ),
                for (final app in aplicativos)
                  ListTile(
                    key: Key('aplicativo_${app.pacote}'),
                    contentPadding: const .symmetric(horizontal: 20),
                    title: Text(app.rotulo),
                    subtitle: Text(switch (_fonte(app.pacote)) {
                      final f? when f.ligada =>
                        'Lido, na conta ${_nomeDaConta(f.conta)}',
                      final f? => 'Desligado (conta ${_nomeDaConta(f.conta)})',
                      null => 'Não lido',
                    }),
                    onTap: () => _trocarConta(app),
                    trailing: Switch(
                      key: Key('ligar_${app.pacote}'),
                      // CALADO-OK: aplicativo sem fonte gravada e' desligado; a linha diz "Não lido"
                      value: _fonte(app.pacote)?.ligada ?? false,
                      onChanged: (ligar) => _ligar(app, ligar),
                    ),
                  ),
                const SizedBox(height: 16),
                Padding(
                  padding: const .symmetric(horizontal: 20),
                  child: OutlinedButton.icon(
                    key: const Key('buscar_avisos'),
                    onPressed: ocupado ? null : _buscar,
                    icon: const Icon(Icons.download_outlined),
                    label: const Text('Trazer os avisos agora'),
                  ),
                ),
              ],
            ),
          ),
        ),
      ),
    );
  }
}
