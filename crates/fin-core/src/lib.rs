// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Nucleo do gaiafin: as regras e o banco cifrado.
//!
//! Nao conhece tela nem transporte. Quem mostra (o aplicativo) so' le a entrada, chama o nucleo e escreve a saida.

pub mod banco;
pub mod diagnostico;
mod erro;

pub use erro::Erro;
