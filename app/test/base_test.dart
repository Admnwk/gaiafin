// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

import 'package:flutter_test/flutter_test.dart';
import 'package:gaiafin/formatos.dart';
import 'package:gaiafin/nucleo.dart';
import 'package:gaiafin/pecas.dart';
import 'package:gaiafin/telas/escolhas.dart';
import 'package:gaiafin/tema.dart';
import 'package:gaiafin/textos.dart';
import 'package:material_ui/material_ui.dart';

/// O contraste entre duas cores, pela formula das diretrizes de acessibilidade (de 1 a 21).
double contraste(Color a, Color b) {
  final la = a.computeLuminance();
  final lb = b.computeLuminance();
  final (claro, escuro) = la > lb ? (la, lb) : (lb, la);
  return (claro + 0.05) / (escuro + 0.05);
}

void main() {
  group('formatos', () {
    test('dinheiro sai com ponto de milhar, virgula e sinal', () {
      expect(numero(0), '0,00');
      expect(numero(5), '0,05');
      expect(numero(-8490), '-84,90');
      expect(numero(123456), '1.234,56');
      expect(numero(100000000), '1.000.000,00');
      expect(dinheiro(123456), 'R\$ 1.234,56');
      expect(dinheiro(-8490), '-R\$ 84,90');
      expect(dinheiro(5000, comMais: true), '+R\$ 50,00');
      expect(dinheiro(0, comMais: true), 'R\$ 0,00');
    });

    test('o dia que ganha ou perde uma hora conta como um dia', () {
      // os dias em que o horario de verao comecou e acabou no Brasil (2018, 2019): o fuso desta maquina pode nao ter
      for (final (ontem, hoje) in [
        ('2018-11-03', DateTime(2018, 11, 4, 10)),
        ('2018-11-04', DateTime(2018, 11, 5)),
        ('2019-02-16', DateTime(2019, 2, 17, 0, 30)),
        ('2019-02-17', DateTime(2019, 2, 18)),
      ]) {
        expect(diaDaLista(ontem, hoje), 'Ontem', reason: ontem);
        expect(diaCurto(ontem, hoje), 'Ontem', reason: ontem);
      }
      expect(diasEntreDatas(DateTime(2018, 10), DateTime(2019, 3)), 151);
      expect(diasEntreDatas(DateTime(2019, 3), DateTime(2018, 10)), -151);
    });

    test('o dia vai e volta do formato do nucleo', () {
      expect(paraIso(DateTime(2026, 3, 7, 23, 59)), '2026-03-07');
      expect(deIso('2026-03-07'), DateTime(2026, 3, 7));
    });

    test('o titulo do dia fala hoje, ontem e o dia da semana', () {
      final hoje = DateTime(2026, 12, 14, 9);
      expect(diaDaLista('2026-12-14', hoje), 'Hoje');
      expect(diaDaLista('2026-12-13', hoje), 'Ontem');
      expect(diaDaLista('2026-12-15', hoje), 'Amanhã');
      expect(diaDaLista('2026-12-05', hoje), 'sábado, 5 de dezembro');
      expect(diaDaLista('2025-12-31', hoje), 'quarta, 31 de dezembro de 2025');
      expect(diaCurto('2026-12-14', hoje), 'Hoje');
      expect(diaCurto('2026-12-13', hoje), 'Ontem');
      expect(diaCurto('2026-01-09', hoje), '09/01/2026');
      expect(mesPorExtenso(hoje), 'dezembro de 2026');
    });

    test('o campo de valor le so os digitos e para no limite', () {
      expect(centavosDoTexto(''), 0);
      expect(centavosDoTexto('1.234,56'), 123456);
      expect(centavosDoTexto('R\$ 0,07'), 7);
      expect(centavosDoTexto('9' * 20), 999999999999);
    });

    test('o valor colado e lido como escrito, ou recusado', () {
      expect(centavosColados('1234,5'), 123450);
      expect(centavosColados('1.234,56'), 123456);
      expect(centavosColados('R\$ 84,90'), 8490);
      expect(centavosColados('-R\$ 7,5'), 750);
      expect(centavosColados('84.90'), 8490);
      expect(centavosColados('1.234'), 123400);
      expect(centavosColados('84'), 8400);
      expect(centavosColados('9.999.999.999,99'), 999999999999);
      expect(centavosColados('10.000.000.000,00'), isNull);
      expect(centavosColados('1,234'), isNull);
      expect(centavosColados('12.34.56'), isNull);
      expect(centavosColados('pizza'), isNull);
      expect(centavosColados('0.500'), isNull);
      expect(centavosColados('0.005'), isNull);
      expect(centavosColados('0.50'), 50);
      expect(centavosColados(''), isNull);
    });

    test('o campo de valor: digitar enche pela direita, colar le o valor', () {
      final campo = SoCentavos();
      TextEditingValue no(String texto, {int? base, int? fim}) =>
          TextEditingValue(
            text: texto,
            selection: TextSelection(
              baseOffset: base ?? texto.length,
              extentOffset: fim ?? base ?? texto.length,
            ),
          );
      // digitar: '1,23' + '4' = 12,34
      expect(campo.formatEditUpdate(no('1,23'), no('1,234')).text, '12,34');
      // colar sobre o campo inteiro selecionado
      expect(
        campo.formatEditUpdate(no('0,00', base: 0, fim: 4), no('1234,5')).text,
        '1.234,50',
      );
      // colar no fim do campo vazio
      expect(
        campo.formatEditUpdate(no('0,00'), no('0,001234,5')).text,
        '1.234,50',
      );
      // colar o que nao e' valor, ou nao cabe: o campo fica como estava
      expect(campo.formatEditUpdate(no('5,00'), no('5,00abc')).text, '5,00');
      expect(
        campo.formatEditUpdate(no('5,00'), no('5,00${'9' * 13}')).text,
        '5,00',
      );
      // o teclado (ou o teste) que troca o texto inteiro: so' digitos seguem a mascara; com virgula, o valor
      expect(campo.formatEditUpdate(no('0,00'), no('500000')).text, '5.000,00');
      expect(
        campo.formatEditUpdate(no('0,00'), no('1.234,56')).text,
        '1.234,56',
      );
      expect(
        campo.formatEditUpdate(no('12,34', base: 0, fim: 5), no('1234,5')).text,
        '1.234,50',
      );
      // so' digitos colados no fim do campo vazio: os zeros de `0,00` nao tomam o lugar dos ultimos digitos
      expect(
        campo.formatEditUpdate(no('0,00'), no('0,001234567890')).text,
        '12.345.678,90',
      );
      // apagar
      expect(campo.formatEditUpdate(no('12,34'), no('12,3')).text, '1,23');
      // digitar o 13o digito: recusado, nao corta
      const cheio = '9.999.999.999,99';
      expect(campo.formatEditUpdate(no(cheio), no('${cheio}1')).text, cheio);
      // texto trocado inteiro com o cursor no fim, comprimento batendo por acaso (6 - 2 == 4): nao e' o `00` do
      // fim que entrou; o campo le a diferenca e nao volta a zero
      expect(
        campo.formatEditUpdate(no('0,00'), no('150000')).text,
        isNot('0,00'),
      );
    });
  });

  group('tema', () {
    for (final brilho in Brightness.values) {
      final p = paletaDe(brilho);
      final nome = brilho.name;

      test('$nome: o texto tem contraste para leitura (4,5 para 1)', () {
        final pares = {
          'texto no fundo': (p.texto, p.fundo),
          'texto no cartao': (p.texto, p.cartao),
          'texto no cartao alto': (p.texto, p.cartaoAlto),
          'texto suave no fundo': (p.textoSuave, p.fundo),
          'texto suave no cartao': (p.textoSuave, p.cartao),
          'texto suave no cartao alto': (p.textoSuave, p.cartaoAlto),
          'primaria no fundo': (p.primaria, p.fundo),
          'primaria no cartao': (p.primaria, p.cartao),
          'sobre a primaria': (p.sobrePrimaria, p.primaria),
          'sobre o recipiente': (p.sobreRecipiente, p.recipiente),
          'sobre o destaque': (p.sobreDestaque, p.destaque),
          'erro no fundo': (p.erro, p.fundo),
          'sobre o erro': (p.sobreErro, p.erro),
          'entrada no fundo': (p.entrada, p.fundo),
          'entrada no cartao': (p.entrada, p.cartao),
          'saida no fundo': (p.saida, p.fundo),
          'saida no cartao': (p.saida, p.cartao),
        };
        for (final MapEntry(key: par, value: (frente, fundo))
            in pares.entries) {
          expect(
            contraste(frente, fundo),
            greaterThanOrEqualTo(4.5),
            reason: '$nome: $par',
          );
        }
      });

      test('$nome: contorno e marcas aparecem (3 para 1)', () {
        expect(contraste(p.contorno, p.fundo), greaterThanOrEqualTo(3));
        for (final simbolo in simbolosDeCor) {
          expect(
            contraste(corDoSimbolo(simbolo, brilho), p.fundo),
            greaterThanOrEqualTo(3),
            reason: '$nome: marca $simbolo',
          );
        }
      });

      test('$nome: o tema usa as cores da paleta', () {
        final tema = temaDe(brilho);
        expect(tema.colorScheme.primary, p.primaria);
        expect(tema.colorScheme.surface, p.fundo);
        expect(tema.brightness, brilho);
        expect(tema.extension<Aparencia>()!.entrada, p.entrada);
        expect(tema.extension<Aparencia>()!.saida, p.saida);
      });
    }

    test('simbolo desconhecido cai no padrao, sem quebrar', () {
      expect(
        corDoSimbolo('de_outra_versao', .light),
        corDoSimbolo('cinza', .light),
      );
      expect(corDoSimbolo(null, .dark), corDoSimbolo('cinza', .dark));
      expect(iconeDoSimbolo('de_outra_versao'), iconeDoSimbolo('ponto'));
    });

    test('toda categoria de comeco usa cor e icone que existem', () {
      final nomes = <String>{};
      for (final categoria in categoriasPadrao) {
        expect(simbolosDeCor, contains(categoria.cor), reason: categoria.nome);
        expect(
          simbolosDeIcone,
          contains(categoria.icone),
          reason: categoria.nome,
        );
        for (final nome in [categoria.nome, ...categoria.partes]) {
          expect(nomes.add(nome), isTrue, reason: 'nome repetido: $nome');
        }
      }
      expect(categoriasPadrao.where((c) => c.receita), isNotEmpty);
      expect(categoriasPadrao.where((c) => !c.receita), isNotEmpty);
    });

    test('simbolo de cor e de icone cabe na regra do nucleo', () {
      final regra = RegExp(r'^[a-z0-9_]{1,24}$');
      for (final simbolo in [...simbolosDeCor, ...simbolosDeIcone]) {
        expect(regra.hasMatch(simbolo), isTrue, reason: simbolo);
      }
    });
  });

  group('textos', () {
    test('codigo conhecido vira frase, sem mostrar o codigo', () {
      for (final codigo in const [
        'banco.chave_errada',
        'banco.falha',
        'guarda.segredo_errado',
        'guarda.frase_errada',
        'guarda.segredo_fraco',
        'guarda.ilegivel',
        'sessao.fechada',
        'sessao.demonstracao',
        'registro.em_uso',
        'conta.tipo',
        'banco.versao_mais_nova',
        'registro.nao_encontrado',
        'categoria.nivel',
        'categoria.natureza',
        'texto.invalido',
        'lancamento.valor_zero',
        'transferencia.mesma_conta',
        'cofre.cancelado',
        'cofre.invalidado',
        'importar.nao_e_extrato',
        'importar.grande',
        'importar.molde',
        'importar.destino',
        'importar.ja_importada',
        'importar.nao_casa',
        'backup.preferencias',
      ]) {
        final texto = textoDoErro(codigo);
        expect(texto, isNot(contains(codigo)), reason: codigo);
        expect(texto, isNot(startsWith('Algo deu errado')), reason: codigo);
      }
    });

    test('codigo desconhecido aparece para quem for relatar', () {
      expect(textoDoErro('coisa.nova'), 'Algo deu errado (coisa.nova).');
      expect(textoDaFalha(StateError('x')), 'Algo deu errado.');
    });

    test('a espera aparece em segundos, minutos e horas', () {
      expect(textoDaEspera(1), '1 s');
      expect(textoDaEspera(59), '59 s');
      expect(textoDaEspera(60), '1 min');
      expect(textoDaEspera(61), '2 min');
      expect(textoDaEspera(3599), '60 min');
      expect(textoDaEspera(3600), '1 h');
      expect(
        textoDaFalha(const Falha(codigo: 'guarda.aguarde', esperaS: 90)),
        'Muitas tentativas. Tente de novo em 2 min.',
      );
      expect(
        textoDaFalha(const Falha(codigo: 'guarda.segredo_errado', esperaS: 0)),
        'Não é esse. Tente de novo.',
      );
    });

    test('os nomes de tela dos tipos do nucleo', () {
      expect(oSegredo(.pin), 'o PIN');
      expect(comMaiuscula(oSegredo(.senha)), 'A senha');
      for (final tipo in TipoDeConta.values) {
        expect(nomeDoTipoDeConta(tipo), isNotEmpty);
      }
      expect(nomeDaNatureza(.despesa), 'Despesa');
      expect(nomeDaNatureza(.receita), 'Receita');
    });
  });

  testWidgets('o calendario abre numa data fora da janela, sem quebrar', (
    tester,
  ) async {
    DateTime? escolhida;
    await tester.pumpWidget(
      MaterialApp(
        home: Builder(
          builder: (context) => TextButton(
            onPressed: () async => escolhida = await escolherData(
              context,
              inicial: DateTime(2031, 3, 14),
              primeiro: DateTime(2016),
              ultimo: DateTime(2028, 12, 31),
            ),
            child: const Text('abrir'),
          ),
        ),
      ),
    );
    await tester.tap(find.text('abrir'));
    await tester.pumpAndSettle();
    expect(tester.takeException(), isNull);
    expect(find.byType(DatePickerDialog), findsOneWidget);
    await tester.tap(find.text('OK'));
    await tester.pumpAndSettle();
    expect(escolhida, DateTime(2031, 3, 14));
  });

  test('parte de mae arquivada continua na lista, como mae', () {
    Categoria cat(String id, String nome, {String? pai}) => Categoria(
      id: id,
      espaco: 'e',
      dados: DadosDaCategoria(
        nome: nome,
        natureza: .despesa,
        pai: pai,
        arquivada: false,
      ),
    );
    final casa = cat('1', 'Casa');
    final luz = cat('2', 'Luz', pai: '1');
    final feira = cat('3', 'Feira', pai: '9'); // a mae '9' foi arquivada
    final mercado = cat('4', 'Mercado');
    final emUso = [casa, luz, feira, mercado];
    expect(categoriasEmOrdem(emUso, .despesa).map((c) => c.dados.nome), [
      'Casa',
      'Luz',
      'Feira',
      'Mercado',
    ]);
    expect(eParte(luz, emUso), isTrue);
    expect(eParte(feira, emUso), isFalse);
  });

  testWidgets('saldo ainda nao lido aparece como R\$ --, nao como zero', (
    tester,
  ) async {
    await tester.pumpWidget(
      MaterialApp(
        theme: temaDe(Brightness.light),
        home: const Column(children: [Valor(null), Valor(0)]),
      ),
    );
    expect(find.text('R\$ --'), findsOneWidget);
    expect(find.text(dinheiro(0)), findsOneWidget);
  });
}
