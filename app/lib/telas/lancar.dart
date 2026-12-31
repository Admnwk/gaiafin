// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

import 'dart:async';

import 'package:flutter/foundation.dart';
import 'package:material_ui/material_ui.dart';

import '../formatos.dart';
import '../nucleo.dart';
import '../pecas.dart';
import '../qr.dart';
import '../sessao.dart';
import '../tema.dart';
import '../textos.dart';
import '../uma_vez.dart';
import 'camera.dart';
import 'escolhas.dart';

/// O que a tela de lancar fez com o movimento.
enum Feito { criado, alterado, excluido }

enum _Tipo { despesa, receita, transferencia }

TipoDeRegistro _registroDe(Movimento movimento) =>
    movimento.transferencia ? .transferencia : .lancamento;

/// Abre a tela de lancar (ou de alterar, com [movimento]) e, na volta, avisa o que foi feito, com o desfazer de
/// quem criou ou excluiu.
Future<void> abrirLancar(
  BuildContext context,
  Sessao sessao, {
  Movimento? movimento,
}) async {
  // o aviso do lancamento anterior ficaria por cima do teclado e do botao de salvar
  final avisos = ScaffoldMessenger.of(context)..removeCurrentSnackBar();
  final feito = await Navigator.of(context).push<(Feito, Movimento)>(
    MaterialPageRoute(
      fullscreenDialog: true,
      builder: (_) => TelaLancar(sessao: sessao, movimento: movimento),
    ),
  );
  if (feito == null) return;
  avisarMovimento(avisos, sessao, feito.$1, feito.$2);
}

/// Avisa no pe' da tela o que aconteceu com o movimento e oferece o desfazer.
void avisarMovimento(
  ScaffoldMessengerState avisos,
  Sessao sessao,
  Feito feito,
  Movimento movimento,
) {
  final registro = _registroDe(movimento);
  final nome = movimento.transferencia ? 'Transferência' : 'Lançamento';
  final grupo = movimento.grupo;
  final (texto, desfazer) = switch (feito) {
    Feito.criado when grupo != null => (
      // o movimento e' a 1a parcela, que pode levar o centavo a mais: "Nx de" ela inflaria o total
      'Compra em ${movimento.parcelas}x salva, a 1ª de ${dinheiro(movimento.valor.abs())}',
      // uma vez: SnackBarAction, um toque so'
      () => sessao.nucleo.excluirCompra(grupo),
    ),
    Feito.criado => (
      '$nome de ${dinheiro(movimento.valor.abs())} ${movimento.transferencia ? 'salva' : 'salvo'}',
      // uma vez: SnackBarAction, um toque so'
      () => sessao.nucleo.excluir(registro, movimento.id),
    ),
    Feito.excluido => (
      '$nome ${movimento.transferencia ? 'excluída' : 'excluído'}',
      // uma vez: SnackBarAction, um toque so'
      () => sessao.nucleo.restaurar(registro, movimento.id),
    ),
    Feito.alterado => (
      '$nome ${movimento.transferencia ? 'alterada' : 'alterado'}',
      null,
    ),
  };
  avisos
    ..hideCurrentSnackBar()
    ..showSnackBar(
      SnackBar(
        content: Text(texto),
        duration: const Duration(seconds: 6),
        // aviso com acao, por padrao, fica ate' alguem fechar: este some sozinho
        persist: false,
        action: desfazer == null
            ? null
            : SnackBarAction(
                label: 'Desfazer',
                onPressed: () async {
                  try {
                    await desfazer();
                    await sessao.depoisDeGravar();
                  } on Object catch (erro) {
                    avisos.showSnackBar(
                      SnackBar(content: Text(textoDaFalha(erro))),
                    );
                  }
                },
              ),
      ),
    );
}

/// Lancar rapido: o valor no teclado do aplicativo, ou tudo numa linha (`mercado 84,90 carteira`), e salvar.
class TelaLancar extends StatefulWidget {
  const TelaLancar({super.key, required this.sessao, this.movimento});

  final Sessao sessao;

  /// O movimento a alterar; vazio para criar.
  final Movimento? movimento;

  @override
  State<TelaLancar> createState() => _EstadoDeLancar();
}

class _EstadoDeLancar extends State<TelaLancar> with UmaDeCadaVez {
  late _Tipo _tipo;
  int _centavos = 0;
  String? _conta;
  String? _destino;
  String? _categoria;
  late String _data;
  final _linha = TextEditingController();
  final _focoDaLinha = FocusNode();

  /// O texto que ja' foi lido (`null`: ler de novo, mesmo que igual) e a descricao que saiu dele.
  String? _lido = '';
  String _descricao = '';

  /// A ultima leitura tirou o valor da linha: trocado no teclado, o numero volta para a descricao, ao salvar.
  bool _valorSaiuDaLinha = false;
  Timer? _pausa;
  Habitos? _habitos;
  bool _contaEscolhida = false;

  /// O valor veio do teclado (ou do QR): o que se escreve na linha nao mexe mais nele.
  bool _valorEscolhido = false;

  /// Despesa ou Receita foi tocada: o sinal lido da linha nao troca o tipo.
  bool _tipoEscolhido = false;

  /// O numero da linha que pode ser o valor ou parte do nome ("loja 24 horas"): quem usa decide.
  ValorEmDuvida? _duvida;
  bool _categoriaEscolhida = false;
  String? _aviso;

  /// O dia veio suposto do QR da nota: salvar pede que quem usa escolha o dia antes.
  bool _diaSuposto = false;

  /// A nota lida pelo QR: salvo o lancamento, o aparelho lembra a nota (e a loja aprende).
  NotaLida? _notaDoQr;

  /// O endereco da consulta da nota lida, para ver o valor no site da Secretaria.
  Uri? _siteDaNota;

  /// Em quantas parcelas a despesa vai: 1 e' a vista.
  int _parcelas = 1;

  Sessao get _sessao => widget.sessao;
  bool get _alterando => widget.movimento != null;

  @override
  void initState() {
    super.initState();
    final movimento = widget.movimento;
    _data = movimento?.data ?? _sessao.hoje;
    if (movimento == null) {
      _tipo = .despesa;
      _conta = _sessao.contasEmUso.firstOrNull?.id;
    } else {
      _tipo = movimento.transferencia
          ? .transferencia
          : (movimento.valor > 0 ? .receita : .despesa);
      _centavos = movimento.valor.abs();
      _conta = movimento.conta;
      _destino = movimento.destino;
      _categoria = movimento.categoria;
      _linha.text = movimento.descricao;
      _lido = movimento.descricao;
      _descricao = movimento.descricao;
      _contaEscolhida = true;
      _categoriaEscolhida = true;
    }
    _lerHabitos();
  }

  @override
  void dispose() {
    _pausa?.cancel();
    _linha.dispose();
    _focoDaLinha.dispose();
    super.dispose();
  }

  Future<void> _lerHabitos() async {
    try {
      final habitos = await _sessao.nucleo.habitos(_sessao.espaco);
      if (!mounted) return;
      setState(() {
        _habitos = habitos;
        final conta = _sessao.conta(habitos.conta);
        if (!_contaEscolhida && conta != null && !conta.dados.arquivada) {
          _conta = conta.id;
        }
      });
    } on Falha {
      // sem habitos a tela funciona igual, so' nao sugere
    }
  }

  NaturezaDaCategoria get _natureza => _tipo == .receita ? .receita : .despesa;

  void _mudarTipo(_Tipo tipo) {
    setState(() {
      _tipo = tipo;
      _tipoEscolhido = true;
      if (tipo == .transferencia) _duvida = null;
      _aviso = null;
      final categoria = _sessao.categoria(_categoria);
      if (tipo == .transferencia ||
          (categoria != null && categoria.dados.natureza != _natureza)) {
        _categoria = null;
        _categoriaEscolhida = false;
      }
      if (tipo == .transferencia && _destino == _conta) _destino = null;
    });
  }

  void _digito(String digito) {
    if (_centavos.toString().length >= digitosDoValor) return;
    setState(() {
      _centavos = _centavos * 10 + int.parse(digito);
      _valorEscolhido = true;
      _duvida = null;
      _aviso = null;
    });
  }

  void _apagar() => setState(() {
    _centavos = _centavos ~/ 10;
    // apagado ate' o fim, a linha volta a poder dizer o valor
    _valorEscolhido = _centavos != 0;
  });

  /// O numero em duvida era mesmo o valor: fica escrito como dinheiro, e a linha e' lida de novo.
  Future<void> _usarDuvida() async {
    final duvida = _duvida;
    if (duvida == null) return;
    setState(() {
      _linha.value = TextEditingValue(
        text: duvida.linha,
        selection: .collapsed(offset: duvida.linha.length),
      );
      _duvida = null;
      _aviso = null;
    });
    await _lerLinha();
  }

  void _aoEscrever(String _) {
    _pausa?.cancel();
    // desfeita a mudanca antes da pausa, o texto volta a ser o lido, e ainda assim se le de novo
    _lido = null;
    // a duvida era do texto de antes
    if (_duvida != null) setState(() => _duvida = null);
    _pausa = Timer(const Duration(milliseconds: 250), _lerLinha);
  }

  /// Entrega a linha ao nucleo e aplica o que ele entendeu, sem passar por cima do que quem usa escolheu a' mao.
  Future<void> _lerLinha() async {
    _pausa?.cancel();
    final texto = _linha.text;
    if (texto == _lido) return;
    // ao alterar, o texto e' so' a descricao: um numero escrito nela nao mexe no valor, na conta nem no tipo
    if (_tipo == .transferencia || _alterando) {
      _lido = texto;
      _descricao = texto.trim();
      return;
    }
    final comValor = _valorEscolhido;
    _valorSaiuDaLinha = false;
    final Rascunho rascunho;
    try {
      rascunho = await _sessao.nucleo.interpretar(
        _sessao.espaco,
        texto,
        comValor: comValor,
        comConta: _contaEscolhida,
      );
    } on Object catch (erro, pilha) {
      // sem leitura, a linha vale como descricao; o erro que nao e' Falha (defeito) vai para o registro. Pelo
      // temporizador da digitacao ninguem espera este Future: um erro que escapasse daqui ficava sem quem o tratasse.
      relatarSeNaoFalha(erro, pilha);
      _lido = texto;
      _descricao = texto.trim();
      return;
    }
    if (!mounted || _linha.text != texto) return;
    // o teclado foi tocado enquanto o nucleo lia: o numero tirado da linha volta para a descricao
    if (comValor != _valorEscolhido) return _lerLinha();
    setState(() {
      _lido = texto;
      _descricao = rascunho.descricao;
      final valor = rascunho.valor;
      _valorSaiuDaLinha = valor != null;
      if (!comValor) {
        // CALADO-OK: o numero que saiu da linha leva junto o valor que veio dele; a tela mostra zero e pede o valor
        _centavos = valor?.abs() ?? 0;
        _duvida = rascunho.duvida;
        if (valor != null) {
          if (!_tipoEscolhido) _tipo = valor > 0 ? .receita : .despesa;
          _aviso = null;
        }
      }
      if (rascunho.conta != null && !_contaEscolhida) _conta = rascunho.conta;
      if (!_categoriaEscolhida) {
        final sugerida = _sessao.categoria(rascunho.categoria);
        if (sugerida != null && sugerida.dados.natureza == _natureza) {
          _categoria = sugerida.id;
        } else if (valor != null ||
            _sessao.categoria(_categoria)?.dados.natureza != _natureza) {
          _categoria = null;
        }
      }
    });
  }

  /// O valor lido da linha foi trocado no teclado: a descricao volta a ter o numero, como esta' escrita. So' ela: a
  /// conta e a categoria que a tela mostra ficam.
  Future<void> _devolverONumero() async {
    if (!_valorSaiuDaLinha || !_valorEscolhido) return;
    if (_tipo == .transferencia) {
      _descricao = _linha.text.trim();
      return;
    }
    final rascunho = await _sessao.nucleo.interpretar(
      _sessao.espaco,
      _linha.text,
      comValor: true,
      comConta: _contaEscolhida,
    );
    _valorSaiuDaLinha = false;
    _descricao = rascunho.descricao;
  }

  /// Le o QR Code (Pix ou nota fiscal) de uma imagem e preenche a tela; nada e' salvo sozinho.
  Future<void> _lerQr() => umaVez(() async {
    if (_sessao.comCamera) {
      final saida = await abrirCamera(context, _sessao);
      if (saida == null || !mounted) return;
      final leitura = saida.leitura;
      if (leitura != null) {
        await _aplicarQr(leitura);
        return;
      }
      // pediu para escolher uma imagem: segue
    }
    final foto = await _sessao.arquivos.imagem();
    if (foto == null || !mounted) return;
    final Luminancia imagem;
    try {
      imagem = await _sessao.abrirFoto(foto);
    } on Exception {
      // CALADO-OK: quem usa ve "Nao deu para abrir essa imagem." (bytes que nao sao imagem: o decodificador lanca
      // Exception; um Error, defeito, sobe para o umaVez e vai ao registro)
      if (mounted) setState(() => _aviso = 'Não deu para abrir essa imagem.');
      return;
    }
    final achado = await _sessao.nucleo.qrNaImagem(
      imagem.bytes,
      imagem.largura,
      imagem.altura,
      imagem.largura,
    );
    final leitura = await lerOsQrs(_sessao.nucleo, achado);
    if (!mounted) return;
    await _aplicarQr(leitura);
  }, aoFalhar: (erro) => setState(() => _aviso = textoDaFalha(erro)));

  /// Preenche a tela com o QR lido, ou mostra o motivo. A nota ja' conhecida avisa; a loja conhecida preenche a
  /// descricao e a categoria.
  Future<void> _aplicarQr(LeituraDoQr leitura) async {
    final lido = leitura.lido;
    if (lido == null) {
      setState(() => _aviso = leitura.aviso);
      return;
    }
    final preenchido = preenchidoDoQr(lido, _sessao.hoje);
    if (preenchido == null) {
      setState(
        () => _aviso = textoDaFalha(
          const Falha(codigo: 'qr.desconhecido', esperaS: 0),
        ),
      );
      return;
    }
    final nota = lido.nota;
    NotaConhecida? conhecida;
    var naoConferiu = false;
    if (nota != null) {
      try {
        conhecida = await _sessao.nucleo.notaConhecida(
          _sessao.espaco,
          nota.chave,
          nota.emitente,
        );
      } on Falha {
        // a tela abre preenchida pelo QR e diz que nao conferiu (a nota pode ja' estar lancada)
        naoConferiu = true;
      }
    }
    if (!mounted) return;
    final descricao = conhecida?.descricaoDaLoja ?? preenchido.descricao;
    final daLoja = _sessao.categoria(conhecida?.categoriaDaLoja);
    final lancadaEm = conhecida?.lancadaEm;
    final aviso = [
      if (lancadaEm != null)
        'Essa nota já foi lançada (${diaCurto(lancadaEm, _sessao.dia)}): salvar lança de novo.',
      if (naoConferiu) 'Não deu para conferir se essa nota já foi lançada: confira na lista antes de salvar.',
      ?preenchido.aviso,
    ].join(' ');
    _pausa?.cancel();
    setState(() {
      _notaDoQr = nota;
      final texto = leitura.texto;
      _siteDaNota = nota == null || texto == null
          ? null
          : enderecoDaNota(texto);
      _tipo = .despesa;
      if (daLoja != null && daLoja.dados.natureza == .despesa) {
        _categoria = daLoja.id;
        _categoriaEscolhida = true;
      }
      final categoria = _sessao.categoria(_categoria);
      if (categoria != null && categoria.dados.natureza != _natureza) {
        _categoria = null;
        _categoriaEscolhida = false;
      }
      // CALADO-OK: a nota sem valor deixa o teclado em zero e a tela pede "digite o valor do cupom" (aviso do preenchido).
      _centavos = preenchido.centavos ?? 0;
      _valorEscolhido = _centavos != 0;
      _tipoEscolhido = true;
      _valorSaiuDaLinha = false;
      _duvida = null;
      _data = preenchido.data;
      _diaSuposto = preenchido.diaSuposto;
      // a descricao vale como veio: o nome da loja com numero ("LOJA 24 HORAS") nao vira valor no interpretar
      _linha.text = descricao;
      _lido = descricao;
      _descricao = descricao;
      _aviso = aviso.isEmpty ? null : aviso;
    });
  }

  /// Abre a consulta da nota no navegador do aparelho (o valor esta' la'; o aplicativo nao acessa a internet).
  Future<void> _verNota() async {
    final site = _siteDaNota;
    if (site == null) return;
    final abriu = await _sessao.abrirEndereco(site);
    if (!abriu && mounted) {
      setState(() => _aviso = 'Não deu para abrir o navegador.');
    }
  }

  Future<void> _escolherData() async {
    final hoje = _sessao.dia;
    final escolhido = await escolherData(
      context,
      inicial: deIso(_data),
      primeiro: DateTime(hoje.year - 10),
      ultimo: DateTime(hoje.year + 2, 12, 31),
    );
    if (escolhido != null) {
      setState(() {
        _data = paraIso(escolhido);
        _diaSuposto = false;
      });
    }
  }

  Future<void> _salvar() => umaVez(() async {
    await _lerLinha();
    if (!mounted) return;
    await _devolverONumero();
    if (!mounted) return;
    final conta = _conta;
    final destino = _destino;
    final duvida = _duvida;
    final falta = _centavos == 0
        ? duvida == null
              ? 'Digite o valor.'
              : 'Digite o valor, ou toque em "Usar ${dinheiro(duvida.valor.abs())} como valor".'
        : _diaSuposto
        ? 'Escolha o dia da compra: a nota não traz o dia.'
        : conta == null
        ? 'Escolha a conta.'
        : _tipo == .transferencia && destino == null
        ? 'Escolha a conta de destino.'
        : null;
    if (falta != null || conta == null) {
      setState(() => _aviso = falta);
      return;
    }
    final antes = widget.movimento;
    final Movimento salvo;
    if (_tipo == .transferencia) {
      salvo = await _sessao.nucleo.salvarTransferencia(
        _sessao.espaco,
        antes,
        DadosDaTransferencia(
          origem: conta,
          destino: destino!,
          valor: _centavos,
          data: _data,
          descricao: _descricao,
        ),
      );
    } else if (_parcelas > 1 && _tipo == .despesa && !_alterando) {
      final parcelas = await _sessao.nucleo.parcelar(
        _sessao.espaco,
        DadosDoLancamento(
          conta: conta,
          categoria: _categoria,
          valor: -_centavos,
          data: _data,
          descricao: _descricao,
        ),
        _parcelas,
      );
      salvo = parcelas.first;
    } else {
      salvo = await _sessao.nucleo.salvarLancamento(
        _sessao.espaco,
        antes,
        DadosDoLancamento(
          conta: conta,
          categoria: _categoria,
          valor: _tipo == .receita ? _centavos : -_centavos,
          data: _data,
          descricao: _descricao,
        ),
      );
    }
    final nota = _notaDoQr;
    if (nota != null && !_alterando && _tipo != .transferencia) {
      try {
        await _sessao.nucleo.lembrarNota(
          _sessao.espaco,
          nota.chave,
          nota.emitente,
          salvo.id,
        );
      } on Falha {
        // CALADO-OK: o lancamento ja' esta' salvo e quem usa o ve na lista; so' a mesma nota lida de novo nao sera'
        // reconhecida (e a loja nao aprende). Repetir o salvar duplicaria o lancamento.
      }
    }
    await _sessao.depoisDeGravar();
    sair((_alterando ? Feito.alterado : Feito.criado, salvo));
  }, aoFalhar: (erro) => setState(() => _aviso = textoDaFalha(erro)));

  Future<void> _excluir() async {
    final movimento = widget.movimento;
    if (movimento == null) return;
    await umaVez(() async {
      await _sessao.nucleo.excluir(_registroDe(movimento), movimento.id);
      await _sessao.depoisDeGravar();
      sair((Feito.excluido, movimento));
    }, aoFalhar: (erro) => setState(() => _aviso = textoDaFalha(erro)));
  }

  /// As categorias oferecidas de pronto: as mais usadas e, para completar, as primeiras da lista.
  List<Categoria> _sugeridas() {
    final emUso = _sessao.categoriasEmUso
        .where((c) => c.dados.natureza == _natureza)
        .toList();
    final habitos = _natureza == .receita
        ? _habitos?.receitas
        : _habitos?.despesas;
    final ids = <String>{
      ?_categoria,
      ...?habitos,
      ...emUso.where((c) => c.dados.pai == null).map((c) => c.id),
    };
    return [for (final id in ids) ?emUso.where((c) => c.id == id).firstOrNull]
        .take(6)
        .toList();
  }

  @override
  Widget build(BuildContext context) {
    final tema = Theme.of(context);
    final aparencia = Aparencia.de(context);
    final transferencia = _tipo == .transferencia;
    final tecladoDoSistema = MediaQuery.viewInsetsOf(context).bottom > 0;
    // no computador a linha recebe o foco: quem tem teclado escreve tudo de uma vez
    final noBolso =
        defaultTargetPlatform == TargetPlatform.android ||
        defaultTargetPlatform == TargetPlatform.iOS;
    // pelo calendario, e nao 24 h atras: no dia seguinte a' entrada do horario de verao (23 h) seriam dois dias
    final dia = _sessao.dia;
    final ontem = paraIso(DateTime(dia.year, dia.month, dia.day - 1));
    final corDoValor = switch (_tipo) {
      _Tipo.despesa => aparencia.saida,
      _Tipo.receita => aparencia.entrada,
      _Tipo.transferencia => tema.colorScheme.onSurface,
    };

    Widget titulo(String texto) => Padding(
      padding: const .only(top: 12, bottom: 4),
      child: Text(
        texto,
        style: tema.textTheme.labelLarge?.copyWith(
          color: tema.colorScheme.onSurfaceVariant,
        ),
      ),
    );

    // as fichas ficam numa linha so', que rola de lado: com o teclado embaixo, a tela cabe sem rolar
    Widget fila(List<Widget> fichas) => SizedBox(
      height: 44,
      child: ListView.separated(
        scrollDirection: .horizontal,
        itemCount: fichas.length,
        separatorBuilder: (_, _) => const SizedBox(width: 8),
        itemBuilder: (_, i) => Center(child: fichas[i]),
      ),
    );

    Widget contas(
      String? escolhida,
      ValueChanged<String> aoEscolher, {
      String? menos,
      required String chave,
    }) {
      return fila([
        for (final conta in _sessao.contasEmUso)
          if (conta.id != menos)
            ChoiceChip(
              key: Key('${chave}_${conta.dados.nome}'),
              avatar: Icon(
                iconeDoSimbolo(conta.dados.icone),
                size: 18,
                color: corDoSimbolo(conta.dados.cor, tema.brightness),
              ),
              showCheckmark: false,
              label: Text(conta.dados.nome),
              selected: conta.id == escolhida,
              onSelected: (_) => aoEscolher(conta.id),
            ),
      ]);
    }

    return Scaffold(
      appBar: AppBar(
        leading: IconButton(
          tooltip: 'Fechar',
          icon: const Icon(Icons.close),
          onPressed: () => Navigator.pop(context),
        ),
        title: Text(_alterando ? 'Alterar' : 'Lançar'),
        actions: [
          if (!_alterando)
            IconButton(
              key: const Key('lerQr'),
              tooltip: 'Ler QR Code',
              icon: const Icon(Icons.qr_code_scanner),
              onPressed: ocupado ? null : _lerQr,
            ),
          if (_alterando)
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
          child: Column(
            children: [
              Expanded(
                child: ListView(
                  padding: const .fromLTRB(20, 4, 20, 12),
                  children: [
                    SegmentedButton<_Tipo>(
                      showSelectedIcon: false,
                      segments: const [
                        ButtonSegment(value: .despesa, label: Text('Despesa')),
                        ButtonSegment(value: .receita, label: Text('Receita')),
                        ButtonSegment(
                          value: .transferencia,
                          label: Text('Transferir'),
                        ),
                      ],
                      selected: {_tipo},
                      // um lancamento nao vira transferencia (nem o contrario): sao registros diferentes
                      onSelectionChanged: (escolha) {
                        final novo = escolha.first;
                        if (_alterando &&
                            (novo == .transferencia) != transferencia) {
                          return;
                        }
                        _mudarTipo(novo);
                      },
                    ),
                    const SizedBox(height: 16),
                    Center(
                      child: FittedBox(
                        child: Text(
                          dinheiro(_tipo == .despesa ? -_centavos : _centavos),
                          key: const Key('valor'),
                          style: tema.textTheme.displaySmall?.copyWith(
                            color: corDoValor,
                            fontFeatures: algarismosDeTabela,
                          ),
                        ),
                      ),
                    ),
                    const SizedBox(height: 12),
                    TextField(
                      key: const Key('linha'),
                      controller: _linha,
                      focusNode: _focoDaLinha,
                      autofocus: !noBolso,
                      textCapitalization: .sentences,
                      textInputAction: .done,
                      maxLength: 200,
                      decoration: InputDecoration(
                        counterText: '',
                        labelText: 'Descrição',
                        hintText: transferencia
                            ? 'Ex.: saque'
                            : 'Ex.: mercado 84,90 carteira',
                        helperText: transferencia || _alterando ? null : 'Dá para escrever tudo numa linha: o que foi, o valor e a conta.',
                        helperMaxLines: 2,
                      ),
                      onChanged: _aoEscrever,
                      onSubmitted: (_) => _salvar(),
                    ),
                    if (_duvida case final duvida?)
                      Align(
                        alignment: Alignment.centerLeft,
                        child: TextButton.icon(
                          key: const Key('usar_valor'),
                          icon: const Icon(Icons.payments_outlined),
                          label: Text(
                            'Usar ${dinheiro(duvida.valor.abs())} como valor',
                          ),
                          onPressed: ocupado ? null : _usarDuvida,
                        ),
                      ),
                    if (_siteDaNota != null && !transferencia)
                      Align(
                        alignment: Alignment.centerLeft,
                        child: TextButton.icon(
                          key: const Key('ver_nota'),
                          icon: const Icon(Icons.open_in_new),
                          label: const Text('Ver a nota no site da SEFAZ'),
                          onPressed: _verNota,
                        ),
                      ),
                    titulo(transferencia ? 'Sai de' : 'Conta'),
                    contas(_conta, chave: 'conta', (id) {
                      setState(() {
                        _conta = id;
                        _contaEscolhida = true;
                        if (_destino == id) _destino = null;
                        _aviso = null;
                      });
                    }),
                    if (transferencia) ...[
                      titulo('Entra em'),
                      contas(_destino, chave: 'destino', menos: _conta, (id) {
                        setState(() {
                          _destino = id;
                          _aviso = null;
                        });
                      }),
                    ] else ...[
                      titulo('Categoria'),
                      fila([
                        ActionChip(
                          key: const Key('outra_categoria'),
                          avatar: const Icon(Icons.list, size: 18),
                          label: const Text('Todas'),
                          onPressed: () async {
                            final id = await escolherCategoria(
                              context,
                              _sessao,
                              natureza: _natureza,
                            );
                            if (id == null || !mounted) return;
                            setState(() {
                              _categoria = id;
                              _categoriaEscolhida = true;
                            });
                          },
                        ),
                        for (final categoria in _sugeridas())
                          ChoiceChip(
                            key: Key('categoria_${categoria.dados.nome}'),
                            showCheckmark: false,
                            avatar: Icon(
                              iconeDoSimbolo(categoria.dados.icone),
                              size: 18,
                              color: corDoSimbolo(
                                categoria.dados.cor,
                                tema.brightness,
                              ),
                            ),
                            label: Text(categoria.dados.nome),
                            selected: categoria.id == _categoria,
                            onSelected: (marcou) => setState(() {
                              _categoria = marcou ? categoria.id : null;
                              _categoriaEscolhida = true;
                            }),
                          ),
                      ]),
                    ],
                    titulo('Dia'),
                    fila([
                      ChoiceChip(
                        showCheckmark: false,
                        label: const Text('Hoje'),
                        // o dia suposto pela nota nao aparece escolhido
                        selected: !_diaSuposto && _data == _sessao.hoje,
                        onSelected: (_) => setState(() {
                          _data = _sessao.hoje;
                          _diaSuposto = false;
                        }),
                      ),
                      ChoiceChip(
                        showCheckmark: false,
                        label: const Text('Ontem'),
                        selected: !_diaSuposto && _data == ontem,
                        onSelected: (_) => setState(() {
                          _data = ontem;
                          _diaSuposto = false;
                        }),
                      ),
                      ChoiceChip(
                        key: const Key('outro_dia'),
                        showCheckmark: false,
                        avatar: const Icon(Icons.event_outlined, size: 18),
                        label: Text(
                          _data == _sessao.hoje || _data == ontem
                              ? 'Outro dia'
                              : diaCurto(_data, _sessao.dia),
                        ),
                        selected:
                            !_diaSuposto &&
                            _data != _sessao.hoje &&
                            _data != ontem,
                        onSelected: (_) => _escolherData(),
                      ),
                    ]),
                    if (_diaSuposto)
                      Padding(
                        padding: const .only(top: 4),
                        child: Text(
                          'A nota não traz o dia: toque no dia da compra.',
                          key: const Key('dia_suposto'),
                          style: TextStyle(
                            color: Theme.of(context).colorScheme.error,
                          ),
                        ),
                      ),
                    if (_tipo == .despesa && !_alterando) ...[
                      titulo(
                        _parcelas == 1 || _centavos == 0
                            ? 'Parcelas'
                            : 'Parcelas: ${textoDasParcelas(_centavos, _parcelas)}',
                      ),
                      fila([
                        for (final n in const [1, 2, 3, 4, 5, 6, 10, 12])
                          ChoiceChip(
                            key: Key('parcelas_$n'),
                            showCheckmark: false,
                            label: Text(n == 1 ? 'À vista' : '${n}x'),
                            selected: _parcelas == n,
                            onSelected: (_) => setState(() => _parcelas = n),
                          ),
                        ActionChip(
                          key: const Key('outras_parcelas'),
                          label: Text(
                            const [1, 2, 3, 4, 5, 6, 10, 12].contains(_parcelas)
                                ? 'Outro'
                                : '${_parcelas}x',
                          ),
                          onPressed: () async {
                            final opcoes = [for (var n = 2; n <= 48; n++) n];
                            final i = await escolherOpcao(context, 'Parcelas', [
                              for (final n in opcoes) '${n}x',
                            ]);
                            if (i != null && mounted) {
                              setState(() => _parcelas = opcoes[i]);
                            }
                          },
                        ),
                      ]),
                    ],
                  ],
                ),
              ),
              if (_aviso != null)
                Padding(
                  padding: const .symmetric(horizontal: 20, vertical: 4),
                  child: Text(
                    _aviso!,
                    key: const Key('aviso_do_lancar'),
                    style: tema.textTheme.bodyMedium?.copyWith(
                      color: tema.colorScheme.error,
                    ),
                  ),
                ),
              if (!tecladoDoSistema)
                Padding(
                  padding: const .symmetric(horizontal: 16),
                  child: TecladoNumerico(
                    aoDigitar: _digito,
                    aoApagar: _apagar,
                    aoConfirmar: _salvar,
                    comFoco: noBolso,
                    ligado: !ocupado,
                  ),
                ),
              Padding(
                padding: const .fromLTRB(20, 8, 20, 12),
                child: SizedBox(
                  width: double.infinity,
                  child: FilledButton(
                    key: const Key('salvar'),
                    onPressed: ocupado ? null : _salvar,
                    child: Text(_alterando ? 'Salvar alteração' : 'Salvar'),
                  ),
                ),
              ),
            ],
          ),
        ),
      ),
    );
  }
}
