// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../falhas.dart';
import '../pecas.dart';
import '../uma_vez.dart';

/// As falhas inesperadas que este aparelho anotou: ver, copiar (para quem quiser relatar) e apagar.
class TelaDeFalhas extends StatefulWidget {
  const TelaDeFalhas({super.key, required this.registro});

  final RegistroDeFalhas registro;

  @override
  State<TelaDeFalhas> createState() => _EstadoDasFalhas();
}

class _EstadoDasFalhas extends State<TelaDeFalhas> with UmaDeCadaVez {
  Future<void> _copiar() => umaVez(() async {
    final avisos = ScaffoldMessenger.of(context);
    await Clipboard.setData(
      ClipboardData(
        text: widget.registro.falhas.map((f) => f.texto).join('\n\n'),
      ),
    );
    avisos
      ..hideCurrentSnackBar()
      ..showSnackBar(const SnackBar(content: Text('Copiado.')));
  });

  Future<void> _apagar() => umaVez(widget.registro.apagar);

  @override
  Widget build(BuildContext context) {
    final tema = Theme.of(context);
    final suave = tema.textTheme.bodyMedium?.copyWith(
      color: tema.colorScheme.onSurfaceVariant,
    );
    return ListenableBuilder(
      listenable: widget.registro,
      builder: (context, _) {
        final falhas = widget.registro.falhas;
        return Scaffold(
          appBar: AppBar(
            title: const Text('Registro de falhas'),
            actions: [
              if (falhas.isNotEmpty) ...[
                IconButton(
                  key: const Key('copiar_falhas'),
                  tooltip: 'Copiar tudo',
                  icon: const Icon(Icons.copy_outlined),
                  onPressed: ocupado ? null : _copiar,
                ),
                IconButton(
                  key: const Key('apagar_falhas'),
                  tooltip: 'Apagar o registro',
                  icon: const Icon(Icons.delete_outline),
                  onPressed: ocupado ? null : _apagar,
                ),
              ],
            ],
          ),
          body: SafeArea(
            child: Coluna(
              largura: 720,
              child: ListView(
                padding: const .fromLTRB(20, 8, 20, 24),
                children: [
                  Text(
                    'O que deu errado por dentro do aplicativo neste aparelho, sem valor, nome nem descrição. '
                    'Nada é enviado: para relatar um problema, copie e mande você.',
                    style: suave,
                  ),
                  const SizedBox(height: 16),
                  if (falhas.isEmpty)
                    Text(
                      'Nenhuma falha anotada.',
                      key: const Key('sem_falhas'),
                      style: tema.textTheme.bodyLarge,
                    ),
                  for (final f in falhas)
                    Padding(
                      padding: const .only(bottom: 16),
                      child: SelectableText(
                        f.texto,
                        style: tema.textTheme.bodySmall,
                      ),
                    ),
                ],
              ),
            ),
          ),
        );
      },
    );
  }
}
