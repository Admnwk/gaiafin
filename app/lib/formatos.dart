// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

/// Como o aplicativo escreve dinheiro e dia. O valor chega do nucleo em centavos inteiros e o dia em `AAAA-MM-DD`;
/// aqui so' se escreve, nada e' calculado.
library;

/// `1.234,56`, `-84,90`, `0,05`.
String numero(int centavos) {
  final total = centavos.abs();
  final inteiro = (total ~/ 100).toString();
  final texto = StringBuffer(centavos < 0 ? '-' : '');
  for (var i = 0; i < inteiro.length; i++) {
    if (i > 0 && (inteiro.length - i) % 3 == 0) texto.write('.');
    texto.write(inteiro[i]);
  }
  texto.write(',');
  texto.write((total % 100).toString().padLeft(2, '0'));
  return texto.toString();
}

/// `R$ 1.234,56`, `-R$ 84,90`; com [comMais], `+R$ 50,00`. O espaco depois do simbolo nao quebra a linha.
String dinheiro(int centavos, {bool comMais = false}) {
  final sinal = centavos < 0 ? '-' : (comMais && centavos > 0 ? '+' : '');
  return '${sinal}R\$ ${numero(centavos.abs())}';
}

/// As parcelas de [centavos] em [vezes], como o nucleo reparte (as primeiras levam o centavo que sobra):
/// `3x de R$ 33,33 (a 1ª de R$ 33,34)`; divisao exata, so' `4x de R$ 25,00`. O texto nunca soma mais que o total.
String textoDasParcelas(int centavos, int vezes) {
  final total = centavos.abs();
  final base = total ~/ vezes;
  final sobra = total % vezes;
  final texto = '${vezes}x de ${dinheiro(base)}';
  if (sobra == 0) return texto;
  final maior = dinheiro(base + 1);
  return sobra == 1
      ? '$texto (a 1ª de $maior)'
      : '$texto (as $sobra primeiras de $maior)';
}

/// O que aparece no lugar de um valor quando quem usa pediu para ocultar.
const String valorOculto = 'R\$ •••••';

String _dois(int n) => n.toString().padLeft(2, '0');

/// O dia como o nucleo recebe: `AAAA-MM-DD`.
String paraIso(DateTime dia) =>
    '${dia.year.toString().padLeft(4, '0')}-${_dois(dia.month)}-${_dois(dia.day)}';

/// O dia que o nucleo devolveu.
DateTime deIso(String texto) => DateTime(
  int.parse(texto.substring(0, 4)),
  int.parse(texto.substring(5, 7)),
  int.parse(texto.substring(8, 10)),
);

/// Quantos dias de calendario vao de um dia ao outro (negativo se [ate] vem antes). Em UTC: com horario de verao no meio o
/// dia local tem 23 ou 25 horas, e a conta pelo relogio dele perderia um dia.
int diasEntreDatas(DateTime de, DateTime ate) => DateTime.utc(
  ate.year,
  ate.month,
  ate.day,
).difference(DateTime.utc(de.year, de.month, de.day)).inDays;

const List<String> _meses = [
  'janeiro',
  'fevereiro',
  'março',
  'abril',
  'maio',
  'junho',
  'julho',
  'agosto',
  'setembro',
  'outubro',
  'novembro',
  'dezembro',
];

const List<String> _diasDaSemana = [
  'segunda',
  'terça',
  'quarta',
  'quinta',
  'sexta',
  'sábado',
  'domingo',
];

/// `dezembro de 2026`.
String mesPorExtenso(DateTime dia) => '${_meses[dia.month - 1]} de ${dia.year}';

/// O titulo do dia na lista: `Hoje`, `Ontem`, `sábado, 6 de dezembro`; com o ano se nao for o de hoje.
String diaDaLista(String dataIso, DateTime hoje) {
  final dia = deIso(dataIso);
  final distancia = diasEntreDatas(dia, hoje);
  if (distancia == 0) return 'Hoje';
  if (distancia == 1) return 'Ontem';
  if (distancia == -1) return 'Amanhã';
  final base =
      '${_diasDaSemana[dia.weekday - 1]}, ${dia.day} de ${_meses[dia.month - 1]}';
  return dia.year == hoje.year ? base : '$base de ${dia.year}';
}

/// `Hoje`, `Ontem` ou `06/12/2026`.
String diaCurto(String dataIso, DateTime hoje) {
  final dia = deIso(dataIso);
  final distancia = diasEntreDatas(dia, hoje);
  if (distancia == 0) return 'Hoje';
  if (distancia == 1) return 'Ontem';
  return '${_dois(dia.day)}/${_dois(dia.month)}/${dia.year}';
}

/// `janeiro de 2027` a partir de `2027-01`.
String mesDaFatura(String mes) =>
    '${_meses[int.parse(mes.substring(5, 7)) - 1]} de ${mes.substring(0, 4)}';

/// `jan` a partir de `2027-01`; com o ano (`jan 27`) quando nao e' o de hoje.
String mesCurto(String mes, DateTime hoje) {
  final nome = _meses[int.parse(mes.substring(5, 7)) - 1].substring(0, 3);
  final ano = int.parse(mes.substring(0, 4));
  return ano == hoje.year ? nome : '$nome ${mes.substring(2, 4)}';
}

/// `05/01` a partir de `2027-01-05`.
String diaEMes(String dataIso) =>
    '${dataIso.substring(8, 10)}/${dataIso.substring(5, 7)}';

/// O mes `AAAA-MM` do dia.
String mesIso(DateTime dia) => paraIso(dia).substring(0, 7);

/// `14/12/2026 as 10:05`, na hora do aparelho.
String dataEHora(DateTime instante) =>
    '${_dois(instante.day)}/${_dois(instante.month)}/${instante.year} '
    '\u00e0s ${_dois(instante.hour)}:${_dois(instante.minute)}';

/// O CNPJ de 14 posicoes no formato `00.000.000/0000-00` (as letras do CNPJ alfanumerico ficam como vieram); outro
/// tamanho volta como veio.
String cnpj(String digitos) {
  if (digitos.length != 14) return digitos;
  final d = digitos;
  return '${d.substring(0, 2)}.${d.substring(2, 5)}.${d.substring(5, 8)}/${d.substring(8, 12)}-${d.substring(12)}';
}
