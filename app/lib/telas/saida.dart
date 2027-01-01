// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

import 'package:flutter/widgets.dart';

import '../sessao.dart';
import '../uma_vez.dart';

/// Antes de tirar as telas da frente (o X da janela, o bloqueio pelo teclado): a gravacao e a troca do banco, da frase ou da
/// senha que estao em curso terminam, e com algo digitado por salvar quem usa escolhe. So' depois da gravacao se sabe se o
/// digitado ficou salvo: a que falhou mostra o erro no formulario, com a pergunta por cima. Devolve se pode sair.
Future<bool> nadaSePerde(Sessao sessao, BuildContext? Function() tela) async {
  await sessao.terminarTrocas();
  await UmaDeCadaVez.terminarAcoes(esperaDoBackupAoSair);
  final onde = tela();
  if (NaoPerdeODigitado.haDigitado &&
      onde != null &&
      onde.mounted &&
      !await querDescartar(onde)) {
    return false;
  }
  // a troca pedida durante as esperas de cima
  await sessao.terminarTrocas();
  return true;
}
