// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

/// As telas da importacao (E5d): escolher o arquivo, mapear a planilha, dizer a conta, a caixa "A confirmar" e as
/// regras de categoria, sobre o nucleo de mentira.
library;

import 'dart:typed_data';

import 'package:flutter_test/flutter_test.dart';
import 'package:gaiafin/nucleo.dart';
import 'package:gaiafin/textos.dart';
import 'package:material_ui/material_ui.dart';

import 'banca.dart';
import 'importar_de_mentira.dart';

const _corrente = ContaDeMentira(
  numero: '111-1',
  linhas: [
    LinhaDoExtrato(
      data: '2026-12-08',
      valor: -1000,
      descricao: 'CAFE DO ZE',
      fitid: 'C1',
    ),
    LinhaDoExtrato(
      data: '2026-12-09',
      valor: -4590,
      descricao: 'POSTO BOA VIAGEM',
      fitid: 'C2',
    ),
    LinhaDoExtrato(
      data: '2026-12-10',
      valor: 250000,
      descricao: 'SALARIO',
      fitid: 'C3',
    ),
  ],
);

const _cartao = ContaDeMentira(
  numero: 'CARTAO-9876',
  tipo: TipoNoArquivo.cartao,
  linhas: [
    LinhaDoExtrato(
      data: '2026-12-09',
      valor: -8990,
      descricao: 'LOJA ONLINE',
      fitid: 'V1',
    ),
  ],
);

Future<String> _novaConta(Banca banca, String nome, TipoDeConta tipo) async {
  final cartao = tipo == TipoDeConta.cartao;
  final conta = await banca.nucleo.salvarConta(
    banca.sessao.espaco,
    null,
    DadosDaConta(
      nome: nome,
      tipo: tipo,
      saldoInicial: 0,
      arquivada: false,
      diaFechamento: cartao ? 3 : null,
      diaVencimento: cartao ? 10 : null,
    ),
  );
  await banca.sessao.depoisDeGravar();
  return conta.id;
}

String _categoria(Banca banca, String nome) =>
    banca.sessao.categorias.firstWhere((c) => c.dados.nome == nome).id;

Future<Banca> _aberta(WidgetTester tester) async {
  final banca = await montar(tester, comBanco: true);
  await digitar(tester, pin);
  return banca;
}

Future<void> _irParaImportar(WidgetTester tester) async {
  await tocar(tester, find.text('Contas').last);
  await tocar(tester, find.byKey(const Key('importar_extrato')));
  expect(find.byKey(const Key('tela_importar')), findsOneWidget);
}

/// Escolhe a conta do aplicativo da conta [indice] do arquivo.
Future<void> _destino(WidgetTester tester, int indice, String conta) async {
  await tocar(tester, find.byKey(Key('conta_no_arquivo_$indice')));
  await _naFolha(tester, conta);
}

/// Toca a opcao [texto] da folha de escolha aberta, rolando a folha (e nao a tela de tras) ate' ela.
Future<void> _naFolha(WidgetTester tester, String texto) async {
  final alvo = find.text(texto);
  if (alvo.evaluate().isEmpty) {
    await tester.scrollUntilVisible(
      alvo,
      120,
      scrollable: find.byType(Scrollable).last,
    );
  }
  await tester.tap(alvo.last);
  await tester.pumpAndSettle();
}

Future<void> _voltar(WidgetTester tester) async {
  tester.state<NavigatorState>(find.byType(Navigator)).pop();
  await tester.pumpAndSettle();
}

Future<List<ItemDaCaixa>> _caixa(Banca banca) =>
    banca.nucleo.caixa(banca.sessao.espaco);

void main() {
  testWidgets(
    'OFX de duas contas: cada uma na sua conta, o resumo e a caixa; da segunda vez a conta vem lembrada',
    (tester) async {
      final banca = await _aberta(tester);
      final corrente = await _novaConta(banca, 'Corrente', .corrente);
      await _novaConta(banca, 'Visa', .cartao);
      await tester.pumpAndSettle();
      expect(find.byKey(const Key('caixa_no_inicio')), findsNothing);

      await _irParaImportar(tester);
      // desistir de escolher nao muda nada
      await tocar(tester, find.byKey(const Key('escolher_arquivo')));
      expect(banca.arquivos.pedidos, 1);
      expect(find.byKey(const Key('importar')), findsNothing);

      banca.arquivos.proximo = arquivoDeMentira(contas: [_corrente, _cartao]);
      await tocar(tester, find.byKey(const Key('escolher_arquivo')));
      expect(find.byKey(const Key('conta_no_arquivo_1')), findsOneWidget);
      // nenhuma conta lembrada ainda: sem destino, nao ha' o que importar
      expect(find.byKey(const Key('importar')), findsNothing);

      // o cartao do arquivo so' oferece as contas de cartao
      await tocar(tester, find.byKey(const Key('conta_no_arquivo_1')));
      expect(find.text('Corrente'), findsNothing);
      await _naFolha(tester, 'Visa');
      await _destino(tester, 0, 'Corrente');
      await tocar(tester, find.byKey(const Key('importar')));
      expect(find.textContaining('4 linhas novas'), findsOneWidget);
      expect(find.byKey(Key('resumo_$corrente')), findsOneWidget);

      await tocar(tester, find.byKey(const Key('ver_a_caixa')));
      expect(find.byKey(const Key('tela_caixa')), findsOneWidget);
      expect(find.text('LOJA ONLINE'), findsOneWidget);
      expect(find.text('Confirmar os 4 sem dúvida'), findsOneWidget);

      // de novo: as contas vem lembradas e tudo ja' estava la'
      await tocar(tester, find.byKey(const Key('importar_da_caixa')));
      banca.arquivos.proximo = arquivoDeMentira(contas: [_corrente, _cartao]);
      await tocar(tester, find.byKey(const Key('escolher_arquivo')));
      expect(find.byKey(const Key('ja_importado')), findsOneWidget);
      expect(find.textContaining('Entra em Corrente'), findsOneWidget);
      expect(find.textContaining('Entra em Visa'), findsOneWidget);
      await tocar(tester, find.byKey(const Key('importar')));
      expect(find.textContaining('Nada novo'), findsOneWidget);
      expect((await _caixa(banca)).length, 4);

      await tocar(tester, find.byKey(const Key('ver_a_caixa')));
      await _voltar(tester);
      await tocar(tester, find.text('Início').last);
      expect(find.text('4 linhas a confirmar'), findsOneWidget);
    },
  );

  testWidgets(
    'a caixa: deslizar confirma e descarta, o lote confirma o resto, e trocar a categoria oferece a regra',
    (tester) async {
      final banca = await _aberta(tester);
      final corrente = await _novaConta(banca, 'Corrente', .corrente);
      await banca.nucleo.importarArquivo(
        banca.sessao.espaco,
        arquivoDeMentira(contas: [_corrente]),
        null,
        [DestinoDaConta(indice: 0, conta: corrente, comoReais: false)],
      );
      await banca.sessao.depoisDeGravar();
      await tester.pumpAndSettle();
      expect(find.text('3 linhas a confirmar'), findsOneWidget);
      await tocar(tester, find.byKey(const Key('caixa_no_inicio')));
      final itens = await _caixa(banca);
      String id(String descricao) =>
          itens.firstWhere((i) => i.descricao == descricao).id;

      // trocar a categoria no ajuste: lanca com ela e oferece a regra com o texto editavel
      await tocar(tester, find.text('CAFE DO ZE'));
      expect(find.byKey(const Key('tela_ajuste')), findsOneWidget);
      await tocar(tester, find.byKey(const Key('categoria')));
      await _naFolha(tester, 'Comer fora');
      await tocar(tester, find.byKey(const Key('confirmar')));
      expect(find.byKey(const Key('oferta_de_regra')), findsOneWidget);
      await tester.enterText(find.byKey(const Key('texto_da_regra')), 'cafe');
      await tocar(tester, find.byKey(const Key('regra_sim')));
      final regras = await banca.nucleo.regras(banca.sessao.espaco);
      expect(
        [for (final r in regras) (r.contem, r.categoria)],
        [('cafe', _categoria(banca, 'Comer fora'))],
      );
      final cafe = (await banca.nucleo.movimentos(
        banca.sessao.espaco,
        const FiltroDeMovimentos(texto: 'cafe', limite: 50),
      )).single;
      expect(cafe.categoria, _categoria(banca, 'Comer fora'));

      // deslizar para a esquerda descarta
      await tester.drag(
        find.byKey(ValueKey('deslizar_${id('POSTO BOA VIAGEM')}')),
        const Offset(-500, 0),
      );
      await tester.pumpAndSettle();
      expect(find.text('POSTO BOA VIAGEM'), findsNothing);
      // para a direita confirma com a sugerida (nenhuma)
      await tester.drag(
        find.byKey(ValueKey('deslizar_${id('SALARIO')}')),
        const Offset(500, 0),
      );
      await tester.pumpAndSettle();
      expect(await _caixa(banca), isEmpty);
      expect(find.byKey(const Key('recado_da_caixa')), findsOneWidget);
      final salario = (await banca.nucleo.movimentos(
        banca.sessao.espaco,
        const FiltroDeMovimentos(texto: 'salario', limite: 50),
      )).single;
      expect((salario.valor, salario.categoria), (250000, null));

      // o mesmo extrato de novo: o cafe ja' veio, o posto descartado nao volta, o salario ja' foi
      await banca.nucleo.importarArquivo(
        banca.sessao.espaco,
        arquivoDeMentira(
          contas: const [
            ContaDeMentira(
              numero: '111-1',
              linhas: [
                LinhaDoExtrato(
                  data: '2026-12-11',
                  valor: -1500,
                  descricao: 'CAFE DO ZE',
                  fitid: 'C4',
                ),
                LinhaDoExtrato(
                  data: '2026-12-11',
                  valor: -3000,
                  descricao: 'FARMACIA',
                  fitid: 'C5',
                ),
              ],
            ),
          ],
        ),
        null,
        [DestinoDaConta(indice: 0, conta: corrente, comoReais: false)],
      );
      await banca.sessao.depoisDeGravar();
      await tester.pumpAndSettle();
      // a regra aprendida ja' sugere a categoria; o lote confirma os dois
      expect(find.textContaining('Comer fora'), findsOneWidget);
      await tocar(tester, find.byKey(const Key('confirmar_lote')));
      await tocar(tester, find.byKey(const Key('confirmar_lote_sim')));
      expect(await _caixa(banca), isEmpty);
      final cafes = await banca.nucleo.movimentos(
        banca.sessao.espaco,
        const FiltroDeMovimentos(texto: 'cafe', limite: 50),
      );
      expect(
        [for (final m in cafes) m.categoria],
        [_categoria(banca, 'Comer fora'), _categoria(banca, 'Comer fora')],
      );
    },
  );

  testWidgets(
    "o 'ja lancado?' casa com o digitado a mao, e Novo lanca a parte",
    (tester) async {
      final banca = await _aberta(tester);
      final corrente = await _novaConta(banca, 'Corrente', .corrente);
      final digitado = await banca.nucleo.salvarLancamento(
        banca.sessao.espaco,
        null,
        DadosDoLancamento(
          conta: corrente,
          valor: -4590,
          data: '2026-12-08',
          descricao: 'gasolina',
        ),
      );
      await banca.nucleo.importarArquivo(
        banca.sessao.espaco,
        arquivoDeMentira(contas: [_corrente]),
        null,
        [DestinoDaConta(indice: 0, conta: corrente, comoReais: false)],
      );
      await banca.sessao.depoisDeGravar();
      await tester.pumpAndSettle();
      await tocar(tester, find.byKey(const Key('caixa_no_inicio')));
      final posto = (await _caixa(banca))
          .firstWhere((i) => i.descricao == 'POSTO BOA VIAGEM');
      expect(find.textContaining('Já lançado? "gasolina"'), findsOneWidget);
      // o lote nao leva a linha com duvida, e ela nao confirma no deslize
      expect(find.text('Confirmar os 2 sem dúvida'), findsOneWidget);
      await tester.drag(
        find.byKey(ValueKey('deslizar_${posto.id}')),
        const Offset(500, 0),
      );
      await tester.pumpAndSettle();
      expect(find.text('POSTO BOA VIAGEM'), findsOneWidget);

      await tocar(tester, find.byKey(Key('casar_${posto.id}')));
      expect(find.text('POSTO BOA VIAGEM'), findsNothing);
      final postos = await banca.nucleo.movimentos(
        banca.sessao.espaco,
        const FiltroDeMovimentos(texto: 'gasolina', limite: 50),
      );
      expect([for (final m in postos) m.id], [digitado.id]);
      expect(
        await banca.nucleo.movimentos(
          banca.sessao.espaco,
          const FiltroDeMovimentos(texto: 'posto', limite: 50),
        ),
        isEmpty,
      );
    },
  );

  testWidgets(
    'planilha com palpite: confere as colunas antes; da segunda vez o molde vem lembrado',
    (tester) async {
      final banca = await _aberta(tester);
      await _novaConta(banca, 'Corrente', .corrente);
      await _irParaImportar(tester);
      Uint8List planilha() => arquivoDeMentira(
        campos: const ['Data', 'Historico', 'Valor'],
        contas: const [
          ContaDeMentira(
            tipo: TipoNoArquivo.desconhecida,
            linhas: [
              LinhaDoExtrato(
                data: '2026-12-05',
                valor: -2000,
                descricao: 'PADARIA',
              ),
            ],
          ),
        ],
        naoLidas: const [
          NaoLida(
            onde: 7,
            motivo: MotivoDaNaoLida.saldo,
            texto: 'SALDO DO DIA;;1.234,56',
          ),
        ],
      );
      banca.arquivos.proximo = planilha();
      await tocar(tester, find.byKey(const Key('escolher_arquivo')));
      expect(find.byKey(const Key('mapear')), findsOneWidget);
      expect(find.byKey(const Key('amostra')), findsOneWidget);
      // enquanto confere as colunas, nao importa
      expect(find.byKey(const Key('importar')), findsNothing);
      await tocar(tester, find.byKey(const Key('ler_com_as_colunas')));
      expect(find.byKey(const Key('mapear')), findsNothing);
      expect(find.text('As que você escolheu.'), findsOneWidget);
      // a linha que nao entra aparece com o texto do arquivo
      await tocar(tester, find.byKey(const Key('nao_lidas')));
      expect(find.text('SALDO DO DIA;;1.234,56'), findsOneWidget);
      await _destino(tester, 0, 'Corrente');
      await tocar(tester, find.byKey(const Key('importar')));
      expect(find.textContaining('1 linha nova foi'), findsOneWidget);

      await _voltar(tester);
      await tocar(tester, find.byKey(const Key('importar_extrato')));
      banca.arquivos.proximo = planilha();
      await tocar(tester, find.byKey(const Key('escolher_arquivo')));
      expect(find.byKey(const Key('mapear')), findsNothing);
      expect(find.text('As mesmas da última vez.'), findsOneWidget);
    },
  );

  testWidgets(
    'a linha cuja conta foi excluida diz isso, so se descarta e nao prende o lote',
    (tester) async {
      final banca = await _aberta(tester);
      final corrente = await _novaConta(banca, 'Corrente', .corrente);
      final antiga = await _novaConta(banca, 'Antiga', .corrente);
      LinhaDoExtrato linha(String texto, int valor) =>
          LinhaDoExtrato(data: '2026-12-10', valor: valor, descricao: texto);
      await banca.nucleo.importarArquivo(
        banca.sessao.espaco,
        arquivoDeMentira(
          contas: [
            ContaDeMentira(
              numero: '1',
              linhas: [linha('FICOU', -1000), linha('E ESTA', -1700)],
            ),
            ContaDeMentira(numero: '2', linhas: [linha('ORFA', -2500)]),
          ],
        ),
        null,
        [
          DestinoDaConta(indice: 0, conta: corrente, comoReais: false),
          DestinoDaConta(indice: 1, conta: antiga, comoReais: false),
        ],
      );
      // a exclusao de hoje recusa; o banco de antes dela pode ter ficado assim
      banca.nucleo.excluirSemConferir(antiga);
      await banca.sessao.depoisDeGravar();
      await tester.pumpAndSettle();
      await tocar(tester, find.byKey(const Key('caixa_no_inicio')));

      expect(
        find.text('A conta desta linha foi excluída: não há onde lançar.'),
        findsOneWidget,
      );
      final orfa = (await _caixa(banca)).firstWhere((i) => i.conta == antiga);
      expect(find.byKey(Key('novo_${orfa.id}')), findsNothing);
      await tocar(tester, find.byKey(const Key('confirmar_lote')));
      await tocar(tester, find.byKey(const Key('confirmar_lote_sim')));
      expect((await _caixa(banca)).single.id, orfa.id);
      await tocar(tester, find.byKey(Key('sem_conta_${orfa.id}')));
      expect(await _caixa(banca), isEmpty);
      // nao ha' para onde desfazer
      expect(find.textContaining('Descartado.'), findsOneWidget);
      expect(find.byKey(const Key('desfazer')), findsNothing);
    },
  );

  testWidgets('as regras: criar, alterar e excluir com Desfazer', (
    tester,
  ) async {
    final banca = await _aberta(tester);
    await tocar(tester, find.text('Ajustes').last);
    await tocar(tester, find.byKey(const Key('abrir_regras')));
    expect(find.byKey(const Key('sem_regras')), findsOneWidget);

    await tocar(tester, find.byKey(const Key('nova_regra')));
    await tester.enterText(find.byKey(const Key('texto_da_regra')), 'Uber');
    // sem categoria nao grava
    await tocar(tester, find.byKey(const Key('salvar')));
    expect(find.text('Escolha a categoria.'), findsOneWidget);
    await tocar(tester, find.byKey(const Key('categoria_da_regra')));
    await _naFolha(tester, 'Aplicativo');
    await tocar(tester, find.byKey(const Key('salvar')));
    expect(find.byKey(const Key('regra_uber')), findsOneWidget);

    await tocar(tester, find.byKey(const Key('regra_uber')));
    await tester.enterText(find.byKey(const Key('texto_da_regra')), '99 pop');
    await tocar(tester, find.byKey(const Key('salvar')));
    expect(find.byKey(const Key('regra_99 pop')), findsOneWidget);
    expect(find.byKey(const Key('regra_uber')), findsNothing);

    await tocar(tester, find.byKey(const Key('regra_99 pop')));
    await tocar(tester, find.byKey(const Key('excluir')));
    expect(find.byKey(const Key('sem_regras')), findsOneWidget);
    await tester.tap(find.byKey(const Key('desfazer')));
    await tester.pumpAndSettle();
    expect(find.byKey(const Key('regra_99 pop')), findsOneWidget);
    final regras = await banca.nucleo.regras(banca.sessao.espaco);
    expect(
      [for (final r in regras) r.categoria],
      [_categoria(banca, 'Aplicativo')],
    );
  });

  testWidgets(
    'o contador da caixa que falha nao some calado: o cartao avisa e leva a caixa',
    (tester) async {
      final banca = await _aberta(tester);
      final corrente = await _novaConta(banca, 'Corrente', .corrente);
      banca.nucleo.falhaAoContarACaixa = 'registro.nao_encontrado';
      await banca.nucleo.importarArquivo(
        banca.sessao.espaco,
        arquivoDeMentira(contas: [_corrente]),
        null,
        [DestinoDaConta(indice: 0, conta: corrente, comoReais: false)],
      );
      await banca.sessao.depoisDeGravar();
      await tester.pumpAndSettle();
      expect(find.byKey(const Key('caixa_no_inicio')), findsOneWidget);
      expect(find.textContaining('Não deu para contar'), findsOneWidget);
      await tocar(tester, find.byKey(const Key('caixa_no_inicio')));
      expect(find.text('CAFE DO ZE'), findsOneWidget);
    },
  );

  testWidgets('o Desfazer da regra que falha mostra o erro', (tester) async {
    final banca = await _aberta(tester);
    await banca.nucleo.salvarRegra(
      banca.sessao.espaco,
      null,
      'uber',
      _categoria(banca, 'Aplicativo'),
    );
    await tocar(tester, find.text('Ajustes').last);
    await tocar(tester, find.byKey(const Key('abrir_regras')));
    await tocar(tester, find.byKey(const Key('regra_uber')));
    await tocar(tester, find.byKey(const Key('excluir')));
    banca.nucleo.falhaAoGravar = 'registro.nao_encontrado';
    await tester.tap(find.byKey(const Key('desfazer')));
    await tester.pumpAndSettle();
    expect(find.text(textoDoErro('registro.nao_encontrado')), findsOneWidget);
    expect(find.byKey(const Key('sem_regras')), findsOneWidget);
  });
}
