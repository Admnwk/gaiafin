// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

/// Os avisos do banco (E6c): a fila do aparelho entra na caixa ao destrancar e ao voltar a' tela, so' sai do
/// aparelho depois de o banco aceitar, a faixa conta o resumo inteiro e a tela liga os aplicativos.
library;

import 'dart:async';

import 'package:flutter_test/flutter_test.dart';
import 'package:gaiafin/nucleo.dart';
import 'package:gaiafin/sessao.dart';
import 'package:gaiafin/telas/avisos.dart';
import 'package:material_ui/material_ui.dart';

import 'avisos_de_mentira.dart';
import 'banca.dart';

const _banco = 'br.exemplo.banco';

Future<Banca> _aberta(WidgetTester tester) async {
  final banca = await montar(tester, comBanco: true);
  banca.avisos.existe = true;
  await digitar(tester, pin);
  return banca;
}

Future<String> _conta(Banca banca, String nome) async {
  final conta = await banca.nucleo.salvarConta(
    banca.sessao.espaco,
    null,
    DadosDaConta(
      nome: nome,
      tipo: TipoDeConta.corrente,
      saldoInicial: 0,
      arquivada: false,
    ),
  );
  await banca.sessao.depoisDeGravar();
  return conta.id;
}

/// O banco ligado na conta [conta], e o leitor do aparelho sabendo disso.
Future<void> _ligarOBanco(Banca banca, String conta) async {
  await banca.nucleo.guardarFonte(_banco, conta, 'Banco Exemplo', ligada: true);
  banca.avisos.ligados = [_banco];
}

Future<List<ItemDaCaixa>> _caixa(Banca banca) =>
    banca.nucleo.caixa(banca.sessao.espaco);

Future<void> _trancarEAbrir(WidgetTester tester, Banca banca) async {
  await banca.sessao.bloquear();
  await tester.pumpAndSettle();
  await digitar(tester, pin);
}

ResumoDosAvisos _resumo({
  int novos = 0,
  int repetidos = 0,
  int semFonte = 0,
  int naoLidos = 0,
  List<String> comDiaIlegivel = const [],
}) => ResumoDosAvisos(
  novos: novos,
  repetidos: repetidos,
  semFonte: semFonte,
  naoLidos: naoLidos,
  comDiaIlegivel: comDiaIlegivel,
);

void main() {
  test('cada campo da entrega aparece sozinho na faixa, com texto proprio', () {
    // a faixa que esquecer um campo do resumo reprova aqui (item OBRIGATORIO da E6c)
    final umDeCada = <String, EntregaDosAvisos>{
      'novos': EntregaDosAvisos(
        resumo: _resumo(novos: 2),
        perdidos: 0,
        recomecada: false,
      ),
      'repetidos': EntregaDosAvisos(
        resumo: _resumo(repetidos: 1),
        perdidos: 0,
        recomecada: false,
      ),
      'sem_fonte': EntregaDosAvisos(
        resumo: _resumo(semFonte: 3),
        perdidos: 0,
        recomecada: false,
      ),
      'nao_lidos': EntregaDosAvisos(
        resumo: _resumo(naoLidos: 4),
        perdidos: 0,
        recomecada: false,
      ),
      'com_dia_ilegivel': EntregaDosAvisos(
        resumo: _resumo(comDiaIlegivel: ['0|x|1', '0|x|2']),
        perdidos: 0,
        recomecada: false,
      ),
      'perdidos': EntregaDosAvisos(
        resumo: _resumo(),
        perdidos: 5,
        recomecada: false,
      ),
      'recomecada': EntregaDosAvisos(
        resumo: _resumo(),
        perdidos: 0,
        recomecada: true,
      ),
    };
    final textos = <String>{};
    for (final MapEntry(key: campo, value: entrega) in umDeCada.entries) {
      final partes = partesDaEntrega(entrega);
      expect(partes, hasLength(1), reason: campo);
      textos.add(partes.single);
    }
    expect(
      textos,
      hasLength(umDeCada.length),
      reason: 'dois campos com o mesmo texto',
    );
    expect(
      partesDaEntrega(umDeCada['com_dia_ilegivel']!).single,
      startsWith('2 '),
    );
    expect(
      partesDaEntrega(
        EntregaDosAvisos(resumo: _resumo(), perdidos: 0, recomecada: false),
      ),
      isEmpty,
    );
  });

  testWidgets(
    'ao destrancar, a fila entra na caixa como aviso, sai do aparelho e a faixa conta tudo',
    (tester) async {
      final banca = await _aberta(tester);
      final conta = await _conta(banca, 'Corrente');
      await _ligarOBanco(banca, conta);
      banca.avisos
        ..chegou(avisoDeCompra())
        // o mesmo aviso de novo: ja' entrou
        ..chegou(avisoDeCompra())
        ..chegou(
          avisoDeCompra(
            chave: '0|br.exemplo.banco|2',
            texto: 'Seu cartao tem novidades',
          ),
        )
        ..chegou(
          avisoDeCompra(chave: '0|br.exemplo.banco|3', data: '14/12/2026'),
        )
        ..perdidos = 1
        ..recomecada = true;
      // o aplicativo desligado depois que o aviso ja' estava na fila
      banca.avisos.fila.add((
        99,
        avisoDeCompra(pacote: 'br.outro.banco', chave: '0|br.outro.banco|1'),
      ));

      await _trancarEAbrir(tester, banca);

      final caixa = await _caixa(banca);
      expect(caixa, hasLength(1));
      expect(caixa.single.origem, OrigemDoItem.aviso);
      expect(caixa.single.importacao, isNull);
      expect(caixa.single.valor, -4290);
      expect(caixa.single.descricao, 'PADARIA BOM DIA');
      expect(caixa.single.conta, conta);
      // a fila saiu do aparelho so' depois do banco aceitar
      expect(banca.avisos.fila, isEmpty);
      expect(banca.avisos.perdidos, 0);
      expect(banca.avisos.recomecada, isFalse);
      final faixa = textoDe(tester, 'faixa_dos_avisos')!;
      expect(faixa, contains('1 novo na caixa'));
      expect(faixa, contains('1 já tinha entrado'));
      expect(faixa, contains('1 de aplicativo desligado ou sem conta'));
      expect(faixa, contains('1 sem valor para lançar'));
      expect(faixa, contains('1 com o dia ilegível'));
      expect(faixa, contains('1 se perdeu no aparelho'));
      expect(faixa, contains('a fila do aparelho não abriu e recomeçou vazia'));

      await tocar(tester, find.byKey(const Key('dispensar_avisos')));
      expect(find.byKey(const Key('faixa_dos_avisos')), findsNothing);
      expect(banca.sessao.entregaDosAvisos, isNull);
    },
  );

  testWidgets(
    'o banco recusa o lote: a fila fica no aparelho e entra na proxima',
    (tester) async {
      final banca = await _aberta(tester);
      final conta = await _conta(banca, 'Corrente');
      await _ligarOBanco(banca, conta);
      banca.avisos.chegou(avisoDeCompra());
      banca.nucleo.falhaAoReceberAvisos = 'banco.falha';

      final relatados = <FlutterErrorDetails>[];
      final antes = FlutterError.onError;
      FlutterError.onError = relatados.add;
      try {
        await _trancarEAbrir(tester, banca);
      } finally {
        FlutterError.onError = antes;
      }
      // a recusa fica no registro, a fila no aparelho, e a faixa diz a quem usa
      expect(relatados, hasLength(1));
      expect(banca.avisos.fila, hasLength(1));
      expect(
        textoDe(tester, 'faixa_dos_avisos'),
        contains('não entraram agora'),
      );
      expect(await _caixa(banca), isEmpty);

      // a volta a' tela tenta de novo; a faixa troca a falha pelo resumo
      await sairEVoltar(tester, banca, const Duration(seconds: 5));
      expect(banca.avisos.fila, isEmpty);
      expect(await _caixa(banca), hasLength(1));
      expect(textoDe(tester, 'faixa_dos_avisos'), contains('1 novo na caixa'));
    },
  );

  testWidgets(
    'a lista do leitor do aparelho se refaz do banco a cada entrega',
    (tester) async {
      final banca = await _aberta(tester);
      final conta = await _conta(banca, 'Corrente');
      await banca.nucleo.guardarFonte(
        _banco,
        conta,
        'Banco Exemplo',
        ligada: true,
      );
      await banca.nucleo.guardarFonte(
        'br.outro.banco',
        conta,
        'Outro',
        ligada: false,
      );
      banca.avisos.ligados = ['br.lixo'];

      await _trancarEAbrir(tester, banca);
      expect(banca.avisos.ligados, [_banco]);
      // fila vazia: nada a contar
      expect(find.byKey(const Key('faixa_dos_avisos')), findsNothing);
    },
  );

  testWidgets('nos dados de exemplo a fila do aparelho nao e\' tocada', (
    tester,
  ) async {
    final banca = await montar(tester, comBanco: true);
    banca.avisos
      ..existe = true
      ..ligados = [_banco]
      ..chegou(avisoDeCompra());
    await banca.sessao.entrarNaDemonstracao();
    await tester.pumpAndSettle();
    expect(await banca.sessao.buscarAvisos(), isNull);
    await sairEVoltar(tester, banca, const Duration(seconds: 5));
    expect(banca.avisos.fila, hasLength(1));
    expect(banca.nucleo.lotesRecebidos, 0);

    await tocar(tester, find.text('Ajustes').last);
    expect(find.byKey(const Key('abrir_avisos')), findsNothing);
  });

  testWidgets('sem avisos no aparelho (Windows) o ajuste nao aparece', (
    tester,
  ) async {
    final banca = await montar(tester, comBanco: true);
    await digitar(tester, pin);
    expect(banca.avisos.existe, isFalse);
    await tocar(tester, find.text('Ajustes').last);
    expect(find.byKey(const Key('abrir_avisos')), findsNothing);
  });

  testWidgets(
    'a tela: o acesso, o caminho das configuracoes restritas, ligar um aplicativo na conta e trazer agora',
    (tester) async {
      final banca = await _aberta(tester);
      final conta = await _conta(banca, 'Corrente');
      await _conta(banca, 'Poupanca');
      banca.avisos.chegou(avisoDeCompra());
      // o aviso de aplicativo ainda nao ligado nao fica na fila, so' o nome
      expect(banca.avisos.fila, isEmpty);

      await tocar(tester, find.text('Ajustes').last);
      await tocar(tester, find.byKey(const Key('abrir_avisos')));
      expect(textoDe(tester, 'acesso_aos_avisos'), 'Não concedido');
      expect(find.byKey(const Key('configuracoes_restritas')), findsOneWidget);

      await tocar(tester, find.byKey(const Key('abrir_ajuste_dos_avisos')));
      expect(banca.avisos.ajustesAbertos, 1);
      // volta do ajuste com o acesso dado
      banca.avisos.temAcesso = true;
      await sairEVoltar(tester, banca, const Duration(seconds: 5));
      expect(textoDe(tester, 'acesso_aos_avisos'), 'Concedido');
      expect(find.byKey(const Key('configuracoes_restritas')), findsNothing);

      // ligar pede a conta; desistir nao liga
      await tocar(tester, find.byKey(const Key('ligar_$_banco')));
      // toca fora da folha: fecha sem escolher
      await tester.tapAt(const Offset(10, 10));
      await tester.pumpAndSettle();
      expect(await banca.nucleo.fontesDeCaptura(), isEmpty);
      expect(banca.avisos.ligados, isEmpty);

      await tocar(tester, find.byKey(const Key('ligar_$_banco')));
      await tester.tap(find.text('Corrente').last);
      await tester.pumpAndSettle();
      final fontes = await banca.nucleo.fontesDeCaptura();
      expect(fontes.single.pacote, _banco);
      expect(fontes.single.conta, conta);
      expect(fontes.single.ligada, isTrue);
      expect(banca.avisos.ligados, [_banco]);
      expect(find.text('Lido, na conta Corrente'), findsOneWidget);

      // o aviso que chega agora fica na fila e entra pelo botao
      banca.avisos.chegou(avisoDeCompra(chave: '0|br.exemplo.banco|7'));
      await tocar(tester, find.byKey(const Key('buscar_avisos')));
      expect(textoDe(tester, 'faixa_dos_avisos'), contains('1 novo na caixa'));
      expect(banca.avisos.fila, isEmpty);

      // fila vazia: o botao diz
      await tocar(tester, find.byKey(const Key('buscar_avisos')));
      expect(find.text('Nenhum aviso esperando na fila.'), findsOneWidget);

      // desligar mantem a conta e tira da lista do leitor
      await tocar(tester, find.byKey(const Key('ligar_$_banco')));
      expect((await banca.nucleo.fontesDeCaptura()).single.ligada, isFalse);
      expect(banca.avisos.ligados, isEmpty);
      expect(find.text('Desligado (conta Corrente)'), findsOneWidget);
    },
  );

  testWidgets('o aparelho sem a tela do ajuste: a tela explica o caminho', (
    tester,
  ) async {
    final banca = await _aberta(tester);
    banca.avisos.ajusteExiste = false;
    await tocar(tester, find.text('Ajustes').last);
    await tocar(tester, find.byKey(const Key('abrir_avisos')));
    expect(find.byKey(const Key('sem_aplicativos')), findsOneWidget);
    await tocar(tester, find.byKey(const Key('abrir_ajuste_dos_avisos')));
    expect(find.textContaining('Acesso às notificações.'), findsOneWidget);
  });

  testWidgets(
    'sem conta cadastrada, ligar avisa em vez de abrir uma lista vazia',
    (tester) async {
      final banca = await _aberta(tester);
      // a Carteira que a primeira abertura cria, excluida: nenhuma conta em uso
      for (final c in banca.sessao.contasEmUso) {
        await banca.nucleo.excluir(TipoDeRegistro.conta, c.id);
      }
      await banca.sessao.depoisDeGravar();
      expect(banca.sessao.contasEmUso, isEmpty);
      banca.avisos.chegou(avisoDeCompra());
      await tocar(tester, find.text('Ajustes').last);
      await tocar(tester, find.byKey(const Key('abrir_avisos')));
      await tocar(tester, find.byKey(const Key('ligar_$_banco')));
      expect(
        find.text('Cadastre antes uma conta para os avisos caírem nela.'),
        findsOneWidget,
      );
      expect(await banca.nucleo.fontesDeCaptura(), isEmpty);
    },
  );

  testWidgets(
    'a falha ao ler a fila fica relatada e nao derruba o destrancar',
    (tester) async {
      final banca = await _aberta(tester);
      final conta = await _conta(banca, 'Corrente');
      await _ligarOBanco(banca, conta);
      banca.avisos
        ..chegou(avisoDeCompra())
        ..falhaAoLer = 'avisos.falha';
      final relatados = <FlutterErrorDetails>[];
      final antes = FlutterError.onError;
      FlutterError.onError = relatados.add;
      try {
        await _trancarEAbrir(tester, banca);
      } finally {
        FlutterError.onError = antes;
      }
      expect(banca.sessao.fase, Fase.aberta);
      expect(relatados, hasLength(1));
      expect(banca.avisos.fila, hasLength(1));
    },
  );

  testWidgets(
    'a lista lida pela entrega nao apaga no aparelho o aplicativo que a tela acabou de ligar',
    (tester) async {
      final banca = await _aberta(tester);
      final conta = await _conta(banca, 'Corrente');
      await _ligarOBanco(banca, conta);
      await tester.pumpAndSettle();
      // a entrega le [banco] e fica com a gravacao no aparelho atrasada
      final segurar = Completer<void>();
      banca.avisos.segurarLigar = segurar;
      final entrega = banca.sessao.buscarAvisos();
      await tester.pump();
      // a tela liga outro aplicativo no meio e repete a lista
      await banca.nucleo.guardarFonte(
        'br.outro.banco',
        conta,
        'Outro',
        ligada: true,
      );
      final repetir = banca.sessao.repetirLigados();
      // tempo de sobra para a repeticao da tela chegar ao aparelho, se ela nao esperasse a entrega
      for (var i = 0; i < 20; i++) {
        await tester.pump();
      }
      segurar.complete();
      await entrega;
      await repetir;
      expect(banca.avisos.ligados, unorderedEquals([_banco, 'br.outro.banco']));
    },
  );

  testWidgets('a falha nova toma o lugar do resumo antigo na faixa', (
    tester,
  ) async {
    final banca = await _aberta(tester);
    final conta = await _conta(banca, 'Corrente');
    await _ligarOBanco(banca, conta);
    banca.avisos.chegou(avisoDeCompra());
    await sairEVoltar(tester, banca, const Duration(seconds: 5));
    expect(textoDe(tester, 'faixa_dos_avisos'), contains('1 novo na caixa'));

    // sem dispensar a faixa, a entrega seguinte falha
    banca.avisos
      ..chegou(avisoDeCompra(chave: '0|br.exemplo.banco|2'))
      ..falhaAoLer = 'avisos.falha';
    final antes = FlutterError.onError;
    FlutterError.onError = (_) {};
    try {
      await sairEVoltar(tester, banca, const Duration(seconds: 5));
    } finally {
      FlutterError.onError = antes;
    }
    final faixa = textoDe(tester, 'faixa_dos_avisos')!;
    expect(faixa, contains('não entraram agora'));
    expect(faixa, isNot(contains('1 novo na caixa')));
  });

  testWidgets(
    'o aparelho que nao apaga a fila depois do banco aceitar: a faixa conta o que entrou e nada duplica',
    (tester) async {
      final banca = await _aberta(tester);
      final conta = await _conta(banca, 'Corrente');
      await _ligarOBanco(banca, conta);
      banca.avisos
        ..chegou(avisoDeCompra())
        ..falhaAoApagar = 'avisos.falha';
      final relatados = <FlutterErrorDetails>[];
      final antes = FlutterError.onError;
      FlutterError.onError = relatados.add;
      try {
        await sairEVoltar(tester, banca, const Duration(seconds: 5));
      } finally {
        FlutterError.onError = antes;
      }
      expect(relatados, hasLength(1));
      expect(await _caixa(banca), hasLength(1));
      expect(banca.avisos.fila, hasLength(1));
      final faixa = textoDe(tester, 'faixa_dos_avisos')!;
      expect(faixa, contains('1 novo na caixa'));
      expect(faixa, isNot(contains('não entraram')));

      // a fila que ficou volta, e o banco a conta como repetida
      await sairEVoltar(tester, banca, const Duration(seconds: 5));
      expect(await _caixa(banca), hasLength(1));
      expect(banca.avisos.fila, isEmpty);
      expect(
        textoDe(tester, 'faixa_dos_avisos'),
        contains('1 já tinha entrado'),
      );
    },
  );

  testWidgets(
    'entrar nos dados de exemplo com a entrega no meio: o lote entra no banco de quem usa, nunca no de exemplo',
    (tester) async {
      final banca = await _aberta(tester);
      final conta = await _conta(banca, 'Corrente');
      await _ligarOBanco(banca, conta);
      await tester.pumpAndSettle();
      banca.avisos.chegou(avisoDeCompra());
      final segurar = Completer<void>();
      banca.avisos.segurarLer = segurar;
      final entrega = banca.sessao.buscarAvisos();
      await tester.pump();
      final exemplo = banca.sessao.entrarNaDemonstracao();
      for (var i = 0; i < 20; i++) {
        await tester.pump();
      }
      // os dados de exemplo esperam a entrega que ja' tinha comecado
      expect(banca.nucleo.exemplo, isFalse);
      segurar.complete();
      await entrega;
      await exemplo;
      await tester.pumpAndSettle();
      expect(banca.nucleo.exemplo, isTrue);
      expect(banca.nucleo.lotesRecebidos, 1);
      expect(banca.avisos.fila, isEmpty);

      // nos dados de exemplo a fila nao e' tocada
      banca.avisos.chegou(avisoDeCompra(chave: '0|br.exemplo.banco|2'));
      expect(await banca.sessao.buscarAvisos(), isNull);
      expect(banca.avisos.fila, hasLength(1));

      // de volta ao banco de quem usa: o primeiro aviso esta' la', o segundo entra agora
      await banca.sessao.bloquear();
      await tester.pumpAndSettle();
      await digitar(tester, pin);
      expect(await _caixa(banca), hasLength(2));
      expect(banca.avisos.fila, isEmpty);
    },
  );
}
