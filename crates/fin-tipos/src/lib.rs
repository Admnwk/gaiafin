// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Os tipos de valor e do contrato do gaiafin.
//!
//! Dinheiro em centavos, data de calendario, identificador, relogio das operacoes, os registros (espaco, conta,
//! categoria, lancamento, transferencia) e a operacao que muda um registro. Aqui so' ha' conta e conferencia de
//! valor: nada de banco, de arquivo, de relogio do aparelho nem de tela.

mod data;
mod dinheiro;
mod id;
mod invalido;
mod operacao;
mod registros;
mod relogio;
pub mod texto;

pub use data::Data;
pub use dinheiro::Dinheiro;
pub use id::Id;
pub use invalido::Invalido;
pub use operacao::{Mudanca, Operacao};
pub use registros::{
    Campos, CamposCategoria, CamposConta, CamposEspaco, CamposLancamento, CamposTransferencia,
    Categoria, Conta, Espaco, Lancamento, Natureza, Registro, TipoConta, TipoEspaco, Transferencia,
};
pub use relogio::{Instante, Relogio};
