// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! As notas fiscais lidas pelo QR Code: a mesma nota lida de novo e' reconhecida pela chave de acesso, e a loja
//! (o CNPJ do emitente) lembra a descricao e a categoria do ultimo lancamento feito com uma nota dela.
//!
//! A loja nao tem tabela propria: ela e' o lancamento VIVO mais recente lembrado com aquele CNPJ, como esta' agora
//! (quem renomeia o lancamento "Nota fiscal 11.222..." para "Padaria" ensina o nome da loja). Lancamento excluido
//! nao conta: nem como nota ja' lancada, nem como loja.

use crate::banco::Banco;
use crate::tabelas::ler;
use crate::Erro;
use fin_tipos::{Id, Invalido, Lancamento};
use rusqlite::{OptionalExtension, TransactionBehavior};

/// O tamanho da chave de acesso da nota.
pub const CHAVE_DA_NOTA: usize = 44;

/// O tamanho do CNPJ (numerico ou alfanumerico).
pub const CNPJ: usize = 14;

/// O que o aparelho ja' sabe de uma nota lida.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct NotaConhecida {
    /// O lancamento (vivo) ja' feito com esta mesma nota.
    pub lancamento: Option<Lancamento>,
    /// A descricao e a categoria do ultimo lancamento (vivo) de uma nota desta loja.
    pub loja: Option<Loja>,
}

/// O que a loja ensinou.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Loja {
    /// A descricao do ultimo lancamento da loja.
    pub descricao: String,
    /// A categoria dele, se tiver.
    pub categoria: Option<Id>,
}

/// Chave de 44 e CNPJ de 14, so' digitos e letras maiusculas (o CNPJ alfanumerico entra na chave).
fn valida(texto: &str, tamanho: usize) -> Result<(), Erro> {
    if texto.len() == tamanho
        && texto
            .bytes()
            .all(|b| b.is_ascii_digit() || b.is_ascii_uppercase())
    {
        Ok(())
    } else {
        Err(Invalido::Texto.into())
    }
}

impl Banco {
    /// O que se sabe da nota (pela chave) e da loja (pelo CNPJ) no espaco.
    ///
    /// # Errors
    /// [`Erro::Invalido`] se a chave ou o CNPJ estiverem fora da forma; [`Erro::Banco`] se a leitura falhar.
    pub fn nota_conhecida(
        &self,
        espaco: Id,
        chave: &str,
        cnpj: &str,
    ) -> Result<NotaConhecida, Erro> {
        valida(chave, CHAVE_DA_NOTA)?;
        valida(cnpj, CNPJ)?;
        let espaco = espaco.to_string();
        let da_nota: Option<String> = self
            .con
            .query_row(
                "SELECT n.lancamento_id FROM nota_lida n JOIN lancamento l ON l.id = n.lancamento_id
                 WHERE n.chave = ?1 AND n.espaco_id = ?2 AND l.excluido = 0",
                (chave, &espaco),
                |l| l.get(0),
            )
            .optional()?;
        let da_loja: Option<String> = self
            .con
            .query_row(
                "SELECT n.lancamento_id FROM nota_lida n JOIN lancamento l ON l.id = n.lancamento_id
                 WHERE n.cnpj = ?1 AND n.espaco_id = ?2 AND l.excluido = 0
                 ORDER BY n.lida_em DESC, n.chave DESC LIMIT 1",
                (cnpj, &espaco),
                |l| l.get(0),
            )
            .optional()?;
        let lancamento = |id: Option<String>| -> Result<Option<Lancamento>, Erro> {
            match id {
                Some(id) => ler::<Lancamento>(
                    &self.con,
                    Id::de_texto(&id).map_err(|_| Erro::NaoEncontrado)?,
                ),
                None => Ok(None),
            }
        };
        Ok(NotaConhecida {
            lancamento: lancamento(da_nota)?,
            loja: lancamento(da_loja)?.map(|l| Loja {
                descricao: l.descricao,
                categoria: l.categoria,
            }),
        })
    }

    /// Lembra que a nota (chave, CNPJ do emitente) foi lancada no lancamento dado. A mesma nota lembrada de novo
    /// (lancada outra vez depois de excluida) passa a apontar para o lancamento novo.
    ///
    /// # Errors
    /// [`Erro::Invalido`] se a chave ou o CNPJ estiverem fora da forma; [`Erro::Referencia`] se o lancamento nao
    /// existir, estiver excluido ou for de outro espaco; [`Erro::Banco`] se a gravacao falhar.
    pub fn lembrar_nota(
        &mut self,
        espaco: Id,
        chave: &str,
        cnpj: &str,
        lancamento: Id,
    ) -> Result<(), Erro> {
        valida(chave, CHAVE_DA_NOTA)?;
        valida(cnpj, CNPJ)?;
        let agora = (self.relogio)();
        let tx = self
            .con
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        match ler::<Lancamento>(&tx, lancamento)? {
            Some(l) if !l.excluido && l.espaco == espaco => {}
            _ => return Err(Erro::Referencia),
        }
        tx.execute(
            "INSERT INTO nota_lida (chave, espaco_id, cnpj, lancamento_id, lida_em) VALUES (?1, ?2, ?3, ?4, ?5)
             ON CONFLICT (chave) DO UPDATE SET espaco_id = ?2, cnpj = ?3, lancamento_id = ?4, lida_em = ?5",
            (
                chave,
                espaco.to_string(),
                cnpj,
                lancamento.to_string(),
                agora,
            ),
        )?;
        tx.commit()?;
        Ok(())
    }
}
