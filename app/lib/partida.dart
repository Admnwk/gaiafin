// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

import 'dart:async';
import 'dart:io';

import 'package:material_ui/material_ui.dart';

import 'aplicativo.dart';
import 'sessao.dart';
import 'tema.dart';

/// O aplicativo ja' esta' aberto nesta pasta de dados, em outra janela.
class AbertoEmOutraJanela implements Exception {
  const AbertoEmOutraJanela();
}

/// Os codigos do sistema para "outro programa esta' com o arquivo": 32 e 33 no Windows; 11, 13 e 35 nos outros.
bool _comOutro(FileSystemException erro) =>
    (Platform.isWindows ? const {32, 33} : const {11, 13, 35}).contains(
      erro.osError?.errorCode,
    );

/// Reserva a [pasta] dos dados para este programa: dois abertos ao mesmo tempo disputavam as preferencias e o backup. A
/// reserva e' do sistema e cai com o programa, mesmo morto no meio; quem chama guarda o que volta, porque ela sai junto
/// com ele. Lanca [AbertoEmOutraJanela] se outro programa esta' com ela. No disco que nao sabe reservar (alguns de rede)
/// o aplicativo abre assim mesmo, sem a reserva.
Future<RandomAccessFile> reservarPasta(
  String pasta, {
  Future<void> Function(RandomAccessFile arquivo) reservar = _reservar,
}) async {
  final arquivo = await File('$pasta${Platform.pathSeparator}aberto.trava')
      .open(mode: FileMode.append);
  try {
    await reservar(arquivo);
  } on FileSystemException catch (erro) {
    // CALADO-OK: sem a reserva o aplicativo so' deixa de avisar que ja' esta' aberto; recusar aqui trancaria os dados
    if (!_comOutro(erro)) return arquivo;
    await arquivo.close();
    throw const AbertoEmOutraJanela();
  }
  return arquivo;
}

Future<void> _reservar(RandomAccessFile arquivo) => arquivo.lock();

/// O que dizer de uma partida que falhou, sem caminho nem nome tecnico.
String textoDaPartida(Object erro) => switch (erro) {
  AbertoEmOutraJanela() => 'O gaiafin já está aberto em outra janela.',
  FileSystemException() => 'A pasta dos seus dados não abriu. Se ela fica em outro disco ou pen drive, confira se está conectado.',
  _ => 'O aplicativo não ligou. Se acontecer de novo, instale outra vez: os seus dados não mudam.',
};

/// A primeira tela, enquanto o aplicativo liga: o que falha antes de haver sessao aparece aqui. Sem ela o programa ficava
/// rodando sem janela nenhuma.
class Partida extends StatefulWidget {
  const Partida({super.key, required this.ligar});

  /// Abre o nucleo e as preferencias. Pode ser chamada de novo depois de falhar.
  final Future<Sessao> Function() ligar;

  @override
  State<Partida> createState() => _EstadoDaPartida();
}

class _EstadoDaPartida extends State<Partida> {
  Sessao? _sessao;
  Object? _erro;
  bool _ligando = false;

  @override
  void initState() {
    super.initState();
    unawaited(_ligar());
  }

  Future<void> _ligar() async {
    if (_ligando) return;
    _ligando = true;
    try {
      final sessao = await widget.ligar();
      if (!mounted) return;
      setState(() => _sessao = sessao);
      unawaited(sessao.iniciar());
    } on Object catch (erro, pilha) {
      if (erro is! AbertoEmOutraJanela) {
        FlutterError.reportError(
          FlutterErrorDetails(
            exception: erro,
            stack: pilha,
            library: 'gaiafin',
            context: ErrorDescription('ao ligar'),
          ),
        );
      }
      if (mounted) setState(() => _erro = erro);
    } finally {
      _ligando = false;
    }
  }

  @override
  Widget build(BuildContext context) {
    final sessao = _sessao;
    if (sessao != null) return Aplicativo(sessao: sessao);
    final erro = _erro;
    return MaterialApp(
      title: 'gaiafin',
      debugShowCheckedModeBanner: false,
      theme: temaDe(.light),
      darkTheme: temaDe(.dark),
      home: Scaffold(
        body: Center(
          child: erro == null
              ? const CircularProgressIndicator()
              : Padding(
                  padding: const .all(24),
                  child: Column(
                    mainAxisSize: .min,
                    children: [
                      Text(
                        textoDaPartida(erro),
                        key: const Key('falha_na_partida'),
                        textAlign: .center,
                      ),
                      const SizedBox(height: 12),
                      FilledButton(
                        key: const Key('ligar_de_novo'),
                        onPressed: () {
                          setState(() => _erro = null);
                          unawaited(_ligar());
                        },
                        child: const Text('Tentar de novo'),
                      ),
                    ],
                  ),
                ),
        ),
      ),
    );
  }
}
