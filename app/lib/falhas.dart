// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

/// O registro das falhas inesperadas, num arquivo deste aparelho. Nada sai daqui: quem usa ve, copia e apaga nos Ajustes.
///
/// O arquivo nao e' cifrado, e por isso nao leva nada do que quem usa digitou: da falha ficam a hora, o tipo do erro (ou o
/// codigo, quando e' do nucleo), em que parte do programa foi e por onde ele passou. A mensagem do erro fica de fora: ela
/// pode trazer um pedaco do que estava sendo lido.
library;

import 'dart:async';
import 'dart:convert';
import 'dart:io';

import 'package:flutter/foundation.dart';

import 'nucleo.dart';

/// Uma falha anotada.
@immutable
class FalhaAnotada {
  const FalhaAnotada({
    required this.quando,
    required this.tipo,
    required this.onde,
    required this.pilha,
    this.vezes = 1,
  });

  /// A hora do aparelho na ultima vez, `AAAA-MM-DD HH:MM:SS`.
  final String quando;

  /// O tipo do erro, ou o codigo da [Falha].
  final String tipo;

  /// O que o programa estava fazendo; vazio quando so' se sabe a pilha.
  final String onde;
  final String pilha;

  /// Quantas vezes seguidas a mesma falha veio.
  final int vezes;

  bool _mesmaQue(FalhaAnotada outra) =>
      tipo == outra.tipo && onde == outra.onde && pilha == outra.pilha;

  Map<String, Object?> _paraJson() => {
    'quando': quando,
    'tipo': tipo,
    'onde': onde,
    'pilha': pilha,
    'vezes': vezes,
  };

  static FalhaAnotada? _deJson(Object? valor) => switch (valor) {
    {
      'quando': final String quando,
      'tipo': final String tipo,
      'onde': final String onde,
      'pilha': final String pilha,
      'vezes': final int vezes,
    } =>
      FalhaAnotada(
        quando: quando,
        tipo: tipo,
        onde: onde,
        pilha: pilha,
        vezes: vezes,
      ),
    _ => null,
  };

  /// O texto para copiar.
  String get texto => [
    '$quando  $tipo${vezes > 1 ? '  ($vezes vezes)' : ''}',
    if (onde.isNotEmpty) onde,
    pilha,
  ].join('\n');
}

/// As ultimas falhas: na memoria ate' se saber a pasta, e dai' em diante no arquivo.
class RegistroDeFalhas extends ChangeNotifier {
  RegistroDeFalhas({this._agora = DateTime.now});

  /// Quantas ficam; a mais antiga sai.
  static const int guardadas = 50;

  /// Quantas linhas da pilha ficam: as de cima dizem onde foi.
  static const int linhasDaPilha = 25;

  final DateTime Function() _agora;
  final List<FalhaAnotada> _falhas = [];
  File? _arquivo;
  Future<void>? _gravando;
  bool _ligando = false;

  /// O arquivo que existe e nao se deixou ler: nada se grava por cima dele, a nao ser o [apagar].
  File? _semLer;

  /// O disco recusou a ultima gravacao.
  IOException? _recusa;
  bool _mudou = false;

  /// Da mais nova para a mais antiga.
  List<FalhaAnotada> get falhas => _falhas.reversed.toList();

  /// Passa a guardar em [arquivo], com o que ja' estava nele. Nao lanca: sem registro o aplicativo abre do mesmo jeito.
  Future<void> ligar(File arquivo) async {
    if (_arquivo != null || _ligando) return;
    _ligando = true;
    final antigas = <FalhaAnotada>[];
    try {
      final lidas = jsonDecode(utf8.decode(await arquivo.readAsBytes()));
      if (lidas is List) {
        antigas.addAll([for (final l in lidas) ?FalhaAnotada._deJson(l)]);
      }
    } on PathNotFoundException {
      // CALADO-OK: nenhuma falha anotada ainda
    } on FormatException catch (erro, pilha) {
      // CALADO-OK: o registro ilegivel recomeca vazio, e esta e' a primeira anotada nele
      anotar(erro, pilha, onde: 'ao ler o registro de falhas');
    } on IOException catch (erro, pilha) {
      // CALADO-OK: o que esta' la' pode estar bom, e gravar por cima o perderia. As falhas desta vez ficam so' na memoria, e a
      // tela dos Ajustes as mostra com esta
      _ligando = false;
      _semLer = arquivo;
      anotar(erro, pilha, onde: 'ao abrir o registro de falhas');
      return;
    }
    // so' agora: o que se anotou durante a leitura ficou na memoria, e entra depois das antigas
    _arquivo = arquivo;
    _semLer = null;
    _ligando = false;
    _falhas.insertAll(0, antigas);
    _aparar();
    notifyListeners();
    await _gravar();
  }

  /// Anota a falha. Nao lanca nem espera o disco.
  void anotar(Object erro, StackTrace? pilha, {String onde = ''}) {
    final nova = FalhaAnotada(
      quando: _agora().toString().split('.').first,
      tipo: erro is Falha ? erro.codigo : '${erro.runtimeType}',
      onde: onde,
      pilha: pilha == null
          ? 'sem a pilha'
          : '$pilha'.trimRight().split('\n').take(linhasDaPilha).join('\n'),
    );
    final ultima = _falhas.lastOrNull;
    if (ultima != null && ultima._mesmaQue(nova)) {
      // o erro de desenho se repete a cada quadro: uma linha so', com a conta
      _falhas.last = FalhaAnotada(
        quando: nova.quando,
        tipo: nova.tipo,
        onde: nova.onde,
        pilha: nova.pilha,
        vezes: ultima.vezes + 1,
      );
    } else {
      _falhas.add(nova);
    }
    _aparar();
    _mudou = true;
    // fora do desenho: a falha pode vir do meio de um quadro, onde avisar quem escuta e' proibido
    scheduleMicrotask(notifyListeners);
    unawaited(_gravar());
  }

  /// A gravacao em curso, para o teste esperar por ela.
  @visibleForTesting
  Future<void> get gravacao => _gravando ?? Future<void>.value();

  /// Apaga tudo, tambem do arquivo, pela mesma fila das gravacoes: a falha que chegar no meio fica. A recusa do disco volta a
  /// quem pediu, com o registro como estava.
  Future<void> apagar() async {
    final antes = List.of(_falhas);
    // o que nao se leu tambem sai: a tela diz que o registro esta' vazio, e ele nao pode voltar na proxima abertura
    final semLer = _semLer;
    _arquivo ??= semLer;
    _falhas.clear();
    _mudou = true;
    await _gravar();
    final recusa = _recusa;
    if (recusa != null) {
      if (semLer != null) _arquivo = null;
      _falhas.insertAll(0, antes);
      _aparar();
      notifyListeners();
      throw recusa;
    }
    _semLer = null;
    notifyListeners();
  }

  void _aparar() {
    if (_falhas.length > guardadas) {
      _falhas.removeRange(0, _falhas.length - guardadas);
    }
  }

  /// Uma gravacao de cada vez; o que chega no meio vai junto na seguinte.
  Future<void> _gravar() {
    final arquivo = _arquivo;
    if (arquivo == null || !_mudou) return gravacao;
    return _gravando ??= _gravarTudo(arquivo);
  }

  /// So' com [_mudou]: a primeira volta tem um `await`, e o `finally` roda depois de [_gravando] receber este futuro.
  Future<void> _gravarTudo(File arquivo) async {
    try {
      while (_mudou) {
        _mudou = false;
        _recusa = null;
        final temporario = File('${arquivo.path}.tmp');
        await temporario.writeAsString(
          jsonEncode([for (final f in _falhas) f._paraJson()]),
          flush: true,
        );
        await temporario.rename(arquivo.path);
      }
    } on IOException catch (erro) {
      // CALADO-OK: anotar a falha de anotar nao teria fim; a falha de origem ja' apareceu na tela dela, e esta fica na
      // memoria ate' fechar (a tela dos Ajustes a mostra). A proxima que chegar leva as duas; o [apagar] repassa a recusa
      _mudou = true;
      _recusa = erro;
    } finally {
      _gravando = null;
    }
  }
}

/// O registro do programa.
final registroDeFalhas = RegistroDeFalhas();

/// Anota em [registro] toda falha que ninguem tratou: a do desenho e das telas (`FlutterError`) e a que escapou de um
/// `await` (`PlatformDispatcher`). As duas continuam a sair no console, como antes.
void vigiarFalhas(RegistroDeFalhas registro) {
  final antes = FlutterError.onError;
  FlutterError.onError = (detalhes) {
    antes?.call(detalhes);
    final contexto = detalhes.context;
    registro.anotar(
      detalhes.exception,
      detalhes.stack,
      // o contexto escrito por este programa e' fixo; o do Flutter pode citar o texto que estava na tela
      onde: detalhes.library == 'gaiafin' && contexto != null
          ? '$contexto'
          : '',
    );
  };
  PlatformDispatcher.instance.onError = (erro, pilha) {
    registro.anotar(erro, pilha);
    // `false`: o motor segue com o aviso dele no console
    return false;
  };
}
