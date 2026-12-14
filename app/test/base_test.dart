// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

import 'package:flutter_test/flutter_test.dart';
import 'package:gaiafin/formatos.dart';
import 'package:gaiafin/nucleo.dart';
import 'package:gaiafin/pecas.dart';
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
  });

  group('tema', () {
    for (final identidade in Identidade.values) {
      for (final brilho in Brightness.values) {
        final p = paletaDe(identidade, brilho);
        final nome = '${identidade.name} ${brilho.name}';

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
          final tema = temaDe(identidade, brilho);
          expect(tema.colorScheme.primary, p.primaria);
          expect(tema.colorScheme.surface, p.fundo);
          expect(tema.brightness, brilho);
          expect(tema.extension<Aparencia>()!.entrada, p.entrada);
          expect(tema.extension<Aparencia>()!.saida, p.saida);
        });
      }
    }

    test('as duas identidades nao tem a mesma forma', () {
      final folha = temaDe(.folha, .light).extension<Aparencia>()!;
      final anil = temaDe(.anil, .light).extension<Aparencia>()!;
      expect(folha.raio, greaterThan(anil.raio));
      expect(folha.comContorno, isFalse);
      expect(anil.comContorno, isTrue);
    });

    test('simbolo desconhecido cai no padrao, sem quebrar', () {
      expect(
        corDoSimbolo('de_outra_versao', .light),
        corDoSimbolo('cinza', .light),
      );
      expect(corDoSimbolo(null, .dark), corDoSimbolo('cinza', .dark));
      expect(iconeDoSimbolo('de_outra_versao'), iconeDoSimbolo('ponto'));
      expect(Identidade.doNome('de_outra_versao'), Identidade.folha);
      expect(Identidade.doNome('anil'), Identidade.anil);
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
        'registro.nao_encontrado',
        'categoria.nivel',
        'categoria.natureza',
        'texto.invalido',
        'lancamento.valor_zero',
        'transferencia.mesma_conta',
        'cofre.cancelado',
        'cofre.invalidado',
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
      expect(nomeDoSegredo(.pin), 'PIN');
      expect(nomeDoSegredo(.senha).toLowerCase(), 'senha');
      for (final tipo in TipoDeConta.values) {
        expect(nomeDoTipoDeConta(tipo), isNotEmpty);
      }
      expect(nomeDaNatureza(.despesa), 'Despesa');
      expect(nomeDaNatureza(.receita), 'Receita');
    });
  });
}
