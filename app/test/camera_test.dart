// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

/// A camera do QR Code liga e desliga com a tela: lida, fechada ou no fundo, ela volta para o sistema.
library;

import 'dart:async';

import 'package:camera_platform_interface/camera_platform_interface.dart';
import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:gaiafin/nucleo.dart';
import 'package:gaiafin/telas/camera.dart';
import 'package:material_ui/material_ui.dart';

import 'banca.dart';

/// A camera do aparelho no teste: guarda quais estao abertas.
class _CameraDeMentira extends CameraPlatform {
  final ligadas = <int>{};
  int criadas = 0;
  final _quadros = <int, StreamController<CameraImageData>>{};
  final _prontas = StreamController<CameraInitializedEvent>.broadcast();

  /// Segura a proxima abertura (o aparelho lento, o pedido de permissao na tela).
  Completer<void>? seguraAbrir;

  /// Segura o proximo desligamento (o aparelho lento).
  Completer<void>? seguraDesligar;

  /// O codigo do erro da proxima abertura, com a camera ja' criada.
  String? falhaAoAbrir;

  void quadro() => _quadros[ligadas.single]!.add(
    CameraImageData(
      format: const CameraImageFormat(ImageFormatGroup.yuv420, raw: 35),
      width: 4,
      height: 3,
      planes: [CameraImagePlane(bytes: Uint8List(12), bytesPerRow: 4)],
    ),
  );

  @override
  Future<List<CameraDescription>> availableCameras() async => const [
    CameraDescription(
      name: 'tras',
      lensDirection: CameraLensDirection.back,
      sensorOrientation: 0,
    ),
  ];

  @override
  Future<int> createCameraWithSettings(
    CameraDescription cameraDescription,
    MediaSettings mediaSettings,
  ) async {
    final id = ++criadas;
    ligadas.add(id);
    return id;
  }

  @override
  Future<void> initializeCamera(
    int cameraId, {
    ImageFormatGroup imageFormatGroup = ImageFormatGroup.unknown,
  }) async {
    final segura = seguraAbrir;
    seguraAbrir = null;
    if (segura != null) await segura.future;
    final falha = falhaAoAbrir;
    falhaAoAbrir = null;
    if (falha != null) throw PlatformException(code: falha);
    _prontas.add(
      CameraInitializedEvent(
        cameraId,
        4,
        3,
        ExposureMode.auto,
        false,
        FocusMode.auto,
        false,
      ),
    );
  }

  @override
  Stream<CameraInitializedEvent> onCameraInitialized(int cameraId) =>
      _prontas.stream.where((e) => e.cameraId == cameraId);

  @override
  Stream<CameraErrorEvent> onCameraError(int cameraId) =>
      StreamController<CameraErrorEvent>().stream;

  @override
  Stream<DeviceOrientationChangedEvent> onDeviceOrientationChanged() =>
      const Stream.empty();

  @override
  bool supportsImageStreaming() => true;

  @override
  Stream<CameraImageData> onStreamedFrameAvailable(
    int cameraId, {
    CameraImageStreamOptions? options,
  }) => (_quadros[cameraId] = StreamController<CameraImageData>(
    onCancel: () async {},
  )).stream;

  @override
  Widget buildPreview(int cameraId) => const SizedBox.expand();

  @override
  Future<void> dispose(int cameraId) async {
    final segura = seguraDesligar;
    seguraDesligar = null;
    if (segura != null) await segura.future;
    ligadas.remove(cameraId);
  }
}

void main() {
  late _CameraDeMentira camera;
  late Banca banca;
  final navegador = GlobalKey<NavigatorState>();

  Future<Future<SaidaDaCamera?>> abrir(WidgetTester tester) async {
    final antes = CameraPlatform.instance;
    camera = _CameraDeMentira();
    CameraPlatform.instance = camera;
    addTearDown(() => CameraPlatform.instance = antes);
    addTearDown(() => tester.binding.handleAppLifecycleStateChanged(.resumed));
    banca = Banca();
    await tester.pumpWidget(
      MaterialApp(navigatorKey: navegador, home: const Text('lancar')),
    );
    return abrirCamera(navegador.currentContext!, banca.sessao);
  }

  /// A roda de "abrindo" nao para: anda o tempo da troca de tela em vez de esperar assentar.
  Future<void> andar(WidgetTester tester) async {
    for (var i = 0; i < 6; i++) {
      await tester.pump(const Duration(milliseconds: 200));
    }
  }

  void estado(WidgetTester tester, List<AppLifecycleState> estados) =>
      estados.forEach(tester.binding.handleAppLifecycleStateChanged);

  testWidgets('lido o QR, a camera desliga e a tela sai sem erro', (
    tester,
  ) async {
    final saida = await abrir(tester);
    await andar(tester);
    expect(camera.ligadas, hasLength(1));
    banca.nucleo
      ..proximosQrs = const QrsDaImagem(textos: ['pix'], ilegiveis: 0)
      ..qrs['pix'] = const QrLido(
        pix: PixLido(recebedor: 'X', cidade: 'Y', valor: 1, dinamico: false),
      );
    camera.quadro();
    await andar(tester);
    expect((await saida)?.leitura?.lido, isNotNull);
    expect(tester.takeException(), isNull);
    expect(find.text('lancar'), findsOneWidget);
    expect(camera.ligadas, isEmpty);
  });

  testWidgets('fechada enquanto a camera abria, ela nao fica ligada', (
    tester,
  ) async {
    await abrir(tester);
    final abrindo = camera.seguraAbrir = Completer<void>();
    await andar(tester);
    expect(camera.ligadas, hasLength(1));
    navegador.currentState!.pop();
    await andar(tester);
    abrindo.complete();
    await andar(tester);
    expect(tester.takeException(), isNull);
    expect(camera.ligadas, isEmpty);
  });

  // o QR que se le na animacao da saida fechava tambem a tela de baixo, com o digitado
  for (final (como, sair) in <(String, Future<void> Function(WidgetTester))>[
    ('pelo X', (tester) => tester.tap(find.byTooltip('Fechar'))),
    ('pelo Voltar', (tester) => tester.binding.handlePopRoute()),
  ]) {
    testWidgets('QR lido com a camera ja saindo $como nao fecha a de baixo', (
      tester,
    ) async {
      final saida = await abrir(tester);
      await andar(tester);
      banca.nucleo
        ..proximosQrs = const QrsDaImagem(textos: ['pix'], ilegiveis: 0)
        ..qrs['pix'] = const QrLido(
          pix: PixLido(recebedor: 'X', cidade: 'Y', valor: 1, dinamico: false),
        );
      await sair(tester);
      camera.quadro();
      await andar(tester);
      expect(await saida, isNull);
      expect(tester.takeException(), isNull);
      expect(find.text('lancar'), findsOneWidget);
      expect(camera.ligadas, isEmpty);
    });
  }

  testWidgets('no fundo ela desliga; na volta, abre outra', (tester) async {
    await abrir(tester);
    await andar(tester);
    estado(tester, [.inactive, .hidden, .paused]);
    await andar(tester);
    expect(camera.ligadas, isEmpty);
    estado(tester, [.hidden, .inactive, .resumed]);
    await andar(tester);
    expect(camera.ligadas, {2});
  });

  testWidgets('foi para o fundo enquanto abria: so liga na volta', (
    tester,
  ) async {
    await abrir(tester);
    final abrindo = camera.seguraAbrir = Completer<void>();
    await andar(tester);
    estado(tester, [.inactive, .hidden, .paused]);
    abrindo.complete();
    await andar(tester);
    expect(camera.ligadas, isEmpty);
    estado(tester, [.hidden, .inactive, .resumed]);
    await andar(tester);
    expect(camera.ligadas, {2});
  });

  testWidgets('o pedido de permissao tira e devolve a tela: uma camera so', (
    tester,
  ) async {
    await abrir(tester);
    final abrindo = camera.seguraAbrir = Completer<void>();
    await andar(tester);
    estado(tester, [.inactive, .resumed]);
    abrindo.complete();
    await andar(tester);
    expect(camera.criadas, 1);
    expect(camera.ligadas, {1});
  });

  testWidgets('volta rapida: a segunda so abre depois de a primeira desligar', (
    tester,
  ) async {
    await abrir(tester);
    await andar(tester);
    final desligando = camera.seguraDesligar = Completer<void>();
    estado(tester, [.inactive, .resumed]);
    await andar(tester);
    expect(camera.criadas, 1);
    desligando.complete();
    await andar(tester);
    expect(camera.ligadas, {2});
  });

  testWidgets('a abertura que falhou por ir ao fundo tenta de novo na volta', (
    tester,
  ) async {
    await abrir(tester);
    final abrindo = camera.seguraAbrir = Completer<void>();
    camera.falhaAoAbrir = 'camera_em_uso';
    await andar(tester);
    estado(tester, [.inactive]);
    abrindo.complete();
    await andar(tester);
    expect(find.byKey(const Key('camera_falha')), findsNothing);
    expect(camera.ligadas, isEmpty);
    // a nova tentativa que falha sem ter ido ao fundo diz o motivo
    camera.falhaAoAbrir = 'camera_em_uso';
    estado(tester, [.resumed]);
    await andar(tester);
    expect(textoDe(tester, 'camera_falha'), startsWith('A câmera não abriu'));
    expect(camera.criadas, 2);
  });

  testWidgets('a que falhou ao abrir e devolvida, com o motivo na tela', (
    tester,
  ) async {
    await abrir(tester);
    camera.falhaAoAbrir = 'CameraAccessDenied';
    await andar(tester);
    expect(textoDe(tester, 'camera_falha'), startsWith('Sem acesso à câmera'));
    expect(camera.ligadas, isEmpty);
  });
}
