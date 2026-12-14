// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! O erro do nucleo. Nunca leva caminho de arquivo, comando do banco nem dado de quem usa: so' o que aconteceu.

use fin_tipos::Invalido;

/// O que pode dar errado no nucleo.
#[derive(Debug, thiserror::Error, PartialEq, Eq)]
#[non_exhaustive]
pub enum Erro {
    /// A chave informada nao abre o arquivo.
    #[error("a chave nao abre este banco")]
    ChaveErrada,
    /// O arquivo e' um banco legivel por qualquer programa: o nucleo recusa trabalhar nele.
    #[error("o arquivo existe e nao esta cifrado")]
    NaoCifrado,
    /// O programa foi compilado sem a cifra: nada e' gravado.
    #[error("o programa foi compilado sem a cifra do banco")]
    SemCifra,
    /// O arquivo foi gravado por uma versao mais nova do programa.
    #[error("o banco e' de uma versao mais nova do programa")]
    VersaoMaisNova,
    /// O banco recusou a operacao; o texto e' so' o nome do codigo de erro.
    #[error("falha no banco ({0})")]
    Banco(String),
    /// O sistema recusou ler ou gravar o arquivo.
    #[error("falha de arquivo ({0:?})")]
    Arquivo(std::io::ErrorKind),
    /// O sistema nao entregou numeros aleatorios.
    #[error("sem fonte de numeros aleatorios")]
    Sorteio,
    /// Um valor ou uma regra do proprio registro foi recusada.
    #[error(transparent)]
    Invalido(#[from] Invalido),
    /// O registro nao existe ou esta' excluido.
    #[error("o registro nao existe")]
    NaoEncontrado,
    /// Outro registro vivo depende deste: ele nao pode ser excluido.
    #[error("o registro ainda e' usado por outro")]
    EmUso,
    /// O espaco, a conta ou a categoria citados nao existem, estao excluidos ou sao de outro espaco.
    #[error("o espaco, a conta ou a categoria citados nao existem neste espaco")]
    Referencia,
    /// Categoria tem dois niveis: a mae nao pode ter mae, e quem tem filhas nao vira filha.
    #[error("categoria tem no maximo dois niveis")]
    CategoriaNivel,
    /// A categoria filha tem de ser da mesma natureza da mae.
    #[error("a categoria filha tem de ser da natureza da mae")]
    CategoriaNatureza,
    /// Uma operacao gravada no registro de operacoes nao pode ser lida.
    #[error("operacao ilegivel no registro de operacoes")]
    OperacaoIlegivel,
    /// A operacao recebida nao e' a seguinte do aparelho de origem, ou ha' outra mais nova do mesmo registro.
    #[error("operacao recebida fora de ordem")]
    ForaDeOrdem,
}

impl Erro {
    /// O codigo estavel do erro, para quem mostra escolher o texto.
    #[must_use]
    pub fn codigo(&self) -> &'static str {
        match self {
            Self::ChaveErrada => "banco.chave_errada",
            Self::NaoCifrado => "banco.nao_cifrado",
            Self::SemCifra => "banco.sem_cifra",
            Self::VersaoMaisNova => "banco.versao_mais_nova",
            Self::Banco(_) => "banco.falha",
            Self::Arquivo(_) => "arquivo.falha",
            Self::Sorteio => "sistema.sem_sorteio",
            Self::Invalido(invalido) => invalido.codigo(),
            Self::NaoEncontrado => "registro.nao_encontrado",
            Self::EmUso => "registro.em_uso",
            Self::Referencia => "registro.referencia",
            Self::CategoriaNivel => "categoria.nivel",
            Self::CategoriaNatureza => "categoria.natureza",
            Self::OperacaoIlegivel => "operacao.ilegivel",
            Self::ForaDeOrdem => "operacao.fora_de_ordem",
        }
    }
}

impl From<std::io::Error> for Erro {
    fn from(e: std::io::Error) -> Self {
        Self::Arquivo(e.kind())
    }
}

impl From<rusqlite::Error> for Erro {
    fn from(e: rusqlite::Error) -> Self {
        // So' o nome do codigo: a mensagem do banco pode trazer o caminho do arquivo ou o comando.
        match e.sqlite_error_code() {
            Some(codigo) => Self::Banco(format!("{codigo:?}")),
            None => Self::Banco("Outro".to_string()),
        }
    }
}
