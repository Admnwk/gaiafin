// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

import 'package:material_ui/material_ui.dart';

/// A cara do aplicativo. Cada identidade tem as suas cores (no claro e no escuro) e a sua forma.
enum Identidade {
  /// Verde de folha sobre papel: cantos largos, superficies cheias.
  folha('Folha'),

  /// Azul de anil com coral sobre cinza frio: cantos curtos, contornos finos.
  anil('Anil');

  const Identidade(this.nome);

  /// O nome que aparece para escolher.
  final String nome;

  static Identidade doNome(String? nome) =>
      values.firstWhere((i) => i.name == nome, orElse: () => folha);
}

/// As cores de uma identidade num brilho. Fonte unica: o tema e o teste de contraste saem daqui.
class Paleta {
  const Paleta({
    required this.primaria,
    required this.sobrePrimaria,
    required this.recipiente,
    required this.sobreRecipiente,
    required this.destaque,
    required this.sobreDestaque,
    required this.fundo,
    required this.cartao,
    required this.cartaoAlto,
    required this.texto,
    required this.textoSuave,
    required this.contorno,
    required this.contornoSuave,
    required this.erro,
    required this.sobreErro,
    required this.entrada,
    required this.saida,
  });

  final Color primaria;
  final Color sobrePrimaria;
  final Color recipiente;
  final Color sobreRecipiente;
  final Color destaque;
  final Color sobreDestaque;
  final Color fundo;
  final Color cartao;
  final Color cartaoAlto;
  final Color texto;
  final Color textoSuave;
  final Color contorno;
  final Color contornoSuave;
  final Color erro;
  final Color sobreErro;

  /// Dinheiro que entrou.
  final Color entrada;

  /// Dinheiro que saiu.
  final Color saida;
}

const Paleta _folhaClara = Paleta(
  primaria: Color(0xFF1F6F5B),
  sobrePrimaria: Color(0xFFFFFFFF),
  recipiente: Color(0xFFCFEBDD),
  sobreRecipiente: Color(0xFF0B3A2E),
  destaque: Color(0xFF8A5A2B),
  sobreDestaque: Color(0xFFFFFFFF),
  fundo: Color(0xFFFBF8F1),
  cartao: Color(0xFFF2EEE3),
  cartaoAlto: Color(0xFFE9E4D6),
  texto: Color(0xFF1D1B16),
  textoSuave: Color(0xFF5A5548),
  contorno: Color(0xFF7C7667),
  contornoSuave: Color(0xFFD9D3C3),
  erro: Color(0xFFB3261E),
  sobreErro: Color(0xFFFFFFFF),
  entrada: Color(0xFF17693F),
  saida: Color(0xFFA63A25),
);

const Paleta _folhaEscura = Paleta(
  primaria: Color(0xFF7FD6B4),
  sobrePrimaria: Color(0xFF00382B),
  recipiente: Color(0xFF0F5343),
  sobreRecipiente: Color(0xFFBFF0DA),
  destaque: Color(0xFFE7BC8B),
  sobreDestaque: Color(0xFF442B0B),
  fundo: Color(0xFF131510),
  cartao: Color(0xFF1E211B),
  cartaoAlto: Color(0xFF292C25),
  texto: Color(0xFFE6E3D8),
  textoSuave: Color(0xFFBEB9A9),
  contorno: Color(0xFF928D7D),
  contornoSuave: Color(0xFF3C3F36),
  erro: Color(0xFFFFB4AB),
  sobreErro: Color(0xFF690005),
  entrada: Color(0xFF7FD6A0),
  saida: Color(0xFFFF9B85),
);

const Paleta _anilClara = Paleta(
  primaria: Color(0xFF2B3A8C),
  sobrePrimaria: Color(0xFFFFFFFF),
  recipiente: Color(0xFFDDE1FF),
  sobreRecipiente: Color(0xFF0E1A5E),
  destaque: Color(0xFFB5442F),
  sobreDestaque: Color(0xFFFFFFFF),
  fundo: Color(0xFFF7F8FC),
  cartao: Color(0xFFECEEF6),
  cartaoAlto: Color(0xFFE1E4F0),
  texto: Color(0xFF171A26),
  textoSuave: Color(0xFF4C5166),
  contorno: Color(0xFF6E7389),
  contornoSuave: Color(0xFFCDD1E0),
  erro: Color(0xFFB3261E),
  sobreErro: Color(0xFFFFFFFF),
  entrada: Color(0xFF0C6B5E),
  saida: Color(0xFFB03A27),
);

const Paleta _anilEscura = Paleta(
  primaria: Color(0xFFB4BEFF),
  sobrePrimaria: Color(0xFF14227A),
  recipiente: Color(0xFF2B3A8C),
  sobreRecipiente: Color(0xFFDDE1FF),
  destaque: Color(0xFFFFB4A3),
  sobreDestaque: Color(0xFF5C1608),
  fundo: Color(0xFF0F1118),
  cartao: Color(0xFF1A1D28),
  cartaoAlto: Color(0xFF242836),
  texto: Color(0xFFE3E5F0),
  textoSuave: Color(0xFFB5B9CC),
  contorno: Color(0xFF8C91A6),
  contornoSuave: Color(0xFF353A4D),
  erro: Color(0xFFFFB4AB),
  sobreErro: Color(0xFF690005),
  entrada: Color(0xFF6FD8C7),
  saida: Color(0xFFFF9E8C),
);

/// As cores da identidade no brilho pedido.
Paleta paletaDe(Identidade identidade, Brightness brilho) =>
    switch ((identidade, brilho)) {
      (Identidade.folha, Brightness.light) => _folhaClara,
      (Identidade.folha, Brightness.dark) => _folhaEscura,
      (Identidade.anil, Brightness.light) => _anilClara,
      (Identidade.anil, Brightness.dark) => _anilEscura,
    };

/// O que o tema do Material nao tem: as cores de entrada e de saida e a forma da identidade.
@immutable
class Aparencia extends ThemeExtension<Aparencia> {
  const Aparencia({
    required this.entrada,
    required this.saida,
    required this.raio,
    required this.comContorno,
  });

  final Color entrada;
  final Color saida;

  /// O raio dos cantos de cartao e de botao.
  final double raio;

  /// Cartao com contorno fino em vez de fundo cheio.
  final bool comContorno;

  static Aparencia de(BuildContext context) =>
      Theme.of(context).extension<Aparencia>()!;

  @override
  Aparencia copyWith({
    Color? entrada,
    Color? saida,
    double? raio,
    bool? comContorno,
  }) => Aparencia(
    entrada: entrada ?? this.entrada,
    saida: saida ?? this.saida,
    raio: raio ?? this.raio,
    comContorno: comContorno ?? this.comContorno,
  );

  @override
  Aparencia lerp(Aparencia? outra, double t) => outra == null
      ? this
      : Aparencia(
          entrada: Color.lerp(entrada, outra.entrada, t)!,
          saida: Color.lerp(saida, outra.saida, t)!,
          raio: raio + (outra.raio - raio) * t,
          comContorno: t < 0.5 ? comContorno : outra.comContorno,
        );
}

/// Os numeros de dinheiro ocupam todos a mesma largura: a coluna de valores nao danca.
const List<FontFeature> algarismosDeTabela = [FontFeature.tabularFigures()];

/// O tema do aplicativo na identidade e no brilho pedidos. A fonte e' a do sistema.
ThemeData temaDe(Identidade identidade, Brightness brilho) {
  final p = paletaDe(identidade, brilho);
  final folha = identidade == Identidade.folha;
  final raio = folha ? 20.0 : 10.0;
  final cores = ColorScheme.fromSeed(seedColor: p.primaria, brightness: brilho)
      .copyWith(
        primary: p.primaria,
        onPrimary: p.sobrePrimaria,
        primaryContainer: p.recipiente,
        onPrimaryContainer: p.sobreRecipiente,
        secondary: p.destaque,
        onSecondary: p.sobreDestaque,
        secondaryContainer: p.recipiente,
        onSecondaryContainer: p.sobreRecipiente,
        tertiary: p.destaque,
        onTertiary: p.sobreDestaque,
        // sem isto o recipiente terciario sai da semente, numa cor de fora da paleta
        tertiaryContainer: p.recipiente,
        onTertiaryContainer: p.sobreRecipiente,
        surface: p.fundo,
        onSurface: p.texto,
        onSurfaceVariant: p.textoSuave,
        surfaceContainerLowest: p.fundo,
        surfaceContainerLow: p.cartao,
        surfaceContainer: p.cartao,
        surfaceContainerHigh: p.cartaoAlto,
        surfaceContainerHighest: p.cartaoAlto,
        outline: p.contorno,
        outlineVariant: p.contornoSuave,
        error: p.erro,
        onError: p.sobreErro,
        surfaceTint: Colors.transparent,
      );
  final forma = RoundedRectangleBorder(borderRadius: .circular(raio));
  final base = ThemeData(colorScheme: cores, brightness: brilho);
  final textos = base.textTheme;
  return base.copyWith(
    scaffoldBackgroundColor: p.fundo,
    extensions: [
      Aparencia(
        entrada: p.entrada,
        saida: p.saida,
        raio: raio,
        comContorno: !folha,
      ),
    ],
    textTheme: textos.copyWith(
      displaySmall: textos.displaySmall?.copyWith(
        fontWeight: folha ? .w700 : .w600,
        letterSpacing: folha ? -0.5 : -1,
      ),
      headlineSmall: textos.headlineSmall?.copyWith(fontWeight: .w700),
      titleLarge: textos.titleLarge?.copyWith(fontWeight: .w700),
      titleMedium: textos.titleMedium?.copyWith(fontWeight: .w600),
      labelLarge: textos.labelLarge?.copyWith(
        fontWeight: .w600,
        letterSpacing: folha ? 0.1 : 0.6,
      ),
    ),
    appBarTheme: AppBarTheme(
      backgroundColor: p.fundo,
      foregroundColor: p.texto,
      elevation: 0,
      scrolledUnderElevation: 0,
      centerTitle: false,
    ),
    cardTheme: CardThemeData(
      color: folha ? p.cartao : p.fundo,
      elevation: 0,
      margin: .zero,
      shape: RoundedRectangleBorder(
        borderRadius: .circular(raio),
        side: folha ? .none : BorderSide(color: p.contornoSuave),
      ),
    ),
    filledButtonTheme: FilledButtonThemeData(
      style: FilledButton.styleFrom(
        minimumSize: const Size(64, 52),
        shape: forma,
      ),
    ),
    outlinedButtonTheme: OutlinedButtonThemeData(
      style: OutlinedButton.styleFrom(
        minimumSize: const Size(64, 52),
        shape: forma,
        side: BorderSide(color: p.contorno),
      ),
    ),
    textButtonTheme: TextButtonThemeData(
      style: TextButton.styleFrom(
        minimumSize: const Size(48, 48),
        shape: forma,
      ),
    ),
    floatingActionButtonTheme: FloatingActionButtonThemeData(
      backgroundColor: folha ? p.primaria : p.destaque,
      foregroundColor: folha ? p.sobrePrimaria : p.sobreDestaque,
      elevation: 2,
      shape: folha ? const StadiumBorder() : forma,
    ),
    chipTheme: ChipThemeData(
      shape: folha ? const StadiumBorder() : forma,
      side: BorderSide(color: p.contornoSuave),
      backgroundColor: p.fundo,
      selectedColor: p.recipiente,
      labelStyle: TextStyle(color: p.texto),
      secondaryLabelStyle: TextStyle(color: p.sobreRecipiente),
      checkmarkColor: p.sobreRecipiente,
    ),
    inputDecorationTheme: InputDecorationThemeData(
      filled: folha,
      fillColor: p.cartao,
      border: folha
          ? OutlineInputBorder(borderRadius: .circular(raio), borderSide: .none)
          : OutlineInputBorder(
              borderRadius: .circular(raio),
              borderSide: BorderSide(color: p.contorno),
            ),
      enabledBorder: folha
          ? OutlineInputBorder(borderRadius: .circular(raio), borderSide: .none)
          : OutlineInputBorder(
              borderRadius: .circular(raio),
              borderSide: BorderSide(color: p.contorno),
            ),
    ),
    navigationBarTheme: NavigationBarThemeData(
      backgroundColor: p.cartao,
      indicatorColor: p.recipiente,
      elevation: 0,
      height: 68,
    ),
    navigationRailTheme: NavigationRailThemeData(
      backgroundColor: p.cartao,
      indicatorColor: p.recipiente,
    ),
    bottomSheetTheme: BottomSheetThemeData(
      backgroundColor: p.fundo,
      shape: RoundedRectangleBorder(
        borderRadius: .vertical(top: .circular(raio + 8)),
      ),
    ),
    dialogTheme: DialogThemeData(backgroundColor: p.fundo, shape: forma),
    dividerTheme: DividerThemeData(color: p.contornoSuave, space: 1),
    snackBarTheme: SnackBarThemeData(
      behavior: .floating,
      shape: RoundedRectangleBorder(borderRadius: .circular(raio.clamp(0, 14))),
    ),
    listTileTheme: const ListTileThemeData(minVerticalPadding: 10),
  );
}

/// As cores que quem usa escolhe para conta e categoria: o simbolo gravado e a cor em cada brilho.
const Map<String, (Color, Color)> _cores = {
  'verde': (Color(0xFF2E7D4F), Color(0xFF86D4A2)),
  'azul': (Color(0xFF2F5FB3), Color(0xFF9DBDF5)),
  'laranja': (Color(0xFFB85C14), Color(0xFFF2B27D)),
  'vermelho': (Color(0xFFB23A32), Color(0xFFF5A39C)),
  'rosa': (Color(0xFFAD3F78), Color(0xFFF2A3CB)),
  'roxo': (Color(0xFF6B48B0), Color(0xFFC4AEF2)),
  'amarelo': (Color(0xFF8A6A00), Color(0xFFE6C75A)),
  'ciano': (Color(0xFF0F7285), Color(0xFF7FD3E3)),
  'cinza': (Color(0xFF5C6370), Color(0xFFB7BDC9)),
};

/// Os simbolos de cor, na ordem em que aparecem para escolher.
List<String> get simbolosDeCor => _cores.keys.toList();

/// A cor do simbolo no brilho do tema; simbolo desconhecido (de uma versao mais nova) cai no cinza.
Color corDoSimbolo(String? simbolo, Brightness brilho) {
  final par = _cores[simbolo] ?? _cores['cinza']!;
  return brilho == Brightness.light ? par.$1 : par.$2;
}

const Map<String, IconData> _icones = {
  'ponto': Icons.circle_outlined,
  'carteira': Icons.account_balance_wallet_outlined,
  'banco': Icons.account_balance_outlined,
  'cartao': Icons.credit_card_outlined,
  'cofre': Icons.savings_outlined,
  'grafico': Icons.show_chart,
  'cesta': Icons.shopping_basket_outlined,
  'casa': Icons.home_outlined,
  'carro': Icons.directions_car_outlined,
  'talher': Icons.restaurant_outlined,
  'saude': Icons.favorite_outline,
  'livro': Icons.menu_book_outlined,
  'lazer': Icons.celebration_outlined,
  'sacola': Icons.shopping_bag_outlined,
  'repetir': Icons.autorenew,
  'trabalho': Icons.work_outline,
  'moeda': Icons.paid_outlined,
  'presente': Icons.card_giftcard_outlined,
  'viagem': Icons.flight_outlined,
  'bicho': Icons.pets_outlined,
  'crianca': Icons.child_care_outlined,
  'ferramenta': Icons.build_outlined,
  'telefone': Icons.smartphone_outlined,
  'roupa': Icons.checkroom_outlined,
};

/// Os simbolos de icone, na ordem em que aparecem para escolher.
List<String> get simbolosDeIcone => _icones.keys.toList();

/// O icone do simbolo; simbolo desconhecido cai no ponto.
IconData iconeDoSimbolo(String? simbolo) =>
    _icones[simbolo] ?? Icons.circle_outlined;
