// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

/// Varredura das telas: toda escrita do nucleo ou da sessao chamada de uma tela passa por uma trava
/// (`lib/uma_vez.dart`). O toque duplo no mesmo quadro chega antes de o botao se apagar; sem a trava, grava duas vezes.
///
/// A chamada passa se estiver dentro de `umaVez(...)`, `umaVezPor(...)` ou de uma funcao do mesmo arquivo que chama
/// uma delas (um "porteiro", como o `_fazer` dos formularios). Fora disso, so' com o comentario `// uma vez: <quem
/// trava>` na mesma linha ou na de cima (o callback que outra tela ja' trava; o Desfazer do aviso, que e' de um toque).
/// Limite conhecido: o texto da chamada dentro de um `umaVez` passa mesmo que ela rode depois (um callback guardado).
library;

import 'dart:io';

import 'package:flutter_test/flutter_test.dart';

/// O que o nucleo grava, abre ou cria.
const escritasDoNucleo = {
  'definirTeto',
  'salvarMeta',
  'criarGuarda',
  'abrirComSegredo',
  'comecarVazio',
  'recuperarComFrase',
  'trocarSegredo',
  'sortearFrase',
  'trocarFrase',
  'abrirComChave',
  'abrirDemonstracao',
  'criarEspaco',
  'garantirComeco',
  'salvarConta',
  'salvarCategoria',
  'salvarLancamento',
  'salvarTransferencia',
  'excluir',
  'restaurar',
  'parcelar',
  'excluirCompra',
  'restaurarCompra',
  'salvarContaFixa',
  'confirmar',
  'pular',
  'importarArquivo',
  'confirmarItem',
  'confirmarItens',
  'descartarItem',
  'desfazerDescarte',
  'casarItem',
  'transferirItem',
  'casarTransferencia',
  'parearItens',
  'juntarAoExtrato',
  'salvarRegra',
  'fazerBackup',
  'restaurarNaPrimeiraVez',
  'restaurarPorCima',
  'definirSenhaDoBackup',
  'guardarFonte',
  'receberAvisos',
  'lembrarNota',
};

/// O que so' le (ou fecha, que pode repetir sem estrago).
const leiturasDoNucleo = {
  'situacaoDaGuarda',
  'segredoAceito',
  'completarPalavra',
  'chaveParaOAparelho',
  'fechar',
  'espacos',
  'contas',
  'categorias',
  'movimentos',
  'posicao',
  'totais',
  'habitos',
  'interpretar',
  'cartao',
  'lancamentosDaFatura',
  'contasFixas',
  'previstas',
  'sugestoesDeFixas',
  'projecao',
  'plano',
  'tetos',
  'metas',
  'autoteste',
  'lerArquivo',
  'caixa',
  'itensNaCaixa',
  'regras',
  'marca',
  'conferirBackup',
  'conferirRestauracao',
  'resumoDoBackup',
  'temSenhaDoBackup',
  'senhaDoBackupAceita',
  'fontesDeCaptura',
  'qrNaImagem',
  'lerQr',
  'notaConhecida',
};

const escritasDaSessao = {
  'abrir',
  'comecarVazio',
  'abrirComBiometria',
  'recuperar',
  'criar',
  'trocarSegredo',
  'sortearFrase',
  'trocarFrase',
  'ligarBiometria',
  'desligarBiometria',
  'entrarNaDemonstracao',
  'concluirPrimeiraVez',
  'escolherPastaDoBackup',
  'esquecerPastaDoBackup',
  'fazerBackup',
  'exportarBackup',
  'restaurarNaPrimeiraVez',
  'restaurarPorCima',
  'definirSenhaDoBackup',
  'buscarAvisos',
  'repetirLigados',
};

/// `bloquear` fecha e pode repetir; `recarregar` e `depoisDeGravar` so' leem; `conta`/`categoria` procuram na lista;
/// `entregarAvisos` (como o `backupAutomatico`) tem fila propria na sessao e nao lanca.
const leiturasDaSessao = {
  'iniciar',
  'recarregar',
  'podeAbrirComBiometria',
  'bloquear',
  'depoisDeGravar',
  'conferirODia',
  'conta',
  'categoria',
  'backupAutomatico',
  'pastaDoBackupValida',
  'terminarTrocas',
  'escolherBackup',
  'resumoDoBackup',
  'temSenhaDoBackup',
  'entregarAvisos',
  'dispensarEntregaDosAvisos',
};

/// Os nomes dos metodos publicos declarados no corpo da classe [classe] de [fonte], qualquer que seja o retorno
/// (`Future<(A, B)>`, `Stream`, `void`...): anda pelos membros de primeiro nivel e pula os corpos.
Set<String> metodosDe(String fonte, String classe) {
  final limpo = _semComentarios(fonte);
  final inicio = limpo.indexOf(RegExp('(abstract )?class $classe\\b'));
  expect(inicio, isNonNegative, reason: 'classe $classe');
  final abre = limpo.indexOf('{', inicio);
  final fim = _fecha(limpo, abre);
  final nomes = <String>{};
  var membro = StringBuffer();
  void fechar() {
    final texto = membro.toString();
    membro = StringBuffer();
    if (RegExp(r'^\s*(static|factory)\b').hasMatch(texto)) return;
    if (RegExp(r'\sget\s').hasMatch(texto)) return;
    final nome = RegExp(r'(?:^|\s)([a-z]\w*)\s*\(').firstMatch(texto)?.group(1);
    if (nome != null) nomes.add(nome);
  }

  var i = abre + 1;
  while (i < fim) {
    final c = limpo[i];
    if (c == '(' || c == '[') {
      final f = _fecha(limpo, i);
      membro.write(limpo.substring(i, f + 1));
      i = f + 1;
    } else if (c == '{') {
      // corpo do metodo: o cabecalho ja' esta' em `membro`
      fechar();
      i = _fecha(limpo, i) + 1;
    } else if (c == ';') {
      fechar();
      i++;
    } else {
      membro.write(c);
      i++;
    }
  }
  return nomes;
}

/// O indice do fechamento do `(`, `{` ou `[` em [abre].
int _fecha(String t, int abre) {
  const pares = {'(': ')', '{': '}', '[': ']'};
  final pilha = <String>[];
  for (var i = abre; i < t.length; i++) {
    final c = t[i];
    if (pares.containsKey(c)) {
      pilha.add(pares[c]!);
    } else if (pilha.isNotEmpty && c == pilha.last) {
      pilha.removeLast();
      if (pilha.isEmpty) return i;
    }
  }
  throw StateError('sem fechamento a partir de $abre');
}

/// O texto com os comentarios trocados por espacos (os indices continuam os mesmos).
String _semComentarios(String t) => t.replaceAllMapped(
  RegExp(r'(?<!:)//[^\n]*'),
  (m) => ' ' * m.group(0)!.length,
);

/// As funcoes do arquivo que chamam `umaVez(` ou `umaVezPor(` no corpo.
Set<String> _porteiros(String t) {
  final nomes = <String>{'umaVez', 'umaVezPor'};
  for (final m in RegExp(
    r'(?:^|\s)(?:Future<[^\n(]*?>|void)\s+(\w+)\s*\(',
  ).allMatches(t)) {
    final parametros = t.indexOf('(', m.start + m.group(0)!.length - 1);
    var i = _fecha(t, parametros) + 1;
    while (i < t.length && ' \n\tasync'.contains(t[i])) {
      i++;
    }
    final String corpo;
    if (t.startsWith('=>', i)) {
      var fim = i;
      while (t[fim] != ';') {
        fim = '({['.contains(t[fim]) ? _fecha(t, fim) + 1 : fim + 1;
      }
      corpo = t.substring(i, fim);
    } else if (i < t.length && t[i] == '{') {
      corpo = t.substring(i, _fecha(t, i));
    } else {
      continue;
    }
    if (RegExp(r'\bumaVez(Por)?\(').hasMatch(corpo)) nomes.add(m.group(1)!);
  }
  return nomes;
}

/// A chamada em [posicao] esta' dentro de um `porteiro(...)`: sobe pelos parenteses abertos ate' o comeco.
bool _dentroDe(String t, int posicao, Set<String> porteiros) {
  var parenteses = 0;
  for (var i = posicao - 1; i >= 0; i--) {
    final c = t[i];
    if (c == ')') {
      parenteses++;
    } else if (c == '(') {
      if (parenteses > 0) {
        parenteses--;
        continue;
      }
      final antes = RegExp(r'([\w.]+)\s*$').firstMatch(t.substring(0, i));
      final nome = antes?.group(1)?.split('.').last;
      if (nome != null && porteiros.contains(nome)) return true;
    }
  }
  return false;
}

/// As escritas fora de trava em [fonte]: "linha: trecho".
List<String> escritasSemTrava(String fonte, Set<String> escritas) {
  final limpo = _semComentarios(fonte);
  final porteiros = _porteiros(limpo);
  final linhas = fonte.split('\n');
  final achadas = <String>[];
  final chamada = RegExp('\\.(${escritas.join('|')})\\b(?!\\s*:)');
  for (final m in chamada.allMatches(limpo)) {
    final linha = '\n'.allMatches(limpo.substring(0, m.start)).length;
    final aqui = linhas[linha];
    final deCima = linha > 0 ? linhas[linha - 1] : '';
    // o aviso vale na propria linha, ou numa linha so' de comentario logo acima
    final avisoAcima =
        deCima.trimLeft().startsWith('//') && deCima.contains('// uma vez:');
    if (aqui.contains('// uma vez:') || avisoAcima) {
      continue;
    }
    if (_dentroDe(limpo, m.start, porteiros)) continue;
    achadas.add('${linha + 1}: ${aqui.trim()}');
  }
  return achadas;
}

void main() {
  final escritas = {...escritasDoNucleo, ...escritasDaSessao};

  test("todo metodo do nucleo e da sessao esta' classificado", () {
    final nucleo = metodosDe(
      File('lib/nucleo.dart').readAsStringSync(),
      'Nucleo',
    );
    expect(
      nucleo.difference({...escritasDoNucleo, ...leiturasDoNucleo}),
      isEmpty,
      reason: 'metodo novo no Nucleo: ponha em escritas ou leituras',
    );
    // e o contrario: a varredura enxerga todo metodo classificado (senao ela esta' cega para algum)
    expect(
      {...escritasDoNucleo, ...leiturasDoNucleo}.difference(nucleo),
      isEmpty,
    );
    final sessao = metodosDe(
      File('lib/sessao.dart').readAsStringSync(),
      'Sessao',
    );
    expect(
      sessao.difference({...escritasDaSessao, ...leiturasDaSessao}),
      isEmpty,
      reason: 'metodo novo na Sessao: ponha em escritas ou leituras',
    );
    expect(
      {...escritasDaSessao, ...leiturasDaSessao}.difference(sessao),
      isEmpty,
    );
  });

  test("as telas so' gravam dentro de uma trava", () {
    final arquivos = [
      ...Directory('lib/telas').listSync().whereType<File>(),
      File('lib/pecas.dart'),
      File('lib/aplicativo.dart'),
    ].where((f) => f.path.endsWith('.dart'));
    final achadas = <String>[];
    for (final arquivo in arquivos) {
      for (final a in escritasSemTrava(arquivo.readAsStringSync(), escritas)) {
        achadas.add('${arquivo.path}:$a');
      }
    }
    expect(achadas, isEmpty);
  });

  test("as telas releem pelo depoisDeGravar, que nao lanca", () {
    // a releitura que falha depois de gravar soltava o botao: o toque seguinte gravava de novo
    final achadas = <String>[];
    for (final arquivo in Directory('lib/telas').listSync().whereType<File>()) {
      final linhas = arquivo.readAsLinesSync();
      for (var i = 0; i < linhas.length; i++) {
        if (RegExp(r'\.recarregar\(').hasMatch(linhas[i])) {
          achadas.add('${arquivo.path}:${i + 1}');
        }
      }
    }
    expect(achadas, isEmpty);
  });

  test("a conta de dias e' so' a do calendario (`diasEntreDatas`)", () {
    final fora = [
      for (final f in Directory('lib').listSync(recursive: true))
        if (f is File &&
            f.path.endsWith('.dart') &&
            !f.path.endsWith('formatos.dart') &&
            f.readAsStringSync().contains('.inDays'))
          f.path,
    ];
    expect(
      fora,
      isEmpty,
      reason: 'com horario de verao, a diferenca entre dois dias locais perde um dia',
    );
  });

  test('a varredura pega a trava tirada de uma tela de verdade', () {
    final contas = File('lib/telas/contas.dart').readAsStringSync();
    const trava = '_fazer(Future<void> Function() acao) => umaVez(';
    expect(contas, contains(trava));
    final semTrava = contas.replaceFirst(
      trava,
      '_fazer(Future<void> Function() acao) => semTrava(',
    );
    expect(escritasSemTrava(contas, escritas), isEmpty);
    expect(escritasSemTrava(semTrava, escritas), isNotEmpty);
  });

  test('a varredura pega a escrita sem trava e solta a travada', () {
    const solta = '''
class A {
  Future<void> _salvar() async {
    await sessao.nucleo.salvarConta(espaco, null, dados);
  }
}''';
    const travada = '''
class A {
  Future<void> _salvar() => umaVez(() async {
    await sessao.nucleo.salvarConta(espaco, null, dados);
  });
}''';
    const porPorteiro = '''
class A {
  Future<void> _fazer(Future<void> Function() acao) => umaVez(acao);
  Future<void> _salvar() => _fazer(() => sessao.nucleo.salvarConta(e, null, d));
}''';
    const comAviso = '''
class A {
  Future<void> _trocar(String novo) async {
    // uma vez: EscolherSegredo._entregar
    await sessao.trocarSegredo(atual, novo, tipo);
  }
}''';
    const avisoNoFimDaLinhaDeCima = '''
class A {
  Future<void> f() async {
    await a.salvarConta(e, null, d); // uma vez: X
    await b.excluir(tipo, id);
  }
}''';
    const parametroComOMesmoNome = '''
class A {
  void f() => g(confirmar: true);
}''';
    expect(escritasSemTrava(solta, escritas), hasLength(1));
    expect(escritasSemTrava(travada, escritas), isEmpty);
    expect(escritasSemTrava(porPorteiro, escritas), isEmpty);
    expect(escritasSemTrava(comAviso, escritas), isEmpty);
    expect(escritasSemTrava(parametroComOMesmoNome, escritas), isEmpty);
    expect(escritasSemTrava(avisoNoFimDaLinhaDeCima, escritas), hasLength(1));
  });
}
