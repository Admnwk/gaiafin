// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

import 'dart:typed_data';
import 'dart:ui' as ui;

import 'formatos.dart';
import 'nucleo.dart';

/// O maior lado da foto entregue ao leitor: a foto de 12 megapixels do celular cai para uns 3, o QR de um cupom
/// continua com varios pixels por modulo e a leitura nao leva segundos.
const ladoMaximoDaFoto = 2048;

/// Uma imagem em luminancia: um byte por pixel (0 = preto), linha a linha, sem bytes de sobra.
class Luminancia {
  const Luminancia(this.bytes, this.largura, this.altura);

  final Uint8List bytes;
  final int largura;
  final int altura;
}

/// Abre a foto (JPEG, PNG...) e devolve a luminancia, reduzida para caber em [ladoMaximo]. Lanca se os bytes nao
/// forem de uma imagem.
Future<Luminancia> luminanciaDaFoto(
  Uint8List foto, {
  int ladoMaximo = ladoMaximoDaFoto,
}) async {
  final buffer = await ui.ImmutableBuffer.fromUint8List(foto);
  // o codec descarta o buffer
  final codec = await ui.instantiateImageCodecWithSize(
    buffer,
    getTargetSize: (largura, altura) {
      final maior = largura > altura ? largura : altura;
      if (maior <= ladoMaximo) return const ui.TargetImageSize();
      return largura >= altura
          ? ui.TargetImageSize(width: ladoMaximo)
          : ui.TargetImageSize(height: ladoMaximo);
    },
  );
  try {
    final quadro = await codec.getNextFrame();
    final imagem = quadro.image;
    try {
      final rgba = await imagem.toByteData();
      if (rgba == null) throw StateError('imagem sem pixels');
      return Luminancia(
        luminanciaDeRgba(rgba.buffer.asUint8List()),
        imagem.width,
        imagem.height,
      );
    } finally {
      imagem.dispose();
    }
  } finally {
    codec.dispose();
  }
}

/// A luminancia (BT.601, inteira) de pixels RGBA com alfa PRE-multiplicado (o `rawRgba` do `toByteData`); o
/// transparente conta como fundo branco (o print de QR em PNG transparente).
Uint8List luminanciaDeRgba(Uint8List rgba) {
  final saida = Uint8List(rgba.length ~/ 4);
  for (var i = 0, j = 0; j < saida.length; i += 4, j++) {
    final y = (299 * rgba[i] + 587 * rgba[i + 1] + 114 * rgba[i + 2]) ~/ 1000;
    final branco = 255 - rgba[i + 3];
    saida[j] = y + branco > 255 ? 255 : y + branco;
  }
  return saida;
}

/// O que o QR preenche na tela de lancar: nada e' salvo sozinho.
class Preenchido {
  const Preenchido({
    required this.descricao,
    required this.data,
    this.centavos,
    this.aviso,
    this.diaSuposto = false,
  });

  /// A descricao do lancamento.
  final String descricao;

  /// O dia, `AAAA-MM-DD`.
  final String data;

  /// O valor (positivo), quando o QR traz.
  final int? centavos;

  /// O que quem usa precisa saber antes de salvar (por exemplo: digitar o valor).
  final String? aviso;

  /// O QR nao traz o dia e [data] foi suposto: a tela so' salva depois de quem usa escolher o dia (o dia decide a
  /// fatura do cartao).
  final bool diaSuposto;
}

/// O lancamento que o QR lido sugere. [hoje] e' o dia do aparelho, `AAAA-MM-DD`. `null` se a leitura nao trouxer
/// Pix nem nota (a ponte sempre traz um; o tipo gerado permite os dois vazios).
Preenchido? preenchidoDoQr(QrLido lido, String hoje) {
  final pix = lido.pix;
  if (pix != null) {
    final valor = pix.valor?.toInt();
    return Preenchido(
      descricao: _semEspacosDobrados(pix.recebedor),
      data: hoje,
      centavos: valor,
      aviso: valor == null ? 'O Pix não traz o valor: digite o valor.' : null,
    );
  }
  final nota = lido.nota;
  if (nota == null) return null;
  final valor = nota.valor?.toInt();
  final dia = nota.data;
  // a nota online so' traz o mes: no mes de hoje, o dia e' hoje; em outro mes, o 1o dia dele, e o aviso pede
  // para conferir o dia
  final data = dia ?? (hoje.startsWith(nota.mes) ? hoje : '${nota.mes}-01');
  final falta = [
    if (valor == null) 'digite o valor do cupom',
    if (dia == null) 'confira o dia da compra',
  ];
  return Preenchido(
    descricao: 'Nota fiscal ${cnpj(nota.emitente)}',
    data: data,
    centavos: valor,
    diaSuposto: dia == null,
    aviso: falta.isEmpty
        ? null
        : 'A nota não traz ${valor == null && dia == null
                  ? 'o valor nem o dia'
                  : valor == null
                  ? 'o valor'
                  : 'o dia'} '
              'sem consultar a Secretaria da Fazenda: ${falta.join(' e ')}.',
  );
}

String _semEspacosDobrados(String texto) =>
    texto.trim().replaceAll(RegExp(r'\s+'), ' ');
