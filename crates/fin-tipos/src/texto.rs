// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Os textos que quem usa digita: nome e descricao.

use crate::Invalido;

/// Quantos caracteres, no maximo, tem um nome (de espaco, de conta, de categoria).
pub const NOME_MAXIMO: usize = 60;

/// Quantos caracteres, no maximo, tem a descricao de um lancamento ou de uma transferencia.
pub const DESCRICAO_MAXIMA: usize = 200;

/// O nome pronto para gravar: sem espacos nas pontas.
///
/// # Errors
/// [`Invalido::Texto`] se ficar vazio, passar de [`NOME_MAXIMO`] caracteres ou tiver caractere de controle.
pub fn nome(texto: &str) -> Result<String, Invalido> {
    let limpo = limpar(texto, NOME_MAXIMO)?;
    if limpo.is_empty() {
        return Err(Invalido::Texto);
    }
    Ok(limpo)
}

/// A descricao pronta para gravar: sem espacos nas pontas. Pode ser vazia.
///
/// # Errors
/// [`Invalido::Texto`] se passar de [`DESCRICAO_MAXIMA`] caracteres ou tiver caractere de controle (quebra de
/// linha inclusive).
pub fn descricao(texto: &str) -> Result<String, Invalido> {
    limpar(texto, DESCRICAO_MAXIMA)
}

fn limpar(texto: &str, maximo: usize) -> Result<String, Invalido> {
    let limpo = texto.trim();
    if limpo.chars().count() > maximo || limpo.chars().any(char::is_control) {
        return Err(Invalido::Texto);
    }
    Ok(limpo.to_string())
}
