// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! O backup: o banco inteiro num arquivo cifrado que sai do aparelho e volta nele ou em outro.
//!
//! O arquivo tem um prefixo fixo, o tamanho do cabecalho (4 bytes, menor primeiro), o cabecalho em JSON e o
//! conteudo cifrado. O conteudo e' a copia do banco feita pelo proprio banco (`VACUUM INTO`, que ja' sai cifrada
//! com a chave do banco), cifrada de novo com AES-256-GCM. A chave dessa segunda cifra sai da chave do banco e de
//! um sal sorteado a cada backup (BLAKE2b com chave), e o prefixo com o cabecalho inteiro vai nos dados associados:
//! nenhum byte do arquivo muda sem a abertura recusar.
//!
//! Quem abre o backup e' a frase de recuperacao (o cabecalho leva a copia do embrulho da frase da guarda) ou a
//! senha propria do backup, se quem usa definiu uma. O PIN ou a senha do dia a dia nao abrem: o arquivo sai do
//! aparelho, e quem o levou tenta sem a espera da tela.
//!
//! Voltar a um backup do mesmo banco (a mesma chave) nao traz de volta a frase nem a senha do backup daquela epoca:
//! seguem as de agora. A do backup so' passa a valer quando ele e' de outro banco.
//!
//! Restaurar troca o banco inteiro (juntar dois bancos e' da sincronizacao). O banco restaurado ganha outro
//! identificador de aparelho: duas copias com o mesmo identificador fariam a sincronizacao pular operacoes de uma
//! delas. A troca acontece em passos que uma queda no meio nao estraga: o banco e a guarda novos sao gravados e
//! conferidos ao lado (`.restaurando`), e so' entao trocam de nome; [`terminar_restauracao`] termina ou desfaz a
//! troca que ficou no meio.

use crate::banco::{agora_ms, novo_id, preparar_a_cifra, Banco, Chave, ESQUEMA};
use crate::guarda::{
    de_hex, desembrulhar, em_hex, semente_da_frase, trocar_nome, Embrulho, Guarda, Lugar, Tipo,
};
use crate::Erro;
use aes_gcm::aead::{Aead, KeyInit, Payload};
use aes_gcm::{Aes256Gcm, Key, Nonce};
use blake2::digest::consts::U32;
use blake2::digest::Mac;
use blake2::Blake2bMac;
use fin_tipos::Relogio;
use rusqlite::{Connection, ErrorCode};
use serde::{Deserialize, Serialize};
use std::io::Write;
use std::path::{Path, PathBuf};
use zeroize::Zeroizing;

/// O sufixo do registro auxiliar do banco que sai, enquanto a troca nao vale.
const DE_LADO: &str = "-wal.restaurando";

/// O comeco de todo backup.
pub const PREFIXO: &[u8; 15] = b"GAIAFIN-BACKUP\n";

/// O maior banco que vai num backup, em bytes. O backup inteiro passa pela memoria.
pub const TETO_BYTES: u64 = 512 * 1024 * 1024;

/// A versao do formato do backup.
const VERSAO: u32 = 1;

/// O maior cabecalho aceito, em bytes: arquivo estragado nao pede memoria a toa.
pub const CABECALHO_MAXIMO: usize = 64 * 1024;

const TAMANHO_DO_SAL: usize = 16;
const TAMANHO_DO_NONCE: usize = 12;
/// O que a cifra acrescenta ao conteudo: a conferencia de 16 bytes.
const CONFERENCIA: usize = 16;

/// Entra na derivacao da chave do conteudo: a chave do banco nao e' usada crua numa segunda cifra.
const ROTULO_DO_CONTEUDO: &[u8] = b"gaiafin backup v1 conteudo";

#[derive(Serialize, Deserialize)]
struct Cabecalho {
    versao: u32,
    criado_ms: i64,
    esquema: u32,
    /// Os bytes do conteudo aberto.
    tamanho: u64,
    sal: String,
    nonce: String,
    frase: Embrulho,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    senha: Option<Embrulho>,
}

/// O unico campo que toda versao do cabecalho tem.
#[derive(Deserialize)]
struct SoAVersao {
    versao: u32,
}

/// O que o cabecalho de um backup diz. Antes de abrir o backup, nada disso esta' conferido: serve para mostrar a
/// quem escolhe o arquivo, nao para decidir.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Resumo {
    /// Quando o backup foi feito, em milissegundos desde 1970 pelo relogio do aparelho que o fez.
    pub criado_ms: i64,
    /// A versao do desenho das tabelas do banco de dentro.
    pub esquema: u32,
    /// O backup tem senha propria (alem da frase).
    pub tem_senha: bool,
}

/// Com o que abrir o backup.
#[derive(Clone, Copy)]
pub enum Abertura<'a> {
    /// A frase de recuperacao de quem fez o backup.
    Frase(&'a str),
    /// A senha propria do backup.
    Senha(&'a str),
}

impl std::fmt::Debug for Abertura<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Frase(_) => "Frase(..)",
            Self::Senha(_) => "Senha(..)",
        })
    }
}

/// Um backup aberto: a chave do banco de dentro e o conteudo, pronto para restaurar.
pub struct Aberto {
    chave: Chave,
    conteudo: Zeroizing<Vec<u8>>,
    cabecalho: Cabecalho,
}

impl Aberto {
    /// O que o cabecalho diz, agora conferido.
    #[must_use]
    pub fn resumo(&self) -> Resumo {
        resumo_do(&self.cabecalho)
    }

    /// O backup e' do banco que abre com esta chave: restaurado por cima dele, a frase e a senha do backup continuam
    /// as de agora. De outro banco, passam a ser as do backup.
    #[must_use]
    pub fn e_do_banco(&self, chave: &Chave) -> bool {
        self.chave.expor() == chave.expor()
    }
}

impl std::fmt::Debug for Aberto {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Aberto")
            .field("resumo", &self.resumo())
            .finish_non_exhaustive()
    }
}

/// Quem vai abrir o banco restaurado.
#[derive(Clone, Copy)]
pub enum Quem<'a> {
    /// A primeira abertura do aparelho: ainda nao ha' banco nem guarda, e o segredo novo passa a abrir.
    Novo {
        /// O PIN ou a senha novos.
        segredo: &'a str,
        /// O que e' o segredo.
        tipo: Tipo,
    },
    /// O aparelho ja' tem banco: o segredo atual confirma a troca (com a contagem de erros da guarda) e continua
    /// abrindo o banco restaurado.
    Atual {
        /// O PIN ou a senha atuais.
        segredo: &'a str,
        /// A hora da tentativa, para a espera da guarda.
        agora_ms: i64,
    },
}

impl std::fmt::Debug for Quem<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Novo { .. } => "Novo(..)",
            Self::Atual { .. } => "Atual(..)",
        })
    }
}

/// Faz o backup do banco aberto. `chave` e' a do banco e `guarda`, a dele (de onde vem o embrulho da frase e o da
/// senha do backup). A copia passa por um arquivo ao lado do banco, apagado no fim, com a trava da guarda presa:
/// dois backups ao mesmo tempo nao usam o mesmo arquivo de passagem.
///
/// # Errors
/// [`Erro::CopiaGrande`] acima de [`TETO_BYTES`]; [`Erro::SemGuarda`] e [`Erro::GuardaIlegivel`] da guarda;
/// [`Erro::Banco`], [`Erro::Arquivo`] e [`Erro::Sorteio`] nas falhas do banco e do sistema.
pub fn gerar(banco: &Banco, chave: &Chave, guarda: &Guarda) -> Result<Vec<u8>, Erro> {
    gerar_ate(banco, chave, guarda, TETO_BYTES)
}

/// [`gerar`] com outro teto, para o teste chegar a ele sem um banco de meio giga.
fn gerar_ate(banco: &Banco, chave: &Chave, guarda: &Guarda, teto: u64) -> Result<Vec<u8>, Erro> {
    let _trava = guarda.travar_a_criada()?;
    let (frase, senha) = guarda.embrulhos_do_backup()?;
    let copia = com_sufixo(guarda.banco(), ".copia");
    apagar_banco(&copia)?;
    let feita = copiar(banco, &copia);
    let lida = feita.and_then(|()| Ok(Zeroizing::new(std::fs::read(&copia)?)));
    apagar_banco(&copia)?;
    let conteudo = lida?;
    let tamanho = u64::try_from(conteudo.len()).map_err(|_| Erro::CopiaGrande)?;
    if tamanho > teto {
        return Err(Erro::CopiaGrande);
    }
    let mut sal = [0u8; TAMANHO_DO_SAL];
    let mut nonce = [0u8; TAMANHO_DO_NONCE];
    getrandom::fill(&mut sal).map_err(|_| Erro::Sorteio)?;
    getrandom::fill(&mut nonce).map_err(|_| Erro::Sorteio)?;
    let cabecalho = Cabecalho {
        versao: VERSAO,
        criado_ms: (banco.relogio)(),
        esquema: banco.esquema()?,
        tamanho,
        sal: em_hex(&sal),
        nonce: em_hex(&nonce),
        frase,
        senha,
    };
    let texto = serde_json::to_vec(&cabecalho).map_err(|_| Erro::CopiaIlegivel)?;
    let tamanho_do_cabecalho = u32::try_from(texto.len()).map_err(|_| Erro::CopiaIlegivel)?;
    let mut saida =
        Vec::with_capacity(PREFIXO.len() + 4 + texto.len() + conteudo.len() + CONFERENCIA);
    saida.extend_from_slice(PREFIXO);
    saida.extend_from_slice(&tamanho_do_cabecalho.to_le_bytes());
    saida.extend_from_slice(&texto);
    let cifrado = cifra_do_conteudo(chave, &sal)?
        .encrypt(
            &Nonce::from(nonce),
            Payload {
                msg: conteudo.as_slice(),
                aad: &saida,
            },
        )
        .map_err(|_| Erro::CopiaIlegivel)?;
    saida.extend_from_slice(&cifrado);
    Ok(saida)
}

/// O que o cabecalho do backup diz, sem abrir o conteudo.
///
/// # Errors
/// [`Erro::NaoECopia`] se os bytes nao forem de um backup; [`Erro::CopiaIlegivel`] se o cabecalho nao se ler;
/// [`Erro::VersaoMaisNova`] se o formato for de um programa mais novo; [`Erro::CopiaGrande`] acima do teto.
pub fn resumo(bytes: &[u8]) -> Result<Resumo, Erro> {
    Ok(resumo_do(&partes(bytes)?.cabecalho))
}

/// Abre o backup com a frase ou com a senha dele.
///
/// # Errors
/// Os de [`resumo`]; [`Erro::FraseErrada`] se a frase nao for valida ou nao abrir; [`Erro::CopiaSemSenha`] se o
/// backup nao tiver senha; [`Erro::CopiaSenhaErrada`] se a senha nao abrir; [`Erro::CopiaIlegivel`] se o conteudo
/// nao conferir; [`Erro::VersaoMaisNova`] se o banco de dentro for de um programa mais novo.
pub fn abrir(bytes: &[u8], abertura: Abertura<'_>) -> Result<Aberto, Erro> {
    let partes = partes(bytes)?;
    let chave = match abertura {
        Abertura::Frase(frase) => {
            let semente = semente_da_frase(frase).ok_or(Erro::FraseErrada)?;
            desembrulhar(&partes.cabecalho.frase, semente.as_slice(), Lugar::Frase)
                .map_err(|_| Erro::CopiaIlegivel)?
                .ok_or(Erro::FraseErrada)?
        }
        Abertura::Senha(senha) => {
            let embrulho = partes.cabecalho.senha.as_ref().ok_or(Erro::CopiaSemSenha)?;
            desembrulhar(embrulho, senha.as_bytes(), Lugar::SenhaDoBackup)
                .map_err(|_| Erro::CopiaIlegivel)?
                .ok_or(Erro::CopiaSenhaErrada)?
        }
    };
    let aberto = abrir_com_chave(partes, chave)?;
    // recusado aqui, antes de qualquer copia ou troca: a restauracao que nao vai dar certo nao comeca
    if aberto.cabecalho.esquema > ESQUEMA {
        return Err(Erro::VersaoMaisNova);
    }
    Ok(aberto)
}

/// Confere um backup gravado com a chave do banco que o fez: o conteudo abre, e o banco de dentro abre com a chave
/// e passa nas duas conferencias (a da cifra, pagina a pagina, e a do proprio banco). O banco de dentro passa por
/// um arquivo de nome sorteado em `rascunho`, apagado no fim. Serve para conferir o arquivo depois de grava-lo, relido do destino.
///
/// # Errors
/// Os de [`resumo`]; [`Erro::CopiaIlegivel`] se o conteudo ou o banco de dentro nao conferirem (tambem quando o
/// backup e' de outro banco).
pub fn conferir(bytes: &[u8], chave: &Chave, rascunho: &Path) -> Result<Resumo, Erro> {
    let aberto = abrir_com_chave(partes(bytes)?, chave.duplicar())?;
    let mut sorteio = [0u8; 8];
    getrandom::fill(&mut sorteio).map_err(|_| Erro::Sorteio)?;
    let caminho = rascunho.join(format!("gaiafin-conferir-{}.db", em_hex(&sorteio)));
    apagar_banco(&caminho)?;
    let conferido = gravar_e_sincronizar(&caminho, &aberto.conteudo)
        .and_then(|()| conferir_arquivo(&caminho, &aberto.chave));
    apagar_banco(&caminho)?;
    conferido?;
    Ok(aberto.resumo())
}

/// Restaura o backup aberto no lugar do banco da guarda e devolve a chave do banco restaurado.
///
/// Com [`Quem::Atual`], quem chama fecha antes o banco aberto deste lugar: o arquivo dele e' trocado. Se o backup e'
/// deste mesmo banco ([`Aberto::e_do_banco`]), a frase de recuperacao e a senha do backup de agora continuam valendo.
///
/// # Errors
/// Com [`Quem::Novo`]: [`Erro::GuardaJaExiste`] se ja' houver banco ou guarda; [`Erro::SegredoFraco`]. Com
/// [`Quem::Atual`]: os de [`Guarda::abrir`]. Nos dois: [`Erro::CopiaIlegivel`] se o banco de dentro nao conferir;
/// [`Erro::VersaoMaisNova`] se ele for de um programa mais novo; [`Erro::Banco`] e [`Erro::Arquivo`]. Em qualquer
/// erro o banco e a guarda que havia ficam como estavam.
pub fn restaurar(aberto: Aberto, guarda: &Guarda, quem: Quem<'_>) -> Result<Chave, Erro> {
    // a trava fica presa do segredo conferido ate' a troca: nenhuma troca de segredo entra no meio
    let do_backup = || {
        (
            aberto.cabecalho.frase.clone(),
            aberto.cabecalho.senha.clone(),
        )
    };
    let (_trava, segredo, tipo, (frase, senha)) = match quem {
        Quem::Novo { segredo, tipo } => {
            let trava = guarda.travar()?;
            if guarda.existe() || guarda.banco().exists() {
                return Err(Erro::GuardaJaExiste);
            }
            (trava, segredo, tipo, do_backup())
        }
        Quem::Atual { segredo, agora_ms } => {
            let trava = guarda.travar_a_criada()?;
            let conferida = guarda.conferir_com_a_trava_presa(segredo, agora_ms)?;
            let embrulhos = if aberto.e_do_banco(&conferida.chave) {
                (conferida.frase, conferida.senha_backup)
            } else {
                do_backup()
            };
            (trava, segredo, conferida.tipo, embrulhos)
        }
    };
    let banco_novo = com_sufixo(guarda.banco(), ".restaurando");
    let guarda_nova = com_sufixo(guarda.arquivo(), ".restaurando");
    desfazer(guarda.banco(), &banco_novo, &guarda_nova)?;
    let preparado = preparar(&aberto, &banco_novo).and_then(|()| {
        guarda.gravar_restaurada(&guarda_nova, &aberto.chave, frase, senha, segredo, tipo)
    });
    if let Err(e) = preparado {
        desfazer(guarda.banco(), &banco_novo, &guarda_nova)?;
        return Err(e);
    }
    // daqui em diante o banco novo esta' conferido e a guarda nova gravada: so' trocam os nomes
    if let Err(e) = trocar(guarda, &banco_novo, &guarda_nova) {
        // com o banco novo ainda ao lado a troca nao valeu, e o que havia volta inteiro; sem ele, ela valeu e quem
        // termina e' a `terminar_restauracao`
        if banco_novo.exists() {
            desfazer(guarda.banco(), &banco_novo, &guarda_nova)?;
        }
        return Err(e);
    }
    Ok(aberto.chave)
}

/// Poe o banco e a guarda novos no lugar. O registro auxiliar do banco que sai pode ter gravacao que so' esta' nele:
/// espera de lado ate' a troca valer (com o nome antigo, o banco novo o leria como seu).
fn trocar(guarda: &Guarda, banco_novo: &Path, guarda_nova: &Path) -> Result<(), Erro> {
    let auxiliar = com_sufixo(guarda.banco(), "-wal");
    let de_lado = com_sufixo(guarda.banco(), DE_LADO);
    if auxiliar.exists() {
        trocar_nome(&auxiliar, &de_lado)?;
    }
    apagar_arquivo(&com_sufixo(guarda.banco(), "-shm"))?;
    trocar_nome(banco_novo, guarda.banco())?;
    trocar_nome(guarda_nova, guarda.arquivo())?;
    let _ = apagar_arquivo(&de_lado); // CALADO-OK: a restauracao valeu; a sobra (cifrada) sai na proxima abertura
    Ok(())
}

/// Termina ou desfaz a restauracao que ficou no meio (o programa caiu durante a troca de nomes). Com o banco
/// restaurado ainda ao lado, a troca nao comecou: os arquivos ao lado saem e fica o que havia. Sem ele, o banco ja'
/// foi trocado: a guarda nova toma o lugar da antiga. Sem restauracao pendente, nada muda.
///
/// # Errors
/// [`Erro::Arquivo`] se os arquivos nao puderem ser trocados ou apagados.
pub fn terminar_restauracao(guarda: &Guarda) -> Result<(), Erro> {
    let banco_novo = com_sufixo(guarda.banco(), ".restaurando");
    let guarda_nova = com_sufixo(guarda.arquivo(), ".restaurando");
    let de_lado = com_sufixo(guarda.banco(), DE_LADO);
    if !guarda_nova.exists() && !banco_novo.exists() && !de_lado.exists() {
        return Ok(());
    }
    let _trava = guarda.travar()?;
    if banco_novo.exists() {
        return desfazer(guarda.banco(), &banco_novo, &guarda_nova);
    }
    if guarda_nova.exists() {
        trocar_nome(&guarda_nova, guarda.arquivo())?;
    }
    apagar_arquivo(&de_lado)
}

/// Grava o banco restaurado ao lado, confere, atualiza o desenho das tabelas e sorteia o aparelho novo.
fn preparar(aberto: &Aberto, banco_novo: &Path) -> Result<(), Erro> {
    gravar_e_sincronizar(banco_novo, &aberto.conteudo)?;
    conferir_arquivo(banco_novo, &aberto.chave)?;
    {
        let banco = Banco::abrir(banco_novo, &aberto.chave)?;
        let aparelho = novo_id(Relogio::novo(agora_ms(), 0))?;
        banco
            .con
            .execute("UPDATE aparelho SET id = ?1", [aparelho.to_string()])?;
        // tudo do registro auxiliar volta ao banco antes de fechar: o banco troca de nome sem os arquivos ao lado
        let (ocupado, paginas, passadas): (i64, i64, i64) =
            banco
                .con
                .query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |l| {
                    Ok((l.get(0)?, l.get(1)?, l.get(2)?))
                })?;
        if ocupado != 0 || paginas != passadas {
            return Err(Erro::Banco("restaurar/checkpoint".to_string()));
        }
    }
    apagar_arquivo(&com_sufixo(banco_novo, "-wal"))?;
    apagar_arquivo(&com_sufixo(banco_novo, "-shm"))?;
    // no Windows sincronizar pede o arquivo aberto para escrita
    std::fs::OpenOptions::new()
        .write(true)
        .open(banco_novo)?
        .sync_all()?;
    Ok(())
}

/// Apaga o banco e a guarda que estavam sendo preparados ao lado. A guarda sai antes: uma queda no meio deixa so'
/// o banco ao lado, que [`terminar_restauracao`] le como troca nao comecada. Na ordem inversa sobraria so' a guarda
/// nova, lida como banco ja' trocado, e ela tomaria o lugar da guarda do banco que ficou. O registro auxiliar posto
/// de lado volta antes de tudo, enquanto o banco ao lado ainda diz que a troca nao valeu.
fn desfazer(banco: &Path, banco_novo: &Path, guarda_nova: &Path) -> Result<(), Erro> {
    let de_lado = com_sufixo(banco, DE_LADO);
    let auxiliar = com_sufixo(banco, "-wal");
    if !banco_novo.exists() {
        // a troca de antes valeu: e' a sobra do banco que saiu, e nao pode voltar como registro do que ficou
        apagar_arquivo(&de_lado)?;
    } else if de_lado.exists() && !auxiliar.exists() {
        trocar_nome(&de_lado, &auxiliar)?;
    }
    apagar_arquivo(guarda_nova)?;
    apagar_banco(banco_novo)
}

/// A copia do banco, cifrada com a chave dele, no caminho (que nao pode existir).
fn copiar(banco: &Banco, destino: &Path) -> Result<(), Erro> {
    let destino = destino
        .to_str()
        .ok_or(Erro::Arquivo(std::io::ErrorKind::InvalidInput))?;
    banco.con.execute("VACUUM INTO ?1", [destino])?;
    Ok(())
}

/// As partes do backup, conferidas no que da' para conferir sem a chave.
struct Partes<'a> {
    cabecalho: Cabecalho,
    /// O prefixo, o tamanho e o cabecalho: os dados associados da cifra.
    associados: &'a [u8],
    cifrado: &'a [u8],
}

fn partes(bytes: &[u8]) -> Result<Partes<'_>, Erro> {
    let resto = bytes
        .strip_prefix(PREFIXO.as_slice())
        .ok_or(Erro::NaoECopia)?;
    let (tamanho, resto) = resto.split_first_chunk::<4>().ok_or(Erro::CopiaIlegivel)?;
    let tamanho = usize::try_from(u32::from_le_bytes(*tamanho)).map_err(|_| Erro::CopiaIlegivel)?;
    if tamanho > CABECALHO_MAXIMO || tamanho > resto.len() {
        return Err(Erro::CopiaIlegivel);
    }
    let (texto, cifrado) = resto.split_at(tamanho);
    // a versao antes do resto: a mais nova pode ter outros campos, e o que falta e' atualizar o programa
    let SoAVersao { versao } = serde_json::from_slice(texto).map_err(|_| Erro::CopiaIlegivel)?;
    if versao > VERSAO {
        return Err(Erro::VersaoMaisNova);
    }
    if versao != VERSAO {
        return Err(Erro::CopiaIlegivel);
    }
    let cabecalho: Cabecalho = serde_json::from_slice(texto).map_err(|_| Erro::CopiaIlegivel)?;
    if cabecalho.tamanho > TETO_BYTES {
        return Err(Erro::CopiaGrande);
    }
    let associados = &bytes[..PREFIXO.len() + 4 + tamanho];
    Ok(Partes {
        cabecalho,
        associados,
        cifrado,
    })
}

fn abrir_com_chave(partes: Partes<'_>, chave: Chave) -> Result<Aberto, Erro> {
    let sal: [u8; TAMANHO_DO_SAL] = de_hex(&partes.cabecalho.sal).ok_or(Erro::CopiaIlegivel)?;
    let nonce: [u8; TAMANHO_DO_NONCE] =
        de_hex(&partes.cabecalho.nonce).ok_or(Erro::CopiaIlegivel)?;
    let conteudo = cifra_do_conteudo(&chave, &sal)?
        .decrypt(
            &Nonce::from(nonce),
            Payload {
                msg: partes.cifrado,
                aad: partes.associados,
            },
        )
        .map_err(|_| Erro::CopiaIlegivel)?;
    let conteudo = Zeroizing::new(conteudo);
    if u64::try_from(conteudo.len()).ok() != Some(partes.cabecalho.tamanho) {
        return Err(Erro::CopiaIlegivel);
    }
    Ok(Aberto {
        chave,
        conteudo,
        cabecalho: partes.cabecalho,
    })
}

/// A cifra do conteudo: a chave dela e' o BLAKE2b-256 com a chave do banco sobre o rotulo e o sal do backup.
fn cifra_do_conteudo(chave: &Chave, sal: &[u8; TAMANHO_DO_SAL]) -> Result<Aes256Gcm, Erro> {
    // a chave do banco tem 32 bytes, que o BLAKE2b aceita como chave (ate' 64): o erro aqui nao acontece
    let mut derivacao = <Blake2bMac<U32> as blake2::digest::KeyInit>::new_from_slice(chave.bytes())
        .map_err(|_| Erro::CopiaIlegivel)?;
    derivacao.update(ROTULO_DO_CONTEUDO);
    derivacao.update(sal);
    let derivada = Zeroizing::new(<[u8; 32]>::from(derivacao.finalize().into_bytes()));
    Ok(Aes256Gcm::new(&Key::<Aes256Gcm>::from(*derivada)))
}

/// Confere o banco do arquivo sem mudar nada nele: a chave abre, a cifra confere cada pagina e o banco confere a
/// propria estrutura.
fn conferir_arquivo(caminho: &Path, chave: &Chave) -> Result<(), Erro> {
    preparar_a_cifra();
    let con = Connection::open(caminho)?;
    con.pragma_update_and_check(None, "cipher_log_level", "NONE", |_| Ok(()))?;
    con.pragma_update(None, "key", chave.para_o_banco().as_str())?;
    con.query_row("SELECT count(*) FROM sqlite_master", [], |l| {
        l.get::<_, i64>(0)
    })
    .map_err(|e| match e.sqlite_error_code() {
        Some(ErrorCode::NotADatabase) => Erro::CopiaIlegivel,
        _ => e.into(),
    })?;
    let mut cifra = con.prepare("PRAGMA cipher_integrity_check")?;
    let falhas = cifra.query_map([], |l| l.get::<_, String>(0))?.count();
    if falhas > 0 {
        return Err(Erro::CopiaIlegivel);
    }
    let estrutura: String = con.query_row("PRAGMA integrity_check", [], |l| l.get(0))?;
    if estrutura != "ok" {
        return Err(Erro::CopiaIlegivel);
    }
    Ok(())
}

fn resumo_do(cabecalho: &Cabecalho) -> Resumo {
    Resumo {
        criado_ms: cabecalho.criado_ms,
        esquema: cabecalho.esquema,
        tem_senha: cabecalho.senha.is_some(),
    }
}

fn gravar_e_sincronizar(caminho: &Path, bytes: &[u8]) -> Result<(), Erro> {
    let mut saida = std::fs::File::create(caminho)?;
    saida.write_all(bytes)?;
    saida.sync_all()?;
    Ok(())
}

fn com_sufixo(caminho: &Path, sufixo: &str) -> PathBuf {
    let mut nome = caminho.as_os_str().to_owned();
    nome.push(sufixo);
    PathBuf::from(nome)
}

/// Apaga o arquivo; o que nao existe ja' esta' apagado.
fn apagar_arquivo(caminho: &Path) -> Result<(), Erro> {
    match std::fs::remove_file(caminho) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.into()),
        _ => Ok(()),
    }
}

/// Apaga o banco e os arquivos que o banco deixa ao lado.
fn apagar_banco(caminho: &Path) -> Result<(), Erro> {
    for sufixo in ["", "-wal", "-shm", "-journal"] {
        apagar_arquivo(&com_sufixo(caminho, sufixo))?;
    }
    Ok(())
}

#[cfg(test)]
mod testes {
    use super::{apagar_arquivo, conferir_arquivo, gerar_ate, partes, TETO_BYTES};
    use crate::banco::Banco;
    use crate::banco::Chave;
    use crate::guarda::{Custo, Guarda, Tipo};
    use crate::Erro;

    #[test]
    fn o_teto_vale_para_o_banco_maior_que_ele_e_nao_para_o_igual() {
        let pasta = tempfile::tempdir().expect("pasta");
        let caminho = pasta.path().join("fin.db");
        let piso = Custo::novo(Custo::MEMORIA_MINIMA_KIB, Custo::VOLTAS_MINIMAS).expect("piso");
        let guarda = Guarda::do_banco(&caminho).com_custo(piso);
        let (chave, _) = guarda.criar("28041793", Tipo::Pin).expect("criar");
        let banco = Banco::abrir(&caminho, &chave).expect("abrir");
        let feito = gerar_ate(&banco, &chave, &guarda, TETO_BYTES).expect("gerar");
        let tamanho = partes(&feito).expect("partes").cabecalho.tamanho;
        assert!(
            gerar_ate(&banco, &chave, &guarda, tamanho).is_ok(),
            "igual ao teto passa"
        );
        assert_eq!(
            gerar_ate(&banco, &chave, &guarda, tamanho - 1).map(|_| ()),
            Err(Erro::CopiaGrande)
        );
    }

    #[test]
    fn o_banco_de_dentro_e_conferido_pagina_a_pagina() {
        let pasta = tempfile::tempdir().expect("pasta");
        let caminho = pasta.path().join("conferir.db");
        let chave = Chave::sortear().expect("chave");
        {
            let banco = Banco::abrir(&caminho, &chave).expect("abrir");
            banco
                .gravar_meta("um", &"x".repeat(20_000))
                .expect("gravar");
            banco
                .con
                .query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |_| Ok(()))
                .expect("checkpoint");
        }
        conferir_arquivo(&caminho, &chave).expect("o banco inteiro confere");
        assert_eq!(
            conferir_arquivo(&caminho, &Chave::sortear().expect("outra")),
            Err(Erro::CopiaIlegivel)
        );
        let mut bytes = std::fs::read(&caminho).expect("ler");
        let meio = bytes.len() - 4096 - 100;
        bytes[meio] ^= 0x01;
        std::fs::write(&caminho, &bytes).expect("gravar");
        assert_eq!(conferir_arquivo(&caminho, &chave), Err(Erro::CopiaIlegivel));
        std::fs::write(
            &caminho,
            b"nao e banco nenhum, so' texto comprido o bastante",
        )
        .expect("gravar");
        assert!(conferir_arquivo(&caminho, &chave).is_err());
    }

    #[test]
    fn apagar_o_que_nao_existe_passa_e_o_que_nao_sai_avisa() {
        let pasta = tempfile::tempdir().expect("pasta");
        apagar_arquivo(&pasta.path().join("nao-existe")).expect("o que nao existe ja' saiu");
        let dentro = pasta.path().join("pasta");
        std::fs::create_dir(&dentro).expect("pasta");
        assert!(
            apagar_arquivo(&dentro).is_err(),
            "uma pasta nao sai como arquivo"
        );
    }
}
