// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! O banco do gaiafin: um arquivo SQLite cifrado por inteiro (SQLCipher) com uma chave de 256 bits.
//!
//! Abrir confere tres coisas antes de devolver o banco: que a cifra esta' compilada no programa, que o arquivo
//! nao e' um banco em claro e que a chave abre. Sem as tres, nada e' lido nem gravado.

use crate::Erro;
use rusqlite::{Connection, ErrorCode, OptionalExtension};
use std::io::Read;
use std::path::Path;
use zeroize::Zeroizing;

/// A versao do desenho das tabelas que este programa conhece.
pub const ESQUEMA: u32 = 1;

/// Os primeiros bytes de um banco SQLite em claro.
const CABECALHO_EM_CLARO: &[u8; 16] = b"SQLite format 3\0";

/// A chave do banco: 256 bits. Some da memoria quando sai de uso e nunca aparece em registro.
pub struct Chave(Zeroizing<[u8; 32]>);

impl Chave {
    /// Sorteia uma chave nova com os numeros aleatorios do sistema.
    ///
    /// # Errors
    /// [`Erro::Sorteio`] se o sistema nao entregar os numeros.
    pub fn sortear() -> Result<Self, Erro> {
        let mut bytes = Zeroizing::new([0u8; 32]);
        getrandom::fill(bytes.as_mut_slice()).map_err(|_| Erro::Sorteio)?;
        Ok(Self(bytes))
    }

    /// Monta a chave a partir dos 32 bytes guardados por quem chama.
    #[must_use]
    pub fn de_bytes(bytes: [u8; 32]) -> Self {
        Self(Zeroizing::new(bytes))
    }

    /// A chave no formato que o banco le como chave pronta (sem derivacao): `x'..64 digitos..'`.
    fn para_o_banco(&self) -> Zeroizing<String> {
        const DIGITOS: &[u8; 16] = b"0123456789abcdef";
        let mut texto = Zeroizing::new(String::with_capacity(67));
        texto.push_str("x'");
        for b in self.0.iter() {
            texto.push(char::from(DIGITOS[usize::from(b >> 4)]));
            texto.push(char::from(DIGITOS[usize::from(b & 0x0f)]));
        }
        texto.push('\'');
        texto
    }
}

impl std::fmt::Debug for Chave {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Chave(..)")
    }
}

/// O banco aberto.
#[derive(Debug)]
pub struct Banco {
    con: Connection,
}

impl Banco {
    /// Abre o banco do caminho com a chave, criando o arquivo e as tabelas se ele nao existir.
    ///
    /// # Errors
    /// [`Erro::NaoCifrado`] se o arquivo for um banco em claro; [`Erro::SemCifra`] se o programa nao tiver a cifra;
    /// [`Erro::ChaveErrada`] se a chave nao abrir; [`Erro::VersaoMaisNova`] se o arquivo for de um programa mais
    /// novo; [`Erro::Banco`] e [`Erro::Arquivo`] nas falhas do banco e do sistema.
    pub fn abrir(caminho: &Path, chave: &Chave) -> Result<Self, Erro> {
        if em_claro(caminho)? {
            return Err(Erro::NaoCifrado);
        }
        let mut con = Connection::open(caminho)?;
        // A cifra escreve na saida de erro a cada chave recusada; quem responde por isso e' o erro tipado.
        con.pragma_update_and_check(None, "cipher_log_level", "NONE", |_| Ok(()))?;
        con.pragma_update(None, "key", chave.para_o_banco().as_str())?;
        // Sem a cifra compilada o comando acima e' ignorado em silencio e o banco sairia em claro.
        let cifra: Option<String> = con
            .query_row("PRAGMA cipher_version", [], |l| l.get(0))
            .optional()?;
        if cifra.is_none_or(|v| v.trim().is_empty()) {
            return Err(Erro::SemCifra);
        }
        // A chave so' e' conferida na primeira leitura do arquivo.
        con.query_row("SELECT count(*) FROM sqlite_master", [], |l| {
            l.get::<_, i64>(0)
        })
        .map_err(|e| match e.sqlite_error_code() {
            Some(ErrorCode::NotADatabase) => Erro::ChaveErrada,
            _ => Erro::from(e),
        })?;
        con.pragma_update(None, "foreign_keys", true)?;
        con.pragma_update_and_check(None, "journal_mode", "WAL", |_| Ok(()))?;
        migrar(&mut con)?;
        Ok(Self { con })
    }

    /// A versao da cifra compilada no programa.
    ///
    /// # Errors
    /// [`Erro::Banco`] se a consulta falhar.
    pub fn versao_da_cifra(&self) -> Result<String, Erro> {
        Ok(self
            .con
            .query_row("PRAGMA cipher_version", [], |l| l.get(0))?)
    }

    /// A versao do desenho das tabelas gravada no arquivo.
    ///
    /// # Errors
    /// [`Erro::Banco`] se a consulta falhar.
    pub fn esquema(&self) -> Result<u32, Erro> {
        Ok(self
            .con
            .pragma_query_value(None, "user_version", |l| l.get(0))?)
    }

    /// Grava (ou troca) um valor de configuracao do proprio banco.
    ///
    /// # Errors
    /// [`Erro::Banco`] se a gravacao falhar.
    pub fn gravar_meta(&self, chave: &str, valor: &str) -> Result<(), Erro> {
        self.con.execute(
            "INSERT INTO meta (chave, valor) VALUES (?1, ?2)
             ON CONFLICT (chave) DO UPDATE SET valor = excluded.valor",
            (chave, valor),
        )?;
        Ok(())
    }

    /// Le um valor de configuracao do proprio banco; `None` se nunca foi gravado.
    ///
    /// # Errors
    /// [`Erro::Banco`] se a leitura falhar.
    pub fn ler_meta(&self, chave: &str) -> Result<Option<String>, Erro> {
        Ok(self
            .con
            .query_row("SELECT valor FROM meta WHERE chave = ?1", [chave], |l| {
                l.get(0)
            })
            .optional()?)
    }
}

/// Diz se o arquivo do caminho e' um banco SQLite em claro. Arquivo que nao existe ou vazio nao e'.
///
/// # Errors
/// [`Erro::Arquivo`] se o arquivo existir e nao puder ser lido.
pub fn em_claro(caminho: &Path) -> Result<bool, Erro> {
    let mut arquivo = match std::fs::File::open(caminho) {
        Ok(a) => a,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(false),
        Err(e) => return Err(e.into()),
    };
    let mut inicio = [0u8; 16];
    match arquivo.read_exact(&mut inicio) {
        Ok(()) => Ok(&inicio == CABECALHO_EM_CLARO),
        Err(e) if e.kind() == std::io::ErrorKind::UnexpectedEof => Ok(false),
        Err(e) => Err(e.into()),
    }
}

/// Leva o arquivo ate' o desenho de tabelas deste programa, uma versao por transacao.
fn migrar(con: &mut Connection) -> Result<(), Erro> {
    let atual: u32 = con.pragma_query_value(None, "user_version", |l| l.get(0))?;
    if atual > ESQUEMA {
        return Err(Erro::VersaoMaisNova);
    }
    if atual < 1 {
        let tx = con.transaction()?;
        tx.execute_batch(
            "CREATE TABLE meta (
                chave TEXT NOT NULL PRIMARY KEY,
                valor TEXT NOT NULL
            ) STRICT, WITHOUT ROWID;",
        )?;
        tx.pragma_update(None, "user_version", 1)?;
        tx.commit()?;
    }
    Ok(())
}
