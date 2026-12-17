// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

import 'package:material_ui/material_ui.dart';

import '../nucleo.dart';
import '../pecas.dart';
import '../sessao.dart';
import '../tema.dart';
import '../textos.dart';

/// As categorias em uso de uma natureza, cada mae seguida das partes dela. A parte cuja mae nao esta' na lista
/// (a mae foi arquivada) aparece como mae: arquivar a mae nao some com as partes, que continuam em uso.
List<Categoria> categoriasEmOrdem(
  List<Categoria> categorias,
  NaturezaDaCategoria? natureza,
) {
  final daNatureza = categorias
      .where((c) => natureza == null || c.dados.natureza == natureza)
      .toList();
  return [
    for (final mae in daNatureza.where((c) => !eParte(c, daNatureza))) ...[
      mae,
      ...daNatureza.where((c) => c.dados.pai == mae.id),
    ],
  ];
}

/// Se a categoria aparece como parte de uma mae que esta' na lista (e vai recuada, abaixo dela).
bool eParte(Categoria categoria, List<Categoria> lista) {
  final pai = categoria.dados.pai;
  return pai != null && lista.any((c) => c.id == pai);
}

Future<T?> _abrirFolha<T>(
  BuildContext context,
  String titulo,
  List<Widget> Function(BuildContext) linhas,
) {
  return showModalBottomSheet<T>(
    context: context,
    showDragHandle: true,
    isScrollControlled: true,
    constraints: const BoxConstraints(maxWidth: 560),
    builder: (context) => DraggableScrollableSheet(
      expand: false,
      initialChildSize: 0.6,
      maxChildSize: 0.9,
      builder: (context, rolagem) => ListView(
        controller: rolagem,
        children: [
          Padding(
            padding: const .fromLTRB(24, 0, 24, 8),
            child: Text(titulo, style: Theme.of(context).textTheme.titleLarge),
          ),
          ...linhas(context),
          const SizedBox(height: 16),
        ],
      ),
    ),
  );
}

/// Abre a lista de contas em uso e devolve a escolhida. [menos] tira uma conta da lista (a origem, quando se
/// escolhe o destino).
Future<String?> escolherConta(
  BuildContext context,
  Sessao sessao, {
  String titulo = 'Conta',
  String? menos,
}) {
  return _abrirFolha<String>(
    context,
    titulo,
    (context) => [
      for (final conta in sessao.contasEmUso)
        if (conta.id != menos)
          ListTile(
            key: Key('escolha_${conta.dados.nome}'),
            leading: Marca(cor: conta.dados.cor, icone: conta.dados.icone),
            title: Text(conta.dados.nome),
            subtitle: Text(nomeDoTipoDeConta(conta.dados.tipo)),
            onTap: () => Navigator.pop(context, conta.id),
          ),
    ],
  );
}

/// Abre a lista de categorias em uso (so' as da [natureza], se dada) e devolve a escolhida.
Future<String?> escolherCategoria(
  BuildContext context,
  Sessao sessao, {
  NaturezaDaCategoria? natureza,
}) {
  return _abrirFolha<String>(
    context,
    'Categoria',
    (context) => [
      for (final categoria in categoriasEmOrdem(
        sessao.categoriasEmUso,
        natureza,
      ))
        ListTile(
          key: Key('escolha_${categoria.dados.nome}'),
          contentPadding: .only(
            left: eParte(categoria, sessao.categoriasEmUso) ? 56 : 24,
            right: 24,
          ),
          leading: Marca(
            cor: categoria.dados.cor,
            icone: categoria.dados.icone,
            tamanho: eParte(categoria, sessao.categoriasEmUso) ? 32 : 40,
          ),
          title: Text(categoria.dados.nome),
          onTap: () => Navigator.pop(context, categoria.id),
        ),
    ],
  );
}

/// Abre uma lista de opcoes de texto e devolve a posicao da escolhida.
Future<int?> escolherOpcao(
  BuildContext context,
  String titulo,
  List<String> opcoes,
) {
  return _abrirFolha<int>(
    context,
    titulo,
    (context) => [
      for (final (i, opcao) in opcoes.indexed)
        ListTile(
          contentPadding: const .symmetric(horizontal: 24),
          title: Text(opcao),
          onTap: () => Navigator.pop(context, i),
        ),
    ],
  );
}

/// A escolha da cor e do icone de uma conta ou de uma categoria.
class EscolherAparencia extends StatelessWidget {
  const EscolherAparencia({
    super.key,
    required this.cor,
    required this.icone,
    required this.aoMudarCor,
    required this.aoMudarIcone,
  });

  final String? cor;
  final String? icone;
  final ValueChanged<String> aoMudarCor;
  final ValueChanged<String> aoMudarIcone;

  @override
  Widget build(BuildContext context) {
    final tema = Theme.of(context);
    final tinta = corDoSimbolo(cor, tema.brightness);
    return Column(
      crossAxisAlignment: .start,
      children: [
        Text('Cor', style: tema.textTheme.titleSmall),
        const SizedBox(height: 8),
        Wrap(
          spacing: 8,
          runSpacing: 8,
          children: [
            for (final simbolo in simbolosDeCor)
              Semantics(
                label: simbolo,
                selected: simbolo == cor,
                button: true,
                child: InkWell(
                  key: Key('cor_$simbolo'),
                  customBorder: const CircleBorder(),
                  onTap: () => aoMudarCor(simbolo),
                  child: Container(
                    width: 44,
                    height: 44,
                    decoration: BoxDecoration(
                      shape: .circle,
                      color: corDoSimbolo(simbolo, tema.brightness),
                      border: Border.all(
                        color: simbolo == cor
                            ? tema.colorScheme.onSurface
                            : Colors.transparent,
                        width: 3,
                      ),
                    ),
                    child: simbolo == cor
                        ? Icon(Icons.check, color: tema.colorScheme.surface)
                        : null,
                  ),
                ),
              ),
          ],
        ),
        const SizedBox(height: 20),
        Text('Ícone', style: tema.textTheme.titleSmall),
        const SizedBox(height: 8),
        Wrap(
          spacing: 8,
          runSpacing: 8,
          children: [
            for (final simbolo in simbolosDeIcone)
              Semantics(
                label: simbolo,
                selected: simbolo == icone,
                button: true,
                child: InkWell(
                  key: Key('icone_$simbolo'),
                  customBorder: const CircleBorder(),
                  onTap: () => aoMudarIcone(simbolo),
                  child: Container(
                    width: 44,
                    height: 44,
                    decoration: BoxDecoration(
                      shape: .circle,
                      color: simbolo == icone
                          ? tinta.withValues(alpha: 0.2)
                          : Colors.transparent,
                      border: Border.all(
                        color: simbolo == icone
                            ? tinta
                            : tema.colorScheme.outlineVariant,
                        width: simbolo == icone ? 2 : 1,
                      ),
                    ),
                    child: Icon(
                      iconeDoSimbolo(simbolo),
                      size: 22,
                      color: simbolo == icone
                          ? tinta
                          : tema.colorScheme.onSurfaceVariant,
                    ),
                  ),
                ),
              ),
          ],
        ),
      ],
    );
  }
}
