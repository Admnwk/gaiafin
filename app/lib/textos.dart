// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

/// O texto de tela de cada codigo de erro do nucleo. O nucleo so' devolve o codigo.
const Map<String, String> _erros = {
  'banco.chave_errada': 'A chave não abre este banco.',
  'banco.nao_cifrado': 'O arquivo do banco não está cifrado.',
  'banco.sem_cifra': 'Este programa foi montado sem a cifra do banco.',
  'banco.versao_mais_nova':
      'O banco foi gravado por uma versão mais nova do programa.',
  'banco.falha': 'O banco recusou a operação.',
  'arquivo.falha': 'Não foi possível ler ou gravar o arquivo.',
  'sistema.sem_sorteio': 'O aparelho não entregou números aleatórios.',
};

/// O texto do erro; codigo que a tela ainda nao conhece sai com o proprio codigo, para poder ser relatado.
String textoDoErro(String codigo) =>
    _erros[codigo] ?? 'Algo deu errado ($codigo).';
