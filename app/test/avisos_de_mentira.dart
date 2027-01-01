// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

import 'dart:async';

import 'package:gaiafin/avisos.dart';
import 'package:gaiafin/nucleo.dart';

/// A fila de avisos do aparelho, na memoria: o que `Fila.kt` e `Avisos.kt` fazem, para os testes da sessao e da
/// tela. Desligada por padrao (o aparelho sem avisos, como o Windows): o teste liga com [existe].
class AvisosDeMentira implements AvisosDoAparelho {
  @override
  bool existe = false;

  bool temAcesso = false;

  /// Quantas vezes a tela pediu o ajuste do sistema; [ajusteExiste] falso faz o aparelho nao ter a tela.
  int ajustesAbertos = 0;
  bool ajusteExiste = true;

  /// Lancado ao pedir o ajuste.
  Object? falhaNoAjuste;

  /// O que o leitor do aparelho guardaria agora (a lista que a sessao repetiu do banco).
  List<String> ligados = const [];

  final vistosNoAparelho = <AplicativoVisto>[];

  /// A fila, cada aviso com o numero dele.
  final fila = <(int, AvisoDoAparelho)>[];
  int _proximo = 1;
  int perdidos = 0;
  bool recomecada = false;

  /// O codigo da falha que a proxima leitura da fila lanca.
  String? falhaAoLer;

  /// O leitor do aparelho recebe um aviso: guarda so' o de aplicativo ligado, como o `Leitor.kt`.
  void chegou(AvisoDoAparelho aviso) {
    if (!vistosNoAparelho.any((v) => v.pacote == aviso.pacote)) {
      vistosNoAparelho.add(
        AplicativoVisto(pacote: aviso.pacote, rotulo: aviso.pacote),
      );
    }
    if (!ligados.contains(aviso.pacote)) return;
    fila.add((_proximo++, aviso));
  }

  @override
  Future<bool> acesso() async => temAcesso;

  @override
  Future<bool> abrirAjuste() async {
    final falha = falhaNoAjuste;
    if (falha != null) throw falha;
    if (!ajusteExiste) return false;
    ajustesAbertos++;
    return true;
  }

  /// Preenchido, o proximo [ligar] espera ele completar antes de gravar a lista (a gravacao atrasada no aparelho).
  Completer<void>? segurarLigar;

  @override
  Future<void> ligar(List<String> pacotes) async {
    final segurar = segurarLigar;
    if (segurar != null) {
      segurarLigar = null;
      await segurar.future;
    }
    ligados = [...pacotes];
  }

  @override
  Future<List<AplicativoVisto>> vistos() async => [...vistosNoAparelho];

  /// Preenchido, o proximo [ler] espera ele completar antes de devolver a fila (a entrega parada no meio).
  Completer<void>? segurarLer;

  @override
  Future<FilaDosAvisos> ler() async {
    final segurar = segurarLer;
    if (segurar != null) {
      segurarLer = null;
      await segurar.future;
    }
    final falha = falhaAoLer;
    if (falha != null) {
      falhaAoLer = null;
      throw Falha(codigo: falha, esperaS: 0);
    }
    return FilaDosAvisos(
      avisos: [for (final (_, a) in fila) a],
      perdidos: perdidos,
      recomecada: recomecada,
      recibo: (fila.isEmpty ? 0 : fila.last.$1, perdidos, recomecada),
    );
  }

  /// O codigo da falha que o proximo [apagar] lanca.
  String? falhaAoApagar;

  @override
  Future<void> apagar(Object recibo) async {
    final falha = falhaAoApagar;
    if (falha != null) {
      falhaAoApagar = null;
      throw Falha(codigo: falha, esperaS: 0);
    }
    final (ate, p, r) = recibo as (int, int, bool);
    fila.removeWhere((e) => e.$1 <= ate);
    perdidos = (perdidos - p).clamp(0, perdidos);
    recomecada = recomecada && !r;
  }
}

/// Um aviso de compra do aplicativo [pacote], com o texto que o leitor de mentira entende.
AvisoDoAparelho avisoDeCompra({
  String pacote = 'br.exemplo.banco',
  String chave = '0|br.exemplo.banco|1',
  int quandoMs = 1797325200000,
  String data = '2026-12-14',
  String texto = 'Compra de R\$ 42,90 aprovada em PADARIA BOM DIA',
}) => AvisoDoAparelho(
  pacote: pacote,
  chave: chave,
  quandoMs: quandoMs,
  data: data,
  titulo: 'Compra aprovada',
  texto: texto,
);
