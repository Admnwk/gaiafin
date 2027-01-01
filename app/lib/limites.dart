// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

/// Os limites que as telas poem nos campos: os mesmos do nucleo (`fin-tipos`). O contrato dos testes confere cada um: o
/// limite entra, e um a mais e' recusado.
library;

/// Quantas letras tem um nome (de conta, categoria, meta) e o texto de uma regra.
const int nomeMaximo = 60;

/// Quantas letras tem a descricao de um lancamento.
const int descricaoMaxima = 200;

/// Em quantas parcelas vai uma compra.
const int parcelasMaximas = 120;
