// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

part of 'contrato.dart';

/// Um caso da guarda, da sessao ou do backup: cada um num nucleo recem-instalado, sem nada gravado.
class CasoDaGuarda {
  const CasoDaGuarda(this.nome, this.espera, this.roteiro);

  final String nome;
  final String espera;
  final Future<dynamic> Function(Nucleo n) roteiro;

  Future<String> rodar(Nucleo n) async {
    try {
      final resposta = await roteiro(n);
      return resposta is String ? resposta : 'ok';
    } on Falha catch (f) {
      return f.codigo;
    } finally {
      await n.fechar();
    }
  }
}

final casosDaGuarda = <CasoDaGuarda>[
  CasoDaGuarda('criar com PIN em sequencia', 'guarda.segredo_fraco', (n) async {
    await n.criarGuarda('12345678', .pin);
  }),
  CasoDaGuarda('criar com senha curta', 'guarda.segredo_fraco', (n) async {
    await n.criarGuarda('abc', .senha);
  }),
  CasoDaGuarda('criar duas vezes', 'guarda.ja_existe', (n) async {
    await n.criarGuarda(pin, .pin);
    await n.criarGuarda(pin, .pin);
  }),
  CasoDaGuarda(
    'abrir sem guarda',
    'guarda.ausente',
    (n) => n.abrirComSegredo(pin),
  ),
  CasoDaGuarda('abrir com o PIN errado', 'guarda.segredo_errado', (n) async {
    await n.criarGuarda(pin, .pin);
    await n.fechar();
    await n.abrirComSegredo('39152804');
  }),
  CasoDaGuarda('o quinto erro faz esperar', '5 guarda.aguarde', (n) async {
    await n.criarGuarda(pin, .pin);
    await n.fechar();
    for (var i = 0; i < 5; i++) {
      try {
        await n.abrirComSegredo('39152804');
      } on Falha catch (f) {
        if (f.codigo != 'guarda.segredo_errado') return '$i ${f.codigo}';
      }
    }
    final s = await n.situacaoDaGuarda();
    try {
      await n.abrirComSegredo(pin);
    } on Falha catch (f) {
      return '${s!.erros} ${f.codigo}';
    }
  }),
  CasoDaGuarda('trocar para um PIN fraco', 'guarda.segredo_fraco', (n) async {
    await n.criarGuarda(pin, .pin);
    await n.trocarSegredo(pin, '11111111', .pin);
  }),
  CasoDaGuarda('trocar com o PIN atual errado', 'guarda.segredo_errado', (
    n,
  ) async {
    await n.criarGuarda(pin, .pin);
    await n.trocarSegredo('39152804', '50617293', .pin);
  }),
  CasoDaGuarda('trocar o PIN: o antigo nao abre', 'guarda.segredo_errado', (
    n,
  ) async {
    await n.criarGuarda(pin, .pin);
    await n.trocarSegredo(pin, '50617293', .pin);
    await n.fechar();
    await n.abrirComSegredo(pin);
  }),
  CasoDaGuarda('recuperar com a frase errada', 'guarda.frase_errada', (
    n,
  ) async {
    await n.criarGuarda(pin, .pin);
    await n.recuperarComFrase('nao e a frase', '50617293', .pin);
  }),
  CasoDaGuarda('recuperar com um PIN fraco', 'guarda.segredo_fraco', (n) async {
    final frase = await n.criarGuarda(pin, .pin);
    await n.recuperarComFrase(frase, '11111111', .pin);
  }),
  CasoDaGuarda('recuperar sem guarda', 'guarda.ausente', (n) async {
    await n.recuperarComFrase('nao e a frase', '50617293', .pin);
  }),
  CasoDaGuarda('recuperar com a frase em maiusculas', 'ok', (n) async {
    final frase = await n.criarGuarda(pin, .pin);
    final dita = '  ${frase.toUpperCase().replaceAll(' ', '  ')} ';
    await n.recuperarComFrase(dita, '50617293', .pin);
  }),
  CasoDaGuarda('trocar por uma frase que nao e frase', 'guarda.frase_errada', (
    n,
  ) async {
    await n.criarGuarda(pin, .pin);
    await n.trocarFrase(pin, 'uma duas tres');
  }),
  CasoDaGuarda('a frase so sorteada nao vale', 'guarda.frase_errada', (
    n,
  ) async {
    await n.criarGuarda(pin, .pin);
    final nova = await n.sortearFrase(pin);
    await n.recuperarComFrase(nova, '50617293', .pin);
  }),
  CasoDaGuarda('a frase trocada tira a antiga', 'guarda.frase_errada', (
    n,
  ) async {
    final antiga = await n.criarGuarda(pin, .pin);
    await n.trocarFrase(pin, await n.sortearFrase(pin));
    await n.recuperarComFrase(antiga, '50617293', .pin);
  }),
  CasoDaGuarda(
    'ler com a sessao fechada',
    'sessao.fechada',
    (n) => n.espacos(),
  ),
  CasoDaGuarda('gravar com a sessao fechada', 'sessao.fechada', (n) async {
    await n.criarEspaco('Casa', .pessoal);
  }),
  CasoDaGuarda('excluir com a sessao fechada', 'sessao.fechada', (n) async {
    await n.excluir(.conta, ninguem);
  }),
  CasoDaGuarda('espaco sem nome', 'registro.incompleto', (n) async {
    await n.criarGuarda(pin, .pin);
    await n.criarEspaco(' ', .pessoal);
  }),
  CasoDaGuarda('comecar vazio com o banco no lugar', 'espacos 1', (n) async {
    await n.criarGuarda(pin, .pin);
    await n.criarEspaco('Casa', .pessoal);
    await n.fechar();
    await n.comecarVazio(pin);
    return 'espacos ${(await n.espacos()).length}';
  }),
  CasoDaGuarda('a chave do aparelho abre', 'espacos 0', (n) async {
    await n.criarGuarda(pin, .pin);
    final chave = await n.chaveParaOAparelho();
    await n.fechar();
    await n.abrirComChave(chave);
    return 'espacos ${(await n.espacos()).length}';
  }),
  CasoDaGuarda('outra chave nao abre', 'banco.chave_errada', (n) async {
    await n.criarGuarda(pin, .pin);
    await n.fechar();
    await n.abrirComChave(List.filled(32, 1));
  }),
  CasoDaGuarda('chave de outro tamanho nao abre', 'banco.chave_errada', (
    n,
  ) async {
    await n.criarGuarda(pin, .pin);
    await n.fechar();
    await n.abrirComChave(List.filled(8, 1));
  }),
  CasoDaGuarda(
    'a chave do aparelho com os dados de exemplo',
    'sessao.demonstracao',
    (n) async {
      await n.abrirDemonstracao();
      await n.chaveParaOAparelho();
    },
  ),
  CasoDaGuarda('backup dos dados de exemplo', 'sessao.demonstracao', (n) async {
    await n.abrirDemonstracao();
    await n.fazerBackup();
  }),
  CasoDaGuarda(
    'backup com a sessao fechada',
    'sessao.fechada',
    (n) => n.fazerBackup(),
  ),
  CasoDaGuarda('conferir o que nao e backup', 'backup.nao_e_backup', (n) async {
    await n.criarGuarda(pin, .pin);
    await n.conferirBackup(Uint8List.fromList([1, 2, 3]));
  }),
  CasoDaGuarda('resumo do que nao e backup', 'backup.nao_e_backup', (n) async {
    await n.resumoDoBackup(Uint8List.fromList([1, 2, 3]));
  }),
  CasoDaGuarda('senha do backup curta', 'guarda.segredo_fraco', (n) async {
    await n.criarGuarda(pin, .pin);
    await n.definirSenhaDoBackup(pin, 'curta');
  }),
  CasoDaGuarda('senha do backup com o PIN errado', 'guarda.segredo_errado', (
    n,
  ) async {
    await n.criarGuarda(pin, .pin);
    await n.definirSenhaDoBackup('39152804', 'uma senha bem longa');
  }),
  CasoDaGuarda('abrir pela senha o backup sem senha', 'backup.sem_senha', (
    n,
  ) async {
    await n.criarGuarda(pin, .pin);
    final bytes = await n.fazerBackup();
    await n.conferirRestauracao(bytes, .senha, 'uma senha bem longa', pin);
  }),
  CasoDaGuarda('abrir o backup com a senha errada', 'backup.senha_errada', (
    n,
  ) async {
    await n.criarGuarda(pin, .pin);
    await n.definirSenhaDoBackup(pin, 'uma senha bem longa');
    final bytes = await n.fazerBackup();
    await n.conferirRestauracao(bytes, .senha, 'outra senha bem longa', pin);
  }),
  CasoDaGuarda(
    'conferir a restauracao com o PIN errado',
    'guarda.segredo_errado',
    (n) async {
      final frase = await n.criarGuarda(pin, .pin);
      final bytes = await n.fazerBackup();
      await n.conferirRestauracao(bytes, .frase, frase, '39152804');
    },
  ),
  CasoDaGuarda('restaurar com a frase errada', 'guarda.frase_errada', (
    n,
  ) async {
    await n.criarGuarda(pin, .pin);
    final bytes = await n.fazerBackup();
    await n.restaurarPorCima(bytes, .frase, 'nao e a frase', pin);
  }),
  CasoDaGuarda(
    'restaurar pela primeira vez onde ja ha dados',
    'guarda.ja_existe',
    (n) async {
      final frase = await n.criarGuarda(pin, .pin);
      final bytes = await n.fazerBackup();
      await n.restaurarNaPrimeiraVez(bytes, .frase, frase, pin, .pin);
    },
  ),
  CasoDaGuarda('o backup traz de volta o que havia', '2 1 1', (n) async {
    final frase = await n.criarGuarda(pin, .pin);
    final c = await Cena.nova(n);
    final conta = await c.conta();
    await c.lancar(conta);
    // vence depois de qualquer dia em que o teste rode
    final fixa = await c.fixa(conta, inicio: '2099-01-05');
    await c.n.confirmar(fixa.id, '2099-01', const AjusteDaPrevista());
    await c.extrato(conta, [linha(valor: -7000)]);
    final bytes = await n.fazerBackup();
    await c.lancar(conta, descricao: 'Depois');
    await n.descartarItem((await c.daCaixa(conta)).single.id);
    await n.restaurarPorCima(bytes, .frase, frase, pin);
    final vistos = await n.movimentos(
      c.espaco,
      const FiltroDeMovimentos(limite: 0),
    );
    final (de, ate, hoje) = ('2099-01-01', '2099-02-28', '2099-01-01');
    final previstas = await n.previstas(c.espaco, de, ate, hoje);
    return '${vistos.length} ${(await c.daCaixa(conta)).length} ${previstas.length}';
  }),
  CasoDaGuarda(
    'senha fraca do backup com o PIN errado',
    'guarda.segredo_fraco 0',
    (n) async {
      await n.criarGuarda(pin, .pin);
      try {
        await n.definirSenhaDoBackup('39152804', 'curta');
      } on Falha catch (f) {
        return '${f.codigo} ${(await n.situacaoDaGuarda())!.erros}';
      }
    },
  ),
  CasoDaGuarda('tem senha do backup, sem guarda', 'guarda.ausente', (n) async {
    return '${await n.temSenhaDoBackup()}';
  }),
  CasoDaGuarda('abrir com chave sem guarda', 'guarda.ausente', (n) async {
    await n.abrirComChave(List.filled(32, 7));
  }),
  CasoDaGuarda('criar espaco sem nome com a sessao fechada', 'sessao.fechada', (
    n,
  ) async {
    await n.criarEspaco(' ', .pessoal);
  }),
  CasoDaGuarda('a frase trocada em maiusculas recupera', 'ok', (n) async {
    await n.criarGuarda(pin, .pin);
    final nova = await n.sortearFrase(pin);
    await n.trocarFrase(pin, ' ${nova.toUpperCase().replaceAll(' ', '  ')} ');
    await n.recuperarComFrase(nova, '50617293', .pin);
  }),
  CasoDaGuarda('completar palavra vazia', '0 0', (n) async {
    return '${n.completarPalavra('', 5).length} ${n.completarPalavra('  ', 5).length}';
  }),
  CasoDaGuarda(
    'primeira vez com a frase errada onde ja ha guarda',
    'guarda.frase_errada',
    (n) async {
      await n.criarGuarda(pin, .pin);
      final bytes = await n.fazerBackup();
      await n.restaurarNaPrimeiraVez(bytes, .frase, 'nao e a frase', pin, .pin);
    },
  ),
  CasoDaGuarda('primeira vez com PIN fraco', 'guarda.ja_existe', (n) async {
    final frase = await n.criarGuarda(pin, .pin);
    final bytes = await n.fazerBackup();
    await n.restaurarNaPrimeiraVez(bytes, .frase, frase, '11111111', .pin);
  }),
  CasoDaGuarda('comeco com o nome vazio', 'registro.incompleto', (n) async {
    await n.criarGuarda(pin, .pin);
    await n.garantirComeco(' ', _primeira, const []);
  }),
  CasoDaGuarda('comeco com a conta errada nao deixa nada', 'cartao.ciclo 0', (
    n,
  ) async {
    await n.criarGuarda(pin, .pin);
    const errada = DadosDaConta(
      nome: 'A',
      tipo: .corrente,
      saldoInicial: 0,
      arquivada: false,
      diaFechamento: 5,
    );
    try {
      await n.garantirComeco('Casa', errada, const []);
    } on Falha catch (f) {
      return '${f.codigo} ${(await n.espacos()).length}';
    }
  }),
  CasoDaGuarda(
    'comeco com a parte sem nome nao deixa nada',
    'registro.incompleto 0',
    (n) async {
      await n.criarGuarda(pin, .pin);
      const categoria = CategoriaDeComeco(
        dados: DadosDaCategoria(
          nome: 'A',
          natureza: .despesa,
          arquivada: false,
        ),
        partes: ['B', ' '],
      );
      try {
        await n.garantirComeco('Casa', _primeira, const [categoria]);
      } on Falha catch (f) {
        return '${f.codigo} ${(await n.espacos()).length}';
      }
    },
  ),
  CasoDaGuarda('comeco com a conta excluida nao cria outra', '0', (n) async {
    await n.criarGuarda(pin, .pin);
    final c = await Cena.nova(n);
    await n.excluir(.conta, await c.conta());
    await n.garantirComeco('Casa', _primeira, const []);
    return '${(await n.contas(c.espaco)).length}';
  }),
  CasoDaGuarda('a nota lembrada depois do backup some ao restaurar', 'false', (
    n,
  ) async {
    final frase = await n.criarGuarda(pin, .pin);
    final c = await Cena.nova(n);
    final feito = await c.lancar(await c.conta());
    final bytes = await n.fazerBackup();
    await n.lembrarNota(c.espaco, '1' * 44, '2' * 14, feito.id);
    await n.restaurarPorCima(bytes, .frase, frase, pin);
    final nota = await n.notaConhecida(c.espaco, '1' * 44, '2' * 14);
    return '${nota.lancamento != null}';
  }),
  CasoDaGuarda('o autoteste passa', 'true', (n) async {
    return '${(await n.autoteste()).passou}';
  }),
];

const _primeira = DadosDaConta(
  nome: 'Carteira',
  tipo: .corrente,
  saldoInicial: 0,
  arquivada: false,
);
