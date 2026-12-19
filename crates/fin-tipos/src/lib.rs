// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Os tipos de valor e do contrato do gaiafin.
//!
//! Dinheiro em centavos, data de calendario, identificador, relogio das operacoes, os registros (espaco, conta,
//! categoria, lancamento, transferencia) e a operacao que muda um registro; a conta do plano do mes e a da
//! importacao de extrato. Aqui so' ha' conta e conferencia de
//! valor: nada de banco, de arquivo, de relogio do aparelho nem de tela.

mod cartao;
mod data;
mod dinheiro;
mod id;
pub mod importar;
mod invalido;
mod mes;
mod operacao;
mod plano;
mod recorrencia;
mod registros;
mod relogio;
pub mod texto;

pub use cartao::Ciclo;
pub use data::Data;
pub use dinheiro::Dinheiro;
pub use id::Id;
pub use invalido::Invalido;
pub use mes::Mes;
pub use operacao::{Mudanca, Operacao};
pub use plano::{
    CategoriaNoPlano, EntradaDoPlano, GastoDaCategoria, MetaDoPlano, MetaNoPlano, Origem,
    PlanoDoMes, SituacaoDaCategoria, SituacaoDaMeta,
};
pub use recorrencia::{Competencia, Frequencia, Ocorrencia, Regra};
pub use registros::{
    Campos, CamposCategoria, CamposConta, CamposEspaco, CamposLancamento, CamposMoldePlanilha,
    CamposObjetivo, CamposPulo, CamposRecorrencia, CamposRegraDeCategoria, CamposTeto,
    CamposTransferencia, Categoria, Conta, Espaco, Lancamento, MoldePlanilha, Natureza, Objetivo,
    Pulo, Recorrencia, Registro, RegraDeCategoria, Teto, TipoConta, TipoEspaco, Transferencia,
};
pub use relogio::{Instante, Relogio};
