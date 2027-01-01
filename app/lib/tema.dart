// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

import 'package:material_ui/material_ui.dart';

/// As cores do aplicativo num brilho: verde de folha sobre papel. Fonte unica: o tema e o teste de contraste saem daqui.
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

/// As cores no brilho pedido.
Paleta paletaDe(Brightness brilho) => switch (brilho) {
  Brightness.light => _folhaClara,
  Brightness.dark => _folhaEscura,
};

/// O que o tema do Material nao tem: as cores de entrada e de saida e o raio dos cantos.
@immutable
class Aparencia extends ThemeExtension<Aparencia> {
  const Aparencia({
    required this.entrada,
    required this.saida,
    required this.raio,
  });

  final Color entrada;
  final Color saida;

  /// O raio dos cantos de cartao e de botao.
  final double raio;

  static Aparencia de(BuildContext context) =>
      Theme.of(context).extension<Aparencia>()!;

  @override
  Aparencia copyWith({Color? entrada, Color? saida, double? raio}) => Aparencia(
    entrada: entrada ?? this.entrada,
    saida: saida ?? this.saida,
    raio: raio ?? this.raio,
  );

  @override
  Aparencia lerp(Aparencia? outra, double t) => outra == null
      ? this
      : Aparencia(
          entrada: Color.lerp(entrada, outra.entrada, t)!,
          saida: Color.lerp(saida, outra.saida, t)!,
          raio: raio + (outra.raio - raio) * t,
        );
}

/// Os numeros de dinheiro ocupam todos a mesma largura: a coluna de valores nao danca.
const List<FontFeature> algarismosDeTabela = [FontFeature.tabularFigures()];

/// O tema do aplicativo no brilho pedido: cantos largos, superficies cheias. A fonte e' a do sistema.
ThemeData temaDe(Brightness brilho) {
  final p = paletaDe(brilho);
  const raio = 20.0;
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
  // o dialogo e a folha tem a cor do fundo: no escuro, com a tela de tras apagada, so' o contorno mostra onde acabam
  final borda = BorderSide(
    color: brilho == .dark ? p.contorno : p.contornoSuave,
  );
  final base = ThemeData(colorScheme: cores, brightness: brilho);
  final textos = base.textTheme;
  return base.copyWith(
    scaffoldBackgroundColor: p.fundo,
    extensions: [Aparencia(entrada: p.entrada, saida: p.saida, raio: raio)],
    textTheme: textos.copyWith(
      displaySmall: textos.displaySmall?.copyWith(
        fontWeight: .w700,
        letterSpacing: -0.5,
      ),
      headlineSmall: textos.headlineSmall?.copyWith(fontWeight: .w700),
      titleLarge: textos.titleLarge?.copyWith(fontWeight: .w700),
      titleMedium: textos.titleMedium?.copyWith(fontWeight: .w600),
      labelLarge: textos.labelLarge?.copyWith(
        fontWeight: .w600,
        letterSpacing: 0.1,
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
      color: p.cartao,
      elevation: 0,
      margin: .zero,
      shape: RoundedRectangleBorder(borderRadius: .circular(raio)),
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
      backgroundColor: p.primaria,
      foregroundColor: p.sobrePrimaria,
      elevation: 2,
      shape: const StadiumBorder(),
    ),
    chipTheme: ChipThemeData(
      shape: const StadiumBorder(),
      side: BorderSide(color: p.contornoSuave),
      backgroundColor: p.fundo,
      selectedColor: p.recipiente,
      labelStyle: TextStyle(color: p.texto),
      secondaryLabelStyle: TextStyle(color: p.sobreRecipiente),
      checkmarkColor: p.sobreRecipiente,
    ),
    inputDecorationTheme: InputDecorationThemeData(
      filled: true,
      fillColor: p.cartao,
      border: OutlineInputBorder(
        borderRadius: .circular(raio),
        borderSide: .none,
      ),
      enabledBorder: OutlineInputBorder(
        borderRadius: .circular(raio),
        borderSide: .none,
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
        side: borda,
      ),
    ),
    dialogTheme: DialogThemeData(
      backgroundColor: p.fundo,
      shape: forma.copyWith(side: borda),
    ),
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
