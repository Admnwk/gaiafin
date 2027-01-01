// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

import 'package:material_ui/material_ui.dart';

import '../formatos.dart';
import '../limites.dart';
import '../nucleo.dart';
import '../pecas.dart';
import '../sessao.dart';
import '../tema.dart';
import '../textos.dart';
import '../uma_vez.dart';
import 'desfazer.dart';
import 'escolhas.dart';

/// Quantos meses adiante o prazo de uma meta pode ir.
const int mesesDePrazo = 120;

/// A cor do aviso de uma categoria contra o teto; sem aviso, nenhuma.
Color? corDaSituacao(SituacaoDaCategoria situacao, ThemeData tema) =>
    switch (situacao) {
      SituacaoDaCategoria.estourou => tema.colorScheme.error,
      SituacaoDaCategoria.perto => corDoSimbolo('laranja', tema.brightness),
      SituacaoDaCategoria.folga || SituacaoDaCategoria.semTeto => null,
    };

/// `92%` do gasto contra o teto.
String porcentoDoTeto(int gasto, int teto) =>
    '${teto <= 0 ? 100 : (gasto * 100) ~/ teto}%';

/// O nome de uma categoria do plano; vazio e' o que nao tem categoria.
String nomeNoPlano(Sessao sessao, String? categoria) => categoria == null
    ? 'Sem categoria'
    : sessao.categoria(categoria)?.dados.nome ?? 'Categoria excluída';

/// O nome de uma meta do plano.
String nomeDaMeta(Sessao sessao, String meta) =>
    sessao.metas.where((m) => m.id == meta).firstOrNull?.dados.nome ?? 'Meta';

String textoDaSituacaoDaMeta(SituacaoDaMeta situacao) => switch (situacao) {
  SituacaoDaMeta.concluida => 'Concluída',
  SituacaoDaMeta.adiantada => 'Adiantada',
  SituacaoDaMeta.emDia => 'Em dia',
  SituacaoDaMeta.atrasada => 'Atrasada',
};

/// O cartao "Posso gastar hoje": quanto da' para gastar por dia ate' o fim do mes. O toque abre a conta, parcela
/// por parcela. Sem teto e sem renda prevista, ensina a por um teto.
class PossoGastarHoje extends StatelessWidget {
  const PossoGastarHoje({super.key, required this.sessao});

  final Sessao sessao;

  @override
  Widget build(BuildContext context) {
    final tema = Theme.of(context);
    final plano = sessao.plano;
    final oculto = sessao.preferencias.ocultarValores;
    final suave = tema.textTheme.bodySmall?.copyWith(
      color: tema.colorScheme.onSurfaceVariant,
    );
    final List<Widget> corpo;
    if (plano == null && sessao.falhaNoPlano != null) {
      corpo = [
        Text('Posso gastar hoje', style: suave),
        const SizedBox(height: 4),
        Text(
          'Não foi possível ler o plano do mês.',
          key: const Key('plano_falhou'),
          style: tema.textTheme.bodyMedium?.copyWith(
            color: tema.colorScheme.error,
          ),
        ),
        const SizedBox(height: 8),
        Align(
          alignment: .centerLeft,
          child: TextButton(
            key: const Key('plano_de_novo'),
            onPressed: sessao.depoisDeGravar,
            child: const Text('Tentar de novo'),
          ),
        ),
      ];
    } else if (plano == null) {
      corpo = [
        Text('Posso gastar hoje', style: suave),
        Valor(null, estilo: tema.textTheme.headlineMedium),
      ];
    } else if (plano.sobra == null) {
      corpo = [
        Text('Posso gastar hoje', style: suave),
        const SizedBox(height: 4),
        Text(
          'Ponha um teto no mês, ou uma conta fixa de entrada, para saber quanto dá para gastar por dia.',
          key: const Key('posso_sem_base'),
          style: tema.textTheme.bodyMedium,
        ),
        const SizedBox(height: 8),
        Align(
          alignment: .centerLeft,
          child: FilledButton.tonal(
            key: const Key('por_teto'),
            onPressed: () => editarTeto(context, sessao, null),
            child: const Text('Pôr um teto'),
          ),
        ),
      ];
    } else {
      final sobra = plano.sobra!;
      final porDia = plano.porDia;
      corpo = [
        Text('Posso gastar hoje', style: suave),
        if (sobra < 0)
          Text(
            oculto ? 'Acima do plano' : 'Acima do plano em ${dinheiro(-sobra)}',
            key: const Key('acima_do_plano'),
            style: tema.textTheme.titleLarge?.copyWith(
              color: tema.colorScheme.error,
            ),
          )
        else if (porDia == null)
          Text(
            'Nada sobra neste mês',
            key: const Key('nada_sobra'),
            style: tema.textTheme.titleLarge,
          )
        else
          FittedBox(
            fit: .scaleDown,
            alignment: .centerLeft,
            child: Valor(
              porDia,
              key: const Key('por_dia'),
              oculto: oculto,
              estilo: tema.textTheme.headlineMedium,
            ),
          ),
        const SizedBox(height: 2),
        Text(
          sobra > 0
              ? '${oculto ? 'Sobra' : 'Sobram ${dinheiro(sobra)}'} para ${plano.dias == 1 ? 'hoje, último dia do mês' : 'os ${plano.dias} dias até o fim do mês'}'
              : 'Toque para ver a conta',
          style: suave,
        ),
        if (plano.tetoAcimaDaRenda)
          Padding(
            padding: const .only(top: 6),
            child: Text(
              'O teto do mês passa do que vai entrar${oculto ? '' : ' (${dinheiro(plano.rendaPrevista)})'}.',
              key: const Key('teto_acima_da_renda'),
              style: suave,
            ),
          ),
      ];
    }
    return Card(
      clipBehavior: .antiAlias,
      child: InkWell(
        key: const Key('posso_gastar'),
        onTap: plano?.sobra == null ? null : () => mostrarAConta(context),
        child: Padding(
          padding: const .fromLTRB(20, 16, 20, 16),
          child: Column(
            crossAxisAlignment: .start,
            children: [
              ...corpo,
              // o aviso de categoria vale com ou sem base: o teto da categoria nao depende do teto do mes
              for (final c in plano?.categorias ?? const <CategoriaNoPlano>[])
                if (c.teto != null && corDaSituacao(c.situacao, tema) != null)
                  Padding(
                    padding: const .only(top: 6),
                    child: Row(
                      children: [
                        Icon(
                          Icons.warning_amber_rounded,
                          size: 18,
                          color: corDaSituacao(c.situacao, tema),
                        ),
                        const SizedBox(width: 8),
                        Expanded(
                          child: Text(
                            '${nomeNoPlano(sessao, c.categoria)}: ${porcentoDoTeto(c.gasto, c.teto!)} do teto',
                            key: Key(
                              'aviso_${nomeNoPlano(sessao, c.categoria)}',
                            ),
                            style: tema.textTheme.bodyMedium,
                          ),
                        ),
                      ],
                    ),
                  ),
            ],
          ),
        ),
      ),
    );
  }

  /// A conta do "posso gastar": a base, menos o gasto de cada categoria, menos o que falta aportar, dividido
  /// pelos dias que faltam.
  void mostrarAConta(BuildContext context) {
    final plano = sessao.plano;
    if (plano == null || plano.sobra == null) return;
    final oculto = sessao.preferencias.ocultarValores;
    showModalBottomSheet<void>(
      context: context,
      showDragHandle: true,
      isScrollControlled: true,
      builder: (context) {
        final tema = Theme.of(context);
        Widget linha(
          String nome,
          int centavos, {
          Key? key,
          bool forte = false,
        }) => Padding(
          padding: const .symmetric(vertical: 4),
          child: Row(
            children: [
              Expanded(
                child: Text(
                  nome,
                  style: forte ? tema.textTheme.titleSmall : null,
                ),
              ),
              Valor(
                centavos,
                key: key,
                oculto: oculto,
                estilo: forte ? tema.textTheme.titleSmall : null,
              ),
            ],
          ),
        );
        final gastos = [
          for (final c in plano.categorias)
            if (c.gasto != 0) c,
        ];
        final faltas = [
          for (final m in plano.metas)
            if (m.falta > 0) m,
        ];
        return SafeArea(
          child: ConstrainedBox(
            constraints: BoxConstraints(
              maxHeight: MediaQuery.sizeOf(context).height * 0.8,
            ),
            child: ListView(
              key: const Key('a_conta'),
              shrinkWrap: true,
              padding: const .fromLTRB(24, 0, 24, 24),
              children: [
                Text('A conta do mês', style: tema.textTheme.titleLarge),
                const SizedBox(height: 12),
                linha(
                  plano.origem == Origem.teto
                      ? 'Teto do mês'
                      : 'O que entrou e vai entrar',
                  plano.base!,
                  key: const Key('conta_base'),
                  forte: true,
                ),
                if (gastos.isNotEmpty) ...[
                  const SizedBox(height: 8),
                  Text(
                    'Menos o gasto e as contas fixas do mês',
                    style: tema.textTheme.labelLarge,
                  ),
                  for (final c in gastos)
                    linha(nomeNoPlano(sessao, c.categoria), -c.gasto),
                ],
                if (faltas.isNotEmpty) ...[
                  const SizedBox(height: 8),
                  Text(
                    'Menos o que falta guardar nas metas',
                    style: tema.textTheme.labelLarge,
                  ),
                  for (final m in faltas)
                    linha(nomeDaMeta(sessao, m.meta), -m.falta),
                ],
                const Divider(height: 24),
                linha(
                  'Sobra no mês',
                  plano.sobra!,
                  key: const Key('conta_sobra'),
                  forte: true,
                ),
                if (plano.porDia != null)
                  linha(
                    plano.dias == 1
                        ? 'Para hoje, último dia do mês'
                        : 'Por dia, nos ${plano.dias} dias que faltam',
                    plano.porDia!,
                    key: const Key('conta_por_dia'),
                    forte: true,
                  ),
              ],
            ),
          ),
        );
      },
    );
  }
}

/// O destino Plano: o que da' para gastar, o teto do mes, o de cada categoria e as metas.
class TelaPlano extends StatelessWidget {
  const TelaPlano({super.key, required this.sessao});

  final Sessao sessao;

  @override
  Widget build(BuildContext context) {
    return ListenableBuilder(
      listenable: sessao,
      builder: (context, _) => _corpo(context),
    );
  }

  Widget _corpo(BuildContext context) {
    final tema = Theme.of(context);
    final plano = sessao.plano;
    final oculto = sessao.preferencias.ocultarValores;
    final suave = tema.textTheme.bodySmall?.copyWith(
      color: tema.colorScheme.onSurfaceVariant,
    );
    final tetoDoMes = plano?.origem == Origem.teto ? plano?.base : null;
    final noPlano = {
      for (final c in plano?.categorias ?? const <CategoriaNoPlano>[])
        c.categoria: c,
    };
    // as maes de despesa em uso, na ordem da lista; a que tem gasto ou teto e saiu da lista (arquivada) vem tambem
    final maes = [
      for (final c in categoriasEmOrdem(sessao.categoriasEmUso, .despesa))
        if (c.dados.pai == null) c.id,
    ];
    final categorias = <String?>[
      ...maes,
      for (final c in noPlano.keys)
        if (!maes.contains(c)) c,
    ];
    Widget titulo(String texto, {Widget? acao}) => Padding(
      padding: const .fromLTRB(20, 24, 20, 8),
      child: Row(
        children: [
          Expanded(child: Text(texto, style: tema.textTheme.titleMedium)),
          ?acao,
        ],
      ),
    );
    return Coluna(
      largura: 720,
      child: ListView(
        key: const Key('tela_plano'),
        padding: const .only(top: 8, bottom: 96),
        children: [
          Padding(
            padding: const .fromLTRB(20, 8, 20, 12),
            child: Text(
              'Plano de ${mesPorExtenso(sessao.dia)}',
              style: tema.textTheme.headlineSmall,
            ),
          ),
          Padding(
            padding: const .symmetric(horizontal: 16),
            child: PossoGastarHoje(sessao: sessao),
          ),
          // plano nao lido: o cartao acima avisa e deixa tentar de novo; teto e metas nao aparecem, para a tela nao
          // afirmar "sem teto" ou "sem metas" sobre o que nao leu, nem abrir o teto em zero por cima do gravado
          if (plano == null)
            Padding(
              padding: const .fromLTRB(20, 16, 20, 8),
              child: Text(
                'O teto, as categorias e as metas aparecem quando o plano for lido.',
                key: const Key('plano_nao_lido'),
                style: suave,
              ),
            )
          else ...[
            titulo('Teto do mês'),
            ListTile(
              key: const Key('teto_do_mes'),
              contentPadding: const .symmetric(horizontal: 20),
              leading: const Icon(Icons.flag_outlined),
              title: tetoDoMes == null
                  ? const Text('Sem teto')
                  : Valor(tetoDoMes, oculto: oculto),
              subtitle: Text(
                tetoDoMes == null
                    ? 'Sem teto, a conta parte do que entrou e vai entrar no mês.'
                    : 'Vale deste mês em diante, até você mudar.',
              ),
              trailing: const Icon(Icons.edit_outlined),
              onTap: () => editarTeto(context, sessao, null),
            ),
            titulo('Por categoria'),
            Padding(
              padding: const .fromLTRB(20, 0, 20, 4),
              child: Text(
                'O gasto do mês com as contas fixas que ainda vão sair. Toque para pôr ou mudar o teto.',
                style: suave,
              ),
            ),
            for (final id in categorias)
              _LinhaDaCategoria(
                sessao: sessao,
                categoria: id,
                noPlano: noPlano[id],
              ),
            titulo(
              'Metas',
              acao: FilledButton.tonalIcon(
                key: const Key('nova_meta'),
                onPressed: () => abrirMeta(context, sessao),
                icon: const Icon(Icons.add),
                label: const Text('Nova'),
              ),
            ),
            if (sessao.metas.isEmpty)
              Padding(
                padding: const .fromLTRB(20, 0, 20, 8),
                child: Text(
                  'Uma meta junta dinheiro numa conta até um prazo. Para guardar, transfira para a conta dela.',
                  key: const Key('sem_metas'),
                  style: suave,
                ),
              ),
            for (final meta in sessao.metas)
              _LinhaDaMeta(
                sessao: sessao,
                meta: meta,
                noPlano: plano.metas
                    .where((m) => m.meta == meta.id)
                    .firstOrNull,
              ),
          ],
        ],
      ),
    );
  }
}

class _LinhaDaCategoria extends StatelessWidget {
  const _LinhaDaCategoria({
    required this.sessao,
    required this.categoria,
    required this.noPlano,
  });

  final Sessao sessao;
  final String? categoria;
  final CategoriaNoPlano? noPlano;

  @override
  Widget build(BuildContext context) {
    final tema = Theme.of(context);
    final oculto = sessao.preferencias.ocultarValores;
    final dados = sessao.categoria(categoria)?.dados;
    final nome = nomeNoPlano(sessao, categoria);
    final linha = noPlano;
    // plano nao lido: o gasto aparece `R$ --`, nunca um zero que nao existe
    // CALADO-OK: categoria sem lancamento no mes mostra gasto R$ 0,00 (o plano lido nao a lista)
    final gasto = sessao.plano == null ? null : linha?.gasto ?? 0;
    final teto = linha?.teto;
    final cor = linha == null ? null : corDaSituacao(linha.situacao, tema);
    return ListTile(
      key: Key('teto_$nome'),
      contentPadding: const .symmetric(horizontal: 20),
      leading: Marca(cor: dados?.cor, icone: dados?.icone),
      title: Row(
        children: [
          Expanded(child: Text(nome)),
          Valor(gasto, oculto: oculto),
        ],
      ),
      subtitle: Column(
        crossAxisAlignment: .start,
        children: [
          if (teto != null) ...[
            const SizedBox(height: 6),
            LinearProgressIndicator(
              value: teto <= 0 ? 1 : (gasto! / teto).clamp(0, 1).toDouble(),
              color: cor,
              borderRadius: BorderRadius.circular(4),
            ),
            const SizedBox(height: 4),
          ],
          Text(
            teto == null
                ? (categoria == null ? 'Sem teto' : 'Sem teto · toque para pôr')
                : '${porcentoDoTeto(gasto!, teto)} de ${oculto ? valorOculto : dinheiro(teto)}',
            style: cor == null ? null : TextStyle(color: cor),
          ),
        ],
      ),
      // o que nao tem categoria nao tem teto
      onTap: categoria == null
          ? null
          : () => editarTeto(context, sessao, categoria),
    );
  }
}

class _LinhaDaMeta extends StatelessWidget {
  const _LinhaDaMeta({
    required this.sessao,
    required this.meta,
    required this.noPlano,
  });

  final Sessao sessao;
  final Meta meta;
  final MetaNoPlano? noPlano;

  @override
  Widget build(BuildContext context) {
    final tema = Theme.of(context);
    final oculto = sessao.preferencias.ocultarValores;
    final dados = meta.dados;
    final m = noPlano;
    String v(int centavos) => oculto ? valorOculto : dinheiro(centavos);
    final cor = switch (m?.situacao) {
      SituacaoDaMeta.atrasada => tema.colorScheme.error,
      SituacaoDaMeta.concluida ||
      SituacaoDaMeta.adiantada => Aparencia.de(context).entrada,
      _ => null,
    };
    return ListTile(
      key: Key('meta_${dados.nome}'),
      contentPadding: const .symmetric(horizontal: 20),
      leading: Marca(cor: dados.cor, icone: dados.icone ?? 'cofre'),
      title: Row(
        children: [
          Expanded(child: Text(dados.nome)),
          if (m != null)
            Text(
              textoDaSituacaoDaMeta(m.situacao),
              style: tema.textTheme.labelLarge?.copyWith(color: cor),
            ),
        ],
      ),
      subtitle: m == null
          ? null
          : Column(
              crossAxisAlignment: .start,
              children: [
                const SizedBox(height: 6),
                LinearProgressIndicator(
                  value: dados.alvo <= 0
                      ? 1
                      : (m.guardado / dados.alvo).clamp(0, 1).toDouble(),
                  color: cor,
                  borderRadius: BorderRadius.circular(4),
                ),
                const SizedBox(height: 4),
                Text(
                  '${v(m.guardado)} de ${v(dados.alvo)} até ${mesDaFatura(dados.prazo)}',
                ),
                if (m.situacao != SituacaoDaMeta.concluida)
                  Text(
                    m.falta > 0
                        ? 'Neste mês: guardar ${v(m.sugerido)}; falta ${v(m.falta)}'
                        : 'Neste mês: ${v(m.feito)} guardados, o do mês está feito',
                    key: Key('meta_mes_${dados.nome}'),
                  ),
              ],
            ),
      onTap: () => abrirMeta(context, sessao, meta),
    );
  }
}

/// Pede o teto do mes ([categoria] vazia) ou o de uma categoria, a valer deste mes em diante.
Future<void> editarTeto(
  BuildContext context,
  Sessao sessao,
  String? categoria,
) async {
  final plano = sessao.plano;
  // o teto que nao foi lido nao abre em zero (o dialogo gravaria por cima do que existe); a tela nem oferece
  if (plano == null) return;
  final atual = categoria == null
      ? (plano.origem == Origem.teto ? plano.base : null)
      : plano.categorias
            .where((c) => c.categoria == categoria)
            .firstOrNull
            ?.teto;
  await showDialog<void>(
    context: context,
    builder: (_) =>
        _DialogoDoTeto(sessao: sessao, categoria: categoria, atual: atual),
  );
}

class _DialogoDoTeto extends StatefulWidget {
  const _DialogoDoTeto({
    required this.sessao,
    required this.categoria,
    required this.atual,
  });

  final Sessao sessao;
  final String? categoria;
  final int? atual;

  @override
  State<_DialogoDoTeto> createState() => _EstadoDoDialogoDoTeto();
}

class _EstadoDoDialogoDoTeto extends State<_DialogoDoTeto>
    with UmaDeCadaVez, NaoPerdeODigitado {
  // CALADO-OK: sem teto vigente o campo abre em R$ 0,00 para digitar
  late int _valor = widget.atual ?? 0;
  String? _erro;

  Future<void> _gravar(int? valor) => umaVez(() async {
    setState(() => _erro = null);
    final sessao = widget.sessao;
    await sessao.nucleo.definirTeto(
      sessao.espaco,
      widget.categoria,
      valor,
      mesIso(sessao.dia),
    );
    await sessao.depoisDeGravar();
    sair();
  }, aoFalhar: (erro) => setState(() => _erro = textoDaFalha(erro)));

  @override
  Object? get digitado => _valor;

  @override
  Widget build(BuildContext context) => guardado(_tela(context));

  Widget _tela(BuildContext context) {
    final tema = Theme.of(context);
    final categoria = widget.categoria;
    return AlertDialog(
      title: Text(
        categoria == null
            ? 'Teto do mês'
            : 'Teto de ${nomeNoPlano(widget.sessao, categoria)}',
      ),
      content: Column(
        mainAxisSize: .min,
        crossAxisAlignment: .start,
        children: [
          CampoDeValor(
            key: const Key('valor_do_teto'),
            centavos: _valor,
            rotulo: 'Até quanto gastar no mês',
            aoMudar: (v) => _valor = v,
          ),
          const SizedBox(height: 8),
          Text(
            'Vale de ${mesDaFatura(mesIso(widget.sessao.dia))} em diante. Os meses que já passaram não mudam.',
            style: tema.textTheme.bodySmall,
          ),
          // fora da fila de botoes: com tres, a fila nao cabe no bolso e empilha
          if (widget.atual != null)
            Padding(
              padding: const .only(top: 8),
              child: TextButton.icon(
                key: const Key('tirar_teto'),
                style: TextButton.styleFrom(padding: .zero),
                onPressed: ocupado ? null : () => _gravar(null),
                icon: const Icon(Icons.close),
                label: const Text('Tirar o teto'),
              ),
            ),
          if (_erro != null)
            Padding(
              padding: const .only(top: 8),
              child: Text(
                _erro!,
                key: const Key('erro'),
                style: TextStyle(color: tema.colorScheme.error),
              ),
            ),
        ],
      ),
      actions: [
        TextButton(
          onPressed: ocupado ? null : sair,
          child: const Text('Cancelar'),
        ),
        FilledButton(
          key: const Key('salvar_teto'),
          onPressed: ocupado ? null : () => _gravar(_valor),
          child: const Text('Salvar'),
        ),
      ],
    );
  }
}

/// Abre a meta para alterar, ou uma nova.
Future<void> abrirMeta(BuildContext context, Sessao sessao, [Meta? meta]) =>
    Navigator.of(context).push<void>(
      MaterialPageRoute(
        builder: (_) => TelaMeta(sessao: sessao, meta: meta),
      ),
    );

/// Criar ou alterar uma meta: o nome, quanto juntar, ate' quando e em que conta o dinheiro fica.
class TelaMeta extends StatefulWidget {
  const TelaMeta({super.key, required this.sessao, this.meta});

  final Sessao sessao;
  final Meta? meta;

  @override
  State<TelaMeta> createState() => _EstadoDaMeta();
}

class _EstadoDaMeta extends State<TelaMeta>
    with UmaDeCadaVez, NaoPerdeODigitado {
  late final _nome = TextEditingController(text: widget.meta?.dados.nome);
  // CALADO-OK: meta nova abre o alvo em R$ 0,00 para digitar
  late int _alvo = widget.meta?.dados.alvo ?? 0;
  late final String _inicio =
      widget.meta?.dados.inicio ?? mesIso(widget.sessao.dia);
  late String _prazo =
      widget.meta?.dados.prazo ??
      mesIso(DateTime(widget.sessao.dia.year + 1, widget.sessao.dia.month));
  late String? _conta = widget.meta?.dados.conta;
  late String? _cor = widget.meta?.dados.cor ?? 'verde';
  late String? _icone = widget.meta?.dados.icone ?? 'cofre';
  String? _erro;

  @override
  void dispose() {
    _nome.dispose();
    super.dispose();
  }

  /// Os meses que o prazo pode ter: do inicio (ou de hoje, se o inicio ja' passou) ate' [mesesDePrazo] adiante;
  /// o prazo gravado fica na lista mesmo fora dela.
  List<String> _meses() {
    final hoje = widget.sessao.dia;
    final inicio = DateTime(
      int.parse(_inicio.substring(0, 4)),
      int.parse(_inicio.substring(5, 7)),
    );
    final primeiro = inicio.isAfter(hoje)
        ? inicio
        : DateTime(hoje.year, hoje.month);
    final meses = [
      for (var i = 0; i <= mesesDePrazo; i++)
        mesIso(DateTime(primeiro.year, primeiro.month + i)),
    ];
    if (!meses.contains(_prazo)) meses.insert(0, _prazo);
    return meses;
  }

  Future<void> _fazer(Future<void> Function() acao) => umaVez(() async {
    setState(() => _erro = null);
    await acao();
    await widget.sessao.depoisDeGravar();
    sair();
  }, aoFalhar: (erro) => setState(() => _erro = textoDaFalha(erro)));

  Future<void> _salvar() {
    final conta = _conta;
    if (conta == null) {
      setState(() => _erro = 'Escolha a conta em que o dinheiro fica.');
      return Future.value();
    }
    return _fazer(
      () => widget.sessao.nucleo.salvarMeta(
        widget.sessao.espaco,
        widget.meta,
        DadosDaMeta(
          nome: _nome.text,
          alvo: _alvo,
          inicio: _inicio,
          prazo: _prazo,
          conta: conta,
          cor: _cor,
          icone: _icone,
        ),
      ),
    );
  }

  Future<void> _excluir() {
    final avisos = ScaffoldMessenger.of(context);
    final meta = widget.meta!;
    return _fazer(() async {
      await widget.sessao.nucleo.excluir(.meta, meta.id);
      avisarExcluido(
        avisos,
        widget.sessao,
        'Meta "${meta.dados.nome}" excluída.',
        .meta,
        meta.id,
      );
    });
  }

  @override
  Object? get digitado => (_nome.text, _alvo, _prazo, _conta, _cor, _icone);

  @override
  Widget build(BuildContext context) => guardado(_tela(context));

  Widget _tela(BuildContext context) {
    final tema = Theme.of(context);
    final sessao = widget.sessao;
    final nova = widget.meta == null;
    // uma conta guarda uma meta so': as das outras metas e o cartao ficam de fora
    final deOutras = {
      for (final m in sessao.metas)
        if (m.id != widget.meta?.id) m.dados.conta,
    };
    final contas = sessao.contasEmUso
        .where((c) => c.dados.tipo != .cartao && !deOutras.contains(c.id))
        .toList();
    final marcadaFora = _conta != null && !contas.any((c) => c.id == _conta)
        ? sessao.conta(_conta)
        : null;
    return Scaffold(
      appBar: AppBar(
        title: Text(nova ? 'Nova meta' : 'Alterar meta'),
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
                  hintText: 'Viagem, reserva, carro...',
                  counterText: '',
                ),
              ),
              const SizedBox(height: 8),
              CampoDeValor(
                key: const Key('alvo'),
                centavos: _alvo,
                rotulo: 'Quanto juntar',
                aoMudar: (v) => _alvo = v,
              ),
              const SizedBox(height: 16),
              DropdownButtonFormField<String>(
                key: const Key('prazo'),
                isExpanded: true,
                initialValue: _prazo,
                decoration: const InputDecoration(labelText: 'Até quando'),
                items: [
                  for (final mes in _meses())
                    DropdownMenuItem(value: mes, child: Text(mesDaFatura(mes))),
                ],
                onChanged: (mes) => setState(() => _prazo = mes ?? _prazo),
              ),
              const SizedBox(height: 16),
              Text(
                'Conta em que o dinheiro fica',
                style: tema.textTheme.titleSmall,
              ),
              const SizedBox(height: 4),
              Text(
                'Para guardar, transfira para ela. O que já está nela conta como guardado.',
                style: tema.textTheme.bodySmall,
              ),
              const SizedBox(height: 8),
              if (contas.isEmpty && marcadaFora == null)
                Text(
                  'Nenhuma conta livre. Crie uma conta (uma poupança, por exemplo) para esta meta.',
                  key: const Key('sem_conta_livre'),
                  style: TextStyle(color: tema.colorScheme.error),
                ),
              Wrap(
                spacing: 8,
                runSpacing: 8,
                children: [
                  // a conta que saiu das escolhas (arquivada) continua marcada ate' quem usa escolher outra
                  if (marcadaFora != null)
                    ChoiceChip(
                      showCheckmark: false,
                      label: Text('${marcadaFora.dados.nome} (arquivada)'),
                      selected: true,
                      onSelected: (_) {},
                    ),
                  for (final conta in contas)
                    ChoiceChip(
                      key: Key('conta_${conta.dados.nome}'),
                      showCheckmark: false,
                      label: Text(conta.dados.nome),
                      selected: _conta == conta.id,
                      onSelected: (_) => setState(() => _conta = conta.id),
                    ),
                ],
              ),
              const SizedBox(height: 16),
              EscolherAparencia(
                cor: _cor,
                icone: _icone,
                aoMudarCor: (cor) => setState(() => _cor = cor),
                aoMudarIcone: (icone) => setState(() => _icone = icone),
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
