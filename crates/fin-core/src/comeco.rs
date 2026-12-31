// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! O comeco do banco: o primeiro espaco, com uma conta e as categorias.
//!
//! Tudo entra numa transacao so'. A primeira abertura cortada no meio nao deixa um espaco pela metade: ou nada entrou, e
//! a abertura seguinte faz de novo, ou entrou tudo.

use crate::banco::Banco;
use crate::registros::mudar_na;
use crate::tabelas::{existe, listar};
use crate::Erro;
use fin_tipos::{CamposCategoria, CamposConta, CamposEspaco, Categoria, Conta, Espaco};
use rusqlite::TransactionBehavior;

/// Uma categoria do comeco, com o nome das partes dela.
#[derive(Debug, Clone)]
pub struct CategoriaDeComeco {
    /// A categoria.
    pub campos: CamposCategoria,
    /// O nome de cada parte; a natureza, a cor e o icone sao os da categoria.
    pub partes: Vec<String>,
}

impl Banco {
    /// Os espacos do banco, do mais antigo para o mais novo; sem nenhum, cria o primeiro com a conta e as categorias
    /// dadas. O banco que ficou pela metade numa abertura cortada (de antes de o comeco ser uma transacao so') ganha o
    /// que nunca chegou a ter: a conta, se nenhuma existiu, e as categorias, se nenhuma existiu. O que quem usa excluiu
    /// conta como ja' existido e nao volta.
    ///
    /// # Errors
    /// [`Erro::Invalido`] se um campo for recusado; [`Erro::Banco`] se a gravacao falhar. Nos dois nada entra.
    pub fn garantir_comeco(
        &mut self,
        espaco: CamposEspaco,
        conta: CamposConta,
        categorias: &[CategoriaDeComeco],
    ) -> Result<Vec<Espaco>, Erro> {
        let agora = (self.relogio)();
        let tx = self
            .con
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let mut espacos: Vec<Espaco> = listar(&tx, "1 = 1 ORDER BY id", [])?;
        let primeiro = match espacos.first() {
            Some(espaco) => espaco.id,
            None => {
                let criado: Espaco = mudar_na(&tx, agora, None, None, espaco)?;
                let id = criado.id;
                espacos.push(criado);
                id
            }
        };
        let nunca_houve = |tabela: &str| {
            existe(&tx, &format!("SELECT 1 FROM {tabela} LIMIT 1"), []).map(|houve| !houve)
        };
        if nunca_houve("conta")? {
            mudar_na::<Conta>(&tx, agora, None, Some(primeiro), conta)?;
        }
        if nunca_houve("categoria")? {
            for categoria in categorias {
                let mae: Categoria =
                    mudar_na(&tx, agora, None, Some(primeiro), categoria.campos.clone())?;
                for parte in &categoria.partes {
                    let campos = CamposCategoria {
                        nome: Some(parte.clone()),
                        pai: Some(Some(mae.id)),
                        ..categoria.campos.clone()
                    };
                    mudar_na::<Categoria>(&tx, agora, None, Some(primeiro), campos)?;
                }
            }
        }
        tx.commit()?;
        Ok(espacos)
    }
}
