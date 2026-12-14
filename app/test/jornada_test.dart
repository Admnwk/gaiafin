// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

import 'package:flutter_test/flutter_test.dart';
import 'package:gaiafin/aplicativo.dart';
import 'package:gaiafin/formatos.dart';
import 'package:gaiafin/nucleo.dart';
import 'package:gaiafin/preferencias.dart';
import 'package:gaiafin/sessao.dart';
import 'package:gaiafin/tema.dart';
import 'package:material_ui/material_ui.dart';

import 'nucleo_de_mentira.dart';

const String pin = '135790';

/// O aplicativo montado sobre o nucleo de mentira, com o relogio na mao do teste.
class Banca {
  Banca({bool biometria = false}) : cofre = CofreDeMentira(pronto: biometria) {
    preferencias = Preferencias(armazem);
    sessao = Sessao(
      nucleo: nucleo,
      cofre: cofre,
      preferencias: preferencias,
      agora: () => agora,
    );
  }

  final nucleo = NucleoDeMentira();
  final CofreDeMentira cofre;
  final armazem = ArmazemDeMentira();
  late final Preferencias preferencias;
  late final Sessao sessao;
  DateTime agora = DateTime(2026, 12, 14, 10);
}

/// Monta o aplicativo. Com [comBanco] o aparelho ja' passou pela primeira abertura e esta' bloqueado.
Future<Banca> montar(
  WidgetTester tester, {
  Size tamanho = const Size(390, 844),
  bool comBanco = false,
  bool biometria = false,
}) async {
  tester.view.physicalSize = tamanho;
  tester.view.devicePixelRatio = 1;
  addTearDown(tester.view.reset);
  final banca = Banca(biometria: biometria);
  if (comBanco) {
    await banca.sessao.criar(pin, .pin);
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

void main() {
  testWidgets('primeira abertura: PIN, frase anotada e conferida, e abre', (
    tester,
  ) async {
    final banca = await montar(tester);
    expect(find.text('Sem cadastro'), findsOneWidget);
    await tocar(tester, find.text('Começar'));
    expect(find.text('Crie um PIN'), findsOneWidget);

    await digitar(tester, '111111');
    expect(
      find.text('Esse PIN é fácil de adivinhar. Evite repetidos e sequências.'),
      findsOneWidget,
    );
    expect(banca.nucleo.segredo, isNull);

    await digitar(tester, pin);
    expect(find.text('Repita o PIN'), findsOneWidget);
    await digitar(tester, '135791');
    expect(
      find.text('Os dois não são iguais. Comece de novo.'),
      findsOneWidget,
    );
    expect(banca.nucleo.segredo, isNull);

    await digitar(tester, pin);
    await digitar(tester, pin);
    expect(banca.nucleo.segredo, pin);
    expect(find.text('Anote a frase de recuperação'), findsOneWidget);
    for (final (i, palavra) in fraseDeMentira.split(' ').indexed) {
      final campo = find.byKey(Key('palavra_${i + 1}'), skipOffstage: false);
      await tester.scrollUntilVisible(campo, 80);
      expect(tester.widget<Text>(campo).data, palavra);
    }
    // a frase ainda nao foi conferida: o aplicativo nao abriu
    expect(banca.sessao.fase, Fase.primeiraVez);

    await tocar(tester, find.text('Anotei as 24 palavras'));
    await conferirFrase(tester, errar: 1);
    expect(find.textContaining('Alguma palavra não bate'), findsOneWidget);
    expect(banca.sessao.fase, Fase.primeiraVez);

    await conferirFrase(tester);
    expect(banca.sessao.fase, Fase.aberta);
    expect(find.byKey(const Key('faixa_da_frase')), findsNothing);
    expect(find.textContaining('Nenhum lançamento ainda'), findsOneWidget);
    expect(textoDe(tester, 'saldo'), dinheiro(0));
    expect(banca.sessao.contas.map((c) => c.dados.nome), ['Carteira']);
    final feira = banca.sessao.categorias.firstWhere(
      (c) => c.dados.nome == 'Feira',
    );
    expect(banca.sessao.categoria(feira.dados.pai)?.dados.nome, 'Mercado');
    expect(
      banca.sessao.categorias.where((c) => c.dados.natureza == .receita),
      isNotEmpty,
    );
  });

  testWidgets('lancar pelo teclado, achar na busca e desfazer', (tester) async {
    final banca = await montar(tester, comBanco: true);
    await digitar(tester, pin);
    expect(banca.sessao.fase, Fase.aberta);

    await tocar(tester, find.byKey(const Key('lancar')));
    await digitar(tester, '4590');
    expect(textoDe(tester, 'valor'), dinheiro(-4590));
    await tester.tap(find.byKey(const Key('tecla_apagar')));
    await tester.pump();
    expect(textoDe(tester, 'valor'), dinheiro(-459));
    await digitar(tester, '0');
    await escrever(tester, const Key('linha'), 'padaria');
    await tester.testTextInput.receiveAction(TextInputAction.done);
    await tester.pumpAndSettle();

    expect(banca.nucleo.lancados, hasLength(1));
    final salvo = banca.nucleo.lancados.single;
    expect(salvo.valor, -4590);
    expect(salvo.data, '2026-12-14');
    expect(salvo.descricao, 'padaria');
    expect(banca.sessao.categoria(salvo.categoria)?.dados.nome, 'Padaria');
    expect(banca.sessao.conta(salvo.conta)?.dados.nome, 'Carteira');
    expect(find.text('Lançamento de ${dinheiro(4590)} salvo'), findsOneWidget);
    expect(find.text('Hoje'), findsOneWidget);
    expect(find.text('padaria'), findsOneWidget);
    expect(find.text(dinheiro(-4590)), findsNWidgets(2));
    expect(find.text('Padaria · Carteira'), findsOneWidget);

    // a busca olha a descricao, a categoria, a categoria de que ela faz parte e a conta
    await escrever(tester, const Key('busca'), 'aluguel');
    expect(find.text('padaria'), findsNothing);
    expect(find.text('Nada encontrado com essa busca.'), findsOneWidget);
    await escrever(tester, const Key('busca'), 'MERCADO');
    expect(find.text('padaria'), findsOneWidget);
    await escrever(tester, const Key('busca'), 'carteira pad');
    expect(find.text('padaria'), findsOneWidget);
    await tocar(tester, find.byTooltip('Limpar a busca'));
    expect(find.text('padaria'), findsOneWidget);

    await tester.tap(find.text('Desfazer'));
    await tester.pumpAndSettle();
    expect(banca.nucleo.lancados, isEmpty);
    expect(find.text('padaria'), findsNothing);
    expect(find.textContaining('Nenhum lançamento ainda'), findsOneWidget);
    expect(textoDe(tester, 'saldo'), dinheiro(0));
  });

  testWidgets('lancar numa linha: o nucleo le valor, categoria e conta', (
    tester,
  ) async {
    final banca = await montar(tester, comBanco: true);
    await digitar(tester, pin);
    await banca.nucleo.salvarConta(
      banca.sessao.espaco,
      null,
      const DadosDaConta(
        nome: 'Banco',
        tipo: .corrente,
        saldoInicial: 100000,
        arquivada: false,
      ),
    );
    await banca.sessao.recarregar();
    await tester.pumpAndSettle();

    await tocar(tester, find.byKey(const Key('lancar')));
    await escrever(tester, const Key('linha'), 'feira 84,90 banco');
    expect(textoDe(tester, 'valor'), dinheiro(-8490));
    expect(
      tester.widget<ChoiceChip>(find.byKey(const Key('conta_Banco'))).selected,
      isTrue,
    );
    expect(
      tester
          .widget<ChoiceChip>(find.byKey(const Key('categoria_Feira')))
          .selected,
      isTrue,
    );
    await tocar(tester, find.byKey(const Key('salvar')));

    final salvo = banca.nucleo.lancados.single;
    expect(salvo.valor, -8490);
    expect(salvo.descricao, 'feira');
    expect(banca.sessao.conta(salvo.conta)?.dados.nome, 'Banco');
    expect(textoDe(tester, 'saldo'), dinheiro(91510));

    // receita: o sinal de mais vira entrada
    await tocar(tester, find.byKey(const Key('lancar')));
    await escrever(tester, const Key('linha'), 'conserto +350');
    expect(textoDe(tester, 'valor'), dinheiro(35000));
    await tocar(tester, find.byKey(const Key('salvar')));
    expect(banca.nucleo.lancados.last.valor, 35000);
    expect(find.text(dinheiro(35000, comMais: true)), findsOneWidget);

    // o filtro de entradas tira a despesa da lista
    await tocar(tester, find.byKey(const Key('filtro_entrada')));
    expect(find.text('conserto'), findsOneWidget);
    expect(find.text('feira'), findsNothing);
  });

  testWidgets('sem valor nao salva, e a falha do nucleo vira frase', (
    tester,
  ) async {
    final banca = await montar(tester, comBanco: true);
    await digitar(tester, pin);
    await tocar(tester, find.byKey(const Key('lancar')));
    await tocar(tester, find.byKey(const Key('salvar')));
    expect(find.text('Digite o valor.'), findsOneWidget);
    expect(banca.nucleo.lancados, isEmpty);

    await digitar(tester, '1000');
    banca.nucleo.falhaAoGravar = 'banco.falha';
    await tocar(tester, find.byKey(const Key('salvar')));
    expect(find.text('O banco recusou a operação.'), findsOneWidget);
    expect(find.textContaining('banco.falha'), findsNothing);
    expect(banca.nucleo.lancados, isEmpty);

    await tocar(tester, find.byKey(const Key('salvar')));
    expect(banca.nucleo.lancados.single.valor, -1000);
  });

  testWidgets('alterar e excluir um lancamento, com desfazer', (tester) async {
    final banca = await montar(tester, comBanco: true);
    await digitar(tester, pin);
    await tocar(tester, find.byKey(const Key('lancar')));
    await digitar(tester, '2500');
    await escrever(tester, const Key('linha'), 'lanche');
    await tocar(tester, find.byKey(const Key('salvar')));

    await tocar(tester, find.text('lanche'));
    expect(find.text('Alterar'), findsOneWidget);
    await digitar(tester, '0');
    await tocar(tester, find.byKey(const Key('salvar')));
    expect(banca.nucleo.lancados.single.valor, -25000);
    expect(find.text('Lançamento alterado'), findsOneWidget);

    await tocar(tester, find.text('lanche'));
    await tocar(tester, find.byKey(const Key('excluir')));
    expect(banca.nucleo.lancados, isEmpty);
    expect(find.text('Lançamento excluído'), findsOneWidget);
    await tester.tap(find.text('Desfazer'));
    await tester.pumpAndSettle();
    expect(banca.nucleo.lancados.single.valor, -25000);
    expect(find.text('lanche'), findsOneWidget);

    // o aviso com o desfazer some sozinho: nao fica na frente da lista para sempre
    await tocar(tester, find.byKey(const Key('lancar')));
    await digitar(tester, '100');
    await tocar(tester, find.byKey(const Key('salvar')));
    expect(find.text('Desfazer'), findsOneWidget);
    await tester.pump(const Duration(seconds: 7));
    await tester.pumpAndSettle();
    expect(find.text('Desfazer'), findsNothing);
    expect(banca.nucleo.lancados, hasLength(2));
  });

  testWidgets('transferencia sai de uma conta e entra na outra', (
    tester,
  ) async {
    final banca = await montar(tester, comBanco: true);
    await digitar(tester, pin);
    await banca.nucleo.salvarConta(
      banca.sessao.espaco,
      null,
      const DadosDaConta(
        nome: 'Banco',
        tipo: .corrente,
        saldoInicial: 50000,
        arquivada: false,
      ),
    );
    await banca.sessao.recarregar();
    await tester.pumpAndSettle();

    await tocar(tester, find.byKey(const Key('lancar')));
    await tocar(tester, find.text('Transferir'));
    await digitar(tester, '10000');
    await tocar(tester, find.byKey(const Key('conta_Banco')));
    await tocar(tester, find.byKey(const Key('salvar')));
    expect(find.text('Escolha a conta de destino.'), findsOneWidget);
    // a conta de origem nao aparece como destino
    expect(find.byKey(const Key('destino_Banco')), findsNothing);
    await tocar(tester, find.byKey(const Key('destino_Carteira')));
    await tocar(tester, find.byKey(const Key('salvar')));

    final salva = banca.nucleo.lancados.single;
    expect(salva.transferencia, isTrue);
    expect(salva.valor, 10000);
    expect(find.text('Banco → Carteira'), findsOneWidget);
    // o total nao muda: o dinheiro so' trocou de conta
    expect(textoDe(tester, 'saldo'), dinheiro(50000));
    final saldos = {
      for (final s in banca.sessao.posicao!.contas) s.conta.dados.nome: s.saldo,
    };
    expect(saldos, {'Carteira': 10000, 'Banco': 40000});
  });

  testWidgets('PIN errado avisa e, depois do quinto, faz esperar', (
    tester,
  ) async {
    final banca = await montar(tester, comBanco: true);
    expect(find.text('Digite o seu PIN'), findsOneWidget);

    await digitar(tester, '246813');
    expect(find.text('Não é esse. Tente de novo.'), findsOneWidget);
    await digitar(tester, '246813');
    await digitar(tester, '246813');
    expect(
      find.text('Não é esse. Tente de novo.\nMais 2 e será preciso esperar.'),
      findsOneWidget,
    );
    await digitar(tester, '246813');
    await digitar(tester, '246813');
    expect(banca.nucleo.erros, 5);
    expect(
      find.text('Muitas tentativas. Tente de novo em 30 s.'),
      findsOneWidget,
    );

    // durante a espera o teclado nao aceita nada: nem o PIN certo abre
    await digitar(tester, pin);
    expect(banca.sessao.fase, Fase.bloqueada);
    expect(banca.nucleo.erros, 5);

    await tester.pump(const Duration(seconds: 1));
    expect(
      find.text('Muitas tentativas. Tente de novo em 29 s.'),
      findsOneWidget,
    );
    banca.nucleo.esperaS = 0;
    await tester.pump(const Duration(seconds: 29));
    await tester.pumpAndSettle();
    expect(find.textContaining('Muitas tentativas'), findsNothing);
    // e o aviso do erro de antes nao volta: a tela fica limpa para a tentativa nova
    expect(textoDe(tester, 'aviso_do_bloqueio'), isEmpty);

    await digitar(tester, pin);
    expect(banca.sessao.fase, Fase.aberta);
    expect(banca.nucleo.erros, 0);
  });

  testWidgets('aparelho que ja esperava abre mostrando a espera', (
    tester,
  ) async {
    final banca = Banca();
    await banca.sessao.criar(pin, .pin);
    await banca.nucleo.fechar();
    banca.nucleo
      ..erros = 7
      ..esperaS = 120;
    tester.view.physicalSize = const Size(390, 844);
    tester.view.devicePixelRatio = 1;
    addTearDown(tester.view.reset);
    await tester.pumpWidget(Aplicativo(sessao: banca.sessao));
    await banca.sessao.iniciar();
    await tester.pump();
    await tester.pump();

    expect(
      find.text('Muitas tentativas. Tente de novo em 2 min.'),
      findsOneWidget,
    );
    await digitar(tester, pin);
    expect(banca.sessao.fase, Fase.bloqueada);
  });

  testWidgets('a frase de recuperacao abre e grava o PIN novo', (tester) async {
    final banca = await montar(tester, comBanco: true);
    await tocar(tester, find.text('Esqueci o PIN'));
    expect(find.text('Digite a frase de recuperação'), findsOneWidget);

    final errada = fraseDeMentira.replaceFirst('abacate', 'zebra');
    await escrever(tester, const Key('frase'), errada);
    expect(find.text('24 de 24 palavras'), findsOneWidget);
    await tocar(tester, find.text('Continuar'));
    await digitar(tester, '246813');
    await digitar(tester, '246813');
    expect(
      find.text('Essa não é a frase de recuperação deste aparelho.'),
      findsOneWidget,
    );
    expect(banca.sessao.fase, Fase.bloqueada);
    expect(banca.nucleo.segredo, pin);

    // maiuscula e espaco a mais nao atrapalham
    await escrever(
      tester,
      const Key('frase'),
      '  ${fraseDeMentira.toUpperCase().replaceAll(' ', '  ')} ',
    );
    await tocar(tester, find.text('Continuar'));
    await digitar(tester, '246813');
    await digitar(tester, '246813');
    expect(banca.sessao.fase, Fase.aberta);
    expect(banca.nucleo.segredo, '246813');
  });

  testWidgets('frase incompleta nao segue, e a palavra se completa', (
    tester,
  ) async {
    await montar(tester, comBanco: true);
    await tocar(tester, find.text('Esqueci o PIN'));
    await escrever(tester, const Key('frase'), 'abacate ba');
    expect(find.text('2 de 24 palavras'), findsOneWidget);
    expect(
      tester.widget<FilledButton>(find.byType(FilledButton)).onPressed,
      isNull,
    );
    await tocar(tester, find.widgetWithText(ActionChip, 'bala'));
    expect(
      tester.widget<TextField>(find.byKey(const Key('frase'))).controller!.text,
      'abacate bala ',
    );
  });

  testWidgets('dados de exemplo: entra, mostra a faixa e sai sem deixar nada', (
    tester,
  ) async {
    final banca = await montar(tester);
    await tocar(tester, find.text('Ver com dados de exemplo'));
    expect(banca.sessao.demonstracao, isTrue);
    expect(find.byKey(const Key('faixa_de_exemplo')), findsOneWidget);
    expect(find.text('Pão e café'), findsOneWidget);
    expect(find.text('Hoje'), findsOneWidget);
    expect(banca.sessao.contas.map((c) => c.dados.nome), [
      'Carteira',
      'Conta corrente',
      'Poupança',
      'Cartão',
    ]);
    // nada foi criado no banco de quem usa
    expect(banca.nucleo.segredo, isNull);

    // a lista traz o resto quando a rolagem chega perto do fim
    await tester.scrollUntilVisible(
      find.text('Chaveiro'),
      600,
      scrollable: find.byType(Scrollable).first,
    );
    expect(find.text('Chaveiro'), findsOneWidget);

    await tocar(tester, find.byKey(const Key('sair_da_faixa')));
    expect(banca.sessao.fase, Fase.primeiraVez);
    expect(find.text('Começar'), findsOneWidget);
    expect(banca.nucleo.lancados, isEmpty);
  });

  testWidgets('esconder os valores troca todo dinheiro por bolinhas', (
    tester,
  ) async {
    final banca = await montar(tester);
    await tocar(tester, find.text('Ver com dados de exemplo'));
    expect(find.text(valorOculto), findsNothing);

    await tocar(tester, find.byKey(const Key('olho')));
    expect(banca.preferencias.ocultarValores, isTrue);
    expect(banca.armazem.valores['ocultar_valores'], isTrue);
    expect(textoDe(tester, 'saldo'), valorOculto);
    expect(find.textContaining(RegExp('[0-9],[0-9]{2}')), findsNothing);
  });

  testWidgets('janela larga: trilho ao lado e resumo com as contas', (
    tester,
  ) async {
    await montar(tester, tamanho: const Size(1280, 800));
    await tocar(tester, find.text('Ver com dados de exemplo'));
    expect(find.byType(NavigationRail), findsOneWidget);
    expect(find.byType(NavigationBar), findsNothing);
    expect(find.text('Poupança'), findsOneWidget);
    expect(find.byKey(const Key('lancar')), findsOneWidget);
    expect(tester.takeException(), isNull);
  });

  testWidgets(
    'com o teclado do sistema aberto o botao de lancar sai da frente',
    (tester) async {
      await montar(tester, comBanco: true);
      await digitar(tester, pin);
      expect(find.byKey(const Key('lancar')), findsOneWidget);

      tester.view.viewInsets = const FakeViewPadding(bottom: 300);
      await tester.pumpAndSettle();
      expect(find.byKey(const Key('lancar')), findsNothing);

      tester.view.viewInsets = FakeViewPadding.zero;
      await tester.pumpAndSettle();
      expect(find.byKey(const Key('lancar')), findsOneWidget);
    },
  );

  testWidgets('bolso estreito: nada estoura nas telas principais', (
    tester,
  ) async {
    await montar(tester, tamanho: const Size(320, 568));
    await tocar(tester, find.text('Ver com dados de exemplo'));
    for (final destino in ['Agenda', 'Contas', 'Ajustes', 'Início']) {
      await tocar(tester, find.text(destino).last);
      expect(tester.takeException(), isNull, reason: destino);
    }
    await tocar(tester, find.byKey(const Key('lancar')));
    expect(tester.takeException(), isNull);
  });

  testWidgets('ajustes: o tema muda na hora e fica gravado', (tester) async {
    final banca = await montar(tester);
    await tocar(tester, find.text('Ver com dados de exemplo'));
    await tocar(tester, find.text('Ajustes'));
    BuildContext contexto() => tester.element(find.byType(NavigationBar));
    expect(Theme.of(contexto()).colorScheme.primary, paletaDe(.light).primaria);

    await tocar(tester, find.text('Escuro'));
    expect(Theme.of(contexto()).colorScheme.primary, paletaDe(.dark).primaria);
    expect(banca.armazem.valores, containsPair('modo', 'dark'));
    expect(banca.armazem.valores.containsKey('identidade'), isFalse);

    // outra abertura le o que ficou gravado
    final outra = Preferencias(banca.armazem);
    await outra.carregar();
    expect(outra.modo, ThemeMode.dark);
    // o arquivo de uma versao que ainda escolhia a identidade abre sem tropecar
    final antiga = Preferencias(
      ArmazemDeMentira()..valores = {'modo': 'light', 'identidade': 'anil'},
    );
    await antiga.carregar();
    expect(antiga.modo, ThemeMode.light);
    // nos dados de exemplo nao ha' o que proteger
    expect(find.byKey(const Key('trocar_segredo')), findsNothing);
  });

  testWidgets('contas: criar com saldo, ver no total e arquivar', (
    tester,
  ) async {
    final banca = await montar(tester, comBanco: true);
    await digitar(tester, pin);
    await tocar(tester, find.text('Contas'));
    await tocar(tester, find.byKey(const Key('nova_conta')));
    await tocar(tester, find.byKey(const Key('salvar')));
    expect(find.text('Esse texto não pode ser usado.'), findsOneWidget);

    await tester.enterText(find.byKey(const Key('nome')), 'Banco');
    await tester.enterText(find.byKey(const Key('saldo_inicial')), '150000');
    await tocar(tester, find.byKey(const Key('cor_roxo')));
    await tocar(tester, find.byKey(const Key('salvar')));

    final banco = banca.sessao.contas.firstWhere(
      (c) => c.dados.nome == 'Banco',
    );
    expect(banco.dados.saldoInicial, 150000);
    expect(banco.dados.cor, 'roxo');
    expect(find.text(dinheiro(150000)), findsNWidgets(2));

    await tocar(tester, find.byKey(const Key('conta_Banco')));
    await tocar(tester, find.text('Arquivada'));
    await tocar(tester, find.byKey(const Key('salvar')));
    expect(find.text('Arquivadas'), findsOneWidget);
    expect(banca.sessao.contasEmUso.map((c) => c.dados.nome), ['Carteira']);
  });

  testWidgets('categorias: criar uma parte e ela aparece embaixo da mae', (
    tester,
  ) async {
    final banca = await montar(tester, comBanco: true);
    await digitar(tester, pin);
    await tocar(tester, find.text('Ajustes'));
    await tocar(tester, find.byKey(const Key('abrir_categorias')));
    await tocar(tester, find.byKey(const Key('nova_categoria')));
    await tester.enterText(find.byKey(const Key('nome')), 'Hortifruti');
    await tocar(tester, find.byKey(const Key('mae_Mercado')));
    await tocar(tester, find.byKey(const Key('salvar')));

    final nova = banca.sessao.categorias.firstWhere(
      (c) => c.dados.nome == 'Hortifruti',
    );
    expect(banca.sessao.categoria(nova.dados.pai)?.dados.nome, 'Mercado');
    expect(nova.dados.natureza, NaturezaDaCategoria.despesa);
    expect(find.byKey(const Key('categoria_Hortifruti')), findsOneWidget);

    await tocar(tester, find.text('Receitas'));
    expect(find.byKey(const Key('categoria_Hortifruti')), findsNothing);
    expect(find.byKey(const Key('categoria_Salário')), findsOneWidget);
  });

  testWidgets('biometria: liga na primeira abertura e abre sem o PIN', (
    tester,
  ) async {
    final banca = await montar(tester, biometria: true);
    await primeiraAbertura(tester);
    expect(find.text('Abrir com a biometria?'), findsOneWidget);
    expect(banca.sessao.fase, Fase.primeiraVez);
    await tocar(tester, find.text('Ligar a biometria'));
    expect(banca.sessao.fase, Fase.aberta);
    expect(banca.cofre.chave, isNotNull);
    expect(banca.preferencias.biometria, isTrue);

    await banca.sessao.bloquear();
    await tester.pumpAndSettle();
    // a tela de bloqueio pede a biometria sozinha
    expect(banca.sessao.fase, Fase.aberta);

    // quem cancela fica na tela do PIN, sem bronca, e pode pedir de novo
    banca.cofre.falhaAoLer = 'cofre.cancelado';
    await banca.sessao.bloquear();
    await tester.pumpAndSettle();
    expect(banca.sessao.fase, Fase.bloqueada);
    expect(find.text('A biometria foi cancelada.'), findsNothing);
    await tocar(tester, find.byKey(const Key('biometria')));
    expect(banca.sessao.fase, Fase.aberta);

    // biometria que mudou no aparelho: avisa e deixa so' o PIN
    banca.cofre.falhaAoLer = 'cofre.invalidado';
    await banca.sessao.bloquear();
    await tester.pumpAndSettle();
    expect(
      find.textContaining('A biometria do aparelho mudou'),
      findsOneWidget,
    );
    expect(find.byKey(const Key('biometria')), findsNothing);
    await digitar(tester, pin);
    expect(banca.sessao.fase, Fase.aberta);
  });

  testWidgets('sem biometria no aparelho a primeira abertura nao oferece', (
    tester,
  ) async {
    final banca = await montar(tester);
    await primeiraAbertura(tester);
    expect(find.text('Abrir com a biometria?'), findsNothing);
    expect(banca.sessao.fase, Fase.aberta);
    await tocar(tester, find.text('Ajustes'));
    expect(find.byKey(const Key('biometria')), findsNothing);
    expect(find.byKey(const Key('trocar_segredo')), findsOneWidget);
  });

  testWidgets('trocar o PIN pede o atual e passa a valer o novo', (
    tester,
  ) async {
    final banca = await montar(tester, comBanco: true);
    await digitar(tester, pin);
    await tocar(tester, find.text('Ajustes'));
    await tocar(tester, find.byKey(const Key('trocar_segredo')));
    await tester.enterText(find.byKey(const Key('segredo_atual')), '246813');
    await tocar(tester, find.byKey(const Key('confirmar_segredo')));
    await digitar(tester, '975310');
    await digitar(tester, '975310');
    // o atual estava errado: nada mudou e a tela volta a pedir
    expect(banca.nucleo.segredo, pin);
    expect(find.byKey(const Key('segredo_atual')), findsOneWidget);

    await tester.enterText(find.byKey(const Key('segredo_atual')), pin);
    await tocar(tester, find.byKey(const Key('confirmar_segredo')));
    await digitar(tester, '975310');
    await digitar(tester, '975310');
    expect(banca.nucleo.segredo, '975310');
    expect(find.text('PIN trocado.'), findsOneWidget);
  });

  testWidgets(
    'quem saiu antes de conferir a frase fica lembrado ate conferir',
    (tester) async {
      final banca = await montar(tester, comBanco: true);
      await digitar(tester, pin);
      expect(find.byKey(const Key('faixa_da_frase')), findsOneWidget);

      await tocar(tester, find.byKey(const Key('anotar_a_frase')));
      await tester.enterText(find.byKey(const Key('segredo_atual')), pin);
      await tocar(tester, find.byKey(const Key('confirmar_segredo')));
      // a frase que estava valendo nunca foi vista: o aplicativo gera outra
      expect(banca.nucleo.frase, isNot(fraseDeMentira));
      final nova = banca.nucleo.frase.split(' ');
      await tocar(tester, find.text('Anotei as 24 palavras'));
      for (var n = 1; n <= nova.length; n++) {
        if (find.text('Palavra $n').evaluate().isEmpty) continue;
        await tocar(tester, find.byKey(Key('opcao_${n}_${nova[n - 1]}')));
      }
      await tocar(tester, find.text('Conferir'));

      expect(banca.preferencias.fraseConferida, isTrue);
      expect(banca.armazem.valores, containsPair('frase_conferida', true));
      expect(find.byKey(const Key('faixa_da_frase')), findsNothing);
    },
  );

  testWidgets('frase nova: pede o PIN, mostra e confere', (tester) async {
    final banca = await montar(tester, comBanco: true);
    await digitar(tester, pin);
    await tocar(tester, find.text('Ajustes'));
    await tocar(tester, find.byKey(const Key('nova_frase')));
    await tester.enterText(find.byKey(const Key('segredo_atual')), '246813');
    await tocar(tester, find.byKey(const Key('confirmar_segredo')));
    expect(find.text('Não é esse. Tente de novo.'), findsOneWidget);
    expect(banca.nucleo.frase, fraseDeMentira);

    await tester.enterText(find.byKey(const Key('segredo_atual')), pin);
    await tocar(tester, find.byKey(const Key('confirmar_segredo')));
    expect(banca.nucleo.frase, isNot(fraseDeMentira));
    expect(find.text('Anote a frase de recuperação'), findsOneWidget);
    expect(
      tester.widget<Text>(find.byKey(const Key('palavra_1'))).data,
      banca.nucleo.frase.split(' ').first,
    );
  });

  testWidgets('um minuto fora da tela fecha o banco; menos que isso, nao', (
    tester,
  ) async {
    final banca = await montar(tester, comBanco: true);
    await digitar(tester, pin);
    await tocar(tester, find.byKey(const Key('lancar')));

    await sairEVoltar(tester, banca, const Duration(seconds: 59));
    expect(banca.sessao.fase, Fase.aberta);

    await sairEVoltar(tester, banca, const Duration(seconds: 60));
    expect(banca.sessao.fase, Fase.bloqueada);
    expect(banca.nucleo.aberto, isFalse);
    // a tela de lancar que estava por cima saiu junto
    expect(find.byKey(const Key('salvar')), findsNothing);
    expect(find.text('Digite o seu PIN'), findsOneWidget);
  });

  testWidgets('bloquear agora fecha o banco e pede o PIN', (tester) async {
    final banca = await montar(tester, comBanco: true);
    await digitar(tester, pin);
    await tocar(tester, find.text('Ajustes'));
    await tocar(tester, find.byKey(const Key('bloquear')));
    expect(banca.nucleo.aberto, isFalse);
    expect(find.text('Digite o seu PIN'), findsOneWidget);
  });
}
