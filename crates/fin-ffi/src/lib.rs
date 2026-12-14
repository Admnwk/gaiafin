// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Ponte entre o aplicativo e o nucleo do gaiafin.
//!
//! As funcoes de [`api`] sao as que o aplicativo chama. Elas so' traduzem a entrada, chamam o nucleo e traduzem a
//! saida: nenhuma regra mora aqui.

pub mod api;
// O arquivo gerado fecha o `match` de cada lista de opcoes com um ramo que nunca roda e que o gerador escreve com
// `unimplemented!`. A licenca vale so' para o que e' gerado; o que e' escrito a mao continua sem ela.
#[allow(clippy::unimplemented)]
mod frb_generated;
