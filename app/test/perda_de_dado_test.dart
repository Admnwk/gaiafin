// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

/// O que nao pode se perder: os backups da pasta, a frase de recuperacao e o comeco do banco, com a operacao recusada,
/// cortada no meio ou repetida.
library;

import 'dart:async';
import 'dart:io';
import 'dart:ui' show AppExitResponse;

import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:gaiafin/aplicativo.dart';
import 'package:gaiafin/backup.dart';
import 'package:gaiafin/nucleo.dart';
import 'package:gaiafin/preferencias.dart';
import 'package:gaiafin/sessao.dart';
import 'package:material_ui/material_ui.dart';

import 'banca.dart';

const _pasta = 'pasta-do-backup';
const _falha = Falha(codigo: 'arquivo.falha', esperaS: 0);

Future<Banca> _aberta() async {
  final banca = Banca();
  await banca.sessao.iniciar();
  await banca.sessao.criar(pin, TipoDeSegredo.pin);
  await banca.sessao.concluirPrimeiraVez();
  return banca;
}

Future<void> _comPasta(Banca banca) async {
  banca.destino.proximaPasta = _pasta;
  expect(await banca.sessao.escolherPastaDoBackup(), isTrue);
}

Future<void> _lancar(Banca banca) async {
  final sessao = banca.sessao;
  await banca.nucleo.salvarLancamento(
    sessao.espaco,
    null,
    DadosDoLancamento(
      conta: sessao.contas.first.id,
      valor: -1500,
      data: sessao.hoje,
      descricao: 'padaria',
    ),
  );
  await sessao.depoisDeGravar();
}

Set<String> _nomes(Banca banca) => banca.destino.pastas[_pasta]!.keys.toSet();

Future<String> _codigo(Future<Object?> Function() fazer) async {
  try {
    await fazer();
  } on Falha catch (f) {
    return f.codigo;
  }
  fail('devia falhar');
}

Future<Banca> _naTela(WidgetTester tester, {String? senha}) async {
  final banca = await montar(tester, comBanco: true, senha: senha);
  if (senha == null) {
    await digitar(tester, pin);
  } else {
    await tester.enterText(find.byKey(const Key('senha')), senha);
    await tocar(tester, find.text('Entrar'));
  }
  expect(banca.sessao.fase, Fase.aberta);
  return banca;
}

/// Ajustes > frase nova, ate' a frase aparecer.
Future<void> _pedirFrase(WidgetTester tester) async {
  await tocar(tester, find.text('Ajustes'));
  await tocar(tester, find.byKey(const Key('nova_frase')));
  await tester.enterText(find.byKey(const Key('segredo_atual')), pin);
  await tocar(tester, find.byKey(const Key('confirmar_segredo')));
  expect(find.text('Anote a frase de recuperação'), findsOneWidget);
}

/// Responde a conferencia da frase que esta' na tela, sem tocar em Conferir.
Future<void> _responder(WidgetTester tester) async {
  final palavras = [
    for (var n = 1; n <= 24; n++)
      tester
          .widget<Text>(find.byKey(Key('palavra_$n'), skipOffstage: false))
          .data!,
  ];
  await tocar(tester, find.text('Anotei as 24 palavras'));
  for (var n = 1; n <= 24; n++) {
    if (find.text('Palavra $n').evaluate().isEmpty) continue;
    await tocar(tester, find.byKey(Key('opcao_${n}_${palavras[n - 1]}')));
  }
}

/// O programa que morre no meio da escrita: o pedaco fica na pasta com o nome do backup, e ninguem o tira.
class _MorreGravando extends DestinoDeMentira {
  _MorreGravando(super.agora);

  bool morrer = false;

  @override
  Future<String> gravar(String pasta, String nome, Uint8List bytes) async {
    if (!morrer) return super.gravar(pasta, nome, bytes);
    morrer = false;
    await super.gravar(
      pasta,
      nome,
      Uint8List.sublistView(bytes, 0, bytes.length - 3),
    );
    return Completer<String>().future;
  }
}

/// A pasta na nuvem que demora: a proxima listagem ainda nao traz o arquivo.
class _DemoraAListar extends DestinoDeMentira {
  _DemoraAListar(super.agora);

  String? escondido;

  @override
  Future<List<BackupNaPasta>> listar(String pasta) async {
    final nome = escondido;
    escondido = null;
    return [
      for (final b in await super.listar(pasta))
        if (b.nome != nome) b,
    ];
  }
}

/// A gravacao na pasta so' responde quando completar.
class _SeguraGravando extends DestinoDeMentira {
  _SeguraGravando(super.agora);

  Completer<void>? segura;

  /// Roda uma vez, com o arquivo ja' na pasta.
  Future<void> Function()? depois;

  @override
  Future<String> gravar(String pasta, String nome, Uint8List bytes) async {
    final espera = segura;
    segura = null;
    await espera?.future;
    final gravado = await super.gravar(pasta, nome, bytes);
    final passo = depois;
    depois = null;
    await passo?.call();
    return gravado;
  }
}

void main() {
  group('restaurar por cima e os backups da pasta', () {
    test('tentativas recusadas nao gravam nem apagam nenhum', () async {
      final banca = await _aberta();
      await _lancar(banca);
      await _comPasta(banca);
      for (var i = 1; i < backupsGuardados; i++) {
        banca.agora = banca.agora.add(const Duration(days: 1));
        await banca.sessao.fazerBackup();
      }
      final antes = _nomes(banca);
      final bytes = banca.destino.pastas[_pasta]!.values.first.$1;
      for (final (frase, segredo, codigo) in [
        for (var i = 0; i < 4; i++)
          (fraseDeMentira, '90817263', 'guarda.segredo_errado'),
        for (var i = 0; i < 8; i++) ('outra frase', pin, 'guarda.frase_errada'),
      ]) {
        banca.agora = banca.agora.add(const Duration(minutes: 1));
        expect(
          await _codigo(
            () => banca.sessao.restaurarPorCima(
              bytes,
              AberturaDoBackup.frase,
              frase,
              segredo,
            ),
          ),
          codigo,
        );
      }
      expect(_nomes(banca), antes);
    });

    test('o backup de antes de restaurar nao toma o lugar de nenhum, e nenhum o tira', () async {
      final banca = await _aberta();
      await _lancar(banca);
      await _comPasta(banca);
      for (var i = 1; i < backupsGuardados; i++) {
        banca.agora = banca.agora.add(const Duration(days: 1));
        await banca.sessao.fazerBackup();
      }
      final antes = _nomes(banca);
      await banca.sessao.restaurarPorCima(
        banca.nucleo.backupDeOutroAparelho(),
        AberturaDoBackup.frase,
        fraseDeMentira,
        pin,
      );
      expect(_nomes(banca), containsAll(antes));
      final deSeguranca = _nomes(banca).difference(antes);
      expect(deSeguranca, hasLength(1));
      expect(nomeDeAntesDeRestaurar(deSeguranca.single), isTrue);
      for (var i = 0; i < backupsGuardados + 2; i++) {
        banca.agora = banca.agora.add(const Duration(days: 1));
        await banca.sessao.fazerBackup();
      }
      expect(_nomes(banca), contains(deSeguranca.single));
      expect(_nomes(banca), hasLength(backupsGuardados + 1));
    });

    test(
      'os dados que mudam com o seletor do backup aberto nao se perdem',
      () async {
        final banca = await _aberta();
        await _lancar(banca);
        final segura = banca.destino.seguraExportar = Completer<void>();
        final codigo = _codigo(
          () => banca.sessao.restaurarPorCima(
            banca.nucleo.backupDeOutroAparelho(),
            AberturaDoBackup.frase,
            fraseDeMentira,
            pin,
          ),
        );
        await pumpEventQueue();
        await _lancar(banca);
        segura.complete();
        expect(await codigo, 'backup.mudou_no_meio');
        expect(banca.nucleo.lancados, hasLength(2));
        expect(banca.sessao.fase, Fase.aberta);
      },
    );

    test(
      'o que entra no banco com o backup de antes ja feito para a restauracao',
      () async {
        final banca = await _aberta();
        final destino = _SeguraGravando(() => banca.agora);
        final sessao = Sessao(
          nucleo: banca.nucleo,
          cofre: banca.cofre,
          preferencias: banca.preferencias,
          destino: destino,
          avisos: banca.avisos,
          agora: () => banca.agora,
        );
        await sessao.iniciar();
        await sessao.abrir(pin);
        destino.proximaPasta = _pasta;
        await sessao.escolherPastaDoBackup();
        await banca.preferencias.marcarFrase(conferida: true);
        destino.depois = () => _lancar(banca);
        final outro = banca.nucleo.backupDeOutroAparelho(
          senha: 'uma senha longa',
        );
        Future<bool> restaurar() => sessao.restaurarPorCima(
          outro,
          AberturaDoBackup.senha,
          'uma senha longa',
          pin,
        );
        final primeira = _codigo(restaurar);
        await expectLater(restaurar(), throwsStateError);
        expect(await primeira, 'backup.mudou_no_meio');
        expect(banca.nucleo.lancados, hasLength(1));
        expect(banca.preferencias.fraseConferida, isTrue);
      },
    );

    test(
      'a frase conferida com o seletor aberto segue conferida na recusa',
      () async {
        final banca = await _aberta();
        final segura = banca.destino.seguraExportar = Completer<void>();
        banca.nucleo.excecaoSemTrocar = const Falha(
          codigo: 'backup.ilegivel',
          esperaS: 0,
        );
        final codigo = _codigo(
          () => banca.sessao.restaurarPorCima(
            banca.nucleo.backupDeOutroAparelho(senha: 'uma senha longa'),
            AberturaDoBackup.senha,
            'uma senha longa',
            pin,
          ),
        );
        await pumpEventQueue();
        final nova = await banca.sessao.sortearFrase(pin);
        await banca.sessao.trocarFrase(pin, nova);
        segura.complete();
        expect(await codigo, 'backup.ilegivel');
        expect(banca.nucleo.frase, nova);
        expect(banca.preferencias.fraseConferida, isTrue);
      },
    );

    test('a restauracao que falha e se repete nao enche a pasta', () async {
      final banca = await _aberta();
      await _lancar(banca);
      await _comPasta(banca);
      for (var i = 0; i < 3; i++) {
        banca.agora = banca.agora.add(const Duration(minutes: 1));
        banca.nucleo.excecaoSemTrocar = _falha;
        expect(
          await _codigo(
            () => banca.sessao.restaurarPorCima(
              banca.nucleo.backupDeOutroAparelho(),
              AberturaDoBackup.frase,
              fraseDeMentira,
              pin,
            ),
          ),
          'arquivo.falha',
        );
      }
      expect(_nomes(banca).where(nomeDeAntesDeRestaurar), hasLength(1));
    });

    test(
      'o backup do mesmo banco nao mexe na frase de agora; o de outro, sim',
      () async {
        final banca = await _aberta();
        await _comPasta(banca);
        final velho = await banca.nucleo.fazerBackup();
        final nova = await banca.sessao.sortearFrase(pin);
        await banca.sessao.trocarFrase(pin, nova);

        expect(
          await banca.sessao.restaurarPorCima(
            velho,
            AberturaDoBackup.frase,
            fraseDeMentira,
            pin,
          ),
          isFalse,
        );
        expect(banca.nucleo.frase, nova);
        expect(banca.preferencias.fraseConferida, isTrue);

        expect(
          await banca.sessao.restaurarPorCima(
            banca.nucleo.backupDeOutroAparelho(senha: 'uma senha longa'),
            AberturaDoBackup.senha,
            'uma senha longa',
            pin,
          ),
          isTrue,
        );
        expect(banca.nucleo.frase, fraseDeMentira);
        expect(banca.preferencias.fraseConferida, isFalse);
      },
    );
  });

  group('dois aparelhos na mesma pasta', () {
    test('cada um so tira os seus, e os de nome antigo ficam', () async {
      final celular = await _aberta();
      final computador = await _aberta();
      await _comPasta(celular);
      computador.destino.pastas[_pasta] = celular.destino.pastas[_pasta]!;
      computador.agora = celular.agora.subtract(const Duration(days: 30));
      await _comPasta(computador);
      expect(
        celular.preferencias.aparelho,
        isNot(computador.preferencias.aparelho),
      );
      final pasta = celular.destino.pastas[_pasta]!;
      final doComputador = pasta.keys.singleWhere(
        (n) => nomeDoAparelho(n, computador.preferencias.aparelho!),
      );
      pasta['gaiafin-2026-01-02-0900.gfbak'] = (pasta[doComputador]!.$1, 1);
      for (var i = 0; i < backupsGuardados + 3; i++) {
        celular.agora = celular.agora.add(const Duration(days: 1));
        await celular.sessao.fazerBackup();
      }
      expect(pasta.keys, contains(doComputador));
      expect(pasta.keys, contains('gaiafin-2026-01-02-0900.gfbak'));
      expect(pasta, hasLength(backupsGuardados + 2));
    });

    test('o nome do aparelho e o mesmo depois de reabrir', () async {
      final banca = await _aberta();
      await _comPasta(banca);
      final reaberta = Preferencias(banca.armazem);
      await reaberta.carregar();
      expect(reaberta.aparelho, banca.preferencias.aparelho);
      expect(reaberta.inacabados, isEmpty);
    });
  });

  test(
    'o backup que o programa nao terminou de gravar sai no proximo',
    () async {
      final banca = await _aberta();
      await _comPasta(banca);
      final destino = _MorreGravando(() => banca.agora)
        ..pastas.addAll(banca.destino.pastas)
        ..morrer = true;
      Sessao aberta() => Sessao(
        nucleo: banca.nucleo,
        cofre: banca.cofre,
        preferencias: banca.preferencias,
        destino: destino,
        avisos: banca.avisos,
        agora: () => banca.agora,
      );
      final primeira = aberta();
      await primeira.iniciar();
      await primeira.abrir(pin);
      banca.agora = banca.agora.add(const Duration(days: 1));
      unawaited(primeira.fazerBackup());
      await pumpEventQueue();
      expect(_nomes(banca), hasLength(2));
      final pedaco = banca.preferencias.inacabados.keys.single;
      expect(_nomes(banca), contains(pedaco));

      // outra abertura do programa, com o que ficou no disco
      await banca.preferencias.carregar();
      final segunda = aberta();
      await segunda.iniciar();
      await segunda.abrir(pin);
      banca.agora = banca.agora.add(const Duration(days: 1));
      await segunda.fazerBackup();
      expect(_nomes(banca), isNot(contains(pedaco)));
      expect(_nomes(banca), hasLength(2));
      expect(banca.preferencias.inacabados, isEmpty);
    },
  );

  test('o anotado que ficou inteiro e a pasta que nao se le ficam', () async {
    final banca = await _aberta();
    await _comPasta(banca);
    final bom = _nomes(banca).single;
    await banca.preferencias.comecarBackup(_pasta, (_) => bom);
    // a leitura falha: nao se sabe se e' um pedaco, e o backup de agora se faz do mesmo jeito
    banca.agora = banca.agora.add(const Duration(days: 1));
    banca.destino.falhaAoLer = 'arquivo.falha';
    await banca.sessao.fazerBackup();
    expect(_nomes(banca), hasLength(2));
    expect(banca.preferencias.inacabados.keys, {bom});
    // lido, confere: fica
    banca.agora = banca.agora.add(const Duration(days: 1));
    await banca.sessao.fazerBackup();
    expect(_nomes(banca), contains(bom));
    expect(banca.preferencias.inacabados, isEmpty);
  });

  test(
    'o banco que fechou com a pasta boa nao vira pasta sem resposta',
    () async {
      final banca = await _aberta();
      await _comPasta(banca);
      banca.nucleo.falhaAoFazerBackup = 'sessao.fechada';
      await expectLater(banca.sessao.fazerBackup(), throwsA(isA<Falha>()));
      expect(banca.preferencias.falhaDoBackup, 'sessao.fechada');
    },
  );

  test(
    'o backup gravado que nao se consegue reler fica, e o proximo o confere',
    () async {
      final banca = await _aberta();
      await _comPasta(banca);
      banca.agora = banca.agora.add(const Duration(days: 1));
      banca.destino.falhaAoLer = 'backup.sem_resposta';
      await expectLater(banca.sessao.fazerBackup(), throwsA(isA<Falha>()));
      expect(_nomes(banca), hasLength(2));
      expect(banca.preferencias.inacabados, hasLength(1));
      expect(banca.preferencias.falhaDoBackup, 'backup.sem_resposta');
      banca.agora = banca.agora.add(const Duration(days: 1));
      await banca.sessao.fazerBackup();
      expect(_nomes(banca), hasLength(3));
      expect(banca.preferencias.inacabados, isEmpty);
    },
  );

  test(
    'o inacabado que nao se le nao toma a vaga de um bom, e os outros saem',
    () async {
      final banca = await _aberta();
      await _comPasta(banca);
      for (var i = 1; i < backupsGuardados; i++) {
        banca.agora = banca.agora.add(const Duration(days: 1));
        await banca.sessao.fazerBackup();
      }
      final bons = _nomes(banca);
      final pasta = banca.destino.pastas[_pasta]!;
      final pedacos = <String>[];
      for (var i = 0; i < 2; i++) {
        banca.agora = banca.agora.add(const Duration(hours: 1));
        final pedaco = await banca.preferencias.comecarBackup(
          _pasta,
          (aparelho) => nomeDoBackup(aparelho, banca.agora),
        );
        final inteiro = pasta[bons.first]!.$1;
        pasta[pedaco] = (
          Uint8List.sublistView(inteiro, 0, inteiro.length - 3),
          banca.agora.millisecondsSinceEpoch,
        );
        pedacos.add(pedaco);
      }
      // a leitura do primeiro falha: fica para a proxima, sem contar; o segundo sai
      banca.agora = banca.agora.add(const Duration(hours: 1));
      banca.destino.falhaAoLer = 'arquivo.falha';
      await banca.sessao.fazerBackup();
      expect(_nomes(banca), contains(pedacos.first));
      expect(_nomes(banca), isNot(contains(pedacos.last)));
      expect(banca.preferencias.inacabados.keys, {pedacos.first});
      expect(_nomes(banca).intersection(bons), hasLength(backupsGuardados - 1));

      // desligar o automatico e voltar a' mesma pasta nao esquece o que falta tirar
      await banca.sessao.esquecerPastaDoBackup();
      banca.agora = banca.agora.add(const Duration(hours: 1));
      await _comPasta(banca);
      expect(_nomes(banca), isNot(contains(pedacos.first)));
    },
  );

  test(
    'o inacabado do banco que saiu fica, e nao toma a vaga de um bom',
    () async {
      final banca = await _aberta();
      await _comPasta(banca);
      final pasta = banca.destino.pastas[_pasta]!;
      final pedaco = await banca.preferencias.comecarBackup(
        _pasta,
        (aparelho) =>
            nomeDoBackup(aparelho, banca.agora.add(const Duration(hours: 1))),
      );
      pasta[pedaco] = (
        Uint8List.sublistView(pasta.values.first.$1, 0, 20),
        banca.agora.millisecondsSinceEpoch,
      );
      await banca.preferencias.esquecerUltimoBackup();
      // outra abertura do programa: o que ficou anotado no disco vale
      await banca.preferencias.carregar();
      for (var i = 0; i < backupsGuardados + 1; i++) {
        banca.agora = banca.agora.add(const Duration(days: 1));
        await banca.sessao.fazerBackup();
      }
      expect(_nomes(banca), contains(pedaco));
      expect(_nomes(banca), hasLength(backupsGuardados + 1));
    },
  );

  test('a pasta que mudou de lugar: o pedaco sai, e nenhum bom', () async {
    final banca = await _aberta();
    await _comPasta(banca);
    for (var i = 2; i < backupsGuardados; i++) {
      banca.agora = banca.agora.add(const Duration(days: 1));
      await banca.sessao.fazerBackup();
    }
    final bons = _nomes(banca);
    final arquivos = banca.destino.pastas.remove(_pasta)!;
    banca.agora = banca.agora.add(const Duration(hours: 1));
    final pedaco = await banca.preferencias.comecarBackup(
      _pasta,
      (aparelho) => nomeDoBackup(aparelho, banca.agora),
    );
    arquivos[pedaco] = (
      Uint8List.sublistView(arquivos.values.first.$1, 0, 20),
      banca.agora.millisecondsSinceEpoch,
    );
    banca.destino.pastas['mudou'] = arquivos;
    banca.agora = banca.agora.add(const Duration(hours: 1));
    banca.destino.proximaPasta = 'mudou';
    await banca.sessao.escolherPastaDoBackup();
    expect(arquivos.keys, containsAll(bons));
    expect(arquivos.keys, isNot(contains(pedaco)));
    expect(arquivos, hasLength(backupsGuardados));
  });

  test('o inacabado que so aparece depois nao toma a vaga de um bom', () async {
    final banca = await _aberta();
    await _comPasta(banca);
    banca.agora = banca.agora.add(const Duration(days: 1));
    // o prazo venceu, e o arquivo ainda nao esta' na pasta quando o seguinte se faz
    banca.destino.falhaAoGravar = 'arquivo.falha';
    expect(await _codigo(banca.sessao.fazerBackup), 'arquivo.falha');
    final atrasado = banca.preferencias.inacabados.keys.single;
    banca.agora = banca.agora.add(const Duration(days: 1));
    await banca.sessao.fazerBackup();
    expect(banca.preferencias.inacabados.keys, {atrasado});
    final pasta = banca.destino.pastas[_pasta]!;
    pasta[atrasado] = (
      Uint8List.sublistView(pasta.values.first.$1, 0, 20),
      banca.agora.millisecondsSinceEpoch,
    );
    banca.agora = banca.agora.add(const Duration(days: 1));
    await banca.sessao.fazerBackup();
    expect(_nomes(banca), isNot(contains(atrasado)));
    expect(_nomes(banca), hasLength(3));

    // o que falha sempre nao faz a lista crescer sem fim
    for (var i = 0; i < inacabadosGuardados + 5; i++) {
      await banca.preferencias.comecarBackup(_pasta, (_) => 'gaiafin_$i.gfbak');
    }
    expect(banca.preferencias.inacabados, hasLength(inacabadosGuardados));
    expect(
      banca.preferencias.inacabados.keys.last,
      'gaiafin_${inacabadosGuardados + 4}.gfbak',
    );
  });

  test('o inacabado que aparece entre as duas listagens nao conta', () async {
    final banca = await _aberta();
    final destino = _DemoraAListar(() => banca.agora);
    final sessao = Sessao(
      nucleo: banca.nucleo,
      cofre: banca.cofre,
      preferencias: banca.preferencias,
      destino: destino,
      avisos: banca.avisos,
      agora: () => banca.agora,
    );
    await sessao.iniciar();
    await sessao.abrir(pin);
    destino.proximaPasta = _pasta;
    await sessao.escolherPastaDoBackup();
    for (var i = 1; i < backupsGuardados; i++) {
      banca.agora = banca.agora.add(const Duration(days: 1));
      await sessao.fazerBackup();
    }
    final pasta = destino.pastas[_pasta]!;
    final bons = pasta.keys.toList()..sort();
    banca.agora = banca.agora.add(const Duration(hours: 1));
    final pedaco = await banca.preferencias.comecarBackup(
      _pasta,
      (aparelho) => nomeDoBackup(aparelho, banca.agora),
    );
    pasta[pedaco] = (
      Uint8List.sublistView(pasta.values.first.$1, 0, 20),
      banca.agora.millisecondsSinceEpoch,
    );
    destino.escondido = pedaco;
    banca.agora = banca.agora.add(const Duration(hours: 1));
    await sessao.fazerBackup();
    // so' o mais velho deu lugar ao novo
    expect(pasta.keys, containsAll(bons.skip(1)));
  });

  test('a falha do automatico nao sai com o salvo em outro lugar', () async {
    final banca = await _aberta();
    final preferencias = banca.preferencias;
    await preferencias.backupFalhou(codigo: 'backup.pasta_perdida', ms: 1);
    await preferencias.backupAvulsoFalhou(codigo: 'arquivo.falha', ms: 2);
    await preferencias.backupAvulso(3);
    expect(preferencias.falhaDoBackup, 'backup.pasta_perdida');
    // e a que foi so' do salvo em outro lugar sai
    await preferencias.backupFeito(ms: 4, marca: 1, nome: 'a', pedido: 'a');
    await preferencias.backupAvulsoFalhou(codigo: 'arquivo.falha', ms: 5);
    await preferencias.backupAvulso(6);
    expect(preferencias.falhaDoBackup, isNull);
    // a falha que demorou a chegar, de um pedido antes do que deu certo
    await preferencias.backupAvulsoFalhou(codigo: 'arquivo.falha', ms: 5);
    expect(preferencias.falhaDoBackup, isNull);
  });

  testWidgets('Voltar durante a troca da senha do backup espera', (
    tester,
  ) async {
    final banca = await _naTela(tester);
    await tocar(tester, find.text('Ajustes'));
    await tocar(tester, find.byKey(const Key('abrir_backup')));
    await tocar(tester, find.byKey(const Key('senha_do_backup')));
    await tester.enterText(find.byKey(const Key('segredo_atual')), pin);
    await tocar(tester, find.byKey(const Key('confirmar_segredo')));
    for (final campo in ['senha_nova_do_backup', 'senha_repetida_do_backup']) {
      await tester.enterText(find.byKey(Key(campo)), 'uma senha bem longa');
    }
    await tester.pump();
    final segura = banca.nucleo.seguraSenhaDoBackup = Completer<void>();
    await tester.tap(find.byKey(const Key('definir_senha_do_backup')));
    await tester.pump();
    await tester.binding.handlePopRoute();
    await tester.pump(const Duration(seconds: 1));
    segura.complete();
    await tester.pumpAndSettle();
    expect(find.textContaining('Senha do backup definida'), findsOneWidget);
  });

  testWidgets('salvar em outro lugar: Voltar espera, e a falha aparece', (
    tester,
  ) async {
    final banca = await _naTela(tester);
    await tocar(tester, find.text('Ajustes'));
    await tocar(tester, find.byKey(const Key('abrir_backup')));
    var seletor = banca.destino.seguraExportar = Completer<void>();
    await tester.tap(find.byKey(const Key('exportar_backup')));
    await tester.pump();
    await tester.binding.handlePopRoute();
    await tester.pump(const Duration(seconds: 1));
    seletor.completeError(_falha);
    await tester.pumpAndSettle();
    expect(find.byType(SnackBar), findsOneWidget);
    expect(find.byKey(const Key('exportar_backup')), findsOneWidget);
    expect(banca.preferencias.falhaDoBackup, isNull);

    // bloqueou no meio: a tela que diria ja' saiu, e o Inicio conta
    await tester.pump(const Duration(seconds: 6));
    seletor = banca.destino.seguraExportar = Completer<void>();
    await tester.pumpAndSettle();
    await tester.tap(find.byKey(const Key('exportar_backup')));
    await tester.pump();
    await banca.sessao.bloquear();
    await tester.pumpAndSettle();
    await digitar(tester, pin);
    // ja' abriu de novo quando o destino responde
    seletor.completeError(_falha);
    await tester.pumpAndSettle();
    expect(banca.preferencias.falhaDoBackup, 'arquivo.falha');
    expect(find.byKey(const Key('cartao_do_backup')), findsOneWidget);
    // o que da' certo depois tira o aviso
    banca.destino.seguraExportar = null;
    await banca.sessao.exportarBackup();
    expect(banca.preferencias.falhaDoBackup, isNull);
  });

  test(
    'o inacabado de outra pasta nao tira da conta o de mesmo nome',
    () async {
      final banca = await _aberta();
      await _comPasta(banca);
      await banca.preferencias.comecarBackup(
        'outra-pasta',
        (aparelho) => _nomes(banca).single,
      );
      for (var i = 0; i < backupsGuardados; i++) {
        banca.agora = banca.agora.add(const Duration(days: 1));
        await banca.sessao.fazerBackup();
      }
      expect(_nomes(banca), hasLength(backupsGuardados));
    },
  );

  test(
    'a senha trocada com um backup no meio: o automatico grava outro',
    () async {
      final banca = await _aberta();
      final destino = _SeguraGravando(() => banca.agora);
      final sessao = Sessao(
        nucleo: banca.nucleo,
        cofre: banca.cofre,
        preferencias: banca.preferencias,
        destino: destino,
        avisos: banca.avisos,
        agora: () => banca.agora,
      );
      await sessao.iniciar();
      await sessao.abrir(pin);
      destino.proximaPasta = _pasta;
      await sessao.escolherPastaDoBackup();
      final segura = destino.segura = Completer<void>();
      banca.agora = banca.agora.add(const Duration(days: 1));
      final fazendo = sessao.fazerBackup();
      await pumpEventQueue();
      final trocando = sessao.definirSenhaDoBackup(pin, 'uma senha bem longa');
      await pumpEventQueue();
      // pedido com os dois na fila: decide depois deles
      final automatico = sessao.backupAutomatico();
      await pumpEventQueue();
      segura.complete();
      await fazendo;
      await trocando;
      await automatico;
      expect(destino.pastas[_pasta], hasLength(3));
      // com o PIN errado nada mudou: o ultimo continua valendo
      expect(
        await _codigo(() => sessao.definirSenhaDoBackup('99999999', null)),
        'guarda.segredo_errado',
      );
      await sessao.backupAutomatico();
      expect(destino.pastas[_pasta], hasLength(3));
    },
  );

  test('o de antes de restaurar de outro aparelho nao passa pelo daqui', () {
    final quando = DateTime(2026, 3, 4, 5, 6);
    expect(
      ehOPedido(
        nomeDoBackupDeAntes('0a1b2c3d', quando),
        nomeDoBackupDeAntes('ffffffff', quando),
      ),
      isFalse,
    );
    expect(
      nomeDoAparelho(nomeDoBackupDeAntes('0a1b2c3d', quando), '0a1b2c3d'),
      isFalse,
    );
  });

  test(
    'a frase ou a senha mudou: o automatico grava outro sem esperar a hora',
    () async {
      final banca = await _aberta();
      await _comPasta(banca);
      final nova = await banca.sessao.sortearFrase(pin);
      banca.destino.falhaAoGravar = 'arquivo.falha';
      await banca.sessao.trocarFrase(pin, nova);
      expect(banca.preferencias.falhaDoBackup, 'arquivo.falha');
      expect(_nomes(banca), hasLength(1));

      banca.agora = banca.agora.add(const Duration(minutes: 1));
      await banca.sessao.backupAutomatico();
      expect(_nomes(banca), hasLength(2));
      banca.agora = banca.agora.add(const Duration(minutes: 1));
      await banca.sessao.backupAutomatico();
      expect(_nomes(banca), hasLength(2), reason: 'ja saiu com a de agora');

      await banca.sessao.definirSenhaDoBackup(pin, 'uma senha bem longa');
      await banca.sessao.backupAutomatico();
      expect(_nomes(banca), hasLength(3));
    },
  );

  test(
    'salvar em outro lugar no computador: relido, e o que havia so sai no fim',
    () async {
      final pasta = Directory.systemTemp.createTempSync('gaiafin_teste');
      addTearDown(() => pasta.deleteSync(recursive: true));
      final caminho = '${pasta.path}${Platform.pathSeparator}meu.gfbak';
      File(caminho).writeAsStringSync('o de antes');
      const destino = DestinoEmDisco();
      // uma pasta no lugar do arquivo ao lado: nao da' para gravar
      final estorvo = Directory('$caminho.parcial')..createSync();
      expect(
        await _codigo(() => destino.gravarConferido(caminho, Uint8List(9))),
        'arquivo.falha',
      );
      expect(File(caminho).readAsStringSync(), 'o de antes');
      estorvo.deleteSync();
      await destino.gravarConferido(caminho, Uint8List.fromList([1, 2, 3]));
      expect(File(caminho).readAsBytesSync(), [1, 2, 3]);
      expect(pasta.listSync(), hasLength(1));
    },
  );

  group('a primeira abertura', () {
    test('o banco que falha ao ganhar o comeco nao leva a frase', () async {
      final banca = Banca();
      await banca.sessao.iniciar();
      banca.nucleo.falhaAoGravar = 'banco.falha';
      expect(await banca.sessao.criar(pin, TipoDeSegredo.pin), fraseDeMentira);
      expect(await _codigo(banca.sessao.concluirPrimeiraVez), 'banco.falha');
      await banca.sessao.concluirPrimeiraVez();
      expect(banca.sessao.contas, hasLength(1));
      expect(banca.sessao.categorias.length, greaterThan(20));
    });

    for (final comConta in [false, true]) {
      test('cortada ${comConta ? 'depois da conta' : 'depois do espaco'}: as '
          'categorias entram na proxima', () async {
        final banca = Banca();
        await banca.nucleo.criarGuarda(pin, TipoDeSegredo.pin);
        final espaco = await banca.nucleo.criarEspaco(
          'Pessoal',
          TipoDeEspaco.pessoal,
        );
        if (comConta) {
          await banca.nucleo.salvarConta(
            espaco.id,
            null,
            const DadosDaConta(
              nome: 'Carteira',
              tipo: TipoDeConta.dinheiro,
              saldoInicial: 0,
              arquivada: false,
            ),
          );
        }
        await banca.nucleo.fechar();
        await banca.sessao.iniciar();
        await banca.sessao.abrir(pin);
        expect(banca.sessao.contas, hasLength(1));
        expect(banca.sessao.categorias.length, greaterThan(20));
      });
    }

    testWidgets('o comeco do banco falhou: a frase ainda da para ver', (
      tester,
    ) async {
      final banca = await montar(tester);
      await tocar(tester, find.text('Começar'));
      await digitar(tester, pin);
      await digitar(tester, pin);
      await _responder(tester);
      banca.nucleo.falhaAoGravar = 'banco.falha';
      await tocar(tester, find.text('Conferir'));
      if (find.text('Agora não').evaluate().isNotEmpty) {
        await tocar(tester, find.text('Agora não'));
      }
      expect(banca.sessao.fase, Fase.primeiraVez);
      expect(find.byType(SnackBar), findsOneWidget, reason: 'a falha aparece');
      await tester.pump(const Duration(seconds: 6));
      await tester.pumpAndSettle();
      await tocar(tester, find.text('Ver a frase de novo'));
      expect(
        tester.widget<Text>(find.byKey(const Key('palavra_1'))).data,
        fraseDeMentira.split(' ').first,
      );
    });

    testWidgets('Voltar com a frase na tela pergunta antes de fechar', (
      tester,
    ) async {
      var fechou = false;
      tester.binding.defaultBinaryMessenger.setMockMethodCallHandler(
        SystemChannels.platform,
        (chamada) async {
          if (chamada.method == 'SystemNavigator.pop') fechou = true;
          return null;
        },
      );
      addTearDown(
        () => tester.binding.defaultBinaryMessenger.setMockMethodCallHandler(
          SystemChannels.platform,
          null,
        ),
      );
      await montar(tester);
      await tocar(tester, find.text('Começar'));
      await digitar(tester, pin);
      await digitar(tester, pin);
      expect(find.text('Anote a frase de recuperação'), findsOneWidget);
      await tester.binding.handlePopRoute();
      await tester.pumpAndSettle();
      expect(fechou, isFalse);
      await tocar(tester, find.byKey(const Key('continuar_anotando')));
      expect(find.text('Anote a frase de recuperação'), findsOneWidget);
      await tester.binding.handlePopRoute();
      await tester.pumpAndSettle();
      await tocar(tester, find.byKey(const Key('sair_sem_anotar')));
      expect(fechou, isTrue);
    });
  });

  group('a frase nova', () {
    testWidgets('Voltar durante o sorteio espera, sem perguntar nada', (
      tester,
    ) async {
      final banca = await _naTela(tester);
      await tocar(tester, find.text('Ajustes'));
      await tocar(tester, find.byKey(const Key('nova_frase')));
      final segura = banca.nucleo.seguraSorteio = Completer<void>();
      await tester.enterText(find.byKey(const Key('segredo_atual')), pin);
      await tester.pump();
      await tester.tap(find.byKey(const Key('confirmar_segredo')));
      await tester.pump();
      await tester.binding.handlePopRoute();
      await tester.pump(const Duration(seconds: 1));
      expect(find.text('Sair sem anotar?'), findsNothing);
      segura.complete();
      await tester.pumpAndSettle();
      expect(find.text('Anote a frase de recuperação'), findsOneWidget);
    });

    testWidgets('bloqueou antes de conferir: a antiga continua abrindo', (
      tester,
    ) async {
      final banca = await _naTela(tester);
      await _pedirFrase(tester);
      await banca.sessao.bloquear();
      await tester.pumpAndSettle();
      expect(banca.sessao.fase, Fase.bloqueada);
      expect(banca.nucleo.frase, fraseDeMentira);
      expect(banca.sessao.anotandoFrase, isFalse);
    });

    testWidgets('na tela para anotar, a ociosidade espera mais', (
      tester,
    ) async {
      final banca = await _naTela(tester);
      await _pedirFrase(tester);
      await tester.pump(tempoOcioso + passoOcioso);
      expect(banca.sessao.fase, Fase.aberta);
      expect(find.text('Anote a frase de recuperação'), findsOneWidget);
      await tester.pump(tempoOciosoAnotando);
      await tester.pumpAndSettle();
      expect(banca.sessao.fase, Fase.bloqueada);
    });

    testWidgets(
      'com a frase nova valendo e o backup demorando, o X nao diz que nada foi salvo',
      (tester) async {
        final banca = await _naTela(tester);
        banca.destino.proximaPasta = _pasta;
        expect(await banca.sessao.escolherPastaDoBackup(), isTrue);
        await _pedirFrase(tester);
        // por anotar, o X pergunta
        var saida = tester.binding.handleRequestAppExit();
        await tester.pumpAndSettle();
        await tocar(tester, find.byKey(const Key('continuar_digitando')));
        expect(await saida, AppExitResponse.cancel);
        await _responder(tester);
        banca.nucleo.seguraBackup = Completer<void>();
        await tester.tap(find.text('Conferir'));
        await tester.pump(const Duration(seconds: 1));
        expect(banca.nucleo.frase, isNot(fraseDeMentira));
        saida = tester.binding.handleRequestAppExit();
        await tester.pump(esperaDoBackupAoSair + const Duration(seconds: 1));
        await tester.pump(const Duration(seconds: 1));
        expect(find.byKey(const Key('descartar_digitado')), findsNothing);
        banca.nucleo.seguraBackup!.complete();
        await tester.pumpAndSettle();
        expect(await saida, AppExitResponse.exit);
      },
    );

    testWidgets('Voltar durante a troca espera; a falha aparece na tela', (
      tester,
    ) async {
      final banca = await _naTela(tester);
      await _pedirFrase(tester);
      await _responder(tester);
      banca.nucleo
        ..seguraTrocaDaFrase = Completer<void>()
        ..excecaoAoTrocarFrase = _falha;
      await tester.tap(find.text('Conferir'));
      await tester.pump();
      await tester.binding.handlePopRoute();
      await tester.pump();
      expect(find.text('Sair sem anotar?'), findsNothing);
      expect(find.text('Confira a anotação'), findsOneWidget);
      banca.nucleo.seguraTrocaDaFrase!.complete();
      await tester.pumpAndSettle();
      expect(find.byKey(const Key('erro_da_conferencia')), findsOneWidget);
      expect(banca.nucleo.frase, fraseDeMentira);

      // de novo, com o disco bom: vale, e a tela diz
      await tocar(tester, find.text('Conferir'));
      expect(banca.nucleo.frase, isNot(fraseDeMentira));
      expect(find.textContaining('Frase nova valendo'), findsOneWidget);
    });
  });

  testWidgets('Voltar durante a troca do PIN espera, e a tela diz que trocou', (
    tester,
  ) async {
    final banca = await _naTela(tester);
    await tocar(tester, find.text('Ajustes'));
    await tocar(tester, find.byKey(const Key('trocar_segredo')));
    await tester.enterText(find.byKey(const Key('segredo_atual')), pin);
    await tocar(tester, find.byKey(const Key('confirmar_segredo')));
    await digitar(tester, '24681357');
    final segura = banca.nucleo.seguraTrocaDoSegredo = Completer<void>();
    for (final digito in '24681357'.split('')) {
      await tester.tap(find.byKey(Key('tecla_$digito')));
      await tester.pump();
    }
    await tester.binding.handlePopRoute();
    await tester.pump();
    segura.complete();
    await tester.pumpAndSettle();
    expect(banca.nucleo.segredo, '24681357');
    expect(find.text('PIN trocado.'), findsOneWidget);
  });

  group('o Enter com o campo vazio nao e tentativa', () {
    testWidgets('no bloqueio', (tester) async {
      final banca = await montar(tester, comBanco: true, senha: 'senha boa 1');
      await tester.showKeyboard(find.byKey(const Key('senha')));
      await tester.testTextInput.receiveAction(TextInputAction.done);
      await tester.pumpAndSettle();
      await tocar(tester, find.text('Entrar'));
      expect(banca.nucleo.erros, 0);
    });

    testWidgets('na restauracao', (tester) async {
      final banca = await _naTela(tester);
      banca.destino
        ..proximaPasta = _pasta
        ..proximoBackup = banca.nucleo.backupDeOutroAparelho();
      await banca.sessao.escolherPastaDoBackup();
      await tocar(tester, find.text('Ajustes'));
      await tocar(tester, find.byKey(const Key('abrir_backup')));
      await tocar(tester, find.byKey(const Key('restaurar_backup')));
      await tocar(tester, find.byKey(const Key('escolher_backup')));
      await tester.enterText(find.byKey(const Key('frase')), fraseDeMentira);
      await tester.pumpAndSettle();
      await tocar(tester, find.byKey(const Key('continuar_restaurar')));
      await tester.showKeyboard(find.byKey(const Key('segredo_atual')));
      await tester.testTextInput.receiveAction(TextInputAction.done);
      await tester.pumpAndSettle();
      expect(banca.nucleo.erros, 0);
      expect(_nomes(banca), hasLength(1));
    });
  });

  group('os dados de exemplo que nao abrem', () {
    testWidgets('a partir dos dados de quem usa: volta ao bloqueio e diz', (
      tester,
    ) async {
      final banca = await _naTela(tester);
      await tocar(tester, find.text('Ajustes'));
      banca.nucleo.gravacoesAntesDeFalhar = 5;
      await tocar(tester, find.byKey(const Key('ver_exemplo')));
      expect(banca.sessao.fase, Fase.bloqueada);
      expect(banca.nucleo.aberto, isFalse, reason: 'o banco de exemplo fechou');
      expect(textoDe(tester, 'aviso_do_bloqueio'), contains('não abriram'));
      expect(banca.preferencias.falhaDoBackup, isNull);
      await digitar(tester, pin);
      expect(banca.sessao.fase, Fase.aberta);
      expect(banca.sessao.demonstracao, isFalse);
      expect(banca.sessao.falhaDoExemplo, isNull);
    });

    test(
      'enquanto eles abrem, nada dos dados de quem usa fica na tela',
      () async {
        final banca = await _aberta();
        final fases = <(Fase, bool)>[];
        banca.sessao.addListener(
          () => fases.add((banca.sessao.fase, banca.sessao.demonstracao)),
        );
        await banca.sessao.entrarNaDemonstracao();
        expect(fases.first, (Fase.carregando, false));
        expect(fases.toSet(), {(Fase.carregando, false), (Fase.aberta, true)});
      },
    );

    test('bloquear no meio da entrada: termina bloqueado', () async {
      final banca = await _aberta();
      final entrada = banca.sessao.entrarNaDemonstracao();
      await banca.sessao.bloquear();
      await entrada;
      expect(banca.sessao.fase, Fase.bloqueada);
      expect(banca.nucleo.aberto, isFalse);
    });

    test('bloquear e entrar na mesma volta: so o bloqueio vale', () async {
      final banca = await _aberta();
      final bloqueando = banca.sessao.bloquear();
      expect(banca.sessao.fase, Fase.carregando);
      await expectLater(banca.sessao.entrarNaDemonstracao(), throwsStateError);
      await bloqueando;
      expect(banca.sessao.fase, Fase.bloqueada);
      expect(banca.sessao.demonstracao, isFalse);
    });

    test('pedidos duas vezes ao mesmo tempo, so um entra', () async {
      final banca = Banca();
      await banca.sessao.iniciar();
      final primeira = banca.sessao.entrarNaDemonstracao();
      await expectLater(banca.sessao.entrarNaDemonstracao(), throwsStateError);
      await primeira;
      expect(banca.sessao.fase, Fase.aberta);
      expect(banca.sessao.demonstracao, isTrue);
      expect(banca.sessao.contas, isNotEmpty);
    });

    test('da primeira abertura: fecha e continua nela', () async {
      final banca = Banca();
      await banca.sessao.iniciar();
      banca.nucleo.excecaoNoExemplo = _falha;
      expect(await _codigo(banca.sessao.entrarNaDemonstracao), 'arquivo.falha');
      expect(banca.sessao.fase, Fase.primeiraVez);
      expect(banca.nucleo.aberto, isFalse);
    });
  });
}
