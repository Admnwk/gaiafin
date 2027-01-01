// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

import 'dart:async';
import 'dart:convert';
import 'dart:math';
import 'dart:typed_data';

import 'package:gaiafin/cofre.dart';
import 'package:gaiafin/nucleo.dart';
import 'package:gaiafin/preferencias.dart';
import 'package:gaiafin/telas/fixas.dart' show mudaASequencia;

import 'importar_de_mentira.dart';
import 'plano_de_mentira.dart';

part 'nucleo_de_mentira_captura.dart';
part 'nucleo_de_mentira_importar.dart';
part 'nucleo_de_mentira_rascunho.dart';
part 'nucleo_de_mentira_regras.dart';

/// A frase que o nucleo de mentira entrega: 24 palavras diferentes.
const String fraseDeMentira =
    'abacate bala cadeira dado escada faca gato hotel ilha janela lago mala '
    'navio olho pato queijo rede sapo tigre uva vela xale zebra amora';

/// A frase digitada, sem ligar para maiuscula, acento nem espaco a mais.
String _fraseLimpa(String texto) =>
    paraBusca(texto).trim().split(RegExp(r'\s+')).join(' ');

const Falha _fechada = Falha(codigo: 'sessao.fechada', esperaS: 0);

class _Dados {
  final espacos = <Espaco>[];
  final contas = <Conta>[];
  final categorias = <Categoria>[];
  final movimentos = <Movimento>[];
  final excluidos = <String>{};
  final fixas = <ContaFixa>[];
  final tetos = <Teto>[];
  final metas = <Meta>[];
  final importados = _Importados();

  /// As ocorrencias de conta fixa ja' confirmadas ou puladas.
  final resolucoes = <_Resolucao>[];

  /// O espaco de cada registro que nao o diz (conta fixa, teto, meta e regra).
  final espacoDe = <String, String>{};

  /// O dia do cadastro de cada conta fixa, quando o relogio do nucleo esta' ligado.
  final cadastros = <String, String>{};

  /// A ordem da ultima alteracao de cada teto: no mesmo mes vale o alterado por ultimo.
  final alteracoes = <String, int>{};

  /// As notas lembradas: chave -> (espaco, cnpj, lancamento, ordem).
  final notasLidas = <String, (String, String, String, int)>{};

  /// Muda quando algo gravado muda.
  int get impressao => Object.hashAll([
    for (final lista in <Iterable<Object?>>[
      espacos,
      contas,
      categorias,
      movimentos,
      fixas,
      tetos,
      metas,
      importados.regras,
      importados.fontes.values,
      excluidos,
      resolucoes,
      notasLidas.values,
      importados.moldes.keys,
      importados.contasLembradas.entries.map((e) => (e.key, e.value)),
      for (final i in importados.caixa) [i.id, i.situacao],
    ])
      Object.hashAll(lista),
    importados.importacoes.length,
  ]);
}

String _dois(int n) => n.toString().padLeft(2, '0');

String _iso(DateTime d) =>
    '${d.year.toString().padLeft(4, '0')}-${_dois(d.month)}-${_dois(d.day)}';

DateTime _data(String iso) => DateTime.utc(
  int.parse(iso.substring(0, 4)),
  int.parse(iso.substring(5, 7)),
  int.parse(iso.substring(8, 10)),
);

/// O mes `AAAA-MM` como numero de meses desde o ano zero, para somar.
int _meses(String mes) =>
    int.parse(mes.substring(0, 4)) * 12 + int.parse(mes.substring(5, 7)) - 1;

String _mes(int meses) => '${meses ~/ 12}-${_dois(meses % 12 + 1)}';

/// O dia do mes, limitado ao ultimo dia dele (31 em fevereiro cai no ultimo).
DateTime _diaDoMes(int meses, int dia) {
  final ano = meses ~/ 12;
  final mes = meses % 12 + 1;
  final ultimo = DateTime.utc(ano, mes + 1, 0).day;
  return DateTime.utc(ano, mes, dia.clamp(1, ultimo));
}

/// O ciclo do cartao, nas mesmas regras de `fin-tipos::Ciclo`.
class _Ciclo {
  const _Ciclo(this.fecha, this.vence);

  final int fecha;
  final int vence;

  int get _seguinte => vence < fecha ? 1 : 0;

  /// Os dois dias no fim do mes curto: fecha na vespera do vencimento.
  DateTime _fechaNo(int meses) {
    final dia = _diaDoMes(meses, fecha);
    return _seguinte == 0 && dia == _diaDoMes(meses, vence)
        ? DateTime.utc(dia.year, dia.month, dia.day - 1)
        : dia;
  }

  String faturaDaCompra(String compra) {
    final m = _meses(compra.substring(0, 7));
    final fechaEm = _data(compra).isBefore(_fechaNo(m)) ? m : m + 1;
    return _mes(fechaEm + _seguinte);
  }

  String fechamento(String fatura) =>
      _iso(_fechaNo(_meses(fatura) - _seguinte));

  String vencimento(String fatura) => _iso(_diaDoMes(_meses(fatura), vence));
}

/// Um nucleo que mora na memoria, para os testes de tela. Segue as regras do nucleo de verdade no que as telas
/// enxergam: a guarda com atraso, as listas, a busca, as somas e o lancar numa linha.
///
/// O que ele nao imita: o id malformado (as telas so' devolvem id que receberam) e o conteudo dos arquivos (o leitor de
/// extrato, de aviso e de QR e' de brinquedo). O resto se confere no `contrato_test.dart`.
class NucleoDeMentira
    with _Regras, _Rascunhos, _Importacao, _Captura
    implements Nucleo {
  String? segredo;
  TipoDeSegredo tipo = TipoDeSegredo.pin;
  String frase = fraseDeMentira;
  int erros = 0;

  /// A espera em vigor; o teste zera para fazer o tempo passar.
  int esperaS = 0;
  bool aberto = false;
  bool exemplo = false;

  /// O codigo da falha que a proxima gravacao lanca.
  String? falhaAoGravar;
  int _serie = 0;
  var _meus = _Dados();
  var _deExemplo = _Dados();

  @override
  _Dados get _dados {
    if (!aberto) throw _fechada;
    return exemplo ? _deExemplo : _meus;
  }

  @override
  String _novoId() => 'id${(++_serie).toString().padLeft(6, '0')}';

  /// O byte que enche a chave do banco de mentira: o banco restaurado de outro aparelho tem outra chave.
  int chaveDoBanco = 7;

  /// A senha do backup definida (`null` sem senha).
  String? senhaDoBackup;

  /// Os backups feitos, pelo numero que vai nos bytes.
  final _copias = <int, _Copia>{};

  /// A marca do banco: anda a cada gravacao aceita.
  int _marca = 0;

  /// O codigo da falha que o proximo [fazerBackup] lanca.
  String? falhaAoFazerBackup;

  /// Quantos backups foram feitos.
  int backupsFeitos = 0;

  /// Quantas gravacoes foram pedidas (as que falharam contam): o toque duplo aparece aqui.
  int gravacoes = 0;

  /// Quantas vezes a guarda foi pedida.
  int guardasPedidas = 0;

  /// Lancado (uma vez) pela proxima chamada: um erro que nao e' [Falha], como o de uma ponte que quebrou.
  Object? excecaoAoAbrir;
  Object? excecaoAoCriar;
  Object? excecaoAoInterpretar;
  Object? excecaoNaSituacao;
  Object? excecaoNaProjecao;

  /// O codigo da falha que as previstas lancam enquanto estiver preenchido.
  String? falhaNasPrevistas;

  /// Quanto [contas] demora DEPOIS de ler: a resposta chega com o que o banco tinha antes.
  Duration atrasoNasContas = Duration.zero;

  /// Quanto [totais] demora DEPOIS de somar.
  Duration atrasoNosTotais = Duration.zero;

  /// Lancado (uma vez) pela proxima leitura das contas.
  Object? excecaoNasContas;

  /// Lancado (uma vez) pela proxima leitura dos movimentos.
  Object? excecaoNosMovimentos;

  /// O que a leitura dos habitos lanca enquanto estiver preenchido.
  Object? erroNosHabitos;

  /// As faturas cuja leitura falha.
  Set<String> faturasQueFalham = {};

  /// O codigo da falha que as contas fixas lancam enquanto estiver preenchido.
  String? falhaNasFixas;

  /// Quanto [lancamentosDaFatura] demora, por mes da fatura.
  Duration Function(String mes)? atrasoNaFatura;

  static void _lancar(Object? Function() pegar, void Function() limpar) {
    final excecao = pegar();
    if (excecao == null) return;
    limpar();
    throw excecao;
  }

  @override
  void _gravar() {
    gravacoes++;
    final faltam = gravacoesAntesDeFalhar;
    if (faltam != null) {
      gravacoesAntesDeFalhar = faltam == 0 ? null : faltam - 1;
      if (faltam == 0) throw const Falha(codigo: 'banco.falha', esperaS: 0);
    }
    final falha = falhaAoGravar;
    if (falha != null) {
      falhaAoGravar = null;
      throw Falha(codigo: falha, esperaS: 0);
    }
    _conferirMarca();
  }

  int? _impressao;

  /// Como no nucleo, a marca so' muda com o que foi gravado: a escrita recusada e a que nao muda nada a deixam igual.
  /// Chamada antes de cada escrita e a cada leitura da marca, para a mudanca desfeita tambem contar.
  void _conferirMarca() {
    final agora = _meus.impressao;
    if (_impressao != null && agora != _impressao) _marca++;
    _impressao = agora;
  }

  /// Os movimentos gravados que nao foram excluidos, do banco de quem usa.
  List<Movimento> get lancados =>
      _meus.movimentos.where((m) => !_meus.excluidos.contains(m.id)).toList();

  @override
  Future<SituacaoDaGuarda?> situacaoDaGuarda() async {
    _lancar(() => excecaoNaSituacao, () => excecaoNaSituacao = null);
    return segredo == null
        ? null
        : SituacaoDaGuarda(
            tipo: tipo,
            erros: erros,
            esperaS: esperaS,
            // como o nucleo: os digitos do PIN anotados na guarda; zero se for senha
            digitos: tipo == TipoDeSegredo.pin ? segredo!.length : 0,
          );
  }

  @override
  bool segredoAceito(String segredo, TipoDeSegredo tipo) {
    if (tipo == TipoDeSegredo.senha) {
      return _Regras._tamanhoDaSenha(segredo, 8);
    }
    if (!RegExp(r'^[0-9]{8,12}$').hasMatch(segredo)) return false;
    final d = segredo.codeUnits;
    bool passo(int p) {
      for (var i = 1; i < d.length; i++) {
        if (d[i] - d[i - 1] != p) return false;
      }
      return true;
    }

    return !passo(0) && !passo(1) && !passo(-1);
  }

  @override
  Future<String> criarGuarda(String segredo, TipoDeSegredo tipo) async {
    guardasPedidas++;
    _lancar(() => excecaoAoCriar, () => excecaoAoCriar = null);
    if (this.segredo != null) {
      throw const Falha(codigo: 'guarda.ja_existe', esperaS: 0);
    }
    _exigirForte(segredo, tipo);
    this.segredo = segredo;
    this.tipo = tipo;
    aberto = true;
    exemplo = false;
    return frase;
  }

  void _exigirForte(String segredo, TipoDeSegredo tipo) {
    if (!segredoAceito(segredo, tipo)) throw _recusa('guarda.segredo_fraco');
  }

  void _conferir(String segredo) {
    if (this.segredo == null) {
      throw const Falha(codigo: 'guarda.ausente', esperaS: 0);
    }
    if (esperaS > 0) throw Falha(codigo: 'guarda.aguarde', esperaS: esperaS);
    if (segredo != this.segredo) {
      erros++;
      if (erros >= 5) esperaS = min(30 << min(erros - 5, 16), 3600);
      throw const Falha(codigo: 'guarda.segredo_errado', esperaS: 0);
    }
    erros = 0;
  }

  @override
  Future<void> abrirComSegredo(String segredo) async {
    _lancar(() => excecaoAoAbrir, () => excecaoAoAbrir = null);
    _conferir(segredo);
    if (sumiu) throw const Falha(codigo: 'banco.sumiu', esperaS: 0);
    aberto = true;
    exemplo = false;
  }

  /// Lancado (uma vez) pelo proximo [comecarVazio], com o segredo ja' aceito (o disco que falhou ao criar).
  Object? excecaoAoComecar;

  /// O arquivo do banco nao esta' no lugar; volta a existir (vazio) com [comecarVazio].
  bool sumiu = false;

  @override
  Future<void> comecarVazio(String segredo) async {
    _conferir(segredo);
    _lancar(() => excecaoAoComecar, () => excecaoAoComecar = null);
    if (sumiu) _meus = _Dados();
    sumiu = false;
    aberto = true;
    exemplo = false;
  }

  @override
  Future<void> recuperarComFrase(
    String frase,
    String segredo,
    TipoDeSegredo tipo,
  ) async {
    await seguraRecuperar?.future;
    _exigirForte(segredo, tipo);
    if (this.segredo == null) throw _recusa('guarda.ausente');
    if (_fraseLimpa(frase) != this.frase) {
      throw const Falha(codigo: 'guarda.frase_errada', esperaS: 0);
    }
    this.segredo = segredo;
    this.tipo = tipo;
    erros = 0;
    esperaS = 0;
    // como na ponte: o segredo novo ja' foi gravado quando a falta do banco aparece
    if (sumiu) throw const Falha(codigo: 'banco.sumiu', esperaS: 0);
    aberto = true;
    exemplo = false;
  }

  @override
  Future<void> trocarSegredo(
    String atual,
    String novo,
    TipoDeSegredo tipo,
  ) async {
    _exigirForte(novo, tipo);
    _conferir(atual);
    await seguraTrocaDoSegredo?.future;
    segredo = novo;
    this.tipo = tipo;
  }

  @override
  Future<String> sortearFrase(String segredo) async {
    _conferir(segredo);
    await seguraSorteio?.future;
    final palavras = frase.split(' ');
    return [...palavras.skip(1), palavras.first].join(' ');
  }

  /// A troca do segredo so' responde quando completar.
  Completer<void>? seguraTrocaDoSegredo;

  /// O sorteio da frase so' responde quando completar.
  Completer<void>? seguraSorteio;

  /// A troca da senha do backup so' responde quando completar.
  Completer<void>? seguraSenhaDoBackup;

  /// Lancado (uma vez) pela proxima troca de frase, com a de antes ainda valendo.
  Object? excecaoAoTrocarFrase;

  /// A troca da frase so' responde quando completar.
  Completer<void>? seguraTrocaDaFrase;

  /// O [fazerBackup] so' responde quando isto completar.
  Completer<void>? seguraBackup;

  @override
  Future<void> trocarFrase(String segredo, String frase) async {
    // o de verdade confere tambem a soma da frase; aqui bastam as 24 palavras da lista
    final limpa = _fraseLimpa(frase);
    final palavras = limpa.split(' ');
    if (palavras.length != 24 ||
        !palavras.every(fraseDeMentira.split(' ').contains)) {
      throw _recusa('guarda.frase_errada');
    }
    _conferir(segredo);
    await seguraTrocaDaFrase?.future;
    _lancar(() => excecaoAoTrocarFrase, () => excecaoAoTrocarFrase = null);
    this.frase = limpa;
  }

  @override
  List<String> completarPalavra(String inicio, int limite) {
    final comeco = paraBusca(inicio.trim());
    return comeco.isEmpty
        ? const []
        : fraseDeMentira
              .split(' ')
              .where((p) => p.startsWith(comeco))
              .take(limite)
              .toList();
  }

  @override
  Future<Uint8List> chaveParaOAparelho() async {
    if (!aberto) throw _fechada;
    if (exemplo) throw const Falha(codigo: 'sessao.demonstracao', esperaS: 0);
    return Uint8List.fromList(List.filled(32, chaveDoBanco));
  }

  @override
  Future<void> abrirComChave(List<int> chave) async {
    const errada = Falha(codigo: 'banco.chave_errada', esperaS: 0);
    if (chave.length != 32) throw errada;
    if (segredo == null) throw _recusa('guarda.ausente');
    if (sumiu) throw _recusa('banco.sumiu');
    if (chave.any((b) => b != chaveDoBanco)) throw errada;
    aberto = true;
    exemplo = false;
  }

  @override
  Future<void> abrirDemonstracao() async {
    // como na ponte: o banco que estava aberto fecha antes
    aberto = false;
    _lancar(() => excecaoNoExemplo, () => excecaoNoExemplo = null);
    _deExemplo = _Dados();
    aberto = true;
    exemplo = true;
  }

  @override
  Future<void> fechar() async {
    aberto = false;
    exemplo = false;
  }

  @override
  Future<List<Espaco>> espacos() async => List.of(_dados.espacos);

  /// Lancado (uma vez) pela proxima entrada nos dados de exemplo.
  Object? excecaoNoExemplo;

  /// Quantas gravacoes ainda dao certo antes de o disco falhar (`null`: nenhuma falha marcada).
  int? gravacoesAntesDeFalhar;

  @override
  Future<List<Espaco>> garantirComeco(
    String nome,
    DadosDaConta conta,
    List<CategoriaDeComeco> categorias,
  ) async {
    final d = _dados;
    // numa transacao so', como o nucleo: a falha nao deixa nada pela metade
    final falta = d.contas.isEmpty || d.categorias.isEmpty;
    if (d.espacos.isNotEmpty && !falta) return List.of(d.espacos);
    _gravar();
    final antes = (d.espacos.length, d.contas.length, d.categorias.length);
    try {
      if (d.espacos.isEmpty) {
        d.espacos.add(
          Espaco(
            id: _novoId(),
            nome: _Regras._nome(nome),
            tipo: TipoDeEspaco.pessoal,
          ),
        );
      }
      final espaco = d.espacos.first.id;
      if (d.contas.isEmpty) _criarConta(espaco, conta);
      if (d.categorias.isEmpty) {
        for (final c in categorias) {
          final mae = _criarCategoria(espaco, c.dados);
          for (final parte in c.partes) {
            _criarCategoria(
              espaco,
              DadosDaCategoria(
                nome: parte,
                natureza: c.dados.natureza,
                pai: mae.id,
                arquivada: false,
                cor: c.dados.cor,
                icone: c.dados.icone,
              ),
            );
          }
        }
      }
    } on Falha {
      d.espacos.length = antes.$1;
      d.contas.length = antes.$2;
      d.categorias.length = antes.$3;
      rethrow;
    }
    return List.of(d.espacos);
  }

  @override
  Future<Espaco> criarEspaco(String nome, TipoDeEspaco tipo) async {
    final d = _dados;
    final espaco = Espaco(id: _novoId(), nome: _Regras._nome(nome), tipo: tipo);
    d.espacos.add(espaco);
    return espaco;
  }

  Conta _montarConta(String id, String espaco, DadosDaConta d) => Conta(
    id: id,
    espaco: espaco,
    dados: DadosDaConta(
      nome: _Regras._nome(d.nome),
      tipo: d.tipo,
      saldoInicial: d.saldoInicial,
      arquivada: d.arquivada,
      cor: _Regras._simbolo(d.cor),
      icone: _Regras._simbolo(d.icone),
      diaFechamento: d.diaFechamento,
      diaVencimento: d.diaVencimento,
      limite: d.limite,
      contaPagamento: d.contaPagamento,
    ),
  );

  Conta _criarConta(String espaco, DadosDaConta dados) {
    final nova = _montarConta(_novoId(), espaco, dados);
    _confereConta(nova);
    _dados.contas.add(nova);
    return nova;
  }

  Categoria _montarCategoria(String id, String espaco, DadosDaCategoria d) =>
      Categoria(
        id: id,
        espaco: espaco,
        dados: DadosDaCategoria(
          nome: _Regras._nome(d.nome),
          natureza: d.natureza,
          pai: d.pai,
          arquivada: d.arquivada,
          cor: _Regras._simbolo(d.cor),
          icone: _Regras._simbolo(d.icone),
        ),
      );

  Categoria _criarCategoria(String espaco, DadosDaCategoria dados) {
    final nova = _montarCategoria(_novoId(), espaco, dados);
    _confereCategoria(nova);
    _dados.categorias.add(nova);
    return nova;
  }

  @override
  Future<List<Conta>> contas(String espaco) async {
    _lancar(() => excecaoNasContas, () => excecaoNasContas = null);
    final lidas = _dados.contas
        .where((c) => c.espaco == espaco && !_dados.excluidos.contains(c.id))
        .toList();
    if (atrasoNasContas > Duration.zero) {
      await Future<void>.delayed(atrasoNasContas);
    }
    return lidas;
  }

  /// A gravacao da conta espera ate' completar.
  Completer<void>? seguraConta;

  @override
  Future<Conta> salvarConta(
    String espaco,
    Conta? antes,
    DadosDaConta dados,
  ) async {
    await seguraConta?.future;
    _gravar();
    if (antes == null) return _criarConta(espaco, dados);
    final atual = _atual(_dados.contas, antes.id, (c) => c.id);
    final (a, g) = (antes.dados, atual.dados);
    final alterada = _montarConta(
      atual.id,
      atual.espaco,
      DadosDaConta(
        nome: _Regras._mudou(dados.nome, a.nome, g.nome),
        tipo: _Regras._mudou(dados.tipo, a.tipo, g.tipo),
        saldoInicial: _Regras._mudou(
          dados.saldoInicial,
          a.saldoInicial,
          g.saldoInicial,
        ),
        arquivada: _Regras._mudou(dados.arquivada, a.arquivada, g.arquivada),
        cor: _Regras._mudou(dados.cor, a.cor, g.cor),
        icone: _Regras._mudou(dados.icone, a.icone, g.icone),
        diaFechamento: _Regras._mudou(
          dados.diaFechamento,
          a.diaFechamento,
          g.diaFechamento,
        ),
        diaVencimento: _Regras._mudou(
          dados.diaVencimento,
          a.diaVencimento,
          g.diaVencimento,
        ),
        limite: _Regras._mudou(dados.limite, a.limite, g.limite),
        contaPagamento: _Regras._mudou(
          dados.contaPagamento,
          a.contaPagamento,
          g.contaPagamento,
        ),
      ),
    );
    if (alterada == atual) return atual;
    if (alterada.dados.tipo == TipoDeConta.cartao &&
        atual.dados.tipo != TipoDeConta.cartao &&
        _guardaMetaOuPagaCartao(atual.id)) {
      throw _recusa('conta.tipo');
    }
    _confereConta(alterada);
    return _dados.contas[_dados.contas.indexOf(atual)] = alterada;
  }

  @override
  Future<List<Categoria>> categorias(String espaco) async => _dados.categorias
      .where((c) => c.espaco == espaco && !_dados.excluidos.contains(c.id))
      .toList();

  @override
  Future<Categoria> salvarCategoria(
    String espaco,
    Categoria? antes,
    DadosDaCategoria dados,
  ) async {
    _gravar();
    if (antes == null) return _criarCategoria(espaco, dados);
    final atual = _atual(_dados.categorias, antes.id, (c) => c.id);
    final (a, g) = (antes.dados, atual.dados);
    final alterada = _montarCategoria(
      atual.id,
      atual.espaco,
      DadosDaCategoria(
        nome: _Regras._mudou(dados.nome, a.nome, g.nome),
        natureza: _Regras._mudou(dados.natureza, a.natureza, g.natureza),
        pai: _Regras._mudou(dados.pai, a.pai, g.pai),
        arquivada: _Regras._mudou(dados.arquivada, a.arquivada, g.arquivada),
        cor: _Regras._mudou(dados.cor, a.cor, g.cor),
        icone: _Regras._mudou(dados.icone, a.icone, g.icone),
      ),
    );
    if (alterada == atual) return atual;
    _confereCategoria(alterada);
    return _dados.categorias[_dados.categorias.indexOf(atual)] = alterada;
  }

  @override
  Movimento _guardar(Movimento movimento) {
    final i = _dados.movimentos.indexWhere((m) => m.id == movimento.id);
    i < 0 ? _dados.movimentos.add(movimento) : _dados.movimentos[i] = movimento;
    return movimento;
  }

  @override
  Future<Movimento> salvarLancamento(
    String espaco,
    Movimento? antes,
    DadosDoLancamento dados,
  ) async {
    _gravar();
    if (antes == null) {
      return _lancarNovo(
        espaco,
        conta: dados.conta,
        categoria: dados.categoria,
        valor: dados.valor,
        data: dados.data,
        descricao: dados.descricao,
      );
    }
    final atual = _atual(
      _dados.movimentos.where((m) => !m.transferencia),
      antes.id,
      (m) => m.id,
    );
    final conta = _Regras._mudou(dados.conta, antes.conta, atual.conta);
    final data = _Regras._mudou(dados.data, antes.data, atual.data);
    final mudouDeLugar = conta != atual.conta || data != atual.data;
    final alterado = Movimento(
      id: atual.id,
      transferencia: false,
      data: _Regras._dia(data),
      valor: _Regras._mudou(dados.valor, antes.valor, atual.valor),
      descricao: _Regras._descricao(
        _Regras._mudou(dados.descricao, antes.descricao, atual.descricao),
      ),
      conta: conta,
      categoria: _Regras._mudou(
        dados.categoria,
        antes.categoria,
        atual.categoria,
      ),
      fatura: mudouDeLugar
          ? _cicloDe(conta)?.faturaDaCompra(data)
          : _faturaQueVale(atual),
      grupo: atual.grupo,
      parcela: atual.parcela,
      parcelas: atual.parcelas,
      recorrencia: atual.recorrencia,
    );
    if (alterado == atual) return atual;
    if (conta != atual.conta) _confereIdentidade(alterado);
    _confereLancamento(_espacoDoMovimento(atual), alterado);
    return _guardar(alterado);
  }

  String _espacoDoMovimento(Movimento m) =>
      _dados.contas.firstWhere((c) => c.id == m.conta).espaco;

  @override
  Movimento _lancarNovo(
    String espaco, {
    required String conta,
    required int valor,
    required String data,
    required String descricao,
    String? categoria,
    String? fatura,
    String? grupo,
    int? parcela,
    int? parcelas,
    String? recorrencia,
  }) {
    final novo = Movimento(
      id: _novoId(),
      transferencia: false,
      data: _Regras._dia(data),
      valor: valor,
      descricao: _Regras._descricao(descricao),
      conta: conta,
      categoria: categoria,
      fatura: fatura == null
          ? _cicloDe(conta)?.faturaDaCompra(data)
          : _Regras._mesBom(fatura),
      grupo: grupo,
      parcela: parcela,
      parcelas: parcelas,
      recorrencia: recorrencia,
    );
    _confereLancamento(espaco, novo);
    return _guardar(novo);
  }

  _Ciclo? _cicloDe(String conta) {
    final dados = _dados.contas.where((c) => c.id == conta).firstOrNull?.dados;
    final fecha = dados?.diaFechamento;
    final vence = dados?.diaVencimento;
    if (dados?.tipo != TipoDeConta.cartao || fecha == null || vence == null) {
      return null;
    }
    return _Ciclo(fecha, vence);
  }

  @override
  Future<Movimento> salvarTransferencia(
    String espaco,
    Movimento? antes,
    DadosDaTransferencia dados,
  ) async {
    _gravar();
    if (antes == null) {
      final nova = Movimento(
        id: _novoId(),
        transferencia: true,
        data: _Regras._dia(dados.data),
        valor: dados.valor,
        descricao: _Regras._descricao(dados.descricao),
        conta: dados.origem,
        destino: dados.destino,
      );
      _confereTransferencia(espaco, nova);
      return _guardar(nova);
    }
    final atual = _atual(
      _dados.movimentos.where((m) => m.transferencia),
      antes.id,
      (m) => m.id,
    );
    final alterada = Movimento(
      id: atual.id,
      transferencia: true,
      data: _Regras._dia(_Regras._mudou(dados.data, antes.data, atual.data)),
      valor: _Regras._mudou(dados.valor, antes.valor, atual.valor),
      descricao: _Regras._descricao(
        _Regras._mudou(dados.descricao, antes.descricao, atual.descricao),
      ),
      conta: _Regras._mudou(dados.origem, antes.conta, atual.conta),
      destino: _Regras._mudou<String?>(
        dados.destino,
        antes.destino,
        atual.destino,
      ),
    );
    if (alterada == atual) return atual;
    if (alterada.conta != atual.conta || alterada.destino != atual.destino) {
      _confereIdentidade(alterada);
    }
    _confereTransferencia(_espacoDoMovimento(atual), alterada);
    return _guardar(alterada);
  }

  @override
  Future<void> excluir(TipoDeRegistro tipo, String id) async {
    _gravar();
    if (!_existe(tipo, id) || !_estaVivo(id)) {
      throw _recusa('registro.nao_encontrado');
    }
    if (_emUso(tipo, id)) throw _recusa('registro.em_uso');
    _anotarAlteracao(id);
    _dados.excluidos.add(id);
  }

  /// O registro some sem a conferencia de uso, como num banco de antes dela.
  void excluirSemConferir(String id) => _dados.excluidos.add(id);

  @override
  Future<void> restaurar(TipoDeRegistro tipo, String id) async {
    _gravar();
    _restaurar(tipo, id);
  }

  void _restaurar(TipoDeRegistro tipo, String id) {
    if (!_existe(tipo, id)) throw _recusa('registro.nao_encontrado');
    if (!_estaVivo(id) &&
        (tipo == TipoDeRegistro.lancamento ||
            tipo == TipoDeRegistro.transferencia)) {
      _confereIdentidade(_dados.movimentos.firstWhere((m) => m.id == id));
    }
    _confereDeNovo(tipo, id);
    if (_dados.excluidos.remove(id)) _anotarAlteracao(id);
  }

  bool _daCategoria(String? categoria, String filtro) {
    if (categoria == null) return false;
    if (categoria == filtro) return true;
    return _dados.categorias.any(
      (c) => c.id == categoria && c.dados.pai == filtro,
    );
  }

  String _palheiro(Movimento m) {
    String conta(String? id) =>
        _dados.contas.where((c) => c.id == id).firstOrNull?.dados.nome ?? '';
    final categoria = _dados.categorias
        .where((c) => c.id == m.categoria)
        .firstOrNull;
    final mae = _dados.categorias
        .where((c) => c.id == categoria?.dados.pai)
        .firstOrNull;
    return paraBusca(
      [
        m.descricao,
        conta(m.conta),
        conta(m.destino),
        categoria?.dados.nome ?? '',
        mae?.dados.nome ?? '',
      ].join(' '),
    );
  }

  @override
  Future<List<Movimento>> movimentos(
    String espaco,
    FiltroDeMovimentos filtro,
  ) async {
    _lancar(() => excecaoNosMovimentos, () => excecaoNosMovimentos = null);
    for (final dia in [filtro.de, filtro.ate, filtro.depoisDaData]) {
      if (dia != null) _Regras._dia(dia);
    }
    final palavras = paraBusca(filtro.texto ?? '')
        .split(RegExp(r'\s+'))
        .where((p) => p.isNotEmpty)
        .toList();
    bool passa(Movimento m) {
      if (_dados.excluidos.contains(m.id)) return false;
      if (filtro.de != null && m.data.compareTo(filtro.de!) < 0) return false;
      if (filtro.ate != null && m.data.compareTo(filtro.ate!) > 0) return false;
      if (filtro.conta != null &&
          m.conta != filtro.conta &&
          m.destino != filtro.conta) {
        return false;
      }
      if (filtro.categoria != null &&
          !_daCategoria(m.categoria, filtro.categoria!)) {
        return false;
      }
      final sentido = m.transferencia
          ? SentidoDoMovimento.transferencia
          : (m.valor > 0
                ? SentidoDoMovimento.entrada
                : SentidoDoMovimento.saida);
      if (filtro.sentido != null && filtro.sentido != sentido) return false;
      final palheiro = _palheiro(m);
      if (!palavras.every(palheiro.contains)) return false;
      final data = filtro.depoisDaData;
      final id = filtro.depoisDoId;
      if (data != null && id != null) {
        final c = m.data.compareTo(data);
        if (c > 0 || (c == 0 && m.id.compareTo(id) >= 0)) return false;
      }
      return true;
    }

    final achados = _movimentosDe(espaco).where(passa).toList()
      ..sort((a, b) {
        final c = b.data.compareTo(a.data);
        return c != 0 ? c : b.id.compareTo(a.id);
      });
    return achados
        .take(filtro.limite == 0 ? 500 : min(filtro.limite, 500))
        .toList();
  }

  @override
  Future<Posicao> posicao(String espaco, {String? ate}) async {
    if (ate != null) _Regras._dia(ate);
    final vivos = _dados.movimentos.where(
      (m) =>
          !_dados.excluidos.contains(m.id) &&
          (ate == null || m.data.compareTo(ate) <= 0),
    );
    final saldos = [
      for (final conta in await contas(espaco))
        SaldoDaConta(
          conta: conta,
          saldo:
              conta.dados.saldoInicial +
              vivos.fold(0, (soma, m) {
                if (!m.transferencia) {
                  return soma + (m.conta == conta.id ? m.valor : 0);
                }
                if (m.conta == conta.id) return soma - m.valor;
                if (m.destino == conta.id) return soma + m.valor;
                return soma;
              }),
        ),
    ];
    return Posicao(
      contas: saldos,
      total: saldos.fold(0, (soma, s) => soma + s.saldo),
    );
  }

  @override
  Future<Totais> totais(String espaco, String de, String ate) async {
    _Regras._dia(de);
    _Regras._dia(ate);
    var entradas = 0;
    var saidas = 0;
    for (final m in _movimentosDe(espaco)) {
      if (m.transferencia || _dados.excluidos.contains(m.id)) continue;
      if (m.data.compareTo(de) < 0 || m.data.compareTo(ate) > 0) continue;
      m.valor > 0 ? entradas += m.valor : saidas += m.valor;
    }
    if (atrasoNosTotais > Duration.zero) {
      await Future<void>.delayed(atrasoNosTotais);
    }
    return Totais(entradas: entradas, saidas: saidas);
  }

  @override
  Future<Habitos> habitos(String espaco) async {
    if (erroNosHabitos case final erro?) throw erro;
    return _habitos(espaco);
  }

  /// Quanto o [interpretar] demora: o nucleo de verdade responde por outra thread, e um toque pode chegar antes.
  Duration atrasoAoInterpretar = Duration.zero;

  @override
  Future<Rascunho> interpretar(
    String espaco,
    String linha, {
    bool comValor = false,
    bool comConta = false,
  }) async {
    _lancar(() => excecaoAoInterpretar, () => excecaoAoInterpretar = null);
    if (atrasoAoInterpretar > Duration.zero) {
      await Future<void>.delayed(atrasoAoInterpretar);
    }
    return _interpretar(espaco, linha, comValor: comValor, comConta: comConta);
  }

  @override
  Future<Cartao> cartao(String conta, String hoje) =>
      _cartaoCom(conta, hoje, const {});

  /// O cartao com o que as contas fixas ainda vao por em cada fatura ([previsto], positivo = a pagar).
  Future<Cartao> _cartaoCom(
    String conta,
    String hoje,
    Map<String, int> previsto,
  ) async {
    _Regras._dia(hoje);
    final achada = _atual(_dados.contas, conta, (c) => c.id);
    final ciclo = _cicloDe(conta);
    if (ciclo == null) throw const Falha(codigo: 'cartao.fatura', esperaS: 0);
    final vivos = _dados.movimentos.where(
      (m) => !_dados.excluidos.contains(m.id),
    );
    final porFatura = <String, int>{ciclo.faturaDaCompra(hoje): 0};
    final transferidos = <String, int>{};
    // o pagamento marcado para depois de hoje fica com a fatura como agendado: ainda nao pagou nada
    var credito = achada.dados.saldoInicial;
    var marcado = 0;
    for (final m in vivos) {
      if (m.transferencia) {
        if (m.destino == conta) {
          m.data.compareTo(hoje) > 0 ? marcado += m.valor : credito += m.valor;
        }
        if (m.conta == conta) {
          // o saque e' como uma compra: entra na fatura do dia dele
          final mes = ciclo.faturaDaCompra(m.data);
          porFatura[mes] = (porFatura[mes] ?? 0) + m.valor;
          transferidos[mes] = (transferidos[mes] ?? 0) + m.valor;
        }
      } else if (m.conta == conta) {
        final mes = m.fatura ?? ciclo.faturaDaCompra(m.data);
        porFatura[mes] = (porFatura[mes] ?? 0) - m.valor;
      }
    }
    previsto.forEach((mes, valor) {
      porFatura[mes] = (porFatura[mes] ?? 0) + valor;
    });
    final futuro = marcado;
    final faturas = <Fatura>[];
    for (final mes in porFatura.keys.toList()..sort()) {
      final valor = porFatura[mes]!;
      final devido = valor < 0 ? 0 : valor;
      final pago = credito.clamp(0, devido);
      credito = credito - pago - (valor < 0 ? valor : 0);
      final agendado = marcado.clamp(0, devido - pago);
      marcado -= agendado;
      final restante = devido - pago - agendado;
      final fechamento = ciclo.fechamento(mes);
      final vencimento = ciclo.vencimento(mes);
      final situacao = hoje.compareTo(fechamento) < 0
          ? SituacaoDaFatura.aberta
          : pago == devido
          ? SituacaoDaFatura.paga
          : hoje.compareTo(vencimento) <= 0
          ? SituacaoDaFatura.fechada
          : SituacaoDaFatura.vencida;
      faturas.add(
        Fatura(
          mes: mes,
          fechamento: fechamento,
          vencimento: vencimento,
          valor: valor,
          transferido: transferidos[mes] ?? 0,
          pago: pago,
          agendado: agendado,
          restante: restante,
          situacao: situacao,
        ),
      );
    }
    final limite = achada.dados.limite;
    final saldo = (await posicao(achada.espaco)).contas
        .firstWhere((s) => s.conta.id == conta)
        .saldo;
    return Cartao(
      conta: achada,
      diaFechamento: ciclo.fecha,
      diaVencimento: ciclo.vence,
      disponivel: limite == null ? null : limite + saldo - futuro,
      faturas: faturas,
    );
  }

  @override
  Future<List<Movimento>> lancamentosDaFatura(String conta, String mes) async {
    final atraso = atrasoNaFatura?.call(mes) ?? Duration.zero;
    if (atraso > Duration.zero) await Future<void>.delayed(atraso);
    if (faturasQueFalham.contains(mes)) {
      throw const Falha(codigo: 'banco.falha', esperaS: 0);
    }
    _Regras._mesBom(mes);
    _atual(_dados.contas, conta, (c) => c.id);
    final ciclo = _cicloDe(conta);
    if (ciclo == null) throw const Falha(codigo: 'cartao.fatura', esperaS: 0);
    return _dados.movimentos
        .where(
          (m) =>
              !_dados.excluidos.contains(m.id) &&
              !m.transferencia &&
              m.conta == conta &&
              (m.fatura ?? ciclo.faturaDaCompra(m.data)) == mes,
        )
        .toList()
      ..sort((a, b) {
        final c = b.data.compareTo(a.data);
        return c != 0 ? c : b.id.compareTo(a.id);
      });
  }

  @override
  Future<List<Movimento>> parcelar(
    String espaco,
    DadosDoLancamento dados,
    int parcelas,
  ) async {
    _gravar();
    _Regras._dia(dados.data);
    if (parcelas < 2 || parcelas > 120) {
      throw const Falha(codigo: 'lancamento.parcela', esperaS: 0);
    }
    if (dados.valor != 0 && dados.valor.abs() < parcelas) {
      throw const Falha(codigo: 'lancamento.parcela', esperaS: 0);
    }
    _contaViva(espaco, dados.conta);
    // recusa antes da primeira parcela: todas ou nenhuma
    if (dados.valor == 0) throw _recusa('lancamento.valor_zero');
    // o limite e' de cada parcela; a primeira e' a maior
    _Regras._noLimite((dados.valor.abs() + parcelas - 1) ~/ parcelas);
    _Regras._descricao(dados.descricao);
    if (dados.categoria case final categoria?) {
      _categoriaViva(espaco, categoria);
    }
    final primeira = _cicloDe(dados.conta)?.faturaDaCompra(dados.data);
    final grupo = _novoId();
    final sinal = dados.valor < 0 ? -1 : 1;
    final total = dados.valor.abs();
    final base = total ~/ parcelas;
    final sobra = total % parcelas;
    final compra = _meses(dados.data.substring(0, 7));
    final dia = int.parse(dados.data.substring(8, 10));
    return [
      for (var k = 0; k < parcelas; k++)
        _lancarNovo(
          espaco,
          conta: dados.conta,
          categoria: dados.categoria,
          valor: sinal * (base + (k < sobra ? 1 : 0)),
          data: _iso(_diaDoMes(compra + k, dia)),
          descricao: dados.descricao,
          fatura: primeira == null ? null : _mes(_meses(primeira) + k),
          grupo: grupo,
          parcela: k + 1,
          parcelas: parcelas,
        ),
    ];
  }

  @override
  Future<List<String>> excluirCompra(String grupo) async {
    _gravar();
    final vivas = _dados.movimentos
        .where((m) => m.grupo == grupo && !_dados.excluidos.contains(m.id))
        .map((m) => m.id)
        .toList();
    if (vivas.isEmpty) {
      throw const Falha(codigo: 'registro.nao_encontrado', esperaS: 0);
    }
    _dados.excluidos.addAll(vivas);
    return vivas;
  }

  @override
  Future<void> restaurarCompra(List<String> parcelas) async {
    _gravar();
    final antes = Set.of(_dados.excluidos);
    try {
      for (final id in parcelas) {
        _restaurar(TipoDeRegistro.lancamento, id);
      }
    } on Falha {
      // todas ou nenhuma
      _dados.excluidos.addAll(antes);
      rethrow;
    }
  }

  @override
  Future<List<ContaFixa>> contasFixas(String espaco) async {
    final falha = falhaNasFixas;
    if (falha != null) throw Falha(codigo: falha, esperaS: 0);
    return _dados.fixas
        .where((f) => !_dados.excluidos.contains(f.id))
        .where(
          (f) => _dados.contas.any(
            (c) => c.id == f.dados.conta && c.espaco == espaco,
          ),
        )
        .toList();
  }

  @override
  Future<ContaFixa> salvarContaFixa(
    String espaco,
    ContaFixa? antes,
    DadosDaContaFixa dados,
  ) async {
    _gravar();
    ContaFixa montar(String id, DadosDaContaFixa d) {
      final fim = d.fim;
      return ContaFixa(
        id: id,
        dados: DadosDaContaFixa(
          conta: d.conta,
          categoria: d.categoria,
          valor: d.valor,
          descricao: _Regras._descricao(d.descricao),
          frequencia: d.frequencia,
          intervalo: d.intervalo,
          dia: d.dia,
          inicio: _Regras._dia(d.inicio),
          fim: fim == null ? null : _Regras._dia(fim),
        ),
      );
    }

    if (antes == null) {
      final nova = montar(_novoId(), dados);
      _confereFixa(espaco, nova.dados);
      _dados.espacoDe[nova.id] = espaco;
      _cadastrarAgora(nova.id);
      _dados.fixas.add(nova);
      return nova;
    }
    final atual = _atual(_dados.fixas, antes.id, (f) => f.id);
    final (a, g) = (antes.dados, atual.dados);
    final alterada = montar(
      atual.id,
      DadosDaContaFixa(
        conta: _Regras._mudou(dados.conta, a.conta, g.conta),
        categoria: _Regras._mudou(dados.categoria, a.categoria, g.categoria),
        valor: _Regras._mudou(dados.valor, a.valor, g.valor),
        descricao: _Regras._mudou(dados.descricao, a.descricao, g.descricao),
        frequencia: _Regras._mudou(
          dados.frequencia,
          a.frequencia,
          g.frequencia,
        ),
        intervalo: _Regras._mudou(dados.intervalo, a.intervalo, g.intervalo),
        dia: _Regras._mudou(dados.dia, a.dia, g.dia),
        inicio: _Regras._mudou(dados.inicio, a.inicio, g.inicio),
        fim: _Regras._mudou(dados.fim, a.fim, g.fim),
      ),
    );
    if (alterada == atual) return atual;
    _confereFixa(_dados.espacoDe[atual.id]!, alterada.dados);
    if (mudaASequencia(atual.dados, alterada.dados)) {
      _cadastrarAgora(atual.id);
    } else {
      _manterOQueEDevido(atual, alterada.dados);
    }
    return _dados.fixas[_dados.fixas.indexOf(atual)] = alterada;
  }

  /// A conta fixa conta a partir da vespera de hoje: a recem cadastrada e a que mudou de repeticao.
  void _cadastrarAgora(String fixa) {
    if (relogio case final agora?) {
      final dia = agora().toUtc();
      _dados.cadastros[fixa] = _iso(
        DateTime.utc(dia.year, dia.month, dia.day - 1),
      );
    }
  }

  /// O corte do cadastro e' por dia, e o que se deve e' por competencia (`cadastro_com_o_dia_novo` do nucleo).
  void _manterOQueEDevido(ContaFixa antes, DadosDaContaFixa nova) {
    final corte = _dados.cadastros[antes.id];
    final agora = relogio;
    if (corte == null || agora == null) return;
    final hoje = _iso(agora().toUtc());
    if (corte.compareTo(hoje) > 0) return;
    String diaSeguinte(String dia, int dias) {
      final d = _data(dia);
      return _iso(DateTime.utc(d.year, d.month, d.day + dias));
    }

    final novas = {
      for (final (c, d) in _ocorrencias(
        nova,
        '0001-01-01',
        diaSeguinte(hoje, 14 * 366),
      ))
        c: d,
    };
    final devida = _ocorrencias(
      antes.dados,
      corte,
      diaSeguinte(corte, 13 * 366),
    ).firstOrNull;
    final paga = _ocorrencias(
      antes.dados,
      '0001-01-01',
      diaSeguinte(corte, -1),
    ).lastOrNull;
    final dePagar = novas[devida?.$1];
    final jaPaga = novas[paga?.$1];
    if (dePagar != null && dePagar.compareTo(corte) < 0) {
      _dados.cadastros[antes.id] = dePagar;
    } else if (jaPaga != null &&
        jaPaga.compareTo(corte) >= 0 &&
        jaPaga.compareTo(diaSeguinte(hoje, -1)) < 0) {
      _dados.cadastros[antes.id] = diaSeguinte(jaPaga, 1);
    }
  }

  /// As ocorrencias da regra entre as duas datas (as duas entram): (competencia, dia).
  List<(String, String)> _ocorrencias(
    DadosDaContaFixa r,
    String de,
    String ate,
  ) {
    final saida = <(String, String)>[];
    final inicio = _data(r.inicio);
    final fim = r.fim;
    bool dentro(DateTime d) {
      final iso = _iso(d);
      return iso.compareTo(de) >= 0 &&
          iso.compareTo(ate) <= 0 &&
          (fim == null || iso.compareTo(fim) <= 0);
    }

    final limite = _data(ate);
    switch (r.frequencia) {
      case Frequencia.semanal:
        for (
          var d = inicio;
          !d.isAfter(limite);
          d = d.add(Duration(days: 7 * r.intervalo))
        ) {
          if (dentro(d)) saida.add((_iso(d), _iso(d)));
        }
      case Frequencia.mensal:
        final dia = r.dia ?? inicio.day;
        for (var m = _meses(r.inicio.substring(0, 7)); ; m += r.intervalo) {
          final d = _diaDoMes(m, dia);
          if (d.isAfter(limite)) break;
          if (dentro(d) && !d.isBefore(inicio)) saida.add((_mes(m), _iso(d)));
        }
      case Frequencia.anual:
        final dia = r.dia ?? inicio.day;
        for (var a = inicio.year; ; a += r.intervalo) {
          final d = _diaDoMes(a * 12 + inicio.month - 1, dia);
          if (d.isAfter(limite)) break;
          if (dentro(d) && !d.isBefore(inicio)) saida.add(('$a', _iso(d)));
        }
    }
    return saida;
  }

  /// O relogio do cadastro das contas fixas. O que venceu antes da vespera do cadastro nao vira prevista. Desligado
  /// (`null`), a conta fixa vale desde o inicio dela: a data do teste nao depende do dia em que ele roda.
  DateTime Function()? relogio;

  /// Os periodos que as telas pediram em [previstas], na ordem (o plano as conta por dentro).
  final pedidosDePrevistas = <(String, String)>[];

  @override
  Future<List<Prevista>> previstas(
    String espaco,
    String de,
    String ate,
    String hoje,
  ) {
    pedidosDePrevistas.add((de, ate));
    return _previstas(espaco, de, ate, hoje);
  }

  Future<List<Prevista>> _previstas(
    String espaco,
    String de,
    String ate,
    String hoje,
  ) async {
    final falha = falhaNasPrevistas;
    if (falha != null) throw Falha(codigo: falha, esperaS: 0);
    for (final dia in [de, ate, hoje]) {
      _Regras._dia(dia);
    }
    final saida = <Prevista>[];
    for (final fixa in await contasFixas(espaco)) {
      final nasceu = _dados.cadastros[fixa.id];
      final desde =
          nasceu != null &&
              nasceu.compareTo(hoje) <= 0 &&
              nasceu.compareTo(de) > 0
          ? nasceu
          : de;
      for (final (competencia, data) in _ocorrencias(fixa.dados, desde, ate)) {
        if (_resolvida(fixa.id, competencia)) continue;
        saida.add(
          Prevista(
            fixa: fixa,
            competencia: competencia,
            data: data,
            atrasada: data.compareTo(hoje) < 0,
          ),
        );
      }
    }
    return saida..sort((a, b) {
      final c = a.data.compareTo(b.data);
      return c != 0 ? c : a.fixa.id.compareTo(b.fixa.id);
    });
  }

  @override
  bool _temCompetencia(String fixa, String competencia) => _dados.fixas
      .where((f) => f.id == fixa)
      .any(
        (f) => _ocorrencias(
          f.dados,
          '0001-01-01',
          '9999-12-31',
        ).any((o) => o.$1 == competencia),
      );

  (ContaFixa, String) _ocorrencia(String fixa, String competencia) {
    final achada = _dados.fixas
        .where((f) => f.id == fixa && !_dados.excluidos.contains(f.id))
        .firstOrNull;
    if (achada == null) {
      throw const Falha(codigo: 'registro.nao_encontrado', esperaS: 0);
    }
    final data = _ocorrencias(
      achada.dados,
      '0001-01-01',
      '9999-12-31',
    ).where((o) => o.$1 == competencia).firstOrNull?.$2;
    if (data == null) {
      throw const Falha(codigo: 'recorrencia.competencia', esperaS: 0);
    }
    return (achada, data);
  }

  @override
  Future<Movimento> confirmar(
    String fixa,
    String competencia,
    AjusteDaPrevista ajuste,
  ) async {
    _gravar();
    final (achada, data) = _ocorrencia(fixa, competencia);
    final movimento = _lancarNovo(
      _dados.espacoDe[fixa]!,
      conta: ajuste.conta ?? achada.dados.conta,
      categoria: achada.dados.categoria,
      valor: ajuste.valor ?? achada.dados.valor,
      data: ajuste.data ?? data,
      descricao: achada.dados.descricao,
      recorrencia: fixa,
    );
    if (_resolvida(fixa, competencia)) {
      _dados.movimentos.removeLast();
      throw _recusa('recorrencia.ja_resolvida');
    }
    _dados.resolucoes.add(
      _Resolucao(movimento.id, fixa, competencia, pulo: false),
    );
    return movimento;
  }

  /// O pulo e a recuperacao pela frase esperam ate' completar.
  Completer<void>? seguraPular;
  Completer<void>? seguraRecuperar;

  @override
  Future<String> pular(String fixa, String competencia) async {
    await seguraPular?.future;
    _gravar();
    _ocorrencia(fixa, competencia);
    if (_resolvida(fixa, competencia)) {
      throw _recusa('recorrencia.ja_resolvida');
    }
    final id = _novoId();
    _dados.resolucoes.add(_Resolucao(id, fixa, competencia, pulo: true));
    return id;
  }

  /// O que [sugestoesDeFixas] devolve: o teste preenche.
  List<SugestaoDeFixa> sugestoes = [];

  @override
  Future<List<SugestaoDeFixa>> sugestoesDeFixas(
    String espaco,
    String hoje,
  ) async {
    final fixas = await contasFixas(espaco);
    // como o nucleo: o que ja' tem conta fixa viva com a mesma conta e a mesma descricao nao e' sugerido
    return sugestoes
        .where(
          (s) => !fixas.any(
            (f) =>
                f.dados.conta == s.conta &&
                paraBusca(f.dados.descricao) == paraBusca(s.descricao),
          ),
        )
        .toList();
  }

  // ------------------------------------------------------------ plano do mes e metas (regras do nucleo)

  @override
  Future<List<Teto>> tetos(String espaco) async => _tetosDe(espaco);

  List<Teto> _tetosDe(String espaco) =>
      _dados.tetos
          .where((t) => _estaVivo(t.id) && _doEspaco(t.id, espaco))
          .toList()
        ..sort((a, b) {
          final c = a.desde.compareTo(b.desde);
          return c != 0 ? c : _ordemDe(a.id).compareTo(_ordemDe(b.id));
        });

  int _ordemDe(String id) => _dados.alteracoes[id] ?? 0;

  void _anotarAlteracao(String id) =>
      _dados.alteracoes[id] = ++_dados.importados.relogio;

  @override
  Future<Teto> definirTeto(
    String espaco,
    String? categoria,
    int? valor,
    String desde,
  ) async {
    _gravar();
    _Regras._mesBom(desde);
    final i = _dados.tetos.lastIndexWhere(
      (t) =>
          _estaVivo(t.id) &&
          _doEspaco(t.id, espaco) &&
          t.categoria == categoria &&
          t.desde == desde,
    );
    final teto = Teto(
      id: i < 0 ? _novoId() : _dados.tetos[i].id,
      categoria: categoria,
      valor: valor,
      desde: desde,
    );
    if (i >= 0 && _dados.tetos[i] == teto) return teto;
    _confereTeto(espaco, teto);
    _dados.espacoDe[teto.id] = espaco;
    _anotarAlteracao(teto.id);
    i < 0 ? _dados.tetos.add(teto) : _dados.tetos[i] = teto;
    return teto;
  }

  @override
  Future<List<Meta>> metas(String espaco) async =>
      _dados.metas
          .where((m) => _estaVivo(m.id) && _doEspaco(m.id, espaco))
          .toList()
        ..sort((a, b) {
          for (final c in [
            a.dados.prazo.compareTo(b.dados.prazo),
            a.dados.nome.compareTo(b.dados.nome),
          ]) {
            if (c != 0) return c;
          }
          return a.id.compareTo(b.id);
        });

  @override
  Future<Meta> salvarMeta(String espaco, Meta? antes, DadosDaMeta dados) async {
    _gravar();
    Meta montar(String id, DadosDaMeta d) => Meta(
      id: id,
      dados: DadosDaMeta(
        nome: _Regras._nome(d.nome),
        alvo: d.alvo,
        inicio: d.inicio,
        prazo: d.prazo,
        conta: d.conta,
        cor: _Regras._simbolo(d.cor),
        icone: _Regras._simbolo(d.icone),
      ),
    );
    _Regras._mesBom(dados.inicio);
    _Regras._mesBom(dados.prazo);
    if (antes == null) {
      final nova = montar(_novoId(), dados);
      _confereMeta(espaco, nova);
      _dados.espacoDe[nova.id] = espaco;
      _dados.metas.add(nova);
      return nova;
    }
    final atual = _atual(_dados.metas, antes.id, (m) => m.id);
    final (a, g) = (antes.dados, atual.dados);
    final alterada = montar(
      atual.id,
      DadosDaMeta(
        nome: _Regras._mudou(dados.nome, a.nome, g.nome),
        alvo: _Regras._mudou(dados.alvo, a.alvo, g.alvo),
        inicio: _Regras._mudou(dados.inicio, a.inicio, g.inicio),
        prazo: _Regras._mudou(dados.prazo, a.prazo, g.prazo),
        conta: _Regras._mudou(dados.conta, a.conta, g.conta),
        cor: _Regras._mudou(dados.cor, a.cor, g.cor),
        icone: _Regras._mudou(dados.icone, a.icone, g.icone),
      ),
    );
    if (alterada == atual) return atual;
    _confereMeta(_dados.espacoDe[atual.id]!, alterada);
    return _dados.metas[_dados.metas.indexOf(atual)] = alterada;
  }

  /// O saldo da conta ate' o dia (ele entra).
  int _saldoAte(String conta, String ate) {
    final dados = _dados.contas.where((c) => c.id == conta).firstOrNull;
    var saldo = dados?.dados.saldoInicial ?? 0;
    for (final m in _dados.movimentos) {
      if (_dados.excluidos.contains(m.id) || m.data.compareTo(ate) > 0) {
        continue;
      }
      if (!m.transferencia) {
        if (m.conta == conta) saldo += m.valor;
      } else if (m.conta == conta) {
        saldo -= m.valor;
      } else if (m.destino == conta) {
        saldo += m.valor;
      }
    }
    return saldo;
  }

  @override
  Future<PlanoDoMes> plano(String espaco, String hoje) async {
    _Regras._dia(hoje);
    final mes = hoje.substring(0, 7);
    final de = '$mes-01';
    final ate = _iso(
      DateTime.utc(
        int.parse(hoje.substring(0, 4)),
        int.parse(hoje.substring(5, 7)) + 1,
        0,
      ),
    );
    final vivas = _dados.categorias.where(
      (c) => c.espaco == espaco && _estaVivo(c.id),
    );
    Categoria? daMae(String? id) {
      final c = vivas.where((c) => c.id == id).firstOrNull;
      if (c == null) return null;
      return vivas.where((m) => m.id == c.dados.pai).firstOrNull ?? c;
    }

    int? vigente(String? categoria) {
      // a lista vem do mes mais antigo e, no mesmo mes, do alterado antes: o ultimo que serve vale
      final achado = _tetosDe(espaco)
          .where((t) => t.categoria == categoria && t.desde.compareTo(mes) <= 0)
          .lastOrNull;
      return achado?.valor;
    }

    var entradasLancadas = 0;
    final lancado = <String?, int>{};
    final previsto = <String?, int>{};
    for (final m in _movimentosDe(espaco)) {
      if (m.transferencia || _dados.excluidos.contains(m.id)) continue;
      if (m.data.compareTo(de) < 0 || m.data.compareTo(ate) > 0) continue;
      final mae = daMae(m.categoria);
      final renda = mae == null
          ? m.valor > 0
          : mae.dados.natureza == NaturezaDaCategoria.receita;
      if (renda) {
        entradasLancadas += m.valor;
      } else {
        lancado[mae?.id] = (lancado[mae?.id] ?? 0) - m.valor;
      }
    }
    var entradasPrevistas = 0;
    for (final p in await _previstas(espaco, '1900-01-01', ate, hoje)) {
      final valor = p.fixa.dados.valor;
      // como o lancamento que a confirmacao grava: pela natureza da categoria, sem ela pelo sinal
      final mae = daMae(p.fixa.dados.categoria);
      final renda = mae == null
          ? valor > 0
          : mae.dados.natureza == NaturezaDaCategoria.receita;
      if (renda) {
        if (!p.atrasada) entradasPrevistas += valor;
      } else {
        previsto[mae?.id] = (previsto[mae?.id] ?? 0) - valor;
      }
    }
    final gastos = <GastoDeCategoria>[];
    final maes = [
      for (final c in vivas)
        if (c.dados.pai == null) c.id,
    ];
    for (final categoria in [...maes, null]) {
      final teto = categoria == null ? null : vigente(categoria);
      final l = lancado[categoria] ?? 0;
      final p = previsto[categoria] ?? 0;
      if (teto != null || l != 0 || p != 0) {
        gastos.add(
          GastoDeCategoria(
            categoria: categoria,
            teto: teto,
            lancado: l,
            previsto: p,
          ),
        );
      }
    }
    final vespera = _iso(
      DateTime.utc(
        int.parse(hoje.substring(0, 4)),
        int.parse(hoje.substring(5, 7)),
        0,
      ),
    );
    return calcularPlano(
      EntradaDePlano(
        hoje: hoje,
        teto: vigente(null),
        entradasLancadas: entradasLancadas,
        entradasPrevistas: entradasPrevistas,
        categorias: gastos,
        metas: [
          for (final m in await metas(espaco))
            MetaDePlano(
              meta: m.id,
              alvo: m.dados.alvo,
              inicio: m.dados.inicio,
              prazo: m.dados.prazo,
              saldoAnterior: _saldoAte(m.dados.conta, vespera),
              saldoHoje: _saldoAte(m.dados.conta, hoje),
            ),
        ],
      ),
    );
  }

  /// Quantas vezes a projecao foi pedida: a leitura mais cara, que a tela escondida nao faz.
  int projecoes = 0;

  @override
  Future<List<DiaProjetado>> projecao(
    String espaco,
    String hoje,
    String fim,
  ) async {
    _lancar(() => excecaoNaProjecao, () => excecaoNaProjecao = null);
    projecoes++;
    _Regras._dia(hoje);
    _Regras._dia(fim);
    if (fim.compareTo(hoje) < 0) return [];
    final maisLonge = _iso(_data(hoje).add(const Duration(days: 400)));
    final ate = fim.compareTo(maisLonge) < 0 ? fim : maisLonge;
    final contas = {for (final c in await this.contas(espaco)) c.id: c};
    bool caixa(String? id) =>
        contas[id] != null && contas[id]!.dados.tipo != TipoDeConta.cartao;
    final saldos = (await posicao(espaco)).contas;
    final dias = <String, (int, int)>{};
    void somar(String dia, int valor) {
      final d = dia.compareTo(hoje) < 0 ? hoje : dia;
      final par = dias[d] ?? (0, 0);
      dias[d] = valor > 0 ? (par.$1 + valor, par.$2) : (par.$1, par.$2 + valor);
    }

    var inicial = 0;
    for (final s in saldos.where((s) => caixa(s.conta.id))) {
      inicial += s.saldo;
    }
    // o que tem data depois de hoje nao entra no saldo de hoje
    for (final m in _dados.movimentos) {
      if (_dados.excluidos.contains(m.id) || m.data.compareTo(hoje) <= 0) {
        continue;
      }
      if (!m.transferencia) {
        if (caixa(m.conta)) {
          inicial -= m.valor;
          if (m.data.compareTo(ate) <= 0) somar(m.data, m.valor);
        }
        continue;
      }
      final sai = caixa(m.conta) && !caixa(m.destino);
      final entra = !caixa(m.conta) && caixa(m.destino);
      if (sai) inicial += m.valor;
      if (entra) inicial -= m.valor;
      if (m.data.compareTo(ate) > 0) continue;
      if (sai) somar(m.data, -m.valor);
      if (entra) somar(m.data, m.valor);
    }
    final nasFaturas = <String, Map<String, int>>{};
    // como o nucleo: todas as atrasadas; a entrada atrasada nao pesa
    for (final p in await _previstas(espaco, '1900-01-01', ate, hoje)) {
      if (p.atrasada && p.fixa.dados.valor > 0) continue;
      final conta = contas[p.fixa.dados.conta];
      if (conta == null) continue;
      if (caixa(conta.id)) {
        somar(p.data, p.fixa.dados.valor);
      } else {
        final ciclo = _cicloDe(conta.id);
        if (ciclo == null) continue;
        final mes = ciclo.faturaDaCompra(p.data);
        final doCartao = nasFaturas[conta.id] ??= {};
        doCartao[mes] = (doCartao[mes] ?? 0) - p.fixa.dados.valor;
      }
    }
    for (final conta in contas.values) {
      if (_cicloDe(conta.id) == null) continue;
      final previsto = nasFaturas[conta.id] ?? const {};
      for (final f in (await _cartaoCom(conta.id, hoje, previsto)).faturas) {
        if (f.restante > 0 && f.vencimento.compareTo(ate) <= 0) {
          somar(f.vencimento, -f.restante);
        }
      }
    }
    final saida = <DiaProjetado>[];
    var saldo = inicial;
    for (
      var d = _data(hoje);
      !d.isAfter(_data(ate));
      d = d.add(const Duration(days: 1))
    ) {
      final iso = _iso(d);
      final (entradas, saidas) = dias[iso] ?? (0, 0);
      saldo += entradas + saidas;
      saida.add(
        DiaProjetado(
          data: iso,
          entradas: entradas,
          saidas: saidas,
          saldo: saldo,
        ),
      );
    }
    return saida;
  }

  @override
  Future<int> marca() async {
    _lancar(() => excecaoNaMarca, () => excecaoNaMarca = null);
    if (!aberto) throw _fechada;
    // a resposta ja' esta' decidida: o que acontece na espera nao muda o que ela diz
    _conferirMarca();
    final lida = _marca;
    await seguraMarca?.future;
    return lida;
  }

  /// A leitura da marca so' responde quando completar.
  Completer<void>? seguraMarca;

  void _soDeQuemUsa() {
    if (!aberto) throw _fechada;
    if (exemplo) throw const Falha(codigo: 'sessao.demonstracao', esperaS: 0);
  }

  @override
  Future<Uint8List> fazerBackup() async {
    _soDeQuemUsa();
    await seguraBackup?.future;
    final falha = falhaAoFazerBackup;
    if (falha != null) {
      falhaAoFazerBackup = null;
      throw Falha(codigo: falha, esperaS: 0);
    }
    backupsFeitos++;
    final numero = _copias.length + 1;
    _copias[numero] = _Copia(
      _copiar(_meus),
      frase,
      senhaDoBackup,
      chaveDoBanco,
      DateTime.now().millisecondsSinceEpoch,
    );
    return _bytesDa(numero);
  }

  @override
  Future<ResumoDoBackup> conferirBackup(Uint8List bytes) async {
    _soDeQuemUsa();
    final copia = _lerBackup(bytes);
    if (copia.chave != chaveDoBanco) {
      throw const Falha(codigo: 'backup.ilegivel', esperaS: 0);
    }
    return _resumo(copia);
  }

  ResumoDoBackup _resumo(_Copia copia) => ResumoDoBackup(
    criadoMs: copia.criadoMs,
    esquema: 10,
    temSenha: copia.senha != null,
  );

  @override
  Future<ResumoDoBackup> resumoDoBackup(Uint8List bytes) async =>
      _resumo(_lerBackup(bytes));

  @override
  Future<void> restaurarNaPrimeiraVez(
    Uint8List bytes,
    AberturaDoBackup abertura,
    String texto,
    String segredo,
    TipoDeSegredo tipo,
  ) async {
    final copia = _lerBackup(bytes);
    _abrirCopia(copia, abertura, texto);
    if (this.segredo != null) {
      throw const Falha(codigo: 'guarda.ja_existe', esperaS: 0);
    }
    if (!segredoAceito(segredo, tipo)) {
      throw const Falha(codigo: 'guarda.segredo_fraco', esperaS: 0);
    }
    _trocarPelo(copia);
    this.segredo = segredo;
    this.tipo = tipo;
    aberto = true;
    exemplo = false;
  }

  @override
  Future<bool> conferirRestauracao(
    Uint8List bytes,
    AberturaDoBackup abertura,
    String texto,
    String segredo,
  ) async {
    _soDeQuemUsa();
    _conferir(segredo);
    final copia = _lerBackup(bytes);
    _abrirCopia(copia, abertura, texto);
    return copia.chave != chaveDoBanco;
  }

  @override
  Future<void> restaurarPorCima(
    Uint8List bytes,
    AberturaDoBackup abertura,
    String texto,
    String segredo,
  ) async {
    _soDeQuemUsa();
    _conferir(segredo);
    final copia = _lerBackup(bytes);
    _abrirCopia(copia, abertura, texto);
    final semTrocar = excecaoSemTrocar;
    if (semTrocar != null) {
      excecaoSemTrocar = null;
      throw semTrocar;
    }
    _trocarPelo(copia);
    final depois = excecaoDepoisDaTroca;
    if (depois != null) {
      excecaoDepoisDaTroca = null;
      if (fechaAoFalhar) aberto = false;
      excecaoNaMarca = excecaoNaMarcaDepoisDaTroca;
      excecaoNaMarcaDepoisDaTroca = null;
      throw depois;
    }
  }

  /// Lancado (uma vez) pela proxima restauracao por cima ANTES de trocar o banco (o disco que falhou na copia).
  Object? excecaoSemTrocar;

  /// Lancado (uma vez) pela proxima restauracao por cima DEPOIS de trocar o banco (a pasta que nao sincronizou).
  Object? excecaoDepoisDaTroca;

  /// Lancado (uma vez) pela proxima leitura da marca.
  Object? excecaoNaMarca;

  /// Vira a [excecaoNaMarca] quando a [excecaoDepoisDaTroca] sai.
  Object? excecaoNaMarcaDepoisDaTroca;

  /// Com [excecaoDepoisDaTroca], o banco nao reabre (como na ponte quando a troca ficou pela metade).
  bool fechaAoFalhar = false;

  /// Lancado (uma vez) pela proxima pergunta se ha' senha do backup.
  Object? excecaoNaSenhaDoBackup;

  @override
  Future<bool> temSenhaDoBackup() async {
    _lancar(() => excecaoNaSenhaDoBackup, () => excecaoNaSenhaDoBackup = null);
    if (segredo == null) throw _recusa('guarda.ausente');
    return senhaDoBackup != null;
  }

  @override
  Future<void> definirSenhaDoBackup(String segredo, String? senha) async {
    if (senha != null && !senhaDoBackupAceita(senha)) {
      throw const Falha(codigo: 'guarda.segredo_fraco', esperaS: 0);
    }
    _conferir(segredo);
    await seguraSenhaDoBackup?.future;
    senhaDoBackup = senha;
  }

  @override
  bool senhaDoBackupAceita(String senha) => _Regras._tamanhoDaSenha(senha, 12);

  @override
  Future<Autoteste> autoteste() async => const Autoteste(
    versao: '0.0.1',
    cifra: '4.20.0 community',
    esquema: 10,
    linha: 'gravado e lido pelo núcleo',
    arquivoIlegivel: true,
    outraChaveRecusada: true,
    passou: true,
  );
}

/// Um backup do nucleo de mentira: os dados de quem usa na hora, e o que abre.
class _Copia {
  _Copia(this.dados, this.frase, this.senha, this.chave, this.criadoMs);

  final _Dados dados;
  final String frase;
  final String? senha;
  final int chave;
  final int criadoMs;
}

_Dados _copiar(_Dados d) => _Dados()
  ..espacos.addAll(d.espacos)
  ..contas.addAll(d.contas)
  ..categorias.addAll(d.categorias)
  ..movimentos.addAll(d.movimentos)
  ..excluidos.addAll(d.excluidos)
  ..fixas.addAll(d.fixas)
  ..tetos.addAll(d.tetos)
  ..metas.addAll(d.metas)
  ..resolucoes.addAll(d.resolucoes)
  ..espacoDe.addAll(d.espacoDe)
  ..cadastros.addAll(d.cadastros)
  ..alteracoes.addAll(d.alteracoes)
  ..notasLidas.addAll(d.notasLidas)
  ..importados.tomar(d.importados);

const _cabecaDoBackup = 'GAIAFIN-BACKUP\n';

/// O backup no nucleo de mentira: os bytes levam so' o numero da copia guardada na memoria.
extension BackupDeMentira on NucleoDeMentira {
  Uint8List _bytesDa(int numero) =>
      Uint8List.fromList(utf8.encode('$_cabecaDoBackup{"copia":$numero}'));

  /// Um backup feito em outro aparelho: outros dados, outra chave, a frase e a senha dadas.
  Uint8List backupDeOutroAparelho({
    String frase = fraseDeMentira,
    String? senha,
    int chave = 9,
    int criadoMs = 1766000000000,
    List<Movimento> movimentos = const [],
  }) {
    final dados = _Dados()..movimentos.addAll(movimentos);
    final numero = _copias.length + 1000;
    _copias[numero] = _Copia(dados, frase, senha, chave, criadoMs);
    return _bytesDa(numero);
  }

  _Copia _lerBackup(Uint8List bytes) {
    final texto = utf8.decode(bytes, allowMalformed: true);
    if (!texto.startsWith(_cabecaDoBackup)) {
      throw const Falha(codigo: 'backup.nao_e_backup', esperaS: 0);
    }
    try {
      final lido = jsonDecode(texto.substring(_cabecaDoBackup.length));
      final copia = _copias[(lido as Map)['copia']];
      if (copia != null) return copia;
    } on FormatException {
      // cai no ilegivel abaixo
    }
    throw const Falha(codigo: 'backup.ilegivel', esperaS: 0);
  }

  void _abrirCopia(_Copia copia, AberturaDoBackup abertura, String texto) {
    switch (abertura) {
      case AberturaDoBackup.frase:
        if (_fraseLimpa(texto) != copia.frase) {
          throw const Falha(codigo: 'guarda.frase_errada', esperaS: 0);
        }
      case AberturaDoBackup.senha:
        if (copia.senha == null) {
          throw const Falha(codigo: 'backup.sem_senha', esperaS: 0);
        }
        if (texto != copia.senha) {
          throw const Falha(codigo: 'backup.senha_errada', esperaS: 0);
        }
    }
  }

  void _trocarPelo(_Copia copia) {
    _meus = _copiar(copia.dados);
    // como o nucleo: no backup do mesmo banco seguem a frase e a senha de agora
    if (segredo == null || copia.chave != chaveDoBanco) {
      frase = copia.frase;
      senhaDoBackup = copia.senha;
    }
    chaveDoBanco = copia.chave;
    _marca++;
    _impressao = _meus.impressao;
  }
}

/// Um cofre do aparelho que mora na memoria.
class CofreDeMentira implements CofreDoAparelho {
  CofreDeMentira({this.pronto = false});

  /// O aparelho tem biometria.
  bool pronto;
  Uint8List? chave;

  /// O codigo da falha que a proxima leitura lanca (quem usa cancelou, por exemplo).
  String? falhaAoLer;

  @override
  Future<bool> disponivel() async => pronto;

  /// Lancado (uma vez) pela proxima pergunta se ha' chave: um cofre que quebrou.
  Object? excecaoNoTemChave;

  @override
  Future<bool> temChave() async {
    final excecao = excecaoNoTemChave;
    if (excecao != null) {
      excecaoNoTemChave = null;
      throw excecao;
    }
    return chave != null;
  }

  /// Roda (uma vez) durante a proxima espera do dedo ao guardar a chave.
  Future<void> Function()? aoGuardar;

  @override
  Future<void> guardar(Uint8List chave) async {
    final espera = aoGuardar;
    aoGuardar = null;
    if (espera != null) await espera();
    this.chave = Uint8List.fromList(chave);
  }

  @override
  Future<Uint8List> ler() async {
    final falha = falhaAoLer;
    if (falha != null) {
      falhaAoLer = null;
      throw Falha(codigo: falha, esperaS: 0);
    }
    return Uint8List.fromList(chave!);
  }

  /// Lancado (uma vez) pelo proximo apagar: um cofre que quebrou.
  Object? excecaoAoApagar;

  @override
  Future<void> apagar() async {
    final excecao = excecaoAoApagar;
    if (excecao != null) {
      excecaoAoApagar = null;
      throw excecao;
    }
    chave = null;
  }
}

/// As preferencias na memoria.
class ArmazemDeMentira implements ArmazemDePreferencias {
  Map<String, Object?> valores = {};

  /// Quanto cada gravacao demora, na ordem em que chegam (a que passar da lista nao demora).
  List<Duration> atrasos = [];
  int _gravadas = 0;

  @override
  Future<Map<String, Object?>> ler() async => Map.of(valores);

  /// Lancado (uma vez) pela proxima gravacao: o disco que recusou.
  Object? excecaoAoGravar;

  /// Quantas das proximas gravacoes o disco recusa (todas com o mesmo erro).
  int recusasAoGravar = 0;

  /// Quantas gravacoes passam antes de as recusas (e a excecao) valerem.
  int aceitasAntesDeRecusar = 0;

  @override
  Future<void> gravar(Map<String, Object?> valores) async {
    if (aceitasAntesDeRecusar > 0) {
      aceitasAntesDeRecusar--;
      this.valores = Map.of(valores);
      return;
    }
    final excecao = excecaoAoGravar;
    if (excecao != null) {
      excecaoAoGravar = null;
      throw excecao;
    }
    if (recusasAoGravar > 0) {
      recusasAoGravar--;
      throw StateError('disco recusou');
    }
    final copia = Map.of(valores);
    final n = _gravadas++;
    if (n < atrasos.length) await Future<void>.delayed(atrasos[n]);
    this.valores = copia;
  }
}
