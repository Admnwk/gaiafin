// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! O banco do gaiafin: um arquivo SQLite cifrado por inteiro (SQLCipher) com uma chave de 256 bits.
//!
//! Abrir confere tres coisas antes de devolver o banco: que a cifra esta' compilada no programa, que o arquivo
//! nao e' um banco em claro e que a chave abre. Sem as tres, nada e' lido nem gravado.

use crate::migracoes::migrar;
use crate::Erro;
use fin_tipos::texto::para_busca;
use fin_tipos::{Id, Relogio};
use rusqlite::functions::FunctionFlags;
use rusqlite::{Connection, ErrorCode, OptionalExtension};
use std::io::Read;
use std::path::Path;
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use zeroize::Zeroizing;

pub use crate::migracoes::ESQUEMA;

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

    /// Outra posse da mesma chave.
    pub(crate) fn duplicar(&self) -> Self {
        Self(self.0.clone())
    }

    /// Os 32 bytes da chave, para a guarda embrulhar.
    pub(crate) fn bytes(&self) -> &[u8; 32] {
        &self.0
    }

    /// Os 32 bytes da chave, para quem vai entrega-los ao cofre do proprio aparelho (o que a biometria libera).
    /// Fora desse uso a chave nao sai do nucleo.
    #[must_use]
    pub fn expor(&self) -> Zeroizing<[u8; 32]> {
        self.0.clone()
    }

    /// A chave no formato que o banco le como chave pronta (sem derivacao): `x'..64 digitos..'`.
    pub(crate) fn para_o_banco(&self) -> Zeroizing<String> {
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
    pub(crate) con: Connection,
    /// De onde vem a hora que carimba as operacoes: milissegundos desde 1970.
    pub(crate) relogio: fn() -> i64,
}

/// Quanto do arquivo fica na memoria, ja' decifrado, em KiB. O padrao (2 MB) nao segura nem os indices de um banco de
/// anos, e cada gravacao decifrava tudo de novo. E' um teto: o banco pequeno ocupa so' o tamanho dele.
const CACHE_KIB: i64 = 16 * 1024;

/// Quantas vezes a troca para o modo WAL e' tentada de novo, e a pausa entre elas: juntas, a mesma espera de 5 s
/// que os outros comandos fazem pela trava do arquivo.
const TENTATIVAS_DO_WAL: u32 = 250;
const PAUSA_DO_WAL: Duration = Duration::from_millis(20);
/// A espera pela trava do arquivo nos outros comandos: o padrao do rusqlite, dito aqui para voltar a ele.
const ESPERA_DA_TRAVA: Duration = Duration::from_secs(5);

/// O erro com o passo em que aconteceu na frente do codigo (`abrir/wal: Unknown 1`), quando e' do banco: a mesma
/// falha em passos diferentes da abertura tem causas diferentes. Os outros erros passam como vieram.
pub(crate) fn no_passo(passo: &str, e: impl Into<Erro>) -> Erro {
    match e.into() {
        Erro::Banco(codigo) => Erro::Banco(format!("{passo}: {codigo}")),
        outro => outro,
    }
}

/// Liga o modo WAL. A troca acontece uma vez na vida do arquivo e, ao contrario dos outros comandos, nao espera
/// pela trava: com outra conexao abrindo o mesmo arquivo no mesmo instante ela e' recusada na hora como ocupada.
/// Por isso tenta de novo, ate' a mesma espera dos outros comandos.
///
/// Com outra conexao LENDO o arquivo a troca chama a espera da conexao (5 s no rusqlite) a cada tentativa: 250
/// tentativas davam ~21 min de aplicativo parado. Durante a troca a espera da conexao fica em zero e quem espera e'
/// este laco; depois ela volta, com erro ou sem.
fn ligar_wal(con: &Connection) -> Result<(), Erro> {
    con.busy_timeout(Duration::ZERO)?;
    let mut resultado = Ok(());
    for _ in 0..=TENTATIVAS_DO_WAL {
        resultado = con.pragma_update_and_check(None, "journal_mode", "WAL", |_| Ok(()));
        match &resultado {
            Err(e) if e.sqlite_error_code() == Some(ErrorCode::DatabaseBusy) => {
                std::thread::sleep(PAUSA_DO_WAL);
            }
            _ => break,
        }
    }
    con.busy_timeout(ESPERA_DA_TRAVA)?;
    Ok(resultado?)
}

/// Prepara a cifra uma vez no processo, antes da primeira abertura, com as outras esperando.
///
/// O SQLite marca que esta' pronto e so' depois prepara a cifra, fora da trava dele: outra abertura que chega nesse
/// meio tempo encontra a cifra por preparar e a chave e' recusada com um erro sem motivo (`SQLITE_ERROR`). Acontece
/// com varias aberturas no primeiro instante do programa (no aplicativo, biometria e PIN juntos; nos testes, a todo
/// momento com muitas linhas). A primeira conexao em memoria faz a preparacao inteira, e quem chega espera nela.
pub(crate) fn preparar_a_cifra() {
    static PREPARO: std::sync::Once = std::sync::Once::new();
    PREPARO.call_once(|| {
        // CALADO-OK: se a preparacao falhar, a abertura logo depois falha com o passo no erro (`abrir/chave`)
        let _ = Connection::open_in_memory();
    });
}

/// Os milissegundos desde 1970 pelo relogio do aparelho; zero se ele estiver antes disso (o relogio que volta
/// ja' e' tratado por quem usa: a espera da guarda e o [`Relogio`] das operacoes nao andam para tras).
#[must_use]
pub fn agora_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .ok()
        .and_then(|d| i64::try_from(d.as_millis()).ok())
        .unwrap_or(0)
}

/// Sorteia o identificador de um registro criado naquele ponto do relogio das operacoes.
///
/// O milissegundo do relogio abre o identificador e o contador ocupa os doze bits seguintes, no lugar de bits
/// sorteados: os registros criados num aparelho saem em ordem de criacao, tambem dentro do mesmo milissegundo
/// ([`Relogio::proximo`] nunca passa o contador de 12 bits; o 4097o vai para o milissegundo seguinte).
pub(crate) fn novo_id(relogio: Relogio) -> Result<Id, Erro> {
    let mut sorteio = [0u8; 10];
    getrandom::fill(&mut sorteio).map_err(|_| Erro::Sorteio)?;
    let [alto, baixo] = relogio.contador().to_be_bytes();
    sorteio[0] = alto;
    sorteio[1] = baixo;
    let milissegundos = u64::try_from(relogio.milissegundos()).unwrap_or(0);
    Ok(Id::v7(milissegundos, sorteio))
}

impl Banco {
    /// Abre o banco que ja' foi criado. Se o arquivo nao esta' la' ou esta' vazio, recusa em vez de criar outro: um
    /// banco novo no lugar pareceria que os dados sempre foram nenhum.
    ///
    /// # Errors
    /// [`Erro::BancoSumiu`]; ou os de [`Banco::abrir`].
    pub fn abrir_existente(caminho: &Path, chave: &Chave) -> Result<Self, Erro> {
        match std::fs::metadata(caminho) {
            Ok(arquivo) if arquivo.len() > 0 => Self::abrir(caminho, chave),
            Ok(_) => Err(Erro::BancoSumiu),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Err(Erro::BancoSumiu),
            Err(e) => Err(e.into()),
        }
    }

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
        preparar_a_cifra();
        let mut con = Connection::open(caminho).map_err(|e| no_passo("abrir/arquivo", e))?;
        // A cifra escreve na saida de erro a cada chave recusada; quem responde por isso e' o erro tipado.
        con.pragma_update_and_check(None, "cipher_log_level", "NONE", |_| Ok(()))
            .map_err(|e| no_passo("abrir/registro_da_cifra", e))?;
        con.pragma_update(None, "key", chave.para_o_banco().as_str())
            .map_err(|e| no_passo("abrir/chave", e))?;
        // Sem a cifra compilada o comando acima e' ignorado em silencio e o banco sairia em claro.
        let cifra: Option<String> = con
            .query_row("PRAGMA cipher_version", [], |l| l.get(0))
            .optional()
            .map_err(|e| no_passo("abrir/versao_da_cifra", e))?;
        if cifra.is_none_or(|v| v.trim().is_empty()) {
            return Err(Erro::SemCifra);
        }
        // A chave so' e' conferida na primeira leitura do arquivo.
        con.query_row("SELECT count(*) FROM sqlite_master", [], |l| {
            l.get::<_, i64>(0)
        })
        .map_err(|e| match e.sqlite_error_code() {
            Some(ErrorCode::NotADatabase) => Erro::ChaveErrada,
            _ => no_passo("abrir/primeira_leitura", e),
        })?;
        con.pragma_update(None, "foreign_keys", true)
            .map_err(|e| no_passo("abrir/chaves_estrangeiras", e))?;
        ligar_wal(&con).map_err(|e| no_passo("abrir/wal", e))?;
        con.pragma_update(None, "cache_size", -CACHE_KIB)
            .map_err(|e| no_passo("abrir/cache", e))?;
        // `dobra(texto)`: o texto em minusculas e sem acento, para a busca comparar como quem usa escreve
        con.create_scalar_function(
            "dobra",
            1,
            FunctionFlags::SQLITE_UTF8.union(FunctionFlags::SQLITE_DETERMINISTIC),
            |argumentos| {
                let texto: Option<String> = argumentos.get(0)?;
                Ok(texto.map(|t| para_busca(&t)))
            },
        )
        .map_err(|e| no_passo("abrir/funcao_dobra", e))?;
        migrar(&mut con)?;
        Ok(Self {
            con,
            relogio: agora_ms,
        })
    }

    /// Troca o relogio que carimba as operacoes (milissegundos desde 1970). Serve para simular, em teste, um
    /// aparelho com o relogio parado ou atrasado.
    #[must_use]
    pub fn com_relogio(mut self, relogio: fn() -> i64) -> Self {
        self.relogio = relogio;
        self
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

#[cfg(test)]
mod testes {
    use super::no_passo;
    use crate::Erro;

    #[test]
    fn o_erro_do_banco_ganha_o_passo_e_os_outros_passam_como_vieram() {
        assert_eq!(
            no_passo("abrir/wal", Erro::Banco("Unknown 1".to_string())),
            Erro::Banco("abrir/wal: Unknown 1".to_string())
        );
        assert_eq!(no_passo("abrir/wal", Erro::ChaveErrada), Erro::ChaveErrada);
    }

    #[test]
    fn o_codigo_estendido_vai_junto_do_nome() {
        let falha = rusqlite::Error::SqliteFailure(
            rusqlite::ffi::Error::new(rusqlite::ffi::SQLITE_IOERR_SHORT_READ),
            Some("/caminho/que/nao/pode/sair".to_string()),
        );
        assert_eq!(
            no_passo("migrar/v2", falha),
            Erro::Banco("migrar/v2: SystemIoFailure 522".to_string())
        );
    }
}
