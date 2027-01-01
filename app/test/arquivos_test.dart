// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

/// O arquivo escolhido e o que o programa morto no meio deixa: nada do que se leu fica em claro na pasta temporaria, e
/// nenhum pedaco fica para sempre.
library;

import 'dart:io';

import 'package:file_selector/file_selector.dart';
import 'package:flutter/foundation.dart';
import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:gaiafin/arquivo.dart';
import 'package:gaiafin/backup.dart';
import 'package:gaiafin/nucleo.dart' show Falha;
import 'package:gaiafin/sobras.dart';
import 'package:gaiafin/textos.dart';

Matcher _falha(String codigo) =>
    throwsA(isA<Falha>().having((f) => f.codigo, 'codigo', codigo));

void main() {
  TestWidgetsFlutterBinding.ensureInitialized();
  late Directory pasta;
  final agora = DateTime(2026, 12, 31, 12);

  setUp(() => pasta = Directory.systemTemp.createTempSync('gaiafin_arquivos'));
  tearDown(() => pasta.deleteSync(recursive: true));

  String em(String nome) => '${pasta.path}${Platform.pathSeparator}$nome';

  File criar(String nome, Duration idade) => File(em(nome))
    ..createSync(recursive: true)
    ..writeAsStringSync('x')
    ..setLastModifiedSync(agora.subtract(idade));

  Set<String> nomes() => {
    for (final item in pasta.listSync())
      item.path.split(Platform.pathSeparator).last,
  };

  group('o canal do Android', () {
    final mensageiro =
        TestDefaultBinaryMessengerBinding.instance.defaultBinaryMessenger;
    void responder(Future<Object?> Function(MethodCall) como) {
      mensageiro.setMockMethodCallHandler(canalDosArquivos, como);
      addTearDown(
        () => mensageiro.setMockMethodCallHandler(canalDosArquivos, null),
      );
    }

    test('o backup vem pelo canal da casa, com o teto dele', () async {
      final pedidos = <MethodCall>[];
      responder((chamada) async {
        pedidos.add(chamada);
        return Uint8List.fromList([1, 2, 3]);
      });
      expect(await const DestinoDoCanal().escolherBackup(), [1, 2, 3]);
      expect(pedidos.single.method, 'escolherArquivo');
      expect(pedidos.single.arguments, {'teto': backupMaximo});
    });

    test('o grande demais diz de que e', () async {
      responder((_) async => throw PlatformException(code: 'arquivo.grande'));
      await expectLater(
        const DestinoDoCanal().escolherBackup(),
        _falha('backup.grande'),
      );
      await expectLater(
        lerPeloCanal(
          'escolherArquivo',
          teto: extratoMaximo,
          seGrande: 'importar.grande',
        ),
        _falha('importar.grande'),
      );
    });

    test('desistiu e falhou continuam coisas diferentes', () async {
      responder((_) async => null);
      expect(await const DestinoDoCanal().escolherBackup(), isNull);
      responder((_) async => throw PlatformException(code: 'arquivo.falha'));
      await expectLater(
        const DestinoDoCanal().escolherBackup(),
        _falha('arquivo.falha'),
      );
    });
  });

  test(
    'no computador o grande e recusado pelo tamanho, e o igual passa',
    () async {
      final arquivo = XFile((criar('extrato.ofx', .zero)).path);
      expect(await lerDoDisco(null, teto: 1, seGrande: 'x'), isNull);
      expect(await lerDoDisco(arquivo, teto: 1, seGrande: 'x'), hasLength(1));
      await expectLater(
        lerDoDisco(arquivo, teto: 0, seGrande: 'importar.grande'),
        _falha('importar.grande'),
      );
      await expectLater(
        lerDoDisco(XFile(em('sumiu.ofx')), teto: 9, seGrande: 'x'),
        _falha('arquivo.falha'),
      );
    },
  );

  test('toda recusa de tamanho tem texto proprio', () {
    for (final codigo in [
      'arquivo.grande',
      'importar.grande',
      'backup.grande',
      'qr.imagem_grande',
    ]) {
      expect(textoDoErro(codigo), isNot(contains(codigo)));
    }
  });

  const copia = '0f1e2d3c-4b5a-6978-8796-a5b4c3d2e1f0';
  const conferir = 'gaiafin-conferir-0123456789abcdef.db';

  test('a copia do extrato que ficou na pasta temporaria sai', () async {
    criar('$copia${Platform.pathSeparator}extrato.ofx', .zero);
    criar('outra${Platform.pathSeparator}coisa.txt', const Duration(days: 9));
    await varrerTemporaria(pasta, agora, comCopias: true);
    expect(nomes(), {'outra'});
  });

  test('no computador a pasta temporaria e de todos: a alheia fica', () async {
    criar('$copia${Platform.pathSeparator}extrato.ofx', .zero);
    await varrerTemporaria(pasta, agora, comCopias: false);
    expect(nomes(), {copia});
  });

  test(
    'o banco da conferencia interrompida sai; o de agora e o alheio ficam',
    () async {
      const dia = Duration(days: 1);
      criar(conferir, dia);
      criar('$conferir-wal', dia);
      // o relogio esteve adiantado
      criar('gaiafin-conferir-00000000000000aa.db', -const Duration(days: 300));
      criar('gaiafin-conferir-ffffffffffffffff.db', const Duration(minutes: 5));
      criar('gaiafin-conferir-notas.db', dia);
      criar('outro-$conferir', dia);
      await varrerTemporaria(pasta, agora, comCopias: false);
      expect(nomes(), {
        'gaiafin-conferir-ffffffffffffffff.db',
        'gaiafin-conferir-notas.db',
        'outro-$conferir',
      });
    },
  );

  test(
    'o pedaco de um backup sai no proximo; o que se grava agora fica',
    () async {
      const dia = Duration(days: 1);
      criar('gaiafin_ab12cd34_2026-12-30-1000.gfbak.parcial', dia);
      criar('gaiafin_ab12cd34_2026-12-30-1000 (1).gfbak.parcial', dia);
      criar('gaiafin_99999999_2026-12-31-1158.gfbak.parcial', .zero);
      criar('gaiafin_ab12cd34_2026-12-29-1000.gfbak', dia);
      criar('planilha.parcial', dia);
      await varrerParciais(pasta, agora);
      expect(nomes(), {
        'gaiafin_99999999_2026-12-31-1158.gfbak.parcial',
        'gaiafin_ab12cd34_2026-12-29-1000.gfbak',
        'planilha.parcial',
      });
    },
  );

  test(
    'gravar e salvar em outro lugar varrem a pasta; a que sumiu nao lanca',
    () async {
      const pedaco = 'gaiafin_ab12cd34_2026-12-20-1000.gfbak.parcial';
      const destino = DestinoEmDisco();
      File sobra() => File(em(pedaco))
        ..writeAsStringSync('x')
        ..setLastModifiedSync(DateTime.now().subtract(const Duration(days: 2)));
      sobra();
      await destino.gravar(pasta.path, 'gaiafin_a_1.gfbak', Uint8List(3));
      expect(nomes(), {'gaiafin_a_1.gfbak'});
      sobra();
      await destino.gravarConferido(em('meu.gfbak'), Uint8List(3));
      expect(nomes(), {'gaiafin_a_1.gfbak', 'meu.gfbak'});
      final antes = FlutterError.onError;
      final relatados = <Object>[];
      FlutterError.onError = (d) => relatados.add(d.exception);
      await varrerParciais(Directory(em('nao_existe')), agora);
      FlutterError.onError = antes;
      expect(relatados, hasLength(1));
    },
  );
}
