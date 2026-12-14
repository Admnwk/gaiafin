// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

import 'package:material_ui/material_ui.dart';

import '../ponte/api.dart' show Autoteste, Falha;
import '../textos.dart';

/// Mostra o autoteste do nucleo: o banco cifrado gravado e lido neste aparelho.
class TelaAutoteste extends StatefulWidget {
  const TelaAutoteste({super.key, required this.executar});

  /// Roda o autoteste no nucleo.
  final Future<Autoteste> Function() executar;

  @override
  State<TelaAutoteste> createState() => _EstadoDaTela();
}

class _EstadoDaTela extends State<TelaAutoteste> {
  late Future<Autoteste> _resultado = widget.executar();

  void _rodarDeNovo() {
    setState(() {
      _resultado = widget.executar();
    });
  }

  @override
  Widget build(BuildContext context) {
    return Scaffold(
      appBar: AppBar(title: const Text('Autoteste do núcleo')),
      body: SafeArea(
        child: Center(
          child: ConstrainedBox(
            constraints: const BoxConstraints(maxWidth: 560),
            child: FutureBuilder<Autoteste>(
              future: _resultado,
              builder: (context, foto) {
                if (foto.connectionState != ConnectionState.done) {
                  return const Center(
                    key: Key('autoteste_rodando'),
                    child: CircularProgressIndicator(),
                  );
                }
                if (foto.hasError) {
                  return _Falhou(erro: foto.error!, tentarDeNovo: _rodarDeNovo);
                }
                return _Resultado(
                  resultado: foto.requireData,
                  rodarDeNovo: _rodarDeNovo,
                );
              },
            ),
          ),
        ),
      ),
    );
  }
}

class _Resultado extends StatelessWidget {
  const _Resultado({required this.resultado, required this.rodarDeNovo});

  final Autoteste resultado;
  final VoidCallback rodarDeNovo;

  @override
  Widget build(BuildContext context) {
    final cores = Theme.of(context).colorScheme;
    final textos = Theme.of(context).textTheme;
    final passou = resultado.passou;
    return ListView(
      padding: const EdgeInsets.all(16),
      children: [
        Card(
          key: const Key('autoteste_estado'),
          color: passou ? cores.primaryContainer : cores.errorContainer,
          child: Padding(
            padding: const EdgeInsets.all(20),
            child: Row(
              children: [
                Icon(
                  passou ? Icons.verified_outlined : Icons.error_outline,
                  size: 36,
                  color: passou
                      ? cores.onPrimaryContainer
                      : cores.onErrorContainer,
                ),
                const SizedBox(width: 16),
                Expanded(
                  child: Text(
                    passou
                        ? 'O banco cifrado funciona neste aparelho.'
                        : 'O banco cifrado não passou no teste.',
                    style: textos.titleMedium?.copyWith(
                      color: passou
                          ? cores.onPrimaryContainer
                          : cores.onErrorContainer,
                    ),
                  ),
                ),
              ],
            ),
          ),
        ),
        const SizedBox(height: 8),
        _Linha(rotulo: 'Versão do núcleo', valor: resultado.versao),
        _Linha(rotulo: 'Cifra do banco', valor: resultado.cifra),
        _Linha(rotulo: 'Versão das tabelas', valor: '${resultado.esquema}'),
        _Linha(rotulo: 'Lido do banco cifrado', valor: resultado.linha),
        _Linha(
          rotulo: 'Arquivo ilegível sem a chave',
          valor: resultado.arquivoIlegivel ? 'sim' : 'não',
          certo: resultado.arquivoIlegivel,
        ),
        _Linha(
          rotulo: 'Outra chave foi recusada',
          valor: resultado.outraChaveRecusada ? 'sim' : 'não',
          certo: resultado.outraChaveRecusada,
        ),
        const SizedBox(height: 16),
        Align(
          alignment: .centerLeft,
          child: FilledButton.tonalIcon(
            key: const Key('autoteste_rodar'),
            onPressed: rodarDeNovo,
            icon: const Icon(Icons.refresh),
            label: const Text('Rodar de novo'),
          ),
        ),
      ],
    );
  }
}

class _Linha extends StatelessWidget {
  const _Linha({required this.rotulo, required this.valor, this.certo});

  final String rotulo;
  final String valor;

  /// `null` quando a linha so' informa; senao, se o valor e' o esperado.
  final bool? certo;

  @override
  Widget build(BuildContext context) {
    final cores = Theme.of(context).colorScheme;
    return ListTile(
      title: Text(rotulo),
      subtitle: Text(valor),
      trailing: switch (certo) {
        null => null,
        true => Icon(Icons.check_circle_outline, color: cores.primary),
        false => Icon(Icons.cancel_outlined, color: cores.error),
      },
    );
  }
}

class _Falhou extends StatelessWidget {
  const _Falhou({required this.erro, required this.tentarDeNovo});

  final Object erro;
  final VoidCallback tentarDeNovo;

  @override
  Widget build(BuildContext context) {
    final erro = this.erro;
    final texto = erro is Falha
        ? textoDoErro(erro.codigo)
        : textoDoErro('aplicativo.inesperado');
    return Padding(
      key: const Key('autoteste_falhou'),
      padding: const EdgeInsets.all(24),
      child: Column(
        mainAxisAlignment: .center,
        children: [
          Icon(
            Icons.error_outline,
            size: 48,
            color: Theme.of(context).colorScheme.error,
          ),
          const SizedBox(height: 16),
          Text(texto, textAlign: .center),
          const SizedBox(height: 16),
          FilledButton(
            onPressed: tentarDeNovo,
            child: const Text('Tentar de novo'),
          ),
        ],
      ),
    );
  }
}
