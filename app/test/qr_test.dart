// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

/// O QR Code na tela de lancar (E6d): a imagem escolhida, o que o nucleo acha nela e a tela preenchida; nada e'
/// salvo sozinho. Codigos FICTICIOS; o nucleo de mentira devolve o que o teste manda.
library;

import 'dart:typed_data';
import 'dart:ui' as ui;

import 'package:flutter_test/flutter_test.dart';
import 'package:gaiafin/nucleo.dart';
import 'package:gaiafin/qr.dart';
import 'package:material_ui/material_ui.dart';

import 'banca.dart';

const _pix = PixLido(
  recebedor: '  PADARIA   EXEMPLO ',
  cidade: 'CIDADE',
  valor: 4290,
  dinamico: false,
);

NotaLida _nota({String mes = '2026-12', String? data, int? valor}) => NotaLida(
  chave: '3' * 44,
  uf: 'SP',
  mes: mes,
  emitente: '11222333000181',
  consumidor: true,
  contingencia: valor != null,
  data: data,
  valor: valor,
);

Future<Banca> _naTelaDeLancar(WidgetTester tester) async {
  final banca = await montar(tester, comBanco: true);
  await digitar(tester, pin);
  await tocar(tester, find.byKey(const Key('lancar')));
  return banca;
}

/// Escolhe uma imagem (bytes de mentira) e toca "Ler QR".
Future<void> _lerImagem(WidgetTester tester, Banca banca) async {
  banca.arquivos.proximaImagem = Uint8List.fromList([1, 2, 3]);
  await tocar(tester, find.byKey(const Key('lerQr')));
}

String? _valorNaTela(WidgetTester tester) => textoDe(tester, 'valor');

String _linha(WidgetTester tester) =>
    tester.widget<TextField>(find.byKey(const Key('linha'))).controller!.text;

void main() {
  _leitorDeQuadros();
  _notaELoja();
  _verANota();

  group('preenchidoDoQr', () {
    test('Pix com valor: recebedor sem espaco dobrado, hoje, sem aviso', () {
      final p = preenchidoDoQr(const QrLido(pix: _pix), '2026-12-14')!;
      expect(p.descricao, 'PADARIA EXEMPLO');
      expect(p.data, '2026-12-14');
      expect(p.centavos, 4290);
      expect(p.aviso, isNull);
    });

    test('Pix sem valor pede o valor', () {
      final p = preenchidoDoQr(
        const QrLido(
          pix: PixLido(recebedor: 'X', cidade: 'Y', dinamico: true),
        ),
        '2026-12-14',
      )!;
      expect(p.centavos, isNull);
      expect(p.aviso, contains('digite o valor'));
    });

    test('nota online: mes de hoje = hoje; outro mes = dia 1 dele', () {
      var p = preenchidoDoQr(QrLido(nota: _nota()), '2026-12-14')!;
      expect(p.descricao, 'Nota fiscal 11.222.333/0001-81');
      expect((p.data, p.centavos), ('2026-12-14', null));
      expect(p.aviso, contains('valor do cupom'));
      // o dia foi suposto: o aviso pede para conferir (revisao a8d39c4)
      expect(p.aviso, contains('confira o dia'));
      p = preenchidoDoQr(QrLido(nota: _nota(mes: '2026-11')), '2026-12-14')!;
      expect(p.data, '2026-11-01');
      expect(p.aviso, contains('confira o dia'));
      // com dia e sem valor (forma que a ponte nao entrega hoje): so' o valor
      p = preenchidoDoQr(
        QrLido(nota: _nota(data: '2026-12-05')),
        '2026-12-14',
      )!;
      expect(p.aviso, isNot(contains('dia')));
      // com valor e sem dia: o aviso nao fica nulo
      p = preenchidoDoQr(
        QrLido(nota: _nota(mes: '2026-11', valor: 100)),
        '2026-12-14',
      )!;
      expect(p.aviso, contains('confira o dia'));
      expect(p.aviso, isNot(contains('valor do cupom')));
    });

    test('nota em contingencia traz dia e valor', () {
      final p = preenchidoDoQr(
        QrLido(nota: _nota(data: '2026-12-05', valor: 4730)),
        '2026-12-14',
      )!;
      expect((p.data, p.centavos, p.aviso), ('2026-12-05', 4730, null));
      expect(p.diaSuposto, isFalse);
    });
  });

  test('leitura sem Pix e sem nota nao lanca: devolve nulo', () {
    expect(preenchidoDoQr(const QrLido(), '2026-12-14'), isNull);
  });

  test('luminancia de RGBA pre-multiplicado: preto, branco e transparente', () {
    final rgba = Uint8List.fromList([
      0, 0, 0, 255, // preto
      255, 255, 255, 255, // branco
      0, 0, 0, 0, // transparente = fundo branco
      0, 0, 0, 128, // preto meio transparente = cinza
    ]);
    expect(luminanciaDeRgba(rgba), [0, 255, 255, 127]);
  });

  testWidgets('a foto de verdade vira luminancia, reduzida ao lado maximo', (
    tester,
  ) async {
    await tester.runAsync(() async {
      final gravador = ui.PictureRecorder();
      final tela = ui.Canvas(gravador)
        ..drawRect(
          const ui.Rect.fromLTWH(0, 0, 40, 20),
          ui.Paint()..color = const ui.Color(0xFFFFFFFF),
        )
        ..drawRect(
          const ui.Rect.fromLTWH(0, 0, 20, 20),
          ui.Paint()..color = const ui.Color(0xFF000000),
        );
      expect(tela, isNotNull);
      final imagem = await gravador.endRecording().toImage(40, 20);
      final png = (await imagem.toByteData(format: ui.ImageByteFormat.png))!;
      imagem.dispose();
      final bytes = png.buffer.asUint8List();
      final inteira = await luminanciaDaFoto(bytes);
      expect((inteira.largura, inteira.altura), (40, 20));
      expect(inteira.bytes.length, 800);
      expect((inteira.bytes[0], inteira.bytes[39]), (0, 255));
      final menor = await luminanciaDaFoto(bytes, ladoMaximo: 10);
      expect((menor.largura, menor.altura), (10, 5));
      await expectLater(
        luminanciaDaFoto(Uint8List.fromList([1, 2, 3])),
        throwsA(isA<Exception>()),
      );
    });
  });

  testWidgets('Pix lido preenche a tela e salva so no toque', (tester) async {
    final banca = await _naTelaDeLancar(tester);
    banca.nucleo
      ..proximosQrs = const QrsDaImagem(textos: ['pix-1'], ilegiveis: 0)
      ..qrs['pix-1'] = const QrLido(pix: _pix);
    final antes = await banca.nucleo.movimentos(
      banca.sessao.espaco,
      const FiltroDeMovimentos(limite: 50),
    );
    await _lerImagem(tester, banca);
    // a imagem chegou inteira ao nucleo: 3 bytes, 1 linha, passo = largura
    expect(banca.nucleo.imagensLidas, [(3, 1, 3, 3)]);
    expect(_valorNaTela(tester), contains('42,90'));
    expect(_linha(tester), 'PADARIA EXEMPLO');
    final depois = await banca.nucleo.movimentos(
      banca.sessao.espaco,
      const FiltroDeMovimentos(limite: 50),
    );
    expect(depois.length, antes.length, reason: 'nada salvo sozinho');
    await tocar(tester, find.byKey(const Key('salvar')));
    final salvos = await banca.nucleo.movimentos(
      banca.sessao.espaco,
      const FiltroDeMovimentos(limite: 50),
    );
    final novo = salvos.firstWhere((m) => !antes.any((a) => a.id == m.id));
    expect(
      (novo.valor, novo.descricao, novo.data),
      (-4290, 'PADARIA EXEMPLO', '2026-12-14'),
    );
  });

  testWidgets('nota sem valor preenche a loja e pede o valor', (tester) async {
    final banca = await _naTelaDeLancar(tester);
    banca.nucleo
      ..proximosQrs = const QrsDaImagem(textos: ['nota-1'], ilegiveis: 0)
      ..qrs['nota-1'] = QrLido(nota: _nota());
    await _lerImagem(tester, banca);
    expect(_linha(tester), 'Nota fiscal 11.222.333/0001-81');
    expect(find.textContaining('valor do cupom'), findsOneWidget);
    await tocar(tester, find.byKey(const Key('salvar')));
    expect(find.text('Digite o valor.'), findsOneWidget);
    // o dia foi suposto: digitar o valor nao apaga o pedido, e salvar espera o dia (revisao bc0a9b0: o dia decide
    // a fatura do cartao)
    final antes = await banca.nucleo.movimentos(
      banca.sessao.espaco,
      const FiltroDeMovimentos(limite: 50),
    );
    await digitar(tester, '1290');
    // o botao "ver a nota" empurra o dia para baixo: rola ate' ele
    await tester.scrollUntilVisible(
      find.byKey(const Key('dia_suposto')),
      120,
      scrollable: find.byType(Scrollable).first,
    );
    expect(find.byKey(const Key('dia_suposto')), findsOneWidget);
    // nenhum dia aparece escolhido enquanto o dia e' suposto (jornada no emulador 21/12)
    bool marcado(String rotulo) => tester
        .widget<ChoiceChip>(
          find.ancestor(
            of: find.text(rotulo),
            matching: find.byType(ChoiceChip),
          ),
        )
        .selected;
    expect(marcado('Hoje'), isFalse);
    await tocar(tester, find.byKey(const Key('salvar')));
    expect(
      find.text('Escolha o dia da compra: a nota não traz o dia.'),
      findsOneWidget,
    );
    var depois = await banca.nucleo.movimentos(
      banca.sessao.espaco,
      const FiltroDeMovimentos(limite: 50),
    );
    expect(depois.length, antes.length);
    await tocar(tester, find.text('Ontem'));
    expect(find.byKey(const Key('dia_suposto')), findsNothing);
    expect(marcado('Ontem'), isTrue);
    await tocar(tester, find.byKey(const Key('salvar')));
    depois = await banca.nucleo.movimentos(
      banca.sessao.espaco,
      const FiltroDeMovimentos(limite: 50),
    );
    final novo = depois.firstWhere((m) => !antes.any((a) => a.id == m.id));
    expect((novo.valor, novo.data), (-1290, '2026-12-13'));
  });

  testWidgets('a nota com o dia (contingencia) salva direto', (tester) async {
    final banca = await _naTelaDeLancar(tester);
    banca.nucleo
      ..proximosQrs = const QrsDaImagem(textos: ['nota-2'], ilegiveis: 0)
      ..qrs['nota-2'] = QrLido(nota: _nota(data: '2026-12-05', valor: 4730));
    await _lerImagem(tester, banca);
    expect(find.byKey(const Key('dia_suposto')), findsNothing);
    await tocar(tester, find.byKey(const Key('salvar')));
    final salvos = await banca.nucleo.movimentos(
      banca.sessao.espaco,
      const FiltroDeMovimentos(limite: 50),
    );
    expect(
      salvos.any((m) => m.valor == -4730 && m.data == '2026-12-05'),
      isTrue,
    );
  });

  testWidgets('o primeiro QR recusado nao impede o seguinte de servir', (
    tester,
  ) async {
    final banca = await _naTelaDeLancar(tester);
    banca.nucleo
      ..proximosQrs = const QrsDaImagem(
        textos: ['propaganda', 'pix-1'],
        ilegiveis: 0,
      )
      ..qrs['pix-1'] = const QrLido(pix: _pix);
    await _lerImagem(tester, banca);
    expect(_linha(tester), 'PADARIA EXEMPLO');
  });

  testWidgets('cada falha da imagem diz o motivo e nao mexe na tela', (
    tester,
  ) async {
    final banca = await _naTelaDeLancar(tester);
    // sem QR
    await _lerImagem(tester, banca);
    expect(find.text('Nenhum QR Code nessa imagem.'), findsOneWidget);
    // QR achado mas ilegivel
    banca.nucleo.proximosQrs = const QrsDaImagem(textos: [], ilegiveis: 1);
    await _lerImagem(tester, banca);
    expect(find.textContaining('foto mais nítida'), findsOneWidget);
    // QR que nao e' Pix nem nota: o motivo do nucleo
    banca.nucleo.proximosQrs = const QrsDaImagem(
      textos: ['site'],
      ilegiveis: 0,
    );
    await _lerImagem(tester, banca);
    expect(
      find.text('Esse QR Code não é de um Pix nem de uma nota fiscal.'),
      findsOneWidget,
    );
    // bytes que nao sao imagem
    banca.abrirFoto = (_) async => throw Exception('nao e imagem');
    await _lerImagem(tester, banca);
    expect(find.text('Não deu para abrir essa imagem.'), findsOneWidget);
    // desistir do seletor: nada muda, nada vai ao nucleo
    final lidas = banca.nucleo.imagensLidas.length;
    await tocar(tester, find.byKey(const Key('lerQr')));
    expect(banca.nucleo.imagensLidas.length, lidas);
    expect(_linha(tester), '');
    expect(_valorNaTela(tester), isNot(contains('42')));
  });

  testWidgets('alterar um lancamento nao oferece ler QR', (tester) async {
    final banca = await _naTelaDeLancar(tester);
    banca.nucleo
      ..proximosQrs = const QrsDaImagem(textos: ['pix-1'], ilegiveis: 0)
      ..qrs['pix-1'] = const QrLido(pix: _pix);
    await _lerImagem(tester, banca);
    await tocar(tester, find.byKey(const Key('salvar')));
    await tocar(tester, find.text('PADARIA EXEMPLO').first);
    expect(find.text('Alterar'), findsOneWidget);
    expect(find.byKey(const Key('lerQr')), findsNothing);
  });
}

void _leitorDeQuadros() {
  group('LeitorDeQuadros', () {
    late NucleoDeMentira nucleo;
    late DateTime agora;
    late LeitorDeQuadros leitor;
    final y = Uint8List(12);

    setUp(() {
      nucleo = NucleoDeMentira();
      agora = DateTime(2026, 12, 14, 10);
      leitor = LeitorDeQuadros(nucleo, agora: () => agora);
    });

    test('quadro sem QR: nulo e nada a dizer', () async {
      expect(await leitor.quadro(y, 4, 3, 4), isNull);
      expect(nucleo.imagensLidas, [(4, 3, 4, 12)]);
    });

    test('QR lido volta; o recusado volta o motivo', () async {
      nucleo
        ..proximosQrs = const QrsDaImagem(textos: ['site'], ilegiveis: 0)
        ..qrs['pix-1'] = const QrLido(pix: _pix);
      final recusa = await leitor.quadro(y, 4, 3, 4);
      expect(
        recusa?.aviso,
        'Esse QR Code não é de um Pix nem de uma nota fiscal.',
      );
      agora = agora.add(const Duration(seconds: 1));
      nucleo.proximosQrs = const QrsDaImagem(textos: ['pix-1'], ilegiveis: 0);
      final lido = await leitor.quadro(y, 4, 3, 4);
      expect(lido?.lido, const QrLido(pix: _pix));
    });

    test(
      'quadro antes do intervalo e quadro com outro em leitura sao pulados',
      () async {
        await leitor.quadro(y, 4, 3, 4);
        agora = agora.add(const Duration(milliseconds: 100));
        expect(await leitor.quadro(y, 4, 3, 4), isNull);
        expect(nucleo.imagensLidas, hasLength(1), reason: 'antes do intervalo');
        agora = agora.add(const Duration(milliseconds: 200));
        await leitor.quadro(y, 4, 3, 4);
        expect(nucleo.imagensLidas, hasLength(2), reason: 'passou o intervalo');
        // sem intervalo, so' a leitura em curso barra
        final livre = LeitorDeQuadros(nucleo, intervalo: Duration.zero);
        final primeiro = livre.quadro(y, 4, 3, 4);
        final segundo = livre.quadro(y, 4, 3, 4);
        expect(await segundo, isNull);
        await primeiro;
        expect(
          nucleo.imagensLidas,
          hasLength(3),
          reason: 'o 2o chegou ocupado',
        );
        await livre.quadro(y, 4, 3, 4);
        expect(nucleo.imagensLidas, hasLength(4), reason: 'livre de novo');
      },
    );

    test(
      'o passo do quadro (bytes de sobra na linha) chega ao nucleo',
      () async {
        await leitor.quadro(Uint8List(5 * 2 + 4), 4, 3, 5);
        expect(nucleo.imagensLidas.single, (4, 3, 5, 14));
      },
    );

    test('falha do nucleo sobe e solta o leitor', () async {
      await expectLater(
        leitor.quadro(Uint8List(2), 4, 3, 4),
        throwsA(isA<Falha>()),
      );
      agora = agora.add(const Duration(seconds: 1));
      expect(await leitor.quadro(y, 4, 3, 4), isNull);
    });
  });
}

void _notaELoja() {
  testWidgets('a loja aprende com o lancamento e a mesma nota avisa', (
    tester,
  ) async {
    final banca = await _naTelaDeLancar(tester);
    final mercado = await banca.nucleo.salvarCategoria(
      banca.sessao.espaco,
      null,
      const DadosDaCategoria(
        nome: 'Mercado',
        natureza: NaturezaDaCategoria.despesa,
        arquivada: false,
      ),
    );
    await banca.sessao.depoisDeGravar();
    banca.nucleo
      ..proximosQrs = const QrsDaImagem(textos: ['nota-1'], ilegiveis: 0)
      ..qrs['nota-1'] = QrLido(nota: _nota(data: '2026-12-05', valor: 4730));
    await _lerImagem(tester, banca);
    // 1a vez: a descricao do CNPJ; salvo, a nota fica lembrada
    expect(_linha(tester), 'Nota fiscal 11.222.333/0001-81');
    await tocar(tester, find.byKey(const Key('salvar')));
    final lembrada = banca.nucleo.notasLidas['3' * 44];
    expect(lembrada, isNotNull);
    // quem usa renomeia e poe a categoria: a loja aprende
    final salvo = (await banca.nucleo.movimentos(
      banca.sessao.espaco,
      const FiltroDeMovimentos(limite: 50),
    )).firstWhere((m) => m.id == lembrada!.$3);
    await banca.nucleo.salvarLancamento(
      banca.sessao.espaco,
      salvo.id,
      DadosDoLancamento(
        conta: salvo.conta,
        categoria: mercado.id,
        valor: salvo.valor,
        data: salvo.data,
        descricao: 'Padaria do bairro',
      ),
    );
    await banca.sessao.depoisDeGravar();
    // a mesma nota de novo: avisa e preenche com a loja
    await tocar(tester, find.byKey(const Key('lancar')));
    banca.nucleo.proximosQrs = const QrsDaImagem(
      textos: ['nota-1'],
      ilegiveis: 0,
    );
    await _lerImagem(tester, banca);
    expect(_linha(tester), 'Padaria do bairro');
    expect(find.textContaining('já foi lançada'), findsOneWidget);
    // a categoria da loja veio junto: o lancamento novo sai com ela
    final ids = {
      for (final m in await banca.nucleo.movimentos(
        banca.sessao.espaco,
        const FiltroDeMovimentos(limite: 50),
      ))
        m.id,
    };
    await tocar(tester, find.byKey(const Key('salvar')));
    final novo = (await banca.nucleo.movimentos(
      banca.sessao.espaco,
      const FiltroDeMovimentos(limite: 50),
    )).firstWhere((m) => !ids.contains(m.id));
    expect((novo.descricao, novo.categoria), ('Padaria do bairro', mercado.id));
    // a nota agora aponta para o lancamento novo
    expect(banca.nucleo.notasLidas['3' * 44]!.$3, novo.id);
  });

  testWidgets('sem conferir a nota, a tela diz (revisao 3dc1584)', (
    tester,
  ) async {
    final banca = await _naTelaDeLancar(tester);
    banca.nucleo
      ..proximosQrs = const QrsDaImagem(textos: ['nota-1'], ilegiveis: 0)
      ..qrs['nota-1'] = QrLido(nota: _nota(data: '2026-12-05', valor: 4730))
      ..falhaAoConferirNota = 'banco.falha';
    await _lerImagem(tester, banca);
    expect(_linha(tester), 'Nota fiscal 11.222.333/0001-81');
    expect(find.textContaining('Não deu para conferir'), findsOneWidget);
  });

  testWidgets('falha ao lembrar a nota nao impede o lancamento salvo', (
    tester,
  ) async {
    final banca = await _naTelaDeLancar(tester);
    banca.nucleo
      ..proximosQrs = const QrsDaImagem(textos: ['nota-1'], ilegiveis: 0)
      ..qrs['nota-1'] = QrLido(nota: _nota(data: '2026-12-05', valor: 4730))
      ..falhaAoLembrarNota = 'banco.falha';
    final antes = (await banca.nucleo.movimentos(
      banca.sessao.espaco,
      const FiltroDeMovimentos(limite: 50),
    )).length;
    await _lerImagem(tester, banca);
    await tocar(tester, find.byKey(const Key('salvar')));
    expect(find.byKey(const Key('salvar')), findsNothing, reason: 'saiu');
    final depois = (await banca.nucleo.movimentos(
      banca.sessao.espaco,
      const FiltroDeMovimentos(limite: 50),
    )).length;
    expect(depois, antes + 1);
    expect(banca.nucleo.notasLidas, isEmpty);
  });
}

void _verANota() {
  test('endereco da nota: so http(s), sem usuario, sem barra invertida', () {
    expect(
      enderecoDaNota('https://www.nfce.fazenda.sp.gov.br/qrcode?p=1|3|1')
          .toString(),
      'https://www.nfce.fazenda.sp.gov.br/qrcode?p=1%7C3%7C1',
    );
    expect(
      enderecoDaNota('www.nfce.fazenda.sp.gov.br/qrcode?p=1')?.host,
      'www.nfce.fazenda.sp.gov.br',
    );
    expect(enderecoDaNota('HTTP://WWW.SEFAZ.EXEMPLO.COM.BR/x')?.scheme, 'http');
    expect(
      enderecoDaNota(r'https://www.w3.org\@sefaz.exemplo.com.br/x'),
      isNull,
    );
    expect(
      enderecoDaNota('https://usuario:senha@sefaz.exemplo.com.br/x'),
      isNull,
    );
    expect(enderecoDaNota('javascript:alert(1)'), isNull);
  });

  testWidgets('a nota oferece ver no site; o Pix nao', (tester) async {
    final banca = await _naTelaDeLancar(tester);
    const url = 'https://www.nfce.fazenda.sp.gov.br/qrcode?p=1|3|1';
    banca.nucleo
      ..proximosQrs = const QrsDaImagem(textos: [url], ilegiveis: 0)
      ..qrs[url] = QrLido(nota: _nota());
    await _lerImagem(tester, banca);
    await tocar(tester, find.byKey(const Key('ver_nota')));
    expect(banca.enderecosAbertos.single.host, 'www.nfce.fazenda.sp.gov.br');
    // o navegador que nao abre avisa
    banca.abreEndereco = false;
    await tocar(tester, find.byKey(const Key('ver_nota')));
    expect(find.text('Não deu para abrir o navegador.'), findsOneWidget);
    // o Pix lido depois tira o botao
    banca.nucleo
      ..proximosQrs = const QrsDaImagem(textos: ['pix-1'], ilegiveis: 0)
      ..qrs['pix-1'] = const QrLido(pix: _pix);
    await _lerImagem(tester, banca);
    expect(find.byKey(const Key('ver_nota')), findsNothing);
  });
}
