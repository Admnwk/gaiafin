// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

import 'package:material_ui/material_ui.dart';

import '../nucleo.dart';
import '../sessao.dart';
import '../textos.dart';
import '../uma_vez.dart';

/// Avisa no pe' da tela o que saiu e oferece o Desfazer. O aviso vai pelo mensageiro guardado, porque a tela de quem
/// excluiu ja' fechou quando o Desfazer e' tocado.
void avisarComDesfazer(
  ScaffoldMessengerState avisos,
  Sessao sessao,
  String texto,
  Future<void> Function() desfazer, {
  String rotulo = 'Desfazer',
}) {
  avisos
    ..hideCurrentSnackBar()
    ..showSnackBar(
      SnackBar(
        content: Text(texto),
        duration: const Duration(seconds: 6),
        // aviso com acao, por padrao, fica ate' alguem fechar: este some sozinho
        persist: false,
        action: SnackBarAction(
          key: const Key('desfazer'),
          label: rotulo,
          onPressed: () => UmaDeCadaVez.contar(() async {
            try {
              await desfazer();
            } on Object catch (erro, pilha) {
              relatarSeNaoFalha(erro, pilha);
              avisos
                ..hideCurrentSnackBar()
                ..showSnackBar(SnackBar(content: Text(textoDaFalha(erro))));
            }
            // tambem depois da falha: de varias, as que ja' voltaram aparecem
            await sessao.depoisDeGravar();
          }),
        ),
      ),
    );
}

/// O aviso de um registro excluido; o Desfazer o restaura.
void avisarExcluido(
  ScaffoldMessengerState avisos,
  Sessao sessao,
  String texto,
  TipoDeRegistro tipo,
  String id,
) => avisarComDesfazer(
  avisos,
  sessao,
  texto,
  // uma vez: SnackBarAction, um toque so'
  () => sessao.nucleo.restaurar(tipo, id),
);
