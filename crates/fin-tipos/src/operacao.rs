// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A operacao: uma mudanca de um registro, como ela fica gravada no registro de operacoes do aparelho.
//!
//! Toda escrita do nucleo e' uma operacao. O estado dos registros e' o resultado de aplicar as operacoes em
//! ordem; por isso o registro de operacoes basta para refazer o banco em outro aparelho.

use crate::{
    CamposCategoria, CamposConta, CamposEspaco, CamposLancamento, CamposMoldePlanilha,
    CamposObjetivo, CamposPulo, CamposRecorrencia, CamposRegraDeCategoria, CamposTeto,
    CamposTransferencia, Id, Relogio,
};
use serde::{Deserialize, Serialize};

/// Os campos que mudaram, por tipo de registro.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "entidade", content = "campos", rename_all = "snake_case")]
pub enum Mudanca {
    /// Mudanca de um espaco.
    Espaco(CamposEspaco),
    /// Mudanca de uma conta.
    Conta(CamposConta),
    /// Mudanca de uma categoria.
    Categoria(CamposCategoria),
    /// Mudanca de um lancamento.
    Lancamento(CamposLancamento),
    /// Mudanca de uma transferencia.
    Transferencia(CamposTransferencia),
    /// Mudanca de uma conta fixa.
    Recorrencia(CamposRecorrencia),
    /// Mudanca de um pulo de conta fixa.
    Pulo(CamposPulo),
    /// Mudanca de um teto do plano do mes.
    Teto(CamposTeto),
    /// Mudanca de uma meta.
    Objetivo(CamposObjetivo),
    /// Mudanca de uma regra de categoria.
    RegraDeCategoria(CamposRegraDeCategoria),
    /// Mudanca de um molde de planilha.
    MoldePlanilha(CamposMoldePlanilha),
}

/// Uma operacao gravada.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Operacao {
    /// O aparelho em que a operacao foi feita.
    pub aparelho: Id,
    /// A ordem da operacao dentro do aparelho: 1, 2, 3, sem pular.
    pub seq: i64,
    /// O relogio da operacao: ordena as operacoes de todos os aparelhos.
    pub relogio: Relogio,
    /// O espaco a que o registro pertence.
    pub espaco: Id,
    /// O registro que mudou.
    pub alvo: Id,
    /// O que mudou.
    #[serde(flatten)]
    pub mudanca: Mudanca,
}
