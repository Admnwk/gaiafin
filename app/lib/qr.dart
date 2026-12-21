// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

import 'dart:typed_data';
import 'dart:ui' as ui;

import 'formatos.dart';
import 'nucleo.dart';
import 'textos.dart';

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

/// O resultado de procurar o QR: o que foi lido, ou o que dizer a quem usa.
class LeituraDoQr {
  const LeituraDoQr.lido(QrLido this.lido, String this.texto) : aviso = null;
  const LeituraDoQr.aviso(String this.aviso) : lido = null, texto = null;

  final QrLido? lido;

  /// O texto do QR lido (o endereco da nota fica para o "Ver a nota no site").
  final String? texto;
  final String? aviso;
}

/// O endereco da consulta da nota, para abrir no navegador: so' http(s), sem usuario no endereco e sem barra
/// invertida (o nucleo ja' conferiu o host na lista das Secretarias; aqui so' se recusa a forma que o navegador
/// leria diferente). `null` se nao servir.
Uri? enderecoDaNota(String texto) {
  final t = texto.trim();
  if (t.contains('\\')) return null;
  final comEsquema = RegExp(r'^https?://', caseSensitive: false).hasMatch(t)
      ? t
      : ['https', t].join('://');
  final uri = Uri.tryParse(comEsquema);
  if (uri == null ||
      !(uri.scheme == 'http' || uri.scheme == 'https') ||
      uri.host.isEmpty ||
      uri.userInfo.isNotEmpty) {
    return null;
  }
  return uri;
}

/// Sem QR achado na imagem.
const semQr = 'Nenhum QR Code nessa imagem.';

/// QR achado e nao lido.
const qrIlegivel =
    'O QR Code da imagem não deu para ler: tente uma foto mais nítida e mais perto.';

/// O primeiro dos QR achados que for Pix ou nota; se nenhum servir, o motivo da recusa do primeiro.
Future<LeituraDoQr> lerOsQrs(Nucleo nucleo, QrsDaImagem achado) async {
  if (achado.textos.isEmpty) {
    return LeituraDoQr.aviso(achado.ilegiveis > 0 ? qrIlegivel : semQr);
  }
  Falha? recusa;
  for (final texto in achado.textos) {
    try {
      return LeituraDoQr.lido(await nucleo.lerQr(texto), texto);
    } on Falha catch (f) {
      recusa ??= f;
    }
  }
  return LeituraDoQr.aviso(textoDaFalha(recusa!));
}

/// Le os quadros da camera, um de cada vez e no maximo um a cada [intervalo]: o quadro que chega com outro em
/// leitura e' descartado (a camera manda ~30 por segundo).
class LeitorDeQuadros {
  LeitorDeQuadros(
    this.nucleo, {
    this.intervalo = const Duration(milliseconds: 250),
    DateTime Function()? agora,
  }) : _agora = agora ?? DateTime.now;

  final Nucleo nucleo;
  final Duration intervalo;
  final DateTime Function() _agora;
  bool _ocupado = false;
  DateTime? _ultimo;

  /// O plano de luminancia de um quadro (`passo` bytes por linha). `null` se o quadro foi pulado ou nao tem QR;
  /// senao o QR lido ou o motivo da recusa (o QR ilegivel nao avisa: o proximo quadro tenta de novo).
  Future<LeituraDoQr?> quadro(
    Uint8List luminancia,
    int largura,
    int altura,
    int passo,
  ) async {
    final agora = _agora();
    final ultimo = _ultimo;
    if (_ocupado || (ultimo != null && agora.difference(ultimo) < intervalo)) {
      return null;
    }
    _ocupado = true;
    _ultimo = agora;
    try {
      final achado = await nucleo.qrNaImagem(
        luminancia,
        largura,
        altura,
        passo,
      );
      if (achado.textos.isEmpty) return null;
      return await lerOsQrs(nucleo, achado);
    } finally {
      _ocupado = false;
    }
  }
}
