// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! O que o aplicativo chama.

use std::path::Path;

/// O erro que chega ao aplicativo: so' o codigo. O texto de tela e' escolhido la'.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Falha {
    /// O codigo estavel do erro (por exemplo `banco.chave_errada`).
    pub codigo: String,
}

impl From<fin_core::Erro> for Falha {
    fn from(e: fin_core::Erro) -> Self {
        Self {
            codigo: e.codigo().to_string(),
        }
    }
}

/// O resultado do autoteste do nucleo.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Autoteste {
    /// A versao do nucleo.
    pub versao: String,
    /// A versao da cifra compilada no programa.
    pub cifra: String,
    /// A versao do desenho das tabelas.
    pub esquema: u32,
    /// A linha lida de volta do banco cifrado.
    pub linha: String,
    /// O arquivo gravado nao e' legivel sem a chave.
    pub arquivo_ilegivel: bool,
    /// Outra chave nao abriu o arquivo.
    pub outra_chave_recusada: bool,
    /// Todas as provas passaram.
    pub passou: bool,
}

/// Prepara a ponte quando o aplicativo abre.
#[flutter_rust_bridge::frb(init)]
pub fn iniciar() {
    flutter_rust_bridge::setup_default_user_utils();
}

/// Roda o autoteste do nucleo numa pasta em que o aplicativo pode gravar (a pasta temporaria dele).
///
/// # Errors
/// A [`Falha`] com o codigo do erro do nucleo.
pub fn autoteste(pasta: String) -> Result<Autoteste, Falha> {
    let r = fin_core::diagnostico::autoteste(Path::new(&pasta))?;
    Ok(Autoteste {
        passou: r.passou(),
        versao: r.versao,
        cifra: r.cifra,
        esquema: r.esquema,
        linha: r.linha,
        arquivo_ilegivel: r.arquivo_ilegivel,
        outra_chave_recusada: r.outra_chave_recusada,
    })
}
