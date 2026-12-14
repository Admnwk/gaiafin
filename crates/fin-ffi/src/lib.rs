// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Ponte entre o aplicativo e o nucleo do gaiafin.
//!
//! As funcoes de [`api`] sao as que o aplicativo chama. Elas so' traduzem a entrada, chamam o nucleo e traduzem a
//! saida: nenhuma regra mora aqui.

pub mod api;
mod frb_generated;
