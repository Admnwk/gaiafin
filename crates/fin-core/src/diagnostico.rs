// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Autoteste do nucleo: prova, no aparelho em que roda, que o banco cifrado funciona de ponta a ponta.
//!
//! Usa um banco descartavel e uma chave sorteada na hora; nao toca nos dados de quem usa.

use crate::banco::{Banco, Chave};
use crate::Erro;
use std::path::Path;

/// O texto que o autoteste grava e le de volta. Tambem e' o que ele procura no arquivo para provar a cifra.
const MARCA: &str = "gravado e lido pelo núcleo";

/// O resultado do autoteste.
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
    /// O arquivo gravado nao e' um banco em claro nem traz a linha legivel.
    pub arquivo_ilegivel: bool,
    /// Outra chave nao abriu o arquivo.
    pub outra_chave_recusada: bool,
}

impl Autoteste {
    /// Todas as provas passaram.
    #[must_use]
    pub fn passou(&self) -> bool {
        self.linha == MARCA && self.arquivo_ilegivel && self.outra_chave_recusada
    }
}

/// Roda o autoteste numa pasta em que o programa pode gravar. O banco descartavel e' apagado no fim.
///
/// # Errors
/// O [`Erro`] da etapa que falhou.
pub fn autoteste(pasta: &Path) -> Result<Autoteste, Erro> {
    let caminho = pasta.join("autoteste.db");
    limpar(&caminho);
    let resultado = rodar(&caminho);
    limpar(&caminho);
    resultado
}

fn rodar(caminho: &Path) -> Result<Autoteste, Erro> {
    let chave = Chave::sortear()?;
    {
        let banco = Banco::abrir(caminho, &chave)?;
        banco.gravar_meta("autoteste", MARCA)?;
    }
    let bytes = std::fs::read(caminho)?;
    let arquivo_ilegivel = !crate::banco::em_claro(caminho)? && !contem(&bytes, MARCA.as_bytes());
    let outra_chave_recusada = matches!(
        Banco::abrir(caminho, &Chave::sortear()?),
        Err(Erro::ChaveErrada)
    );
    let banco = Banco::abrir(caminho, &chave)?;
    Ok(Autoteste {
        versao: env!("CARGO_PKG_VERSION").to_string(),
        cifra: banco.versao_da_cifra()?,
        esquema: banco.esquema()?,
        linha: banco.ler_meta("autoteste")?.unwrap_or_default(),
        arquivo_ilegivel,
        outra_chave_recusada,
    })
}

fn contem(onde: &[u8], trecho: &[u8]) -> bool {
    onde.windows(trecho.len()).any(|j| j == trecho)
}

/// Apaga o banco descartavel e os arquivos que o banco cria ao lado dele. Nao existir nao e' erro.
fn limpar(caminho: &Path) {
    for sufixo in ["", "-wal", "-shm"] {
        let mut nome = caminho.as_os_str().to_owned();
        nome.push(sufixo);
        let _ = std::fs::remove_file(nome);
    }
}
