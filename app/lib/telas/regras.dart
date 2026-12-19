// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

import 'package:material_ui/material_ui.dart';

import '../nucleo.dart';
import '../pecas.dart';
import '../sessao.dart';
import '../textos.dart';
import '../uma_vez.dart';
import 'escolhas.dart';

/// As regras de categoria: a linha importada cuja descricao tem o texto ja' vem com a categoria. A regra de texto
/// mais longo vence.
class TelaRegras extends StatefulWidget {
  const TelaRegras({super.key, required this.sessao});

  final Sessao sessao;

  @override
  State<TelaRegras> createState() => _EstadoDasRegras();
}

class _EstadoDasRegras extends State<TelaRegras> {
  List<Regra>? _regras;
  Object? _erro;
  int _pedido = 0;
  int _versao = -1;

  Sessao get _sessao => widget.sessao;

  @override
  void initState() {
    super.initState();
    _sessao.addListener(_aoMudarASessao);
    _aoMudarASessao();
  }

  @override
  void dispose() {
    _sessao.removeListener(_aoMudarASessao);
    super.dispose();
  }

  void _aoMudarASessao() {
    if (_sessao.fase != .aberta || _sessao.versao == _versao) return;
    _versao = _sessao.versao;
    _ler();
  }

  Future<void> _ler() async {
    final pedido = ++_pedido;
    try {
      final regras = await _sessao.nucleo.regras(_sessao.espaco);
      if (!mounted || pedido != _pedido) return;
      setState(() {
        _regras = [...regras]..sort((a, b) => a.contem.compareTo(b.contem));
        _erro = null;
      });
    } on Object catch (erro) {
      if (!mounted || pedido != _pedido) return;
      setState(() => _erro = erro);
    }
  }

  Future<void> _abrir([Regra? regra]) => Navigator.of(context).push<void>(
    MaterialPageRoute(
      builder: (_) => TelaRegra(sessao: _sessao, regra: regra),
    ),
  );

  @override
  Widget build(BuildContext context) {
    final tema = Theme.of(context);
    final regras = _regras;
    return Scaffold(
      appBar: AppBar(
        title: const Text('Regras de categoria'),
        actions: [
          IconButton(
            key: const Key('nova_regra'),
            tooltip: 'Nova regra',
            icon: const Icon(Icons.add),
            onPressed: _abrir,
          ),
        ],
      ),
      body: SafeArea(
        child: Coluna(
          largura: 720,
          child: ListView(
            key: const Key('tela_regras'),
            padding: const .only(top: 8, bottom: 24),
            children: [
              Padding(
                padding: const .fromLTRB(20, 0, 20, 8),
                child: Text(
                  'Ao importar um extrato, a linha cuja descrição tiver o texto já vem com a categoria. '
                  'Você ainda confere antes de lançar.',
                  style: tema.textTheme.bodyMedium?.copyWith(
                    color: tema.colorScheme.onSurfaceVariant,
                  ),
                ),
              ),
              if (_erro != null)
                Padding(
                  padding: const .all(20),
                  child: Text(textoDaFalha(_erro!)),
                )
              else if (regras == null)
                const Padding(
                  padding: .all(32),
                  child: Center(child: CircularProgressIndicator()),
                )
              else if (regras.isEmpty)
                Padding(
                  padding: const .all(32),
                  child: Text(
                    'Nenhuma regra ainda. Elas nascem quando você troca a categoria de uma linha importada, '
                    'ou aqui, em Nova regra.',
                    key: const Key('sem_regras'),
                    textAlign: .center,
                  ),
                )
              else
                for (final regra in regras)
                  ListTile(
                    key: Key('regra_${regra.contem}'),
                    leading: Marca(
                      cor: _sessao.categoria(regra.categoria)?.dados.cor,
                      icone: _sessao.categoria(regra.categoria)?.dados.icone,
                    ),
                    title: Text('Tem "${regra.contem}"'),
                    subtitle: Text(
                      _sessao.categoria(regra.categoria)?.dados.nome ??
                          'Categoria excluída',
                    ),
                    onTap: () => _abrir(regra),
                  ),
            ],
          ),
        ),
      ),
    );
  }
}

/// Criar ou alterar uma regra.
class TelaRegra extends StatefulWidget {
  const TelaRegra({super.key, required this.sessao, this.regra});

  final Sessao sessao;
  final Regra? regra;

  @override
  State<TelaRegra> createState() => _EstadoDaRegra();
}

class _EstadoDaRegra extends State<TelaRegra> with UmaDeCadaVez {
  late final _texto = TextEditingController(text: widget.regra?.contem);
  late String? _categoria = widget.regra?.categoria;
  String? _erro;

  Sessao get _sessao => widget.sessao;

  @override
  void dispose() {
    _texto.dispose();
    super.dispose();
  }

  Future<void> _fazer(Future<void> Function() acao) => umaVez(() async {
    setState(() => _erro = null);
    await acao();
    await _sessao.depoisDeGravar();
    sair();
  }, aoFalhar: (erro) => setState(() => _erro = textoDaFalha(erro)));

  Future<void> _salvar() {
    final categoria = _categoria;
    if (categoria == null) {
      setState(() => _erro = 'Escolha a categoria.');
      return Future.value();
    }
    return _fazer(
      () => _sessao.nucleo.salvarRegra(
        _sessao.espaco,
        widget.regra?.id,
        _texto.text,
        categoria,
      ),
    );
  }

  Future<void> _excluir() {
    final avisos = ScaffoldMessenger.of(context);
    final regra = widget.regra!;
    return _fazer(() async {
      await _sessao.nucleo.excluir(TipoDeRegistro.regra, regra.id);
      avisos.showSnackBar(
        SnackBar(
          content: Text('Regra "${regra.contem}" excluída.'),
          action: SnackBarAction(
            key: const Key('desfazer'),
            label: 'Desfazer',
            onPressed: () async {
              try {
                // uma vez: o Desfazer do aviso e' de um toque
                await _sessao.nucleo.restaurar(TipoDeRegistro.regra, regra.id);
                await _sessao.depoisDeGravar();
              } on Object catch (erro, pilha) {
                relatarSeNaoFalha(erro, pilha);
                avisos.showSnackBar(
                  SnackBar(content: Text(textoDaFalha(erro))),
                );
              }
            },
          ),
        ),
      );
    });
  }

  @override
  Widget build(BuildContext context) {
    final tema = Theme.of(context);
    final nova = widget.regra == null;
    final categoria = _sessao.categoria(_categoria);
    return Scaffold(
      appBar: AppBar(
        title: Text(nova ? 'Nova regra' : 'Alterar regra'),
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
                key: const Key('texto_da_regra'),
                controller: _texto,
                autofocus: nova,
                maxLength: 60,
                decoration: const InputDecoration(
                  labelText: 'Quando a descrição tiver',
                  helperText: 'Maiúsculas e acentos não importam.',
                  counterText: '',
                ),
              ),
              const SizedBox(height: 8),
              ListTile(
                key: const Key('categoria_da_regra'),
                contentPadding: .zero,
                leading: Marca(
                  cor: categoria?.dados.cor,
                  icone: categoria?.dados.icone ?? 'ponto',
                ),
                title: Text(categoria?.dados.nome ?? 'Escolher a categoria'),
                subtitle: const Text('Usar a categoria'),
                onTap: () async {
                  final id = await escolherCategoria(context, _sessao);
                  if (id != null && mounted) setState(() => _categoria = id);
                },
              ),
            ],
          ),
        ),
      ),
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
