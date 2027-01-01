// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

import 'package:material_ui/material_ui.dart';

import '../limites.dart';
import '../nucleo.dart';
import '../pecas.dart';
import '../sessao.dart';
import '../textos.dart';
import '../uma_vez.dart';
import 'desfazer.dart';
import 'escolhas.dart';

/// As categorias do espaco, despesas e receitas, cada uma com as partes dela.
Future<void> abrirCategorias(BuildContext context, Sessao sessao) =>
    Navigator.of(context).push<void>(
      MaterialPageRoute(
        builder: (_) => Scaffold(
          appBar: AppBar(),
          // a rota nao e' reconstruida pela casca: escuta a sessao para ver a categoria nova
          body: SafeArea(
            child: ListenableBuilder(
              listenable: sessao,
              builder: (_, _) => TelaCategorias(sessao: sessao),
            ),
          ),
        ),
      ),
    );

class TelaCategorias extends StatefulWidget {
  const TelaCategorias({super.key, required this.sessao});

  final Sessao sessao;

  @override
  State<TelaCategorias> createState() => _EstadoDasCategorias();
}

class _EstadoDasCategorias extends State<TelaCategorias> {
  NaturezaDaCategoria _natureza = .despesa;

  Future<void> _abrir([Categoria? categoria]) {
    return Navigator.of(context).push<void>(
      MaterialPageRoute(
        builder: (_) => TelaCategoria(
          sessao: widget.sessao,
          categoria: categoria,
          natureza: _natureza,
        ),
      ),
    );
  }

  @override
  Widget build(BuildContext context) {
    final tema = Theme.of(context);
    final todas = widget.sessao.categorias;
    final naoArquivadas = todas.where((c) => !c.dados.arquivada).toList();
    final emUso = categoriasEmOrdem(naoArquivadas, _natureza);
    final arquivadas = todas
        .where((c) => c.dados.arquivada && c.dados.natureza == _natureza)
        .toList();
    Widget linha(Categoria categoria) => ListTile(
      key: Key('categoria_${categoria.dados.nome}'),
      contentPadding: .only(
        left: eParte(categoria, naoArquivadas) ? 52 : 20,
        right: 20,
      ),
      dense: eParte(categoria, naoArquivadas),
      leading: Marca(
        cor: categoria.dados.cor,
        icone: categoria.dados.icone,
        tamanho: eParte(categoria, naoArquivadas) ? 30 : 40,
      ),
      title: Text(categoria.dados.nome),
      onTap: () => _abrir(categoria),
    );
    return Coluna(
      largura: 720,
      child: ListView(
        padding: const .only(top: 8, bottom: 96),
        children: [
          Padding(
            padding: const .fromLTRB(20, 8, 20, 12),
            child: Row(
              children: [
                Expanded(
                  child: Text(
                    'Categorias',
                    style: tema.textTheme.headlineSmall,
                  ),
                ),
                FilledButton.tonalIcon(
                  key: const Key('nova_categoria'),
                  onPressed: _abrir,
                  icon: const Icon(Icons.add),
                  label: const Text('Nova'),
                ),
              ],
            ),
          ),
          Padding(
            padding: const .symmetric(horizontal: 20),
            child: SegmentedButton<NaturezaDaCategoria>(
              showSelectedIcon: false,
              segments: const [
                ButtonSegment(value: .despesa, label: Text('Despesas')),
                ButtonSegment(value: .receita, label: Text('Receitas')),
              ],
              selected: {_natureza},
              onSelectionChanged: (e) => setState(() => _natureza = e.first),
            ),
          ),
          const SizedBox(height: 8),
          for (final categoria in emUso) linha(categoria),
          if (arquivadas.isNotEmpty) ...[
            Padding(
              padding: const .fromLTRB(20, 24, 20, 4),
              child: Text(
                'Arquivadas',
                style: tema.textTheme.labelLarge?.copyWith(
                  color: tema.colorScheme.onSurfaceVariant,
                ),
              ),
            ),
            for (final categoria in arquivadas) linha(categoria),
          ],
        ],
      ),
    );
  }
}

/// Criar ou alterar uma categoria.
class TelaCategoria extends StatefulWidget {
  const TelaCategoria({
    super.key,
    required this.sessao,
    required this.natureza,
    this.categoria,
  });

  final Sessao sessao;

  /// A natureza de uma categoria nova; a de uma categoria que ja' existe nao muda.
  final NaturezaDaCategoria natureza;
  final Categoria? categoria;

  @override
  State<TelaCategoria> createState() => _EstadoDaCategoria();
}

class _EstadoDaCategoria extends State<TelaCategoria>
    with UmaDeCadaVez, NaoPerdeODigitado {
  late final _nome = TextEditingController(text: widget.categoria?.dados.nome);
  // a mae que nao existe mais (excluida) conta como nenhuma: e' assim que a lista ja' mostra esta categoria
  late String? _pai =
      widget.sessao.categorias.any((c) => c.id == widget.categoria?.dados.pai)
      ? widget.categoria?.dados.pai
      : null;
  late bool _arquivada = widget.categoria?.dados.arquivada ?? false;
  late String? _cor = widget.categoria?.dados.cor ?? 'verde';
  late String? _icone = widget.categoria?.dados.icone ?? 'ponto';
  String? _erro;

  NaturezaDaCategoria get _natureza =>
      widget.categoria?.dados.natureza ?? widget.natureza;

  @override
  void dispose() {
    _nome.dispose();
    super.dispose();
  }

  Future<void> _fazer(Future<void> Function() acao) => umaVez(() async {
    setState(() => _erro = null);
    await acao();
    await widget.sessao.depoisDeGravar();
    sair();
  }, aoFalhar: (erro) => setState(() => _erro = textoDaFalha(erro)));

  Future<void> _salvar() => _fazer(
    () => widget.sessao.nucleo.salvarCategoria(
      widget.sessao.espaco,
      widget.categoria,
      DadosDaCategoria(
        nome: _nome.text,
        natureza: _natureza,
        pai: _pai,
        arquivada: _arquivada,
        cor: _cor,
        icone: _icone,
      ),
    ),
  );

  Future<void> _excluir() {
    final avisos = ScaffoldMessenger.of(context);
    final categoria = widget.categoria!;
    return _fazer(() async {
      await widget.sessao.nucleo.excluir(.categoria, categoria.id);
      avisarExcluido(
        avisos,
        widget.sessao,
        'Categoria "${categoria.dados.nome}" excluída.',
        .categoria,
        categoria.id,
      );
    });
  }

  @override
  Object? get digitado => (_nome.text, _pai, _arquivada, _cor, _icone);

  @override
  Widget build(BuildContext context) => guardado(_tela(context));

  Widget _tela(BuildContext context) {
    final tema = Theme.of(context);
    final nova = widget.categoria == null;
    final id = widget.categoria?.id;
    final todas = widget.sessao.categoriasEmUso;
    // uma categoria com partes nao pode virar parte de outra: so' ha' dois niveis
    final temPartes = id != null && todas.any((c) => c.dados.pai == id);
    // a mae marcada que saiu das escolhas (arquivada); procurada sem supor que ainda esteja na sessao
    final maeArquivada = _pai == null || todas.any((m) => m.id == _pai)
        ? null
        : widget.sessao.categorias.where((c) => c.id == _pai).firstOrNull;
    final maes = todas
        .where(
          (c) =>
              c.dados.pai == null &&
              c.dados.natureza == _natureza &&
              c.id != id,
        )
        .toList();
    return Scaffold(
      appBar: AppBar(
        title: Text(
          nova
              ? 'Nova categoria de ${nomeDaNatureza(_natureza).toLowerCase()}'
              : 'Alterar categoria',
        ),
        actions: [
          if (!nova)
            IconButton(
              key: const Key('excluir'),
              tooltip: 'Excluir',
              icon: const Icon(Icons.delete_outline),
              onPressed: ocupado ? null : _excluir,
            ),
        ],
      ),
      body: SafeArea(
        child: Coluna(
          child: ListView(
            padding: const .fromLTRB(20, 8, 20, 24),
            children: [
              TextField(
                key: const Key('nome'),
                controller: _nome,
                autofocus: nova,
                textCapitalization: .sentences,
                maxLength: nomeMaximo,
                decoration: const InputDecoration(
                  labelText: 'Nome',
                  counterText: '',
                ),
              ),
              if (!temPartes && (maes.isNotEmpty || maeArquivada != null)) ...[
                const SizedBox(height: 16),
                Text('Faz parte de', style: tema.textTheme.titleSmall),
                const SizedBox(height: 8),
                Wrap(
                  spacing: 8,
                  children: [
                    ChoiceChip(
                      showCheckmark: false,
                      label: const Text('Nenhuma'),
                      selected: _pai == null,
                      onSelected: (_) => setState(() => _pai = null),
                    ),
                    // a mae arquivada continua marcada ate' quem usa escolher outra
                    if (maeArquivada != null)
                      ChoiceChip(
                        showCheckmark: false,
                        label: Text('${maeArquivada.dados.nome} (arquivada)'),
                        selected: true,
                        onSelected: (_) {},
                      ),
                    for (final mae in maes)
                      ChoiceChip(
                        key: Key('mae_${mae.dados.nome}'),
                        showCheckmark: false,
                        label: Text(mae.dados.nome),
                        selected: _pai == mae.id,
                        onSelected: (_) => setState(() => _pai = mae.id),
                      ),
                  ],
                ),
              ],
              const SizedBox(height: 16),
              EscolherAparencia(
                cor: _cor,
                icone: _icone,
                aoMudarCor: (cor) => setState(() => _cor = cor),
                aoMudarIcone: (icone) => setState(() => _icone = icone),
              ),
              if (!nova)
                SwitchListTile(
                  contentPadding: .zero,
                  title: const Text('Arquivada'),
                  subtitle: const Text(
                    'Sai das listas de escolha. Os lançamentos continuam.',
                  ),
                  value: _arquivada,
                  onChanged: (v) => setState(() => _arquivada = v),
                ),
            ],
          ),
        ),
      ),
      // fora da lista: o botao fica a' vista por mais comprido que o formulario seja
      bottomNavigationBar: SafeArea(
        child: Coluna(
          justa: true,
          child: Padding(
            padding: const .fromLTRB(20, 8, 20, 12),
            child: Column(
              mainAxisSize: .min,
              crossAxisAlignment: .stretch,
              children: [
                if (_erro != null)
                  Padding(
                    padding: const .only(bottom: 8),
                    child: Text(
                      _erro!,
                      key: const Key('erro'),
                      style: TextStyle(color: tema.colorScheme.error),
                    ),
                  ),
                FilledButton(
                  key: const Key('salvar'),
                  onPressed: ocupado ? null : _salvar,
                  child: const Text('Salvar'),
                ),
              ],
            ),
          ),
        ),
      ),
    );
  }
}
