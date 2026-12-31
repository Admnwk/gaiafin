// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

/// O backup pela sessao: fazer, conferir o relido, guardar os 7 mais novos, o automatico, exportar e restaurar.
library;

import 'dart:async';
import 'dart:convert';
import 'dart:io';
import 'dart:typed_data';

import 'package:flutter_test/flutter_test.dart';
import 'package:gaiafin/backup.dart';
import 'package:gaiafin/nucleo.dart';
import 'package:gaiafin/sessao.dart';

import 'banca.dart';

const _pasta = 'pasta-do-backup';

/// Uma sessao aberta com os dados de quem usa.
Future<Banca> _aberta({bool biometria = false}) async {
  final banca = Banca(biometria: biometria);
  await banca.sessao.iniciar();
  await banca.sessao.criar(pin, TipoDeSegredo.pin);
  await banca.sessao.concluirPrimeiraVez();
  return banca;
}

Future<void> _lancar(Banca banca, {int valor = -1500}) async {
  final sessao = banca.sessao;
  await banca.nucleo.salvarLancamento(
    sessao.espaco,
    null,
    DadosDoLancamento(
      conta: sessao.contas.first.id,
      valor: valor,
      data: sessao.hoje,
      descricao: 'padaria',
    ),
  );
  await sessao.depoisDeGravar();
}

Future<void> _comPasta(Banca banca) async {
  banca.destino.proximaPasta = _pasta;
  expect(await banca.sessao.escolherPastaDoBackup(), isTrue);
}

/// Os nomes da pasta, com o nome sorteado deste aparelho trocado por `meu`.
List<String> _nomes(Banca banca) => [
  for (final nome in banca.destino.pastas[_pasta]!.keys)
    nome.replaceFirst('_${banca.preferencias.aparelho}_', '_meu_'),
]..sort();

String _doDia(DateTime instante) => nomeDoBackup('meu', instante);

Future<String> _codigo(Future<Object?> Function() fazer) async {
  try {
    await fazer();
  } on Falha catch (f) {
    return f.codigo;
  }
  fail('devia falhar');
}

void main() {
  test('o nome do backup leva a data e a hora do aparelho', () {
    expect(
      nomeDoBackup('0a1b2c3d', DateTime(2026, 3, 4, 5, 6)),
      'gaiafin_0a1b2c3d_2026-03-04-0506.gfbak',
    );
    expect(
      nomeDoBackupDeAntes('0a1b2c3d', DateTime(2026, 3, 4, 5, 6)),
      'gaiafin_0a1b2c3d-antes-de-restaurar_2026-03-04-0506.gfbak',
    );
    expect(nomeDeBackup('gaiafin_0a1b2c3d_2026-03-04-0506 (1).gfbak'), isTrue);
    expect(nomeDeBackup('gaiafin-2026-03-04-0506.gfbak'), isTrue);
    expect(
      nomeDeBackup('gaiafin_0a1b2c3d_2026-03-04-0506.gfbak.parcial'),
      isFalse,
    );
    expect(sortearAparelho(), matches(RegExp(r'^[0-9a-f]{8}$')));
    expect(nomeDeBackup('outro-2026.gfbak'), isFalse);
    expect(
      comecaComoBackup(Uint8List.fromList(utf8.encode('GAIAFIN-BACKUP\nx'))),
      isTrue,
    );
    expect(
      comecaComoBackup(Uint8List.fromList(utf8.encode('GAIAFIN'))),
      isFalse,
    );
  });

  test(
    'sem pasta nao ha backup; escolher a pasta ja grava o primeiro, conferido',
    () async {
      final banca = await _aberta();
      expect(await _codigo(banca.sessao.fazerBackup), 'backup.sem_pasta');
      expect(banca.nucleo.backupsFeitos, 0);

      // desistiu do seletor: nada muda
      expect(await banca.sessao.escolherPastaDoBackup(), isFalse);
      expect(banca.preferencias.pastaDoBackup, isNull);

      await _comPasta(banca);
      expect(banca.preferencias.pastaDoBackup, _pasta);
      expect(_nomes(banca), ['gaiafin_meu_2026-12-14-1000.gfbak']);
      expect(
        banca.preferencias.ultimoBackupMs,
        banca.agora.millisecondsSinceEpoch,
      );
      expect(banca.preferencias.falhaDoBackup, isNull);
      expect(await banca.sessao.pastaDoBackupValida(), isTrue);
    },
  );

  test(
    'o relido que nao confere sai da pasta e nao conta como feito',
    () async {
      final banca = await _aberta();
      await _comPasta(banca);
      final ultimo = banca.preferencias.ultimoBackupMs;
      banca.agora = banca.agora.add(const Duration(hours: 1));
      banca.destino.lidoNoLugar = banca.nucleo.backupDeOutroAparelho();

      expect(await _codigo(banca.sessao.fazerBackup), 'backup.ilegivel');
      expect(_nomes(banca), ['gaiafin_meu_2026-12-14-1000.gfbak']);
      expect(banca.preferencias.ultimoBackupMs, ultimo);
      expect(banca.preferencias.falhaDoBackup, 'backup.ilegivel');
      expect(banca.sessao.backupPedeAtencao, isTrue);

      // o proximo que da' certo limpa o aviso
      await banca.sessao.fazerBackup();
      expect(banca.preferencias.falhaDoBackup, isNull);
      expect(banca.sessao.backupPedeAtencao, isFalse);
    },
  );

  test(
    'a pasta guarda os 7 mais novos e nao apaga o que nao e backup',
    () async {
      final banca = await _aberta();
      await _comPasta(banca);
      final pasta = banca.destino.pastas[_pasta]!;
      // nome de backup deste aparelho, conteudo de outro programa, mais velho que todos: fica
      final alheio = nomeDoBackup(banca.preferencias.aparelho!, DateTime(2000));
      pasta[alheio] = (Uint8List.fromList(utf8.encode('nao sou backup')), 0);
      pasta['notas.txt'] = (Uint8List(3), 0);
      for (var i = 0; i < 9; i++) {
        banca.agora = banca.agora.add(const Duration(days: 1));
        await banca.sessao.fazerBackup();
      }
      final nomes = _nomes(banca);
      expect(nomes, contains('gaiafin_meu_2000-01-01-0000.gfbak'));
      expect(nomes, contains('notas.txt'));
      final nossos = nomes
          .where((n) => n.startsWith('gaiafin_meu_2026'))
          .toList();
      expect(nossos, hasLength(backupsGuardados));
      expect(nossos.first, 'gaiafin_meu_2026-12-17-1000.gfbak');
      expect(nossos.last, 'gaiafin_meu_2026-12-23-1000.gfbak');
    },
  );

  test('relogio que esteve adiantado: o backup novo fica, e o de data futura nao toma o lugar dele', () async {
    final banca = await _aberta();
    await _comPasta(banca);
    final hoje = banca.agora;
    for (var i = 0; i < backupsGuardados; i++) {
      banca.agora = hoje.add(Duration(days: 400 + i));
      await banca.sessao.fazerBackup();
    }
    // o relogio volta para o dia certo
    for (var i = 1; i <= backupsGuardados + 2; i++) {
      banca.agora = hoje.add(Duration(days: i));
      await banca.sessao.fazerBackup();
      expect(_nomes(banca), contains(_doDia(banca.agora)));
    }
    expect(
      _nomes(banca).where((n) => !n.startsWith('gaiafin_meu_2028')),
      hasLength(backupsGuardados),
    );
  });

  test(
    'relogio atrasado agora: os backups recentes parecem futuros e ficam',
    () async {
      final banca = await _aberta();
      await _comPasta(banca);
      final hoje = banca.agora;
      final recentes = <String>[];
      // o primeiro de hoje ja' existe (a escolha da pasta grava um): comeca amanha
      for (var i = 1; i < backupsGuardados; i++) {
        banca.agora = hoje.add(Duration(days: i));
        await banca.sessao.fazerBackup();
        recentes.add(_doDia(banca.agora));
      }
      for (var i = 30; i > 20; i--) {
        banca.agora = hoje.subtract(Duration(days: i));
        await banca.sessao.fazerBackup();
        expect(_nomes(banca), contains(_doDia(banca.agora)));
      }
      expect(_nomes(banca), containsAll(recentes));
    },
  );

  group('comecar vazio e a pasta do automatico', () {
    Future<Banca> trancada() async {
      final banca = await _aberta();
      await _comPasta(banca);
      await banca.sessao.bloquear();
      return banca;
    }

    test('o nucleo recusou: a pasta continua escolhida', () async {
      final banca = await trancada();
      expect(
        await _codigo(() => banca.sessao.comecarVazio('90516284')),
        'guarda.segredo_errado',
      );
      expect(banca.preferencias.pastaDoBackup, _pasta);
    });

    test('o arquivo voltou antes do toque: a pasta continua', () async {
      final banca = await trancada();
      await banca.sessao.comecarVazio(pin);
      expect(banca.sessao.fase, Fase.aberta);
      expect(banca.sessao.contas, isNotEmpty);
      expect(banca.preferencias.pastaDoBackup, _pasta);
    });

    test(
      'dois pedidos juntos, o primeiro recusado: a pasta segue esquecida',
      () async {
        final banca = await trancada();
        banca.nucleo.sumiu = true;
        final recusado = _codigo(() => banca.sessao.comecarVazio('90516284'));
        final aceito = banca.sessao.comecarVazio(pin);
        expect(await recusado, 'guarda.segredo_errado');
        await aceito;
        expect(banca.sessao.fase, Fase.aberta);
        expect(banca.preferencias.pastaDoBackup, isNull);
      },
    );

    test('o disco falhou ao criar o banco: a pasta segue esquecida', () async {
      final banca = await trancada();
      banca.nucleo.sumiu = true;
      banca.nucleo.excecaoAoComecar = const Falha(
        codigo: 'banco.falha',
        esperaS: 0,
      );
      expect(
        await _codigo(() => banca.sessao.comecarVazio(pin)),
        'banco.falha',
      );
      expect(banca.preferencias.pastaDoBackup, isNull);
    });

    test('comecou vazio: a pasta e\' esquecida', () async {
      final banca = await trancada();
      banca.nucleo.sumiu = true;
      await banca.sessao.comecarVazio(pin);
      expect(banca.preferencias.pastaDoBackup, isNull);
    });
  });

  test(
    'a data futura de poucas horas tambem nao toma o lugar de um backup',
    () async {
      final banca = await _aberta();
      await _comPasta(banca);
      final hoje = banca.agora;
      banca.agora = hoje.add(const Duration(days: 30, hours: 12));
      await banca.sessao.fazerBackup();
      final adiantado = _doDia(banca.agora);
      final certos = <String>[];
      for (var i = 24; i <= 30; i++) {
        banca.agora = hoje.add(Duration(days: i));
        await banca.sessao.fazerBackup();
        certos.add(_doDia(banca.agora));
      }
      expect(certos, hasLength(backupsGuardados));
      expect(_nomes(banca), unorderedEquals([...certos, adiantado]));
    },
  );

  test('dois backups no mesmo minuto nao se apagam', () async {
    final banca = await _aberta();
    await _comPasta(banca);
    await banca.sessao.fazerBackup();
    expect(_nomes(banca), [
      'gaiafin_meu_2026-12-14-1000 (1).gfbak',
      'gaiafin_meu_2026-12-14-1000.gfbak',
    ]);
  });

  group('o automatico', () {
    test('so grava com 20 h desde o ultimo e o banco mudado', () async {
      final banca = await _aberta();
      await _comPasta(banca);
      expect(banca.nucleo.backupsFeitos, 1);

      // mudou, mas faz pouco tempo
      await _lancar(banca);
      banca.agora = banca.agora.add(const Duration(hours: 19));
      await banca.sessao.backupAutomatico();
      expect(banca.nucleo.backupsFeitos, 1);

      // tempo de sobra e mudou: grava
      banca.agora = banca.agora.add(const Duration(hours: 1));
      await banca.sessao.backupAutomatico();
      expect(banca.nucleo.backupsFeitos, 2);

      // tempo de sobra e nada mudou: nao grava
      banca.agora = banca.agora.add(const Duration(days: 3));
      await banca.sessao.backupAutomatico();
      expect(banca.nucleo.backupsFeitos, 2);
    });

    test('o relogio do aparelho recuado grava', () async {
      final banca = await _aberta();
      await _comPasta(banca);
      await _lancar(banca);
      banca.agora = banca.agora.subtract(const Duration(days: 2));
      await banca.sessao.backupAutomatico();
      expect(banca.nucleo.backupsFeitos, 2);
    });

    test('grava ao bloquear, antes de fechar o banco', () async {
      final banca = await _aberta();
      await _comPasta(banca);
      await _lancar(banca);
      banca.agora = banca.agora.add(const Duration(days: 1));
      await banca.sessao.bloquear();
      expect(banca.sessao.fase, Fase.bloqueada);
      expect(banca.nucleo.backupsFeitos, 2);
      expect(banca.nucleo.aberto, isFalse);
    });

    test('a falha nao para nada e fica no aviso', () async {
      final banca = await _aberta();
      await _comPasta(banca);
      await _lancar(banca);
      banca.agora = banca.agora.add(const Duration(days: 1));
      banca.destino.pastas.remove(_pasta);
      await banca.sessao.backupAutomatico();
      expect(banca.preferencias.falhaDoBackup, 'backup.pasta_perdida');
      expect(banca.sessao.backupPedeAtencao, isTrue);
      expect(await banca.sessao.pastaDoBackupValida(), isFalse);
      await banca.sessao.bloquear();
      expect(banca.sessao.fase, Fase.bloqueada);
    });

    test('sem pasta e nos dados de exemplo nao grava', () async {
      final banca = await _aberta();
      await _lancar(banca);
      banca.agora = banca.agora.add(const Duration(days: 1));
      await banca.sessao.backupAutomatico();
      expect(banca.nucleo.backupsFeitos, 0);

      await _comPasta(banca);
      await banca.sessao.bloquear();
      await banca.sessao.entrarNaDemonstracao();
      banca.agora = banca.agora.add(const Duration(days: 2));
      await banca.sessao.backupAutomatico();
      await banca.sessao.bloquear();
      expect(banca.nucleo.backupsFeitos, 1);
      expect(await _codigo(banca.sessao.exportarBackup), 'sessao.fechada');
    });
  });

  test('o aviso do Inicio: com lancamento e sem backup ha 7 dias', () async {
    final banca = await _aberta();
    expect(banca.sessao.backupPedeAtencao, isFalse, reason: 'sem lancamento');
    // sem backup nenhum, os 7 dias contam de quando o banco foi visto com lancamento
    banca.agora = banca.agora.add(const Duration(days: 30));
    await _lancar(banca);
    expect(
      banca.preferencias.semBackupDesdeMs,
      banca.agora.millisecondsSinceEpoch,
    );
    expect(banca.sessao.backupPedeAtencao, isFalse);
    banca.agora = banca.agora.add(const Duration(days: 7));
    expect(banca.sessao.backupPedeAtencao, isTrue, reason: 'nunca fez');

    await _comPasta(banca);
    expect(banca.sessao.backupPedeAtencao, isFalse);
    banca.agora = banca.agora.add(const Duration(days: 6, hours: 23));
    expect(banca.sessao.backupPedeAtencao, isFalse);
    banca.agora = banca.agora.add(const Duration(hours: 1));
    expect(banca.sessao.backupPedeAtencao, isTrue);
  });

  test('exportar confere e entrega ao seletor; desistir nao falha', () async {
    final banca = await _aberta();
    expect(await banca.sessao.exportarBackup(), isTrue);
    expect(
      banca.destino.exportados.single.$1,
      'gaiafin_avulso_2026-12-14-1000.gfbak',
    );
    banca.destino.desistirDeExportar = true;
    expect(await banca.sessao.exportarBackup(), isFalse);
  });

  test('o backup salvo em outro lugar conta para o aviso do Inicio, e nao para o automatico', () async {
    final banca = await _aberta();
    await _lancar(banca);
    banca.agora = banca.agora.add(const Duration(days: 7));
    expect(banca.sessao.backupPedeAtencao, isTrue);

    banca.destino.desistirDeExportar = true;
    expect(await banca.sessao.exportarBackup(), isFalse);
    expect(banca.sessao.ultimoBackupDeTodosMs, isNull, reason: 'desistiu');
    expect(banca.sessao.backupPedeAtencao, isTrue);

    banca.destino.desistirDeExportar = false;
    final salvo = banca.agora.millisecondsSinceEpoch;
    expect(await banca.sessao.exportarBackup(), isTrue);
    expect(banca.sessao.ultimoBackupDeTodosMs, salvo);
    expect(banca.sessao.backupPedeAtencao, isFalse);
    expect(banca.preferencias.ultimoBackupMs, isNull);
    // fica no disco: a proxima abertura ainda sabe
    await banca.preferencias.carregar();
    expect(banca.preferencias.backupAvulsoMs, salvo);

    // vale o mais novo dos dois, venha de onde vier
    banca.agora = banca.agora.add(const Duration(minutes: 5));
    await _comPasta(banca);
    final daPasta = banca.agora.millisecondsSinceEpoch;
    expect(banca.preferencias.ultimoBackupMs, daPasta);
    expect(banca.sessao.ultimoBackupDeTodosMs, daPasta);
    banca.agora = banca.agora.add(const Duration(minutes: 5));
    expect(await banca.sessao.exportarBackup(), isTrue);
    expect(banca.preferencias.ultimoBackupMs, daPasta);
    expect(
      banca.sessao.ultimoBackupDeTodosMs,
      banca.agora.millisecondsSinceEpoch,
    );
  });

  test('comecar vazio esquece o backup dos dados que sumiram', () async {
    final banca = await _aberta();
    await _lancar(banca);
    await _comPasta(banca);
    expect(await banca.sessao.exportarBackup(), isTrue);
    await banca.sessao.bloquear();
    banca.nucleo.sumiu = true;
    await banca.sessao.comecarVazio(pin);
    expect(banca.sessao.ultimoBackupDeTodosMs, isNull);
    expect(banca.preferencias.marcaDoUltimoBackup, isNull);
  });

  group('achados da revisao 7808676', () {
    test('o disco falhou depois de comecar vazio: o backup dos dados sumidos nao vale para o banco novo', () async {
      final banca = await _aberta();
      await _comPasta(banca);
      expect(await banca.sessao.exportarBackup(), isTrue);
      await banca.sessao.bloquear();
      banca.nucleo.sumiu = true;
      banca.nucleo.excecaoAoComecar = const Falha(
        codigo: 'banco.falha',
        esperaS: 0,
      );
      expect(
        await _codigo(() => banca.sessao.comecarVazio(pin)),
        'banco.falha',
      );
      await banca.preferencias.carregar();
      expect(banca.sessao.ultimoBackupDeTodosMs, isNull);
      expect(banca.preferencias.marcaDoUltimoBackup, isNull);
    });

    test('recusado, ou com o disco recusando, comecar vazio nao mexe no que se sabia do backup', () async {
      final banca = await _aberta();
      await _comPasta(banca);
      final ultimo = banca.preferencias.ultimoBackupMs;
      final marca = banca.preferencias.marcaDoUltimoBackup;
      await banca.sessao.bloquear();
      banca.nucleo.sumiu = true;
      Future<void> comoEstava() async {
        for (var i = 0; i < 2; i++) {
          expect(banca.preferencias.pastaDoBackup, _pasta);
          expect(banca.preferencias.ultimoBackupMs, ultimo);
          expect(banca.preferencias.marcaDoUltimoBackup, marca);
          await banca.preferencias.carregar();
        }
      }

      expect(
        await _codigo(() => banca.sessao.comecarVazio('90516284')),
        'guarda.segredo_errado',
      );
      await comoEstava();
      banca.armazem.excecaoAoGravar = const FileSystemException('disco');
      await expectLater(
        banca.sessao.comecarVazio(pin),
        throwsA(isA<FileSystemException>()),
      );
      expect(banca.nucleo.sumiu, isTrue, reason: 'nenhum banco nasceu');
      await comoEstava();
    });

    test(
      'o seletor que ficou aberto nao marca o banco novo como guardado',
      () async {
        final banca = await _aberta();
        final seletor = banca.destino.seguraExportar = Completer<void>();
        final exportando = banca.sessao.exportarBackup();
        await pumpEventQueue();
        await banca.sessao.bloquear();
        banca.nucleo.sumiu = true;
        await banca.sessao.comecarVazio(pin);
        seletor.complete();
        expect(await exportando, isTrue);
        expect(banca.sessao.ultimoBackupDeTodosMs, isNull);
      },
    );

    test('o backup feito com o relogio adiantado nao cala o aviso', () async {
      final banca = await _aberta();
      final certo = banca.agora;
      banca.agora = certo.add(const Duration(days: 365));
      expect(await banca.sessao.exportarBackup(), isTrue);
      banca.agora = certo;
      await _lancar(banca);
      // foi feito, no mais tardar, agora: os 7 dias contam daqui
      expect(banca.sessao.ultimoBackupDeTodosMs, certo.millisecondsSinceEpoch);
      banca.agora = certo.add(const Duration(days: 7));
      expect(banca.sessao.backupPedeAtencao, isTrue);
      // a leitura nao espera o disco: a data acertada chega nele em seguida
      await pumpEventQueue();
      await banca.preferencias.carregar();
      expect(banca.sessao.backupPedeAtencao, isTrue);
      // a data do relogio adiantado chega e nao vale como backup novo
      banca.agora = certo.add(const Duration(days: 365));
      expect(banca.sessao.backupPedeAtencao, isTrue);
    });

    test('o ultimo da pasta com data futura: com a pasta, o automatico grava outro; sem ela, vira agora', () async {
      final banca = await _aberta();
      final certo = banca.agora;
      banca.agora = certo.add(const Duration(days: 365));
      await _comPasta(banca);
      final futuro = banca.agora.millisecondsSinceEpoch;
      banca.agora = certo;
      await _lancar(banca);
      expect(banca.preferencias.ultimoBackupMs, futuro);
      await banca.sessao.backupAutomatico();
      expect(banca.preferencias.ultimoBackupMs, certo.millisecondsSinceEpoch);

      banca.agora = certo.add(const Duration(days: 365));
      await banca.sessao.fazerBackup();
      await banca.sessao.esquecerPastaDoBackup();
      banca.agora = certo;
      await _lancar(banca);
      expect(banca.preferencias.ultimoBackupMs, certo.millisecondsSinceEpoch);
    });

    test(
      'o primeiro lancamento visto com o relogio adiantado volta a ser contado',
      () async {
        final banca = await _aberta();
        final certo = banca.agora;
        banca.agora = certo.add(const Duration(days: 365));
        await _lancar(banca);
        banca.agora = certo;
        await _lancar(banca);
        expect(
          banca.preferencias.semBackupDesdeMs,
          certo.millisecondsSinceEpoch,
        );
        banca.agora = certo.add(const Duration(days: 7));
        expect(banca.sessao.backupPedeAtencao, isTrue);
      },
    );

    test('restauracao que falhou depois de trocar o banco: o salvo antes era do banco que saiu', () async {
      final banca = await _aberta();
      await _lancar(banca);
      banca.nucleo.excecaoDepoisDaTroca = const Falha(
        codigo: 'arquivo.falha',
        esperaS: 0,
      );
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
      expect(banca.destino.exportados, hasLength(1));
      expect(banca.sessao.ultimoBackupDeTodosMs, isNull);
    });

    test(
      'o seletor que responde enquanto comecar vazio grava tambem nao conta',
      () async {
        final banca = await _aberta();
        final seletor = banca.destino.seguraExportar = Completer<void>();
        final exportando = banca.sessao.exportarBackup();
        await pumpEventQueue();
        await banca.sessao.bloquear();
        banca.nucleo.sumiu = true;
        // a gravacao que larga o backup de antes demora: o seletor responde no meio dela
        banca.armazem.atrasos = List.filled(
          50,
          const Duration(milliseconds: 20),
        );
        final comecando = banca.sessao.comecarVazio(pin);
        await pumpEventQueue();
        seletor.complete();
        expect(await exportando, isTrue);
        await comecando;
        expect(banca.sessao.ultimoBackupDeTodosMs, isNull);
        expect(banca.preferencias.backupAvulsoMs, isNull);
      },
    );

    test(
      'a pasta com data futura e o banco sem mudar: a data vira a de agora',
      () async {
        final banca = await _aberta();
        await _lancar(banca);
        final certo = banca.agora;
        banca.agora = certo.add(const Duration(days: 365));
        await _comPasta(banca);
        final feitos = banca.nucleo.backupsFeitos;
        banca.agora = certo;
        await banca.sessao.backupAutomatico();
        expect(banca.nucleo.backupsFeitos, feitos, reason: 'nada mudou');
        expect(banca.preferencias.ultimoBackupMs, certo.millisecondsSinceEpoch);
        banca.agora = certo.add(const Duration(days: 7));
        expect(banca.sessao.backupPedeAtencao, isTrue);
      },
    );

    test('o relogio que perdeu a data nao troca as datas boas', () async {
      final banca = await _aberta();
      expect(await banca.sessao.exportarBackup(), isTrue);
      final certo = banca.agora;
      banca.agora = DateTime(2000);
      await _lancar(banca);
      banca.agora = certo;
      await _lancar(banca);
      expect(banca.sessao.ultimoBackupDeTodosMs, certo.millisecondsSinceEpoch);
    });

    test(
      'restaurado, o seletor que responde na espera do dedo nao conta',
      () async {
        final banca = await _aberta(biometria: true);
        await banca.sessao.ligarBiometria();
        await _comPasta(banca);
        final seletor = banca.destino.seguraExportar = Completer<void>();
        final exportando = banca.sessao.exportarBackup();
        await pumpEventQueue();
        int? noDedo = -1;
        banca.cofre.aoGuardar = () async {
          seletor.complete();
          await exportando;
          noDedo = banca.sessao.ultimoBackupDeTodosMs;
        };
        await banca.sessao.restaurarPorCima(
          banca.nucleo.backupDeOutroAparelho(),
          AberturaDoBackup.frase,
          fraseDeMentira,
          pin,
        );
        expect(noDedo, isNull);
        expect(banca.sessao.ultimoBackupDeTodosMs, isNull);
      },
    );

    test(
      'o seletor que responde no meio de um comecar vazio que se desfaz conta',
      () async {
        final banca = await _aberta();
        final salvo = banca.agora.millisecondsSinceEpoch;
        final seletor = banca.destino.seguraExportar = Completer<void>();
        final exportando = banca.sessao.exportarBackup();
        await pumpEventQueue();
        await banca.sessao.bloquear();
        banca.nucleo.sumiu = true;
        final gravacoes = List.filled(50, const Duration(milliseconds: 20));
        banca.armazem.atrasos = gravacoes;
        final recusado = _codigo(() => banca.sessao.comecarVazio('90516284'));
        await pumpEventQueue();
        seletor.complete();
        expect(await exportando, isTrue);
        expect(await recusado, 'guarda.segredo_errado');
        expect(banca.preferencias.backupAvulsoMs, salvo);
      },
    );

    test('restauracao que falhou sem trocar o banco: a pasta nao ganha copia repetida', () async {
      final banca = await _aberta();
      await _lancar(banca);
      await _comPasta(banca);
      expect(await banca.sessao.exportarBackup(), isTrue);
      banca.agora = banca.agora.add(const Duration(minutes: 5));
      banca.nucleo.excecaoSemTrocar = const Falha(
        codigo: 'arquivo.falha',
        esperaS: 0,
      );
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
      final feitos = banca.nucleo.backupsFeitos;
      expect(banca.sessao.ultimoBackupDeTodosMs, isNull);
      banca.agora = banca.agora.add(const Duration(minutes: 1));
      await banca.sessao.backupAutomatico();
      expect(banca.nucleo.backupsFeitos, feitos);
      // conferido pela marca: o da pasta e' destes dados
      expect(
        banca.preferencias.ultimoBackupMs,
        banca.agora.millisecondsSinceEpoch,
      );
    });

    test('restauracao que falhou depois de trocar, com pasta: o banco novo ganha backup sem esperar as 20 h', () async {
      final banca = await _aberta();
      await _lancar(banca);
      await _comPasta(banca);
      banca.nucleo.excecaoDepoisDaTroca = const Falha(
        codigo: 'arquivo.falha',
        esperaS: 0,
      );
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
      expect(banca.sessao.ultimoBackupDeTodosMs, isNull);
      final feitos = banca.nucleo.backupsFeitos;
      banca.agora = banca.agora.add(const Duration(minutes: 1));
      await banca.sessao.backupAutomatico();
      expect(banca.nucleo.backupsFeitos, feitos + 1);
    });

    test('restaurado: a chave velha sai do cofre antes de o disco demorar com as preferencias', () async {
      final banca = await _aberta(biometria: true);
      await banca.sessao.ligarBiometria();
      await _comPasta(banca);
      final ordem = <String>[];
      banca.preferencias.addListener(() {
        if (banca.preferencias.ultimoBackupMs == null) {
          ordem.add(banca.cofre.chave == null ? 'sem a velha' : 'com a velha');
        }
      });
      banca.cofre.aoGuardar = () async => ordem.add('o dedo');
      await banca.sessao.restaurarPorCima(
        banca.nucleo.backupDeOutroAparelho(),
        AberturaDoBackup.frase,
        fraseDeMentira,
        pin,
      );
      expect(ordem.take(2), ['sem a velha', 'o dedo']);
      expect(banca.cofre.chave!.first, 9);
    });

    test(
      'a data esquecida so volta se o arquivo da pasta ainda confere',
      () async {
        final banca = await _aberta();
        await _lancar(banca);
        final certo = banca.agora;
        banca.agora = certo.add(const Duration(days: 365));
        await _comPasta(banca);
        banca.agora = certo;
        banca.destino.pastas[_pasta]!.clear();
        final feitos = banca.nucleo.backupsFeitos;
        await banca.sessao.backupAutomatico();
        expect(banca.nucleo.backupsFeitos, feitos + 1);
        expect(_nomes(banca), hasLength(1));
        expect(banca.preferencias.ultimoBackupMs, certo.millisecondsSinceEpoch);
      },
    );

    test(
      'o relogio que perdeu a data nao troca a do ultimo da pasta',
      () async {
        final banca = await _aberta();
        await _lancar(banca);
        await _comPasta(banca);
        final ultimo = banca.preferencias.ultimoBackupMs;
        banca.agora = DateTime(1970, 1, 2);
        await banca.sessao.backupAutomatico();
        expect(banca.preferencias.ultimoBackupMs, ultimo);
        expect(_nomes(banca), hasLength(1));
      },
    );

    test(
      'um backup antigo que sobrou na pasta nao passa pelo destes dados',
      () async {
        final banca = await _aberta();
        await _lancar(banca);
        await _comPasta(banca);
        final antigo = banca.destino.pastas[_pasta]!.keys.single;
        await _lancar(banca, valor: -2500);
        final certo = banca.agora;
        banca.agora = certo.add(const Duration(days: 365));
        await banca.sessao.fazerBackup();
        banca.agora = certo.add(const Duration(minutes: 1));
        banca.destino.pastas[_pasta]!.removeWhere((nome, _) => nome != antigo);
        final feitos = banca.nucleo.backupsFeitos;
        await banca.sessao.backupAutomatico();
        expect(banca.nucleo.backupsFeitos, feitos + 1);
        expect(_nomes(banca), hasLength(2));
      },
    );

    test(
      'salvo em outro lugar com o disco recusando a anotacao: foi salvo',
      () async {
        final banca = await _aberta();
        banca.armazem.excecaoAoGravar = const FileSystemException('disco');
        expect(await banca.sessao.exportarBackup(), isTrue);
        expect(banca.destino.exportados, hasLength(1));
      },
    );
  });

  group('restaurar', () {
    test('na primeira vez, pela frase do outro aparelho', () async {
      final banca = Banca();
      await banca.sessao.iniciar();
      expect(banca.sessao.fase, Fase.primeiraVez);
      final bytes = banca.nucleo.backupDeOutroAparelho(chave: 9);
      final resumo = await banca.sessao.resumoDoBackup(bytes);
      expect(resumo.temSenha, isFalse);

      await banca.sessao.restaurarNaPrimeiraVez(
        bytes,
        AberturaDoBackup.frase,
        fraseDeMentira,
        pin,
        TipoDeSegredo.pin,
      );
      expect(banca.sessao.fase, Fase.aberta);
      expect(banca.nucleo.chaveDoBanco, 9);
      expect(banca.preferencias.fraseConferida, isTrue);
    });

    test(
      'por cima, sem pasta, desistir de exportar o atual cancela tudo',
      () async {
        final banca = await _aberta();
        await _lancar(banca);
        final antes = banca.nucleo.lancados;
        banca.destino.desistirDeExportar = true;
        final bytes = banca.nucleo.backupDeOutroAparelho();
        expect(
          await _codigo(
            () => banca.sessao.restaurarPorCima(
              bytes,
              AberturaDoBackup.frase,
              fraseDeMentira,
              pin,
            ),
          ),
          'backup.sem_copia_do_atual',
        );
        expect(banca.nucleo.lancados, antes);
        expect(banca.nucleo.chaveDoBanco, 7);
      },
    );

    test('por cima, com pasta: o atual vai antes para a pasta e a biometria e refeita', () async {
      final banca = await _aberta(biometria: true);
      await banca.sessao.ligarBiometria();
      expect(banca.cofre.chave!.first, 7);
      await _lancar(banca);
      await _comPasta(banca);
      banca.agora = banca.agora.add(const Duration(minutes: 5));
      final bytes = banca.nucleo.backupDeOutroAparelho(
        senha: 'uma senha longa do backup',
      );

      await banca.sessao.restaurarPorCima(
        bytes,
        AberturaDoBackup.senha,
        'uma senha longa do backup',
        pin,
      );
      expect(_nomes(banca), hasLength(2), reason: 'o atual foi guardado antes');
      expect(banca.nucleo.lancados, isEmpty);
      expect(banca.nucleo.chaveDoBanco, 9);
      expect(banca.cofre.chave!.first, 9, reason: 'a chave do cofre e a nova');
      expect(banca.preferencias.biometria, isTrue);
      expect(banca.preferencias.ultimoBackupMs, isNull);
      expect(banca.preferencias.fraseConferida, isFalse);
      expect(banca.sessao.fase, Fase.aberta);
    });

    test('por cima com o PIN errado nao troca nada', () async {
      final banca = await _aberta();
      await _lancar(banca);
      await _comPasta(banca);
      final antes = banca.nucleo.lancados;
      final bytes = banca.nucleo.backupDeOutroAparelho();
      expect(
        await _codigo(
          () => banca.sessao.restaurarPorCima(
            bytes,
            AberturaDoBackup.frase,
            fraseDeMentira,
            '99999999',
          ),
        ),
        'guarda.segredo_errado',
      );
      expect(banca.nucleo.lancados, antes);
      expect(banca.preferencias.ultimoBackupMs, isNotNull);
    });
  });

  test('a frase nova ja grava um backup que abre com ela', () async {
    final banca = await _aberta();
    await _comPasta(banca);
    banca.agora = banca.agora.add(const Duration(minutes: 1));
    final frase = await banca.sessao.sortearFrase(pin);
    expect(banca.nucleo.backupsFeitos, 1, reason: 'nada mudou ainda');
    await banca.sessao.trocarFrase(pin, frase);
    expect(banca.nucleo.backupsFeitos, 2);
  });

  group('achados da revisao 52414fb', () {
    test('depois de restaurar por cima, o cofre que quebra nao impede as listas do backup', () async {
      final banca = await _aberta(biometria: true);
      await banca.sessao.ligarBiometria();
      await _lancar(banca);
      await _comPasta(banca);
      banca.cofre.excecaoAoApagar = StateError('cofre quebrou');
      final bytes = banca.nucleo.backupDeOutroAparelho();
      await banca.sessao.restaurarPorCima(
        bytes,
        AberturaDoBackup.frase,
        fraseDeMentira,
        pin,
      );
      expect(banca.sessao.fase, Fase.aberta);
      expect(banca.nucleo.chaveDoBanco, 9);
      // as listas sao as do banco restaurado (sem o lancamento de antes)
      expect(banca.sessao.posicao, isNotNull);
      expect(banca.nucleo.lancados, isEmpty);
      // a chave velha nao ficou valendo para a biometria
      expect(banca.preferencias.biometria, isFalse);
    });

    test(
      'a leitura que diz se ha lancamento falhar nao tranca o resto',
      () async {
        final banca = await _aberta();
        await _lancar(banca);
        final versao = banca.sessao.versao;
        banca.nucleo.excecaoNosMovimentos = StateError('quebrou');
        await banca.sessao.recarregar();
        expect(banca.sessao.versao, greaterThan(versao));
      },
    );

    test(
      'a pasta so e invalida quando se perdeu, nao quando a leitura falhou',
      () async {
        final banca = await _aberta();
        await _comPasta(banca);
        banca.destino.excecaoNaValidacao = const Falha(
          codigo: 'arquivo.falha',
          esperaS: 0,
        );
        expect(
          await _codigo(banca.sessao.pastaDoBackupValida),
          'arquivo.falha',
        );
        banca.destino.excecaoNaValidacao = const Falha(
          codigo: 'backup.pasta_perdida',
          esperaS: 0,
        );
        expect(await banca.sessao.pastaDoBackupValida(), isFalse);
      },
    );

    test('pasta nova com o primeiro backup falhando: o automatico grava nela sem esperar 20 h', () async {
      final banca = await _aberta();
      await _comPasta(banca);
      banca.destino.proximaPasta = 'pasta-nova';
      banca.destino.falhaAoGravar = 'arquivo.falha';
      expect(
        await _codigo(banca.sessao.escolherPastaDoBackup),
        'arquivo.falha',
      );
      expect(banca.destino.pastas['pasta-nova'], isEmpty);
      banca.agora = banca.agora.add(const Duration(minutes: 10));
      await banca.sessao.backupAutomatico();
      expect(banca.destino.pastas['pasta-nova'], hasLength(1));
      expect(banca.preferencias.falhaDoBackup, isNull);
    });
  });

  group('achados da revisao b1582a9', () {
    test('a leitura de "ha lancamento" que falha logo ao abrir nao esconde o aviso', () async {
      final banca = await _aberta();
      await _lancar(banca);
      await banca.sessao.bloquear();
      banca.nucleo.excecaoNosMovimentos = const Falha(
        codigo: 'banco.falha',
        esperaS: 0,
      );
      await banca.sessao.abrir(pin);
      banca.agora = banca.agora.add(const Duration(days: 7));
      expect(banca.sessao.backupPedeAtencao, isTrue);
    });

    test('preferencia que nao grava depois de restaurar nao deixa a chave velha no cofre', () async {
      final banca = await _aberta(biometria: true);
      await banca.sessao.ligarBiometria();
      expect(banca.cofre.chave!.first, 7);
      final bytes = banca.nucleo.backupDeOutroAparelho();
      banca.armazem.excecaoAoGravar = StateError('disco recusou');
      await banca.sessao.restaurarPorCima(
        bytes,
        AberturaDoBackup.frase,
        fraseDeMentira,
        pin,
      );
      expect(banca.nucleo.chaveDoBanco, 9);
      expect(banca.cofre.chave?.first, isNot(7));
      expect(banca.sessao.fase, Fase.aberta);
    });
  });

  group('achados da revisao 6325cc9', () {
    test(
      'a leitura que falha num banco vazio nao anota "sem backup desde"',
      () async {
        final banca = await _aberta();
        banca.nucleo.excecaoNosMovimentos = const Falha(
          codigo: 'banco.falha',
          esperaS: 0,
        );
        await banca.sessao.recarregar();
        expect(banca.preferencias.semBackupDesdeMs, isNull);
        banca.agora = banca.agora.add(const Duration(days: 8));
        await banca.sessao.recarregar();
        expect(banca.sessao.backupPedeAtencao, isFalse);
      },
    );

    test('o disco que recusa esquecer o ultimo backup nao deixa a frase do backup como conferida', () async {
      final banca = await _aberta();
      await banca.preferencias.marcarFrase(conferida: true);
      final bytes = banca.nucleo.backupDeOutroAparelho(
        senha: 'uma senha longa do backup',
      );
      // o backup salvo do atual e a frase por conferir gravam antes de restaurar; depois, as duas de desligar a biometria e a de esquecer o
      // ultimo backup sao recusadas
      banca.armazem
        ..aceitasAntesDeRecusar = 2
        ..recusasAoGravar = 3;
      await banca.sessao.restaurarPorCima(
        bytes,
        AberturaDoBackup.senha,
        'uma senha longa do backup',
        pin,
      );
      expect(banca.preferencias.ultimoBackupMs, isNull);
      expect(banca.preferencias.fraseConferida, isFalse);
      expect(banca.sessao.fase, Fase.aberta);
    });
  });

  group('achados da revisao 2a8fc02', () {
    test('backup gravado e conferido com a preferencia recusada: e\' backup feito e os velhos saem', () async {
      final banca = await _aberta();
      await _comPasta(banca);
      for (var i = 0; i < backupsGuardados; i++) {
        banca.agora = banca.agora.add(const Duration(days: 1));
        await banca.sessao.fazerBackup();
      }
      banca.agora = banca.agora.add(const Duration(days: 1));
      banca.armazem.excecaoAoGravar = const FileSystemException('disco');
      await banca.sessao.fazerBackup();
      expect(banca.preferencias.falhaDoBackup, isNull);
      expect(_nomes(banca), hasLength(backupsGuardados));
    });

    test('backup que falha com a preferencia recusada: o codigo do backup chega a quem pediu', () async {
      final banca = await _aberta();
      await _comPasta(banca);
      banca.destino.falhaAoGravar = 'arquivo.sem_espaco';
      banca.armazem.excecaoAoGravar = const FileSystemException('disco');
      expect(await _codigo(banca.sessao.fazerBackup), 'arquivo.sem_espaco');
    });

    test('gosto recusado e\' regravado ao sair da tela', () async {
      final banca = await _aberta();
      banca.armazem.excecaoAoGravar = const FileSystemException('disco');
      await banca.preferencias.ocultar(true);
      expect(banca.armazem.valores['ocultar_valores'], isNot(isTrue));
      await banca.sessao.backupAutomatico();
      expect(banca.armazem.valores['ocultar_valores'], isTrue);
    });
  });

  group('achados da revisao 6884678', () {
    test(
      'frase nova que o nucleo recusa: a velha vale e segue conferida',
      () async {
        final banca = await _aberta();
        await banca.preferencias.marcarFrase(conferida: true);
        final antes = banca.nucleo.frase;
        expect(
          await _codigo(() => banca.sessao.sortearFrase('99999999')),
          'guarda.segredo_errado',
        );
        final nova = await banca.sessao.sortearFrase(pin);
        banca.nucleo.excecaoAoTrocarFrase = const Falha(
          codigo: 'arquivo.falha',
          esperaS: 0,
        );
        expect(
          await _codigo(() => banca.sessao.trocarFrase(pin, nova)),
          'arquivo.falha',
        );
        expect(banca.nucleo.frase, antes);
        expect(banca.preferencias.fraseConferida, isTrue);
        expect(banca.armazem.valores['frase_conferida'], isTrue);
      },
    );

    test(
      'restaurar na primeira vez com o disco recusando: abre o banco do backup',
      () async {
        final banca = Banca();
        await banca.sessao.iniciar();
        final bytes = banca.nucleo.backupDeOutroAparelho(chave: 9);
        banca.armazem.recusasAoGravar = 5;
        await banca.sessao.restaurarNaPrimeiraVez(
          bytes,
          AberturaDoBackup.frase,
          fraseDeMentira,
          pin,
          TipoDeSegredo.pin,
        );
        expect(banca.sessao.fase, Fase.aberta);
        expect(banca.nucleo.chaveDoBanco, 9);
        expect(banca.preferencias.fraseConferida, isTrue);
      },
    );

    test('restaurar pela senha com o disco recusando: nada troca', () async {
      final banca = await _aberta();
      await banca.preferencias.marcarFrase(conferida: true);
      final chave = banca.nucleo.chaveDoBanco;
      final bytes = banca.nucleo.backupDeOutroAparelho(
        senha: 'uma senha longa do backup',
      );
      // a 1a gravacao e' a do backup salvo do atual; a recusada e' a da frase por conferir
      banca.armazem
        ..aceitasAntesDeRecusar = 1
        ..excecaoAoGravar = const FileSystemException('disco');
      await expectLater(
        banca.sessao.restaurarPorCima(
          bytes,
          AberturaDoBackup.senha,
          'uma senha longa do backup',
          pin,
        ),
        throwsA(isA<FileSystemException>()),
      );
      expect(banca.nucleo.chaveDoBanco, chave);
      expect(banca.preferencias.fraseConferida, isTrue);
    });

    test(
      'biometria que nao grava com o cofre que nao apaga: desligada na memoria',
      () async {
        final banca = await _aberta(biometria: true);
        banca.armazem.excecaoAoGravar = const FileSystemException('disco');
        banca.cofre.excecaoAoApagar = StateError('cofre');
        await expectLater(
          banca.sessao.ligarBiometria(),
          throwsA(isA<FileSystemException>()),
        );
        expect(banca.preferencias.biometria, isFalse);
        expect(await banca.sessao.podeAbrirComBiometria(), isFalse);
      },
    );
  });

  group('achados da revisao 7405647', () {
    test(
      'pasta nova que o disco recusa: a escolha falha e a pasta de antes segue',
      () async {
        final banca = await _aberta();
        await _comPasta(banca);
        final ultimo = banca.preferencias.ultimoBackupMs;
        banca.destino.proximaPasta = 'pasta-nova';
        banca.armazem.excecaoAoGravar = const FileSystemException('disco');
        await expectLater(
          banca.sessao.escolherPastaDoBackup(),
          throwsA(isA<FileSystemException>()),
        );
        expect(banca.preferencias.pastaDoBackup, _pasta);
        expect(banca.preferencias.ultimoBackupMs, ultimo);
        await banca.sessao.backupAutomatico();
        expect(banca.armazem.valores['pasta_do_backup'], _pasta);
      },
    );

    test('desligar o automatico que o disco recusa: segue ligado', () async {
      final banca = await _aberta();
      await _comPasta(banca);
      banca.armazem.excecaoAoGravar = const FileSystemException('disco');
      await expectLater(
        banca.sessao.esquecerPastaDoBackup(),
        throwsA(isA<FileSystemException>()),
      );
      expect(banca.preferencias.pastaDoBackup, _pasta);
    });
  });

  group('achados da revisao c3ecdf1', () {
    test('restaurar pela senha que falha depois da troca: a frase do backup fica por conferir', () async {
      final banca = await _aberta();
      await banca.preferencias.marcarFrase(conferida: true);
      final bytes = banca.nucleo.backupDeOutroAparelho(
        senha: 'uma senha longa do backup',
      );
      banca.nucleo.excecaoDepoisDaTroca = const Falha(
        codigo: 'arquivo.falha',
        esperaS: 0,
      );
      await expectLater(
        banca.sessao.restaurarPorCima(
          bytes,
          AberturaDoBackup.senha,
          'uma senha longa do backup',
          pin,
        ),
        throwsA(isA<Falha>()),
      );
      expect(banca.preferencias.fraseConferida, isFalse);
    });

    test(
      'restaurar pela senha errada do backup: a frase segue conferida',
      () async {
        final banca = await _aberta();
        await banca.preferencias.marcarFrase(conferida: true);
        final bytes = banca.nucleo.backupDeOutroAparelho(
          senha: 'uma senha longa do backup',
        );
        expect(
          await _codigo(
            () => banca.sessao.restaurarPorCima(
              bytes,
              AberturaDoBackup.senha,
              'outra senha longa qualquer',
              pin,
            ),
          ),
          'backup.senha_errada',
        );
        expect(banca.preferencias.fraseConferida, isTrue);
      },
    );

    test(
      'a releitura da guarda falha: a noticia continua a de quem abriu',
      () async {
        final banca = await _aberta();
        await banca.sessao.bloquear();
        banca.nucleo
          ..sumiu = true
          ..excecaoNaSituacao = StateError('ponte');
        var avisos = 0;
        banca.sessao.addListener(() => avisos++);
        expect(
          await _codigo(
            () => banca.sessao.recuperar(
              fraseDeMentira,
              '24681357',
              TipoDeSegredo.pin,
            ),
          ),
          'banco.sumiu',
        );
        expect(avisos, 1);
        banca.nucleo.excecaoNaSituacao = StateError('ponte');
        expect(
          await _codigo(() => banca.sessao.abrir('99999999')),
          'guarda.segredo_errado',
        );
        expect(avisos, 2);
      },
    );

    test(
      'a guarda que nao releu nao deixa a espera nem o tipo antigos',
      () async {
        final banca = await _aberta();
        await banca.sessao.bloquear();
        banca.nucleo
          ..esperaS = 30
          ..excecaoNaSituacao = StateError('ponte');
        expect(await _codigo(() => banca.sessao.abrir(pin)), 'guarda.aguarde');
        expect(banca.sessao.guarda!.esperaS, 30);
        banca.nucleo
          ..sumiu = true
          ..excecaoNaSituacao = StateError('ponte');
        expect(
          await _codigo(
            () => banca.sessao.recuperar(
              fraseDeMentira,
              'uma senha nova e longa',
              TipoDeSegredo.senha,
            ),
          ),
          'banco.sumiu',
        );
        expect(banca.sessao.guarda!.tipo, TipoDeSegredo.senha);
        expect(banca.sessao.guarda!.esperaS, 0);
      },
    );

    test('restauracao que falhou e banco sem resposta: bloqueia', () async {
      final banca = await _aberta();
      await _comPasta(banca);
      final bytes = banca.nucleo.backupDeOutroAparelho();
      // a marca so' e' lida depois da troca (o backup de antes ja' leu a dele)
      banca.nucleo
        ..excecaoDepoisDaTroca = const Falha(
          codigo: 'arquivo.falha',
          esperaS: 0,
        )
        ..excecaoNaMarcaDepoisDaTroca = const Falha(
          codigo: 'banco.falha',
          esperaS: 0,
        );
      expect(
        await _codigo(
          () => banca.sessao.restaurarPorCima(
            bytes,
            AberturaDoBackup.frase,
            fraseDeMentira,
            pin,
          ),
        ),
        'arquivo.falha',
      );
      expect(banca.sessao.fase, Fase.bloqueada);
      expect(banca.sessao.falhaQueFechou, isNotNull);
    });

    test(
      'bloqueou com o seletor aberto: nada muda, e o bloqueio diz',
      () async {
        final banca = await _aberta();
        await banca.preferencias.marcarFrase(conferida: true);
        final seletor = banca.destino.seguraExportar = Completer<void>();
        final restaurando = expectLater(
          banca.sessao.restaurarPorCima(
            banca.nucleo.backupDeOutroAparelho(
              senha: 'uma senha longa do backup',
            ),
            AberturaDoBackup.senha,
            'uma senha longa do backup',
            pin,
          ),
          throwsA(isA<Falha>()),
        );
        await pumpEventQueue();
        await banca.sessao.bloquear();
        seletor.complete();
        await restaurando;
        expect(banca.sessao.fase, Fase.bloqueada);
        expect(banca.sessao.falhaQueFechou, isA<Falha>());
        expect(banca.preferencias.fraseConferida, isTrue);
        expect(banca.nucleo.chaveDoBanco, 7);
      },
    );

    test('bloqueou enquanto o banco respondia: o bloqueio diz', () async {
      final banca = await _aberta();
      final seletor = banca.destino.seguraExportar = Completer<void>();
      final restaurando = expectLater(
        banca.sessao.restaurarPorCima(
          banca.nucleo.backupDeOutroAparelho(),
          AberturaDoBackup.frase,
          fraseDeMentira,
          pin,
        ),
        throwsA(isA<Falha>()),
      );
      await pumpEventQueue();
      final resposta = banca.nucleo.seguraMarca = Completer<void>();
      seletor.completeError(const Falha(codigo: 'arquivo.falha', esperaS: 0));
      await pumpEventQueue();
      expect(banca.sessao.falhaQueFechou, isNull);
      final bloqueando = banca.sessao.bloquear();
      await pumpEventQueue();
      resposta.complete();
      await restaurando;
      await bloqueando;
      expect(banca.sessao.fase, Fase.bloqueada);
      expect(banca.sessao.falhaQueFechou, isA<Falha>());
    });
  });
}
