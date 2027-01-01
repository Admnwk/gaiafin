// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

/// O que os testes de tela dividem: o aplicativo sobre o nucleo de mentira e os gestos.
library;

import 'dart:async';
import 'dart:typed_data';

import 'package:flutter_test/flutter_test.dart';
import 'package:gaiafin/aplicativo.dart';
import 'package:gaiafin/arquivo.dart';
import 'package:gaiafin/backup.dart';
import 'package:gaiafin/janela.dart';
import 'package:gaiafin/nucleo.dart' show Falha;
import 'package:gaiafin/preferencias.dart';
import 'package:gaiafin/qr.dart';
import 'package:gaiafin/sessao.dart';
import 'package:material_ui/material_ui.dart';

import 'nucleo_de_mentira.dart';
import 'avisos_de_mentira.dart';
import 'nucleo_hostil.dart';

export 'nucleo_de_mentira.dart';

const String pin = '13579024';

/// O seletor de arquivos do teste: devolve o [proximo] (e o esquece); sem ele, quem usa desistiu.
class ArquivosDeMentira implements EscolherArquivo {
  Uint8List? proximo;
  int pedidos = 0;

  /// O que os arquivos soltos na janela tem, pelo caminho; o que nao esta' aqui nao se deixa ler.
  final soltos = <String, Uint8List>{};

  @override
  Future<Uint8List> extratoSolto(String caminho) async =>
      soltos[caminho] ??
      (throw const Falha(codigo: 'arquivo.falha', esperaS: 0));

  @override
  Future<Uint8List?> extrato() async {
    pedidos++;
    final arquivo = proximo;
    proximo = null;
    return arquivo;
  }

  /// A proxima imagem que o seletor devolve (e esquece); sem ela, quem usa desistiu.
  Uint8List? proximaImagem;

  @override
  Future<Uint8List?> imagem() async {
    pedidos++;
    final imagem = proximaImagem;
    proximaImagem = null;
    return imagem;
  }
}

/// O destino do backup do teste: pastas na memoria. [proximaPasta] e [proximoBackup] sao o que o seletor devolve
/// (e esquece); sem eles, quem usa desistiu.
class DestinoDeMentira implements DestinoDoBackup {
  DestinoDeMentira(this._agora);

  final DateTime Function() _agora;

  /// Os arquivos de cada pasta: nome -> (bytes, quando).
  final pastas = <String, Map<String, (Uint8List, int)>>{};
  String? proximaPasta;
  Uint8List? proximoBackup;

  /// O codigo da falha que a proxima gravacao lanca.
  String? falhaAoGravar;

  /// O que a proxima leitura devolve no lugar do gravado (o arquivo estragou no caminho).
  Uint8List? lidoNoLugar;

  /// Quem usa desiste do seletor do exportar.
  bool desistirDeExportar = false;

  /// O seletor do exportar fica aberto ate' completar.
  Completer<void>? seguraExportar;
  final exportados = <(String, Uint8List)>[];

  Map<String, (Uint8List, int)> _da(String pasta) =>
      pastas[pasta] ??
      (throw const Falha(codigo: 'backup.pasta_perdida', esperaS: 0));

  @override
  Future<String?> escolherPasta() async {
    final pasta = proximaPasta;
    proximaPasta = null;
    if (pasta != null) pastas.putIfAbsent(pasta, () => {});
    return pasta;
  }

  /// Lancado (uma vez) pela proxima conferencia da pasta.
  Object? excecaoNaValidacao;

  @override
  Future<bool> pastaValida(String pasta) async {
    final excecao = excecaoNaValidacao;
    if (excecao != null) {
      excecaoNaValidacao = null;
      throw excecao;
    }
    return pastas.containsKey(pasta);
  }

  @override
  Future<String> gravar(String pasta, String nome, Uint8List bytes) async {
    final arquivos = _da(pasta);
    final falha = falhaAoGravar;
    if (falha != null) {
      falhaAoGravar = null;
      throw Falha(codigo: falha, esperaS: 0);
    }
    var livre = nome;
    for (var n = 1; arquivos.containsKey(livre); n++) {
      livre = nome.replaceFirst(extensaoDoBackup, ' ($n)$extensaoDoBackup');
    }
    arquivos[livre] = (
      Uint8List.fromList(bytes),
      _agora().millisecondsSinceEpoch,
    );
    return livre;
  }

  /// O codigo da falha que a proxima leitura lanca.
  String? falhaAoLer;

  @override
  Future<Uint8List> ler(String pasta, String nome) async {
    final falha = falhaAoLer;
    if (falha != null) {
      falhaAoLer = null;
      throw Falha(codigo: falha, esperaS: 0);
    }
    final trocado = lidoNoLugar;
    if (trocado != null) {
      lidoNoLugar = null;
      return trocado;
    }
    final arquivo = _da(pasta)[nome];
    if (arquivo == null) throw const Falha(codigo: 'arquivo.falha', esperaS: 0);
    return arquivo.$1;
  }

  @override
  Future<List<BackupNaPasta>> listar(String pasta) async => [
    for (final MapEntry(:key, :value) in _da(pasta).entries)
      if (nomeDeBackup(key)) BackupNaPasta(key, value.$2),
  ];

  @override
  Future<void> apagar(String pasta, String nome) async =>
      _da(pasta).remove(nome);

  @override
  Future<bool> exportar(String nomeSugerido, Uint8List bytes) async {
    await seguraExportar?.future;
    if (desistirDeExportar) return false;
    exportados.add((nomeSugerido, bytes));
    return true;
  }

  @override
  Future<Uint8List?> escolherBackup() async {
    final bytes = proximoBackup;
    proximoBackup = null;
    return bytes;
  }
}

/// O aplicativo montado sobre o nucleo de mentira, com o relogio na mao do teste.
class Banca {
  Banca({bool biometria = false, this.janela})
    : cofre = CofreDeMentira(pronto: biometria) {
    preferencias = Preferencias(armazem);
    // a sessao fala com o nucleo pelo hostil (respostas fora de ordem); o teste le o de mentira direto
    sessao = Sessao(
      nucleo: hostil,
      cofre: cofre,
      preferencias: preferencias,
      arquivos: arquivos,
      destino: destino,
      avisos: avisos,
      janela: janela,
      agora: () => agora,
      abrirFoto: (foto) => abrirFoto(foto),
      abrirEndereco: (endereco) async {
        enderecosAbertos.add(endereco);
        return abreEndereco;
      },
    );
  }

  /// A janela do computador; sem ela, como no telefone.
  final Janela? janela;

  /// Os enderecos que o aplicativo mandou abrir no navegador, e se o navegador abre.
  final enderecosAbertos = <Uri>[];
  bool abreEndereco = true;

  /// O decodificador da foto do teste: os bytes viram uma imagem de 1 linha; o teste troca para falhar.
  Future<Luminancia> Function(Uint8List foto) abrirFoto = (foto) async =>
      Luminancia(foto, foto.length, 1);

  /// A fila de avisos do aparelho; desligada (como no Windows) ate' o teste ligar.
  final avisos = AvisosDeMentira();

  late final destino = DestinoDeMentira(() => agora);

  final nucleo = NucleoDeMentira();

  /// Por onde a sessao fala com ele; o teste segura as respostas.
  late final hostil = NucleoHostil(nucleo);
  final arquivos = ArquivosDeMentira();
  final CofreDeMentira cofre;
  final armazem = ArmazemDeMentira();
  late final Preferencias preferencias;
  late final Sessao sessao;
  DateTime agora = DateTime(2026, 12, 14, 10);
}

/// Monta o aplicativo. Com [comBanco] o aparelho ja' passou pela primeira abertura e esta' bloqueado; com [senha],
/// a guarda e' de senha, e nao de PIN.
Future<Banca> montar(
  WidgetTester tester, {
  Size tamanho = const Size(390, 844),
  bool comBanco = false,
  bool biometria = false,
  String? senha,
  Janela? janela,
}) async {
  tester.view.physicalSize = tamanho;
  tester.view.devicePixelRatio = 1;
  addTearDown(tester.view.reset);
  final banca = Banca(biometria: biometria, janela: janela);
  if (comBanco) {
    await banca.sessao.criar(senha ?? pin, senha == null ? .pin : .senha);
    await banca.nucleo.fechar();
  }
  await tester.pumpWidget(Aplicativo(sessao: banca.sessao));
  await banca.sessao.iniciar();
  await tester.pumpAndSettle();
  return banca;
}

/// O texto mostrado pelo widget da chave (ele mesmo, ou o texto dentro dele).
String? textoDe(WidgetTester tester, String chave) {
  final achado = find.byKey(Key(chave));
  final widget = tester.widget(achado);
  if (widget is Text) return widget.data;
  return tester
      .widget<Text>(find.descendant(of: achado, matching: find.byType(Text)))
      .data;
}

/// O aplicativo sai da tela e volta, passando pelos estados que o sistema passa.
Future<void> sairEVoltar(
  WidgetTester tester,
  Banca banca,
  Duration fora,
) async {
  for (final estado in <AppLifecycleState>[.inactive, .hidden, .paused]) {
    tester.binding.handleAppLifecycleStateChanged(estado);
  }
  banca.agora = banca.agora.add(fora);
  for (final estado in <AppLifecycleState>[.hidden, .inactive, .resumed]) {
    tester.binding.handleAppLifecycleStateChanged(estado);
  }
  await tester.pumpAndSettle();
}

Future<void> digitar(WidgetTester tester, String digitos) async {
  for (final digito in digitos.split('')) {
    await tester.tap(find.byKey(Key('tecla_$digito')));
    await tester.pump();
  }
  await tester.pumpAndSettle();
}

/// A primeira rolagem da tela que nao e' a das faixas de aviso do alto.
Finder primeiraLista() {
  final faixas = find
      .descendant(
        of: find.byKey(const Key('faixas')),
        matching: find.byType(Scrollable),
      )
      .evaluate()
      .toSet();
  return find
      .byElementPredicate((e) => e.widget is Scrollable && !faixas.contains(e))
      .first;
}

/// Toca no alvo. Se ele esta' numa lista e ainda nao foi montado, rola ate' ele aparecer.
Future<void> tocar(WidgetTester tester, Finder alvo) async {
  if (alvo.evaluate().isEmpty) {
    await tester.scrollUntilVisible(alvo, 120, scrollable: primeiraLista());
  }
  // so' rola se o toque nao alcanca o alvo (fora da tela, ou embaixo do pe' fixo): rolar sempre tiraria da vista
  // o que o teste olha em seguida
  final ponto = tester.getCenter(alvo);
  final caixa = tester.renderObject(alvo);
  final alcanca =
      (Offset.zero & tester.view.physicalSize).contains(ponto) &&
      tester.hitTestOnBinding(ponto).path.any((e) => e.target == caixa);
  if (!alcanca) {
    await tester.ensureVisible(alvo);
    await tester.pumpAndSettle();
  }
  await tester.tap(alvo);
  await tester.pumpAndSettle();
}

/// Escreve num campo e deixa passar a pausa que as telas esperam antes de ler o texto.
Future<void> escrever(WidgetTester tester, Key campo, String texto) async {
  await tester.enterText(find.byKey(campo), texto);
  await tester.pump(const Duration(milliseconds: 300));
  await tester.pumpAndSettle();
}

/// Responde a conferencia da frase: acha as posicoes pedidas e toca a palavra de cada uma.
Future<void> conferirFrase(WidgetTester tester, {int errar = 0}) async {
  final palavras = fraseDeMentira.split(' ');
  var erradas = errar;
  for (var n = 1; n <= palavras.length; n++) {
    if (find.text('Palavra $n').evaluate().isEmpty) continue;
    var escolha = find.byKey(Key('opcao_${n}_${palavras[n - 1]}'));
    if (erradas > 0) {
      erradas--;
      escolha = find
          .byWidgetPredicate(
            (w) =>
                w is ChoiceChip &&
                '${w.key}'.contains("opcao_${n}_") &&
                !'${w.key}'.contains(palavras[n - 1]),
          )
          .first;
    }
    await tocar(tester, escolha);
  }
  await tocar(tester, find.text('Conferir'));
}

Future<void> primeiraAbertura(WidgetTester tester) async {
  await tocar(tester, find.text('Começar'));
  await digitar(tester, pin);
  await digitar(tester, pin);
  await tocar(tester, find.text('Anotei as 24 palavras'));
  await conferirFrase(tester);
}
