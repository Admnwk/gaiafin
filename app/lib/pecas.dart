// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import 'formatos.dart';
import 'tema.dart';
import 'textos.dart';

/// O teclado de numeros do aplicativo: dez digitos, apagar e, se pedido, uma tecla a mais. Tambem ouve o teclado
/// de verdade (digitos, apagar e Enter) quando esta' com o foco.
class TecladoNumerico extends StatelessWidget {
  const TecladoNumerico({
    super.key,
    required this.aoDigitar,
    required this.aoApagar,
    this.aoConfirmar,
    this.extra,
    this.comFoco = true,
    this.ligado = true,
    this.alturaDaTecla = 54,
  });

  final ValueChanged<String> aoDigitar;
  final VoidCallback aoApagar;

  /// O que o Enter do teclado de verdade faz.
  final VoidCallback? aoConfirmar;

  /// A tecla do canto de baixo, a' esquerda (vazia se nao houver).
  final Widget? extra;

  /// Pega o foco ao aparecer, para o teclado de verdade valer sem um toque antes.
  final bool comFoco;
  final bool ligado;
  final double alturaDaTecla;

  KeyEventResult _tecla(FocusNode no, KeyEvent evento) {
    if (!ligado || evento is KeyUpEvent) return .ignored;
    // Ctrl+1 e' atalho, nao um digito
    if (HardwareKeyboard.instance.isControlPressed) return .ignored;
    final tecla = evento.logicalKey;
    if (tecla == LogicalKeyboardKey.backspace) {
      aoApagar();
      return .handled;
    }
    if (tecla == LogicalKeyboardKey.enter ||
        tecla == LogicalKeyboardKey.numpadEnter) {
      aoConfirmar?.call();
      return aoConfirmar == null ? .ignored : .handled;
    }
    final letra = evento.character;
    if (letra != null && letra.length == 1 && '0123456789'.contains(letra)) {
      aoDigitar(letra);
      return .handled;
    }
    return .ignored;
  }

  @override
  Widget build(BuildContext context) {
    Widget tecla(String digito) => _Tecla(
      key: Key('tecla_$digito'),
      altura: alturaDaTecla,
      aoTocar: ligado ? () => aoDigitar(digito) : null,
      child: Text(digito),
    );
    final linhas = [
      for (final linha in const ['123', '456', '789'])
        Row(children: [for (final d in linha.split('')) tecla(d)]),
      Row(
        children: [
          Expanded(child: extra ?? const SizedBox.shrink()),
          tecla('0'),
          _Tecla(
            key: const Key('tecla_apagar'),
            altura: alturaDaTecla,
            aoTocar: ligado ? aoApagar : null,
            rotulo: 'Apagar',
            child: const Icon(Icons.backspace_outlined),
          ),
        ],
      ),
    ];
    return Focus(
      autofocus: comFoco,
      onKeyEvent: _tecla,
      child: Column(mainAxisSize: .min, children: linhas),
    );
  }
}

class _Tecla extends StatelessWidget {
  const _Tecla({
    super.key,
    required this.altura,
    required this.aoTocar,
    required this.child,
    this.rotulo,
  });

  final double altura;

  final VoidCallback? aoTocar;
  final Widget child;
  final String? rotulo;

  @override
  Widget build(BuildContext context) {
    final tema = Theme.of(context);
    return Expanded(
      child: Padding(
        padding: const .all(4),
        child: Semantics(
          label: rotulo,
          button: true,
          child: Material(
            color: tema.colorScheme.surfaceContainer,
            borderRadius: .circular(Aparencia.de(context).raio.clamp(0, 16)),
            child: InkWell(
              borderRadius: .circular(Aparencia.de(context).raio.clamp(0, 16)),
              onTap: aoTocar == null
                  ? null
                  : () {
                      HapticFeedback.selectionClick();
                      aoTocar!();
                    },
              child: SizedBox(
                height: altura,
                child: Center(
                  child: DefaultTextStyle.merge(
                    style: tema.textTheme.headlineSmall?.copyWith(
                      fontWeight: .w500,
                      fontFeatures: algarismosDeTabela,
                    ),
                    child: child,
                  ),
                ),
              ),
            ),
          ),
        ),
      ),
    );
  }
}

/// As bolinhas do PIN: uma por digito esperado, cheia quando o digito foi dado.
class PontosDoPin extends StatelessWidget {
  const PontosDoPin({super.key, required this.digitados, required this.total});

  final int digitados;
  final int total;

  @override
  Widget build(BuildContext context) {
    final cores = Theme.of(context).colorScheme;
    return Semantics(
      label: '$digitados de $total dígitos',
      child: Row(
        mainAxisSize: .min,
        children: [
          for (var i = 0; i < total; i++)
            AnimatedContainer(
              duration: const Duration(milliseconds: 120),
              margin: const .symmetric(horizontal: 7),
              width: 16,
              height: 16,
              decoration: BoxDecoration(
                shape: .circle,
                color: i < digitados ? cores.primary : Colors.transparent,
                border: Border.all(
                  color: i < digitados ? cores.primary : cores.outline,
                  width: 2,
                ),
              ),
            ),
        ],
      ),
    );
  }
}

/// Um valor em dinheiro. Com [oculto], mostra bolinhas no lugar dos numeros.
class Valor extends StatelessWidget {
  const Valor(
    this.centavos, {
    super.key,
    this.estilo,
    this.oculto = false,
    this.comCor = false,
    this.comMais = false,
    this.naLinha = false,
  });

  /// `null` enquanto o saldo nao foi lido (ou a leitura falhou): aparece `R$ --`, nunca um zero que nao existe.
  final int? centavos;
  final TextStyle? estilo;
  final bool oculto;

  /// Pinta de entrada ou de saida conforme o sinal.
  final bool comCor;
  final bool comMais;

  /// Ao lado do titulo, numa linha de lista: com a letra grande encolhe, em vez de tomar a linha inteira.
  final bool naLinha;

  @override
  Widget build(BuildContext context) {
    final aparencia = Aparencia.de(context);
    final centavos = this.centavos;
    final cor = !comCor || centavos == null || centavos == 0
        ? null
        : (centavos > 0 ? aparencia.entrada : aparencia.saida);
    final texto = Text(
      oculto
          ? valorOculto
          : centavos == null
          ? 'R\$ --'
          : dinheiro(centavos, comMais: comMais),
      semanticsLabel: centavos == null && !oculto
          ? 'valor ainda não lido'
          : null,
      maxLines: 1,
      softWrap: false,
      style: (estilo ?? DefaultTextStyle.of(context).style).copyWith(
        color: cor,
        fontFeatures: algarismosDeTabela,
      ),
    );
    if (!naLinha) return texto;
    return ConstrainedBox(
      constraints: const BoxConstraints(maxWidth: 170),
      child: FittedBox(fit: .scaleDown, alignment: .centerRight, child: texto),
    );
  }
}

/// O valor para o meio de uma frase: escondido, as bolinhas no lugar dos numeros, como em [Valor].
String textoDoValor(int centavos, {required bool oculto}) =>
    oculto ? valorOculto : dinheiro(centavos);

/// O circulo com o icone e a cor que quem usa escolheu para uma conta ou uma categoria.
class Marca extends StatelessWidget {
  const Marca({super.key, this.cor, this.icone, this.tamanho = 40, this.dado});

  /// O simbolo da cor.
  final String? cor;

  /// O simbolo do icone.
  final String? icone;
  final double tamanho;

  /// Um icone que nao vem de simbolo (o da transferencia, por exemplo).
  final IconData? dado;

  @override
  Widget build(BuildContext context) {
    final tinta = corDoSimbolo(cor, Theme.of(context).brightness);
    return Container(
      width: tamanho,
      height: tamanho,
      decoration: BoxDecoration(
        color: tinta.withValues(alpha: 0.16),
        shape: .circle,
      ),
      child: Icon(
        dado ?? iconeDoSimbolo(icone),
        size: tamanho * 0.55,
        color: tinta,
      ),
    );
  }
}

/// Um campo de valor em dinheiro: quem usa digita so' os numeros e os centavos entram pela direita.
class CampoDeValor extends StatefulWidget {
  const CampoDeValor({
    super.key,
    required this.centavos,
    required this.aoMudar,
    required this.rotulo,
  });

  /// O valor ao abrir, sem sinal.
  final int centavos;
  final ValueChanged<int> aoMudar;
  final String rotulo;

  @override
  State<CampoDeValor> createState() => _EstadoDoCampoDeValor();
}

class _EstadoDoCampoDeValor extends State<CampoDeValor> {
  late final TextEditingController _texto = TextEditingController(
    text: numero(widget.centavos.abs()),
  );

  @override
  void dispose() {
    _texto.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    return TextField(
      controller: _texto,
      keyboardType: TextInputType.number,
      textAlign: .end,
      inputFormatters: [SoCentavos()],
      style: const TextStyle(fontFeatures: algarismosDeTabela),
      decoration: InputDecoration(labelText: widget.rotulo, prefixText: 'R\$ '),
      onChanged: (texto) => widget.aoMudar(centavosDoTexto(texto)),
    );
  }
}

/// O limite de digitos de um valor: o maior valor que o nucleo aceita tem doze.
const int digitosDoValor = 12;

/// Os centavos escritos num texto, olhando so' os digitos: `1.234,56` e `123456` dao 123456.
int centavosDoTexto(String texto) {
  // os zeros da esquerda nao contam no limite: `0,00` + `1234567890` sao dez digitos, nao treze
  final digitos = texto
      .replaceAll(RegExp('[^0-9]'), '')
      .replaceFirst(RegExp('^0+'), '');
  if (digitos.isEmpty) return 0;
  final cabem = digitos.length > digitosDoValor
      ? digitos.substring(0, digitosDoValor)
      : digitos;
  return int.parse(cabem);
}

/// Os centavos de um valor colado, lido como no Brasil: `1234,5`, `1.234,56`, `R$ 84,90`, `84.90`. A virgula
/// separa os centavos (um ou dois digitos) e o ponto, os milhares (grupos de tres); sem virgula, um ponto seguido
/// de um ou dois digitos separa os centavos. O sinal e' ignorado (o campo guarda o valor sem sinal). `null` se o
/// texto nao for um valor ou passar de [digitosDoValor] digitos.
int? centavosColados(String colado) {
  var texto = colado.trim();
  if (texto.startsWith('-') || texto.startsWith('+')) {
    texto = texto.substring(1).trimLeft();
  }
  if (texto.startsWith('R\$')) texto = texto.substring(2).trimLeft();
  if (texto.startsWith('-') || texto.startsWith('+')) {
    texto = texto.substring(1).trimLeft();
  }
  String inteiro;
  String? decimal;
  final virgula = texto.indexOf(',');
  final ponto = texto.lastIndexOf('.');
  if (virgula >= 0) {
    inteiro = texto.substring(0, virgula);
    decimal = texto.substring(virgula + 1);
  } else if (ponto >= 0 &&
      !texto.substring(0, ponto).contains('.') &&
      texto.length - ponto - 1 <= 2) {
    inteiro = texto.substring(0, ponto);
    decimal = texto.substring(ponto + 1);
  } else {
    inteiro = texto;
  }
  final soDigitos = RegExp(r'^[0-9]+$');
  if (inteiro.contains('.')) {
    final grupos = inteiro.split('.');
    // `0.500` nao e' milhar (ninguem escreve zero na frente): e' o 0,500 de fora, e lido como 500,00 seria mil vezes
    // o valor
    if (grupos.first.isEmpty ||
        grupos.first.length > 3 ||
        grupos.first.startsWith('0')) {
      return null;
    }
    if (grupos.skip(1).any((g) => g.length != 3)) return null;
    inteiro = grupos.join();
  }
  if (!soDigitos.hasMatch(inteiro)) return null;
  final centavos = switch (decimal) {
    null => '00',
    final d when d.length == 1 && soDigitos.hasMatch(d) => '${d}0',
    final d when d.length == 2 && soDigitos.hasMatch(d) => d,
    _ => null,
  };
  if (centavos == null) return null;
  final digitos = '$inteiro$centavos'.replaceFirst(RegExp('^0+(?=.)'), '');
  if (digitos.length > digitosDoValor) return null;
  return int.parse(digitos);
}

/// O campo de valor enche da direita para a esquerda, digito a digito (`1`, `12`, `1,23`). O texto que entra com
/// virgula, ponto ou simbolo (colado) e' lido como um valor escrito (`1234,5` da' 1.234,50); o que nao for valor,
/// ou nao couber, e' recusado sem mudar o campo, em vez de virar outro numero.
class SoCentavos extends TextInputFormatter {
  @override
  TextEditingValue formatEditUpdate(
    TextEditingValue antigo,
    TextEditingValue novo,
  ) {
    final int centavos;
    final colado = _inserido(antigo, novo);
    // so' digitos: a mascara (digitar, ou o teclado que troca o texto inteiro); com virgula, ponto ou `R$`: um
    // valor escrito, lido como tal (`1234,5` nao vira 123,45)
    if (colado.contains(RegExp('[^0-9]'))) {
      final lido = centavosColados(colado);
      if (lido == null) return antigo;
      centavos = lido;
    } else {
      final digitos = novo.text.replaceAll(RegExp('[^0-9]'), '');
      final semZeros = digitos.replaceFirst(RegExp('^0+'), '');
      if (semZeros.length > digitosDoValor) return antigo;
      centavos = centavosDoTexto(novo.text);
    }
    final texto = numero(centavos);
    return TextEditingValue(
      text: texto,
      selection: TextSelection.collapsed(offset: texto.length),
    );
  }
}

/// O trecho que entrou no campo nesta edicao: o que foi escrito ou colado no lugar da selecao antiga. Sem selecao
/// conhecida, o miolo que difere entre o texto antigo e o novo.
String _inserido(TextEditingValue antigo, TextEditingValue novo) {
  final selecao = antigo.selection;
  final fim = novo.selection.baseOffset;
  if (selecao.isValid && novo.selection.isCollapsed) {
    final inicio = selecao.start;
    final removido = selecao.end - selecao.start;
    // o comprimento sozinho bate por acaso (`0,00` trocado inteiro por `150000`): o que ficou antes e depois do
    // trecho tem de ser o do texto antigo
    if (fim >= inicio &&
        fim <= novo.text.length &&
        selecao.end <= antigo.text.length &&
        novo.text.length - (fim - inicio) == antigo.text.length - removido &&
        novo.text.startsWith(antigo.text.substring(0, inicio)) &&
        novo.text.endsWith(antigo.text.substring(selecao.end))) {
      return novo.text.substring(inicio, fim);
    }
  }
  var prefixo = 0;
  while (prefixo < antigo.text.length &&
      prefixo < novo.text.length &&
      antigo.text[prefixo] == novo.text[prefixo]) {
    prefixo++;
  }
  var sufixo = 0;
  while (sufixo < antigo.text.length - prefixo &&
      sufixo < novo.text.length - prefixo &&
      antigo.text[antigo.text.length - 1 - sufixo] ==
          novo.text[novo.text.length - 1 - sufixo]) {
    sufixo++;
  }
  return novo.text.substring(prefixo, novo.text.length - sufixo);
}

/// Mostra o erro numa faixa no pe' da tela, com o texto que o codigo dele tem.
void mostrarFalha(BuildContext context, Object erro) {
  ScaffoldMessenger.of(context)
    ..hideCurrentSnackBar()
    ..showSnackBar(SnackBar(content: Text(textoDaFalha(erro))));
}

/// A largura a partir da qual o aplicativo usa o desenho de janela larga.
const double larguraDeJanela = 760;

/// A largura da area do conteudo a partir da qual uma tela se parte em duas colunas.
const double larguraDeDuasColunas = 1000;

/// O maximo que as duas colunas tomam: mais que isto, o valor no fim da linha fica longe do nome dele.
const double larguraDasColunas = 1200;

/// A largura da janela em que o trilho mostra os nomes ao lado. Antes disto, abri-lo tiraria das telas a largura das
/// duas colunas: alargar a janela faria sumir uma.
const double larguraDoTrilhoAberto = 1280;

/// O celular virado de lado: larga e baixa demais para o teclado de numeros ficar embaixo do resto. As telas o poem ao
/// lado.
bool telaDeitada(BuildContext context) {
  final tela = MediaQuery.sizeOf(context);
  return tela.height < 480 && tela.width >= 560;
}

/// A altura da tecla que cabe em [telaDeitada].
const double teclaDeitada = 48;

/// Centraliza o conteudo e limita a largura: numa janela larga, um formulario nao vira uma faixa esticada.
class Coluna extends StatelessWidget {
  const Coluna({
    super.key,
    required this.child,
    this.largura = 560,
    this.rolavel = false,
    this.justa = false,
  });

  final Widget child;
  final double largura;

  /// A tela ocupa a altura toda e, onde nao cabe (aparelho pequeno, letra grande), rola em vez de estourar.
  final bool rolavel;

  /// Fica da altura do filho, em vez de tomar a altura que houver (para o pe' fixo de um formulario).
  final bool justa;

  @override
  Widget build(BuildContext context) {
    if (!rolavel) {
      return Align(
        alignment: .topCenter,
        heightFactor: justa ? 1 : null,
        child: ConstrainedBox(
          constraints: BoxConstraints(maxWidth: largura),
          child: child,
        ),
      );
    }
    return LayoutBuilder(
      builder: (context, espaco) => SingleChildScrollView(
        child: Align(
          alignment: .topCenter,
          heightFactor: 1,
          // a largura limitada POR FORA da medida da altura: medido na largura da janela, o texto que quebra na coluna
          // contava uma linha so', e a tela estourava pela diferenca
          child: ConstrainedBox(
            constraints: BoxConstraints(
              maxWidth: largura,
              minHeight: espaco.maxHeight,
            ),
            child: IntrinsicHeight(child: child),
          ),
        ),
      ),
    );
  }
}

/// O conteudo de um destino da casca: uma lista so' ou, na janela larga, duas colunas que rolam cada uma por si, com o
/// [titulo] parado em cima. A ordem na lista unica e' o titulo, a [esquerda] e a [direita].
class DuasColunas extends StatelessWidget {
  const DuasColunas({
    super.key,
    this.titulo,
    required this.esquerda,
    required this.direita,
    this.pe = 96,
  });

  final Widget? titulo;
  final List<Widget> esquerda;
  final List<Widget> direita;

  /// O espaco no fim da lista, para o botao que flutua sobre ela nao tapar a ultima linha.
  final double pe;

  @override
  Widget build(BuildContext context) => LayoutBuilder(
    builder: (context, espaco) {
      // sem o que por na direita, metade da janela ficaria vazia
      if (espaco.maxWidth < larguraDeDuasColunas || direita.isEmpty) {
        return Coluna(
          largura: 720,
          child: ListView(
            padding: .only(top: 8, bottom: pe),
            children: [?titulo, ...esquerda, ...direita],
          ),
        );
      }
      Widget coluna(List<Widget> filhos) => Expanded(
        child: ListView(
          primary: false,
          padding: .only(top: titulo == null ? 8 : 0, bottom: pe),
          children: filhos,
        ),
      );
      return Coluna(
        largura: larguraDasColunas,
        child: Column(
          children: [
            if (titulo != null)
              Padding(padding: const .only(top: 8), child: titulo),
            Expanded(
              child: Row(
                crossAxisAlignment: .start,
                children: [
                  coluna(esquerda),
                  const SizedBox(width: 16),
                  coluna(direita),
                ],
              ),
            ),
          ],
        ),
      );
    },
  );
}

/// O calendario para escolher uma data. A janela `primeiro`..`ultimo` e' alargada ate' a data de partida: uma
/// parcela de daqui a quatro anos ou uma conta fixa antiga abrem no dia delas, sem o calendario recusar a abrir.
Future<DateTime?> escolherData(
  BuildContext context, {
  required DateTime inicial,
  required DateTime primeiro,
  required DateTime ultimo,
}) {
  final dia = DateUtils.dateOnly(inicial);
  return showDatePicker(
    context: context,
    initialDate: dia,
    firstDate: dia.isBefore(primeiro) ? dia : primeiro,
    lastDate: dia.isAfter(ultimo) ? dia : ultimo,
  );
}
