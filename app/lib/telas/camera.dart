// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

import 'dart:async';

import 'package:camera/camera.dart';
import 'package:material_ui/material_ui.dart';

import '../qr.dart';
import '../sessao.dart';
import '../textos.dart';
import '../uma_vez.dart';

/// O que a camera devolve: o QR lido, ou ([lido] vazio) o pedido de escolher uma imagem no lugar.
class SaidaDaCamera {
  const SaidaDaCamera.lido(LeituraDoQr this.leitura);
  const SaidaDaCamera.imagem() : leitura = null;

  /// O QR lido (com o texto); vazio quando quem usa pediu a imagem.
  final LeituraDoQr? leitura;
}

/// Abre a camera para ler o QR Code. `null` se quem usa voltou sem ler.
Future<SaidaDaCamera?> abrirCamera(BuildContext context, Sessao sessao) =>
    Navigator.of(context).push<SaidaDaCamera>(
      MaterialPageRoute(
        fullscreenDialog: true,
        builder: (_) => TelaCamera(sessao: sessao),
      ),
    );

/// A camera de tras, com cada quadro entregue ao leitor de QR do nucleo (no aparelho, sem servico de fora). Sem a
/// permissao, a tela explica e oferece escolher uma imagem.
class TelaCamera extends StatefulWidget {
  const TelaCamera({super.key, required this.sessao});

  final Sessao sessao;

  @override
  State<TelaCamera> createState() => _EstadoDaCamera();
}

class _EstadoDaCamera extends State<TelaCamera> with WidgetsBindingObserver {
  CameraController? _camera;
  late final LeitorDeQuadros _leitor = LeitorDeQuadros(widget.sessao.nucleo);

  /// Por que a camera nao abriu; `null` enquanto abre ou aberta.
  String? _falha;

  /// O motivo do ultimo QR recusado (continua lendo).
  String? _aviso;
  bool _saiu = false;

  /// Abrindo: o pedido de permissao deixa o aplicativo inativo e de volta, e a volta nao abre uma 2a camera.
  bool _abrindo = false;

  /// O aplicativo esta' fora da tela: a camera que terminar de abrir agora e' desligada.
  bool _fora = false;

  /// Foi para o fundo durante esta abertura: a falha dela pode ser so' por isso, e se tenta de novo na volta.
  bool _foiAoFundo = false;

  /// A camera anterior desligando: a proxima so' abre depois.
  Future<void> _desligando = Future<void>.value();

  @override
  void initState() {
    super.initState();
    WidgetsBinding.instance.addObserver(this);
    unawaited(_abrir());
  }

  @override
  void dispose() {
    WidgetsBinding.instance.removeObserver(this);
    _saiu = true;
    final camera = _camera;
    _camera = null;
    unawaited(_desligar(camera));
    super.dispose();
  }

  @override
  void didChangeAppLifecycleState(AppLifecycleState estado) {
    // fora da tela a camera fica com o sistema; na volta, abre de novo
    if (estado == AppLifecycleState.inactive) {
      _fora = true;
      _foiAoFundo = true;
      final camera = _camera;
      if (camera == null) return;
      setState(() => _camera = null);
      _desligando = _desligar(camera);
    } else if (estado == AppLifecycleState.resumed) {
      _fora = false;
      if (_camera == null && _falha == null) unawaited(_abrir());
    }
  }

  /// Para os quadros e devolve a camera ao sistema. Nao lanca e nao mexe na tela, que pode ja' ter saido.
  Future<void> _desligar(CameraController? camera) async {
    if (camera == null) return;
    try {
      if (camera.value.isStreamingImages) await camera.stopImageStream();
    } on CameraException {
      // CALADO-OK: a camera ja' estava parando; quem usa nao ve nada (a tela esta' saindo ou indo para o fundo)
    }
    try {
      await camera.dispose();
    } on Object catch (erro, pilha) {
      // CALADO-OK: nao ha' o que quem usa faca; a proxima abertura diz se a camera ficou presa
      relatarSeNaoFalha(erro, pilha);
    }
  }

  Future<void> _abrir() async {
    if (_abrindo) return;
    _abrindo = true;
    CameraController? aberta;
    var deNovo = false;
    _foiAoFundo = _fora;
    try {
      await _desligando;
      final cameras = await availableCameras();
      if (cameras.isEmpty) {
        _falhou('Este aparelho não tem câmera.');
        return;
      }
      final tras = cameras.firstWhere(
        (c) => c.lensDirection == CameraLensDirection.back,
        orElse: () => cameras.first,
      );
      final camera = aberta = CameraController(
        tras,
        ResolutionPreset.high,
        enableAudio: false,
        imageFormatGroup: ImageFormatGroup.yuv420,
      );
      await camera.initialize();
      if (!_saiu && mounted && !_fora) await camera.startImageStream(_quadro);
      // de novo depois da espera: quem saiu, ou foi para o fundo, enquanto ela abria nao a deixa ligada
      if (_saiu || !mounted) return;
      if (_fora) {
        deNovo = true;
        return;
      }
      aberta = null;
      setState(() {
        _camera = camera;
        _falha = null;
      });
    } on CameraException catch (e) {
      final semAcesso = const {
        'CameraAccessDenied',
        'CameraAccessDeniedWithoutPrompt',
        'CameraAccessRestricted',
      }.contains(e.code);
      if (_foiAoFundo && !semAcesso) {
        // CALADO-OK: a roda segue na tela e a volta abre de novo; se falhar outra vez, o motivo aparece
        deNovo = true;
        return;
      }
      _falhou(
        semAcesso
            ? 'Sem acesso à câmera. Para ler com a câmera, permita o acesso nas configurações do aparelho; ou escolha uma imagem.'
            : 'A câmera não abriu. Escolha uma imagem com o QR Code.',
      );
    } finally {
      await _desligar(aberta);
      _abrindo = false;
      // voltou antes de esta terminar: a volta achou `_abrindo` e nao abriu outra
      if (deNovo && !_fora && !_saiu && mounted) unawaited(_abrir());
    }
  }

  void _falhou(String motivo) {
    if (mounted) setState(() => _falha = motivo);
  }

  void _quadro(CameraImage quadro) {
    if (_saiu || quadro.planes.isEmpty) return;
    // plano 0 do YUV_420_888 = luminancia, 1 byte por pixel, `bytesPerRow` por linha
    final y = quadro.planes.first;
    unawaited(
      _leitor
          .quadro(y.bytes, quadro.width, quadro.height, y.bytesPerRow)
          .then(_leu, onError: _errou),
    );
  }

  /// Fecha esta tela, uma vez so': o QR lido com ela ja' de saida fecharia a de baixo, com o que foi digitado nela.
  void _fechar([SaidaDaCamera? saida]) {
    if (_saiu) return;
    _saiu = true;
    Navigator.pop(context, saida);
  }

  void _leu(LeituraDoQr? leitura) {
    if (leitura == null || _saiu || !mounted) return;
    if (leitura.lido != null) return _fechar(SaidaDaCamera.lido(leitura));
    if (leitura.aviso != _aviso) setState(() => _aviso = leitura.aviso);
  }

  void _errou(Object erro, StackTrace pilha) {
    relatarSeNaoFalha(erro, pilha);
    if (!_saiu && mounted) setState(() => _aviso = textoDaFalha(erro));
  }

  @override
  Widget build(BuildContext context) {
    final camera = _camera;
    final falha = _falha;
    final cores = Theme.of(context).colorScheme;
    final tela = Scaffold(
      appBar: AppBar(
        leading: IconButton(
          tooltip: 'Fechar',
          icon: const Icon(Icons.close),
          onPressed: _fechar,
        ),
        title: const Text('Ler QR Code'),
      ),
      body: SafeArea(
        child: Column(
          children: [
            Expanded(
              child: Center(
                child: falha != null
                    ? Padding(
                        padding: const .all(24),
                        child: Text(
                          falha,
                          key: const Key('camera_falha'),
                          textAlign: TextAlign.center,
                        ),
                      )
                    : camera == null || !camera.value.isInitialized
                    ? const CircularProgressIndicator()
                    : CameraPreview(camera),
              ),
            ),
            if (falha == null)
              Padding(
                padding: const .fromLTRB(20, 12, 20, 4),
                child: Text(
                  _aviso ?? 'Aponte para o QR Code do Pix ou da nota fiscal. Nada é lançado sem você conferir.',
                  key: const Key('camera_aviso'),
                  textAlign: TextAlign.center,
                  style: _aviso == null ? null : TextStyle(color: cores.error),
                ),
              ),
            Padding(
              padding: const .fromLTRB(20, 8, 20, 16),
              child: OutlinedButton.icon(
                key: const Key('escolher_imagem'),
                icon: const Icon(Icons.image_outlined),
                label: const Text('Escolher uma imagem'),
                onPressed: () => _fechar(const SaidaDaCamera.imagem()),
              ),
            ),
          ],
        ),
      ),
    );
    return PopScope(
      // o Voltar do sistema tambem deixa a tela de saida
      onPopInvokedWithResult: (saiu, _) {
        if (saiu) _saiu = true;
      },
      child: tela,
    );
  }
}
