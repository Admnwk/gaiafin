// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

import 'dart:math';

import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../nucleo.dart';
import '../pecas.dart';
import '../sessao.dart';
import '../textos.dart';
import '../uma_vez.dart';
import 'backup.dart';
import 'frase.dart';
import 'segredo.dart';

enum _Passo { boasVindas, segredo, frase, conferir, biometria }

/// A primeira abertura: boas-vindas, criar o PIN (ou a senha), anotar a frase de recuperacao e, se o aparelho
/// tiver, ligar a biometria. Nenhum cadastro, nenhuma conta em servidor.
class PrimeiraVez extends StatefulWidget {
  const PrimeiraVez({super.key, required this.sessao, this.sorteio});

  final Sessao sessao;

  /// O sorteio das palavras conferidas; o teste passa um conhecido.
  final Random? sorteio;

  @override
  State<PrimeiraVez> createState() => _EstadoDaPrimeiraVez();
}

class _EstadoDaPrimeiraVez extends State<PrimeiraVez>
    with UmaDeCadaVez, SemVoltar {
  _Passo _passo = .boasVindas;
  String _frase = '';
  TipoDeSegredo _tipo = .pin;
  final _passoAtras = PassoAtras();

  Sessao get _sessao => widget.sessao;

  Future<void> _criar(String segredo, TipoDeSegredo tipo) async {
    // uma vez: EscolherSegredo._entregar
    final frase = await semVoltar(() => _sessao.criar(segredo, tipo));
    if (!mounted) return;
    setState(() {
      _frase = frase;
      _tipo = tipo;
      _passo = .frase;
    });
  }

  Future<void> _conferida() async {
    await semVoltar(() => _sessao.preferencias.marcarFrase(conferida: true));
    if (!mounted) return;
    if (_sessao.biometriaDisponivel) {
      setState(() => _passo = .biometria);
    } else {
      await _concluir();
    }
  }

  Future<void> _concluir({bool comBiometria = false}) => umaVez(() async {
    try {
      if (comBiometria) await _sessao.ligarBiometria();
    } on Object catch (erro) {
      // a biometria que nao ligou nao impede de entrar: da' para ligar depois, nos ajustes
      if (mounted) mostrarFalha(context, erro);
    }
    // a frase so' sai da memoria com o aplicativo aberto: se o comeco do banco falhar, da' para ver de novo
    await _sessao.concluirPrimeiraVez();
    _frase = '';
  });

  /// Na tela da frase o Voltar fecharia o aplicativo, e a frase, que so' aparece aqui, se perderia sem aviso.
  Future<void> _sairDaFrase() async {
    final sair = await querSairSemAnotar(
      context,
      'Só esta frase abre os seus dados se você esquecer o PIN ou a senha, e ela não aparece de novo. Se sair agora, '
      'anote uma frase nova quando voltar: o aplicativo vai lembrar.',
    );
    if (sair) await SystemNavigator.pop();
  }

  Future<void> _verExemplo() => umaVez(_sessao.entrarNaDemonstracao);

  @override
  Widget build(BuildContext context) {
    final voltar = switch (_passo) {
      _ when preso || ocupado => () {},
      _Passo.frase => _sairDaFrase,
      _Passo.segredo => () {
        if (_passoAtras.tentar()) return;
        setState(() => _passo = .boasVindas);
      },
      _Passo.conferir => () => setState(() => _passo = .frase),
      _ => null,
    };
    return PopScope(
      canPop: voltar == null,
      onPopInvokedWithResult: (saiu, _) {
        if (!saiu) voltar?.call();
      },
      child: Scaffold(
        appBar: _passo == .boasVindas
            ? null
            : AppBar(
                automaticallyImplyLeading: false,
                leading: voltar == null || _passo == .frase
                    ? null
                    : IconButton(
                        tooltip: 'Voltar',
                        icon: const Icon(Icons.arrow_back),
                        onPressed: voltar,
                      ),
                title: Text(switch (_passo) {
                  _Passo.segredo => 'Passo 1 de 3',
                  _Passo.frase || _Passo.conferir => 'Passo 2 de 3',
                  _ => 'Passo 3 de 3',
                }),
              ),
        body: SafeArea(
          child: switch (_passo) {
            _Passo.boasVindas => _BoasVindas(
              ocupado: ocupado,
              aoComecar: () => setState(() => _passo = .segredo),
              aoRestaurar: () => Navigator.of(context).push<void>(
                MaterialPageRoute(
                  builder: (_) =>
                      TelaRestaurar(sessao: _sessao, porCima: false),
                ),
              ),
              aoVerExemplo: _verExemplo,
            ),
            _Passo.segredo => EscolherSegredo(
              nucleo: _sessao.nucleo,
              passoAtras: _passoAtras,
              aoEscolher: _criar,
            ),
            _Passo.frase => MostrarFrase(
              frase: _frase,
              aoAnotar: () => setState(() => _passo = .conferir),
            ),
            _Passo.conferir => ConferirFrase(
              frase: _frase,
              sorteio: widget.sorteio,
              aoConferir: _conferida,
              aoVerDeNovo: () => setState(() => _passo = .frase),
            ),
            _Passo.biometria => _Biometria(
              tipo: _tipo,
              ocupado: ocupado,
              aoLigar: () => _concluir(comBiometria: true),
              aoPular: _concluir,
            ),
          },
        ),
      ),
    );
  }
}

class _BoasVindas extends StatelessWidget {
  const _BoasVindas({
    required this.ocupado,
    required this.aoComecar,
    required this.aoRestaurar,
    required this.aoVerExemplo,
  });

  final bool ocupado;
  final VoidCallback aoComecar;

  /// Quem ja' tem um backup (de outro aparelho) comeca por ele.
  final VoidCallback aoRestaurar;
  final VoidCallback aoVerExemplo;

  @override
  Widget build(BuildContext context) {
    final tema = Theme.of(context);
    Widget promessa(IconData icone, String titulo, String texto) => Padding(
      padding: const .symmetric(vertical: 10),
      child: Row(
        crossAxisAlignment: .start,
        children: [
          Icon(icone, color: tema.colorScheme.primary),
          const SizedBox(width: 16),
          Expanded(
            child: Column(
              crossAxisAlignment: .start,
              children: [
                Text(titulo, style: tema.textTheme.titleMedium),
                const SizedBox(height: 2),
                Text(
                  texto,
                  style: tema.textTheme.bodyMedium?.copyWith(
                    color: tema.colorScheme.onSurfaceVariant,
                  ),
                ),
              ],
            ),
          ),
        ],
      ),
    );
    return Coluna(
      rolavel: true,
      largura: 480,
      child: Padding(
        padding: const .fromLTRB(24, 32, 24, 24),
        child: Column(
          crossAxisAlignment: .start,
          children: [
            Text(
              'gaiafin',
              style: tema.textTheme.displaySmall?.copyWith(
                color: tema.colorScheme.primary,
              ),
            ),
            const SizedBox(height: 8),
            Text(
              'O seu dinheiro, anotado no seu aparelho.',
              style: tema.textTheme.titleLarge,
            ),
            const SizedBox(height: 24),
            promessa(
              Icons.lock_outline,
              'Fica só aqui',
              'Os dados moram neste aparelho, num banco cifrado. Nada vai para servidor.',
            ),
            promessa(
              Icons.person_off_outlined,
              'Sem cadastro',
              'Não pede e-mail, telefone nem documento. Você cria um PIN e começa.',
            ),
            promessa(
              Icons.key_outlined,
              'A chave é sua',
              'Uma frase de recuperação, que só você anota, abre tudo se você esquecer o PIN ou a senha.',
            ),
            const Spacer(),
            SizedBox(
              width: double.infinity,
              child: FilledButton(
                onPressed: ocupado ? null : aoComecar,
                child: const Text('Começar'),
              ),
            ),
            const SizedBox(height: 8),
            SizedBox(
              width: double.infinity,
              child: OutlinedButton(
                key: const Key('ja_tenho_backup'),
                onPressed: ocupado ? null : aoRestaurar,
                child: const Text('Já tenho um backup'),
              ),
            ),
            const SizedBox(height: 8),
            SizedBox(
              width: double.infinity,
              child: TextButton(
                onPressed: ocupado ? null : aoVerExemplo,
                child: ocupado
                    ? const SizedBox(
                        width: 20,
                        height: 20,
                        child: CircularProgressIndicator(strokeWidth: 3),
                      )
                    : const Text('Ver com dados de exemplo'),
              ),
            ),
          ],
        ),
      ),
    );
  }
}

class _Biometria extends StatelessWidget {
  const _Biometria({
    required this.tipo,
    required this.ocupado,
    required this.aoLigar,
    required this.aoPular,
  });

  /// O segredo que acabou de ser criado: continua valendo ao lado da biometria.
  final TipoDeSegredo tipo;
  final bool ocupado;
  final VoidCallback aoLigar;
  final VoidCallback aoPular;

  @override
  Widget build(BuildContext context) {
    final tema = Theme.of(context);
    return Coluna(
      rolavel: true,
      largura: 420,
      child: Padding(
        padding: const .fromLTRB(24, 8, 24, 24),
        child: Column(
          children: [
            const Spacer(),
            Icon(Icons.fingerprint, size: 72, color: tema.colorScheme.primary),
            const SizedBox(height: 16),
            Text(
              'Abrir com a biometria?',
              style: tema.textTheme.headlineSmall,
              textAlign: .center,
            ),
            const SizedBox(height: 8),
            Text(
              'O dedo ou o rosto que já destrava este aparelho passa a abrir o aplicativo. ${comMaiuscula(oSegredo(tipo))} continua valendo.',
              style: tema.textTheme.bodyMedium?.copyWith(
                color: tema.colorScheme.onSurfaceVariant,
              ),
              textAlign: .center,
            ),
            const Spacer(),
            SizedBox(
              width: double.infinity,
              child: FilledButton(
                onPressed: ocupado ? null : aoLigar,
                child: const Text('Ligar a biometria'),
              ),
            ),
            const SizedBox(height: 8),
            SizedBox(
              width: double.infinity,
              child: TextButton(
                onPressed: ocupado ? null : aoPular,
                child: const Text('Agora não'),
              ),
            ),
          ],
        ),
      ),
    );
  }
}
