// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

/// O que os testes de tela dividem: o aplicativo sobre o nucleo de mentira e os gestos.
library;

import 'dart:typed_data';

import 'package:flutter_test/flutter_test.dart';
import 'package:gaiafin/aplicativo.dart';
import 'package:gaiafin/arquivo.dart';
import 'package:gaiafin/preferencias.dart';
import 'package:gaiafin/sessao.dart';
import 'package:material_ui/material_ui.dart';

import 'nucleo_de_mentira.dart';
import 'nucleo_hostil.dart';

export 'nucleo_de_mentira.dart';

const String pin = '13579024';

/// O seletor de arquivos do teste: devolve o [proximo] (e o esquece); sem ele, quem usa desistiu.
class ArquivosDeMentira implements EscolherArquivo {
  Uint8List? proximo;
  int pedidos = 0;

  @override
  Future<Uint8List?> extrato() async {
    pedidos++;
    final arquivo = proximo;
    proximo = null;
    return arquivo;
  }
}

/// O aplicativo montado sobre o nucleo de mentira, com o relogio na mao do teste.
class Banca {
  Banca({bool biometria = false}) : cofre = CofreDeMentira(pronto: biometria) {
    preferencias = Preferencias(armazem);
    // a sessao fala com o nucleo pelo hostil (respostas fora de ordem); o teste le o de mentira direto
    sessao = Sessao(
      nucleo: NucleoHostil(nucleo),
      cofre: cofre,
      preferencias: preferencias,
      arquivos: arquivos,
      agora: () => agora,
    );
  }

  final nucleo = NucleoDeMentira();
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
}) async {
  tester.view.physicalSize = tamanho;
  tester.view.devicePixelRatio = 1;
  addTearDown(tester.view.reset);
  final banca = Banca(biometria: biometria);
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

/// Toca no alvo. Se ele esta' numa lista e ainda nao foi montado, rola ate' ele aparecer.
Future<void> tocar(WidgetTester tester, Finder alvo) async {
  if (alvo.evaluate().isEmpty) {
    await tester.scrollUntilVisible(
      alvo,
      120,
      scrollable: find.byType(Scrollable).first,
    );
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
