// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A guarda da chave do banco.
//!
//! A chave do banco e' sorteada no aparelho e ninguem a digita. Ela fica num arquivo ao lado do banco, embrulhada
//! duas vezes: pelo segredo de quem usa (um PIN ou uma senha) e pela frase de recuperacao (24 palavras, mostradas
//! uma vez). Qualquer um dos dois abre; sem os dois, nada abre. Trocar o segredo embrulha a mesma chave de novo: o
//! banco nao e' recifrado.
//!
//! O segredo vira chave pelo Argon2id (RFC 9106), com o custo gravado no proprio arquivo, e o embrulho e'
//! AES-256-GCM com o lugar do embrulho nos dados associados: o embrulho da frase nao vale no lugar do embrulho do
//! segredo. O arquivo e' trocado inteiro de uma vez: uma queda no meio deixa o anterior como estava.
//!
//! A cada tentativa o arquivo anota o erro ANTES de conferir o segredo, e a partir do quinto erro seguido a
//! proxima tentativa tem de esperar. A espera protege de quem tenta pela tela; de quem levou o arquivo, quem
//! protege e' o custo do Argon2id e o tamanho do segredo. A espera e' medida pelo relogio do aparelho: o relogio
//! que volta recomeca a espera, mas quem adianta o relogio do aparelho encurta a espera. Nenhum relogio que o
//! programa enxerga sobrevive a fechar o programa e nao pode ser adiantado, e por isso a espera e' um freio de
//! tela e nao a protecao do segredo.
//!
//! Ler, conferir e gravar o arquivo acontece com a trava da guarda presa (um arquivo `.trava` ao lado): duas
//! chamadas ao mesmo tempo passam uma de cada vez.

use crate::banco::Chave;
use crate::Erro;
use aes_gcm::aead::{Aead, KeyInit, Payload};
use aes_gcm::{Aes256Gcm, Key, Nonce};
use argon2::{Algorithm, Argon2, Block, Params, Version};
use bip39::{Language, Mnemonic};
use fin_tipos::texto::para_busca;
use serde::{Deserialize, Serialize};
use std::io::Write;
use std::path::{Path, PathBuf};
use zeroize::{Zeroize, Zeroizing};

/// A versao do formato do arquivo da guarda.
const VERSAO: u32 = 1;

/// Quantas palavras tem a frase de recuperacao: 256 bits sorteados mais 8 de soma de verificacao.
pub const PALAVRAS: usize = 24;

/// O menor PIN aceito ao criar ou trocar, em digitos. Com os dois arquivos copiados do aparelho a espera nao vale
/// (ela e' do programa, nao do arquivo): 8 digitos sao cem milhoes de tentativas sob o Argon2id, 6 seriam um milhao.
pub const PIN_MINIMO: usize = 8;
/// Os digitos do PIN das guardas criadas antes de o arquivo anotar o tamanho dele: o aplicativo so' criava PIN
/// de 6. Esse PIN continua abrindo; o minimo vale so' para o segredo novo.
pub const PIN_ANTIGO: u32 = 6;
/// O maior PIN aceito, em digitos.
pub const PIN_MAXIMO: usize = 12;
/// A menor senha aceita, em caracteres.
pub const SENHA_MINIMA: usize = 8;
/// A maior senha aceita, em caracteres.
pub const SENHA_MAXIMA: usize = 128;
/// A menor senha do backup aceita, em caracteres. O arquivo do backup sai do aparelho, e quem o levou tenta sem a
/// espera da tela: a senha do backup tem de aguentar sozinha, sob o Argon2id.
pub const SENHA_DO_BACKUP_MINIMA: usize = 12;

/// Quantos erros seguidos passam sem espera.
pub const ERROS_SEM_ESPERA: u32 = 5;
/// A espera depois do ultimo erro sem espera, em segundos; dobra a cada erro seguinte.
pub const ESPERA_INICIAL_S: u32 = 30;
/// A maior espera, em segundos.
pub const ESPERA_MAXIMA_S: u32 = 3600;

/// O que quem usa digita para abrir.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Tipo {
    /// So' digitos, de [`PIN_MINIMO`] a [`PIN_MAXIMO`].
    Pin,
    /// Qualquer texto, de [`SENHA_MINIMA`] a [`SENHA_MAXIMA`] caracteres.
    Senha,
}

/// O custo de transformar o segredo em chave: quanto mais caro, mais lenta e' cada tentativa de quem levou o
/// arquivo. Nao existe custo abaixo do piso.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Custo {
    memoria_kib: u32,
    voltas: u32,
}

impl Custo {
    /// O custo com que a guarda nasce: 64 MiB e tres voltas (a segunda recomendacao da RFC 9106, secao 4).
    pub const PADRAO: Self = Self {
        memoria_kib: 64 * 1024,
        voltas: 3,
    };
    /// A menor memoria aceita para criar um embrulho, em KiB (19 MiB).
    pub const MEMORIA_MINIMA_KIB: u32 = 19 * 1024;
    /// O menor numero de voltas aceito para criar um embrulho.
    pub const VOLTAS_MINIMAS: u32 = 2;
    /// A maior memoria que um arquivo pode pedir, em KiB (1 GiB): arquivo estragado nao esgota o aparelho.
    pub const MEMORIA_MAXIMA_KIB: u32 = 1024 * 1024;
    /// O maior numero de voltas que um arquivo pode pedir.
    pub const VOLTAS_MAXIMAS: u32 = 64;

    /// Um custo proprio, para o aparelho que aguenta mais que o padrao (ou para o teste, que usa o piso).
    ///
    /// # Errors
    /// [`Erro::Custo`] abaixo de [`Custo::MEMORIA_MINIMA_KIB`] ou de [`Custo::VOLTAS_MINIMAS`], ou acima de
    /// [`Custo::MEMORIA_MAXIMA_KIB`] ou de [`Custo::VOLTAS_MAXIMAS`].
    pub fn novo(memoria_kib: u32, voltas: u32) -> Result<Self, Erro> {
        let aceito = (Self::MEMORIA_MINIMA_KIB..=Self::MEMORIA_MAXIMA_KIB).contains(&memoria_kib)
            && (Self::VOLTAS_MINIMAS..=Self::VOLTAS_MAXIMAS).contains(&voltas);
        if aceito {
            Ok(Self {
                memoria_kib,
                voltas,
            })
        } else {
            Err(Erro::Custo)
        }
    }

    /// A memoria, em KiB.
    #[must_use]
    pub const fn memoria_kib(self) -> u32 {
        self.memoria_kib
    }

    /// As voltas.
    #[must_use]
    pub const fn voltas(self) -> u32 {
        self.voltas
    }
}

/// A frase de recuperacao: [`PALAVRAS`] palavras separadas por um espaco. Some da memoria quando sai de uso e
/// nunca aparece em registro.
pub struct Frase(Zeroizing<String>);

impl Frase {
    /// As palavras, na ordem, separadas por um espaco.
    #[must_use]
    pub fn texto(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Debug for Frase {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Frase(..)")
    }
}

/// Como a guarda esta': o que pedir a quem usa e quanto falta para a proxima tentativa.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Situacao {
    /// O que quem usa digita para abrir.
    pub tipo: Tipo,
    /// Quantos erros seguidos ja' aconteceram.
    pub erros: u32,
    /// Quantos segundos faltam para a proxima tentativa ser aceita; zero se ja' pode.
    pub espera_s: u32,
    /// Quantos digitos tem o PIN, para a tela saber quando ele acabou; zero se o segredo for senha.
    pub digitos: u32,
}

/// O lugar de um embrulho no arquivo. Entra nos dados associados da cifra.
#[derive(Clone, Copy)]
pub(crate) enum Lugar {
    Segredo,
    Frase,
    /// A senha propria do backup: o embrulho dela nao vale no lugar do embrulho do segredo (senao a senha do backup
    /// abriria o aplicativo).
    SenhaDoBackup,
}

impl Lugar {
    const fn rotulo(self) -> &'static [u8] {
        match self {
            Self::Segredo => b"gaiafin guarda v1 segredo",
            Self::Frase => b"gaiafin guarda v1 frase",
            Self::SenhaDoBackup => b"gaiafin backup v1 senha",
        }
    }
}

#[derive(Serialize, Deserialize)]
struct Arquivo {
    versao: u32,
    tipo: Tipo,
    segredo: Embrulho,
    frase: Embrulho,
    erros: u32,
    ultimo_erro_ms: i64,
    /// Quantos digitos tem o PIN; nada se for senha ou se a guarda for de antes deste campo (PIN de
    /// [`PIN_ANTIGO`]). Nao diz nada que a tela do aplicativo ja' nao diga.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    digitos: Option<u32>,
    /// A chave do banco embrulhada pela senha do backup; nada se quem usa nao definiu uma. Vai junto em todo backup.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    senha_backup: Option<Embrulho>,
    /// Os campos que um programa mais novo pos neste mesmo formato: sao regravados como estavam, senao abrir uma vez com
    /// o programa antigo os apagaria.
    #[serde(flatten)]
    outros: serde_json::Map<String, serde_json::Value>,
}

/// So' a versao do formato: o resto de um formato mais novo pode ter outra forma.
#[derive(Deserialize)]
struct SoAVersao {
    versao: u32,
}

/// Os digitos do segredo, se ele for PIN.
fn digitos_do(segredo: &str, tipo: Tipo) -> Option<u32> {
    match tipo {
        Tipo::Pin => u32::try_from(segredo.len()).ok(),
        Tipo::Senha => None,
    }
}

/// A chave do banco embrulhada por um segredo: o custo e o sal da derivacao, e a chave cifrada.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Embrulho {
    memoria_kib: u32,
    voltas: u32,
    sal: String,
    nonce: String,
    chave: String,
    /// O que um programa mais novo pos aqui: vai junto em toda copia do embrulho.
    #[serde(flatten)]
    outros: serde_json::Map<String, serde_json::Value>,
}

const TAMANHO_DO_SAL: usize = 16;
const TAMANHO_DO_NONCE: usize = 12;
/// A chave cifrada: os 32 bytes dela mais os 16 da conferencia da cifra.
const TAMANHO_DO_EMBRULHO: usize = 48;

/// O que a guarda tinha quando o segredo abriu ([`Guarda::conferir_com_a_trava_presa`]).
pub(crate) struct Conferida {
    pub(crate) chave: Chave,
    pub(crate) tipo: Tipo,
    pub(crate) frase: Embrulho,
    pub(crate) senha_backup: Option<Embrulho>,
}

/// Apaga o arquivo; o que nao existe ja' esta' apagado.
fn apagar(caminho: &Path) -> Result<(), Erro> {
    match std::fs::remove_file(caminho) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.into()),
        _ => Ok(()),
    }
}

/// A guarda da chave de um banco.
#[derive(Debug, Clone)]
pub struct Guarda {
    banco: PathBuf,
    arquivo: PathBuf,
    custo: Custo,
}

impl Guarda {
    /// A guarda do banco que fica (ou vai ficar) no caminho informado. O arquivo dela mora ao lado.
    #[must_use]
    pub fn do_banco(banco: &Path) -> Self {
        let mut nome = banco.as_os_str().to_owned();
        nome.push(".guarda");
        Self {
            banco: banco.to_path_buf(),
            arquivo: PathBuf::from(nome),
            custo: Custo::PADRAO,
        }
    }

    /// Troca o custo dos embrulhos que esta guarda fizer daqui em diante. Os que ja' existem continuam abrindo
    /// com o custo gravado neles.
    #[must_use]
    pub fn com_custo(mut self, custo: Custo) -> Self {
        self.custo = custo;
        self
    }

    /// O arquivo da guarda existe.
    #[must_use]
    pub fn existe(&self) -> bool {
        self.arquivo.exists()
    }

    /// Como a guarda esta'; `None` se ela ainda nao foi criada.
    ///
    /// # Errors
    /// [`Erro::GuardaIlegivel`] se o arquivo estiver estragado; [`Erro::VersaoMaisNova`] se foi gravado por um programa mais
    /// novo; [`Erro::Arquivo`] se nao puder ser lido.
    pub fn situacao(&self, agora_ms: i64) -> Result<Option<Situacao>, Erro> {
        if !self.existe() {
            return Ok(None);
        }
        let arquivo = self.ler()?;
        Ok(Some(Situacao {
            tipo: arquivo.tipo,
            erros: arquivo.erros,
            espera_s: espera_s(arquivo.erros, arquivo.ultimo_erro_ms, agora_ms),
            digitos: match arquivo.tipo {
                Tipo::Pin => arquivo.digitos.unwrap_or(PIN_ANTIGO),
                Tipo::Senha => 0,
            },
        }))
    }

    /// Cria a guarda: sorteia a chave do banco e a frase de recuperacao e grava os dois embrulhos. A frase so'
    /// existe no que esta funcao devolve.
    ///
    /// # Errors
    /// [`Erro::GuardaJaExiste`] se ja' houver guarda ou banco no lugar (chave nova por cima de dado vivo perderia
    /// tudo); [`Erro::SegredoFraco`] se o segredo for recusado; [`Erro::Sorteio`] e [`Erro::Arquivo`] nas falhas
    /// do sistema.
    pub fn criar(&self, segredo: &str, tipo: Tipo) -> Result<(Chave, Frase), Erro> {
        // conferir e gravar com a trava presa: dois `criar` ao mesmo tempo nao gravam duas chaves
        let _trava = self.travar()?;
        if self.existe() || self.banco.exists() {
            return Err(Erro::GuardaJaExiste);
        }
        conferir_segredo(segredo, tipo)?;
        let chave = Chave::sortear()?;
        let (frase, semente) = sortear_frase()?;
        let arquivo = Arquivo {
            versao: VERSAO,
            tipo,
            segredo: self.embrulhar(&chave, segredo.as_bytes(), Lugar::Segredo)?,
            frase: self.embrulhar(&chave, semente.as_slice(), Lugar::Frase)?,
            erros: 0,
            ultimo_erro_ms: 0,
            digitos: digitos_do(segredo, tipo),
            senha_backup: None,
            outros: serde_json::Map::new(),
        };
        self.gravar(&arquivo)?;
        Ok((chave, frase))
    }

    /// Desfaz a guarda que acabou de nascer e cujo banco nao nasceu (o disco recusou): sem isso a frase, que so'
    /// existia na resposta que virou erro, ficaria perdida, e a segunda tentativa seria recusada. So' para quem acabou
    /// de chamar [`Guarda::criar`]: o banco, se chegou a existir, ainda nao tem nada.
    ///
    /// # Errors
    /// [`Erro::Arquivo`] se o banco ou a guarda nao sairem.
    pub fn desfazer_criacao(&self) -> Result<(), Erro> {
        let _trava = self.travar()?;
        // o banco sai antes: sobrando so' ele, a criacao seguinte seria recusada para sempre
        apagar(&self.banco)?;
        for sufixo in ["-wal", "-shm", "-journal"] {
            let mut nome = self.banco.as_os_str().to_owned();
            nome.push(sufixo);
            // CALADO-OK: sem o banco, o proximo nao le a sobra dele (o registro auxiliar e' de outro arquivo)
            let _ = apagar(Path::new(&nome));
        }
        apagar(&self.arquivo)
    }

    /// Ha' senha do backup definida.
    ///
    /// # Errors
    /// [`Erro::SemGuarda`], [`Erro::GuardaIlegivel`] e [`Erro::Arquivo`] como em [`Guarda::situacao`].
    pub fn tem_senha_do_backup(&self) -> Result<bool, Erro> {
        let _trava = self.travar_a_criada()?;
        Ok(self.ler()?.senha_backup.is_some())
    }

    /// Define (ou troca) a senha do backup; `None` tira a senha, e so' a frase abre os backups seguintes. Pede o
    /// segredo atual, com a mesma contagem de erros de [`Guarda::abrir`]. Os backups ja' gravados continuam com a
    /// senha que levaram.
    ///
    /// # Errors
    /// [`Erro::SegredoFraco`] se a senha for recusada ([`conferir_senha_do_backup`]); os de [`Guarda::abrir`].
    pub fn definir_senha_do_backup(
        &self,
        segredo: &str,
        senha: Option<&str>,
        agora_ms: i64,
    ) -> Result<(), Erro> {
        if let Some(senha) = senha {
            conferir_senha_do_backup(senha)?;
        }
        let _trava = self.travar_a_criada()?;
        let mut arquivo = self.ler()?;
        let chave = self.abrir_lido(&mut arquivo, segredo, agora_ms)?;
        arquivo.senha_backup = senha
            .map(|senha| self.embrulhar(&chave, senha.as_bytes(), Lugar::SenhaDoBackup))
            .transpose()?;
        self.gravar(&arquivo)
    }

    /// Os embrulhos que vao no backup: o da frase (copia exata) e o da senha do backup, se houver. Chamada so' com
    /// a trava presa ([`Guarda::travar_a_criada`]).
    pub(crate) fn embrulhos_do_backup(&self) -> Result<(Embrulho, Option<Embrulho>), Erro> {
        let arquivo = self.ler()?;
        Ok((arquivo.frase, arquivo.senha_backup))
    }

    /// Confere o segredo como [`Guarda::abrir`] (espera e contagem de erros) e devolve o que a guarda tem. Chamada
    /// so' com a trava presa: quem chama segue com ela ate' terminar o que o segredo autorizou.
    pub(crate) fn conferir_com_a_trava_presa(
        &self,
        segredo: &str,
        agora_ms: i64,
    ) -> Result<Conferida, Erro> {
        let mut arquivo = self.ler()?;
        let chave = self.abrir_lido(&mut arquivo, segredo, agora_ms)?;
        Ok(Conferida {
            chave,
            tipo: arquivo.tipo,
            frase: arquivo.frase,
            senha_backup: arquivo.senha_backup,
        })
    }

    /// Monta, sem gravar no lugar definitivo, a guarda de um banco restaurado: o segredo embrulha a chave que veio
    /// do backup, com os embrulhos da frase e da senha do backup que quem chama escolheu. Grava em `destino`.
    pub(crate) fn gravar_restaurada(
        &self,
        destino: &Path,
        chave: &Chave,
        frase: Embrulho,
        senha_backup: Option<Embrulho>,
        segredo: &str,
        tipo: Tipo,
    ) -> Result<(), Erro> {
        conferir_segredo(segredo, tipo)?;
        let arquivo = Arquivo {
            versao: VERSAO,
            tipo,
            segredo: self.embrulhar(chave, segredo.as_bytes(), Lugar::Segredo)?,
            frase,
            erros: 0,
            ultimo_erro_ms: 0,
            digitos: digitos_do(segredo, tipo),
            senha_backup,
            // a chave e' outra: o que um programa mais novo guardou sobre a de antes nao vale para ela
            outros: serde_json::Map::new(),
        };
        gravar_em(&arquivo, destino, &self.ao_lado(".novo"))
    }

    /// O caminho do arquivo da guarda.
    pub(crate) fn arquivo(&self) -> &Path {
        &self.arquivo
    }

    /// O caminho do banco desta guarda.
    pub(crate) fn banco(&self) -> &Path {
        &self.banco
    }

    /// Abre com o segredo e devolve a chave do banco.
    ///
    /// # Errors
    /// [`Erro::Aguarde`] se ainda falta esperar (o segredo nem e' conferido); [`Erro::SegredoErrado`] se ele nao
    /// abre; [`Erro::SemGuarda`] se a guarda nao foi criada; [`Erro::GuardaIlegivel`] se o arquivo estiver
    /// estragado.
    pub fn abrir(&self, segredo: &str, agora_ms: i64) -> Result<Chave, Erro> {
        let _trava = self.travar_a_criada()?;
        let mut arquivo = self.ler()?;
        self.abrir_lido(&mut arquivo, segredo, agora_ms)
    }

    /// Troca o segredo (e o tipo dele). Pede o segredo atual, com a mesma contagem de erros de [`Guarda::abrir`].
    ///
    /// # Errors
    /// [`Erro::SegredoFraco`] se o novo for recusado; os de [`Guarda::abrir`] para o segredo atual.
    pub fn trocar_segredo(
        &self,
        atual: &str,
        novo: &str,
        tipo: Tipo,
        agora_ms: i64,
    ) -> Result<(), Erro> {
        conferir_segredo(novo, tipo)?;
        let _trava = self.travar_a_criada()?;
        let mut arquivo = self.ler()?;
        let chave = self.abrir_lido(&mut arquivo, atual, agora_ms)?;
        arquivo.segredo = self.embrulhar(&chave, novo.as_bytes(), Lugar::Segredo)?;
        arquivo.tipo = tipo;
        arquivo.digitos = digitos_do(novo, tipo);
        self.gravar(&arquivo)
    }

    /// Sorteia uma frase de recuperacao para quem usa anotar. Pede o segredo atual e nao grava a frase: a de antes
    /// continua abrindo ate' [`Guarda::trocar_frase`], e quem parar no meio da anotacao nao fica sem nenhuma.
    ///
    /// # Errors
    /// Os de [`Guarda::abrir`].
    pub fn sortear_frase(&self, segredo: &str, agora_ms: i64) -> Result<Frase, Erro> {
        self.abrir(segredo, agora_ms)?;
        Ok(sortear_frase()?.0)
    }

    /// Passa a valer a frase que quem usa anotou e conferiu; a anterior deixa de abrir. Pede o segredo atual.
    ///
    /// # Errors
    /// [`Erro::FraseErrada`] se o texto nao for uma frase valida; os de [`Guarda::abrir`].
    pub fn trocar_frase(&self, segredo: &str, frase: &str, agora_ms: i64) -> Result<(), Erro> {
        let semente = semente_da_frase(frase).ok_or(Erro::FraseErrada)?;
        let _trava = self.travar_a_criada()?;
        let mut arquivo = self.ler()?;
        let chave = self.abrir_lido(&mut arquivo, segredo, agora_ms)?;
        arquivo.frase = self.embrulhar(&chave, semente.as_slice(), Lugar::Frase)?;
        self.gravar(&arquivo)
    }

    /// Abre pela frase de recuperacao e ja' grava um segredo novo no lugar do esquecido. Devolve a chave do banco.
    /// A frase e' lida sem ligar para maiusculas, acentos ou espacos a mais.
    ///
    /// # Errors
    /// [`Erro::SegredoFraco`] se o segredo novo for recusado; [`Erro::FraseErrada`] se a frase nao for uma frase
    /// valida ou nao abrir; [`Erro::SemGuarda`] e [`Erro::GuardaIlegivel`] como em [`Guarda::abrir`].
    pub fn recuperar(&self, frase: &str, novo: &str, tipo: Tipo) -> Result<Chave, Erro> {
        conferir_segredo(novo, tipo)?;
        let _trava = self.travar_a_criada()?;
        let mut arquivo = self.ler()?;
        let semente = semente_da_frase(frase).ok_or(Erro::FraseErrada)?;
        let chave = desembrulhar(&arquivo.frase, semente.as_slice(), Lugar::Frase)?
            .ok_or(Erro::FraseErrada)?;
        arquivo.segredo = self.embrulhar(&chave, novo.as_bytes(), Lugar::Segredo)?;
        arquivo.tipo = tipo;
        arquivo.digitos = digitos_do(novo, tipo);
        arquivo.erros = 0;
        arquivo.ultimo_erro_ms = 0;
        self.gravar(&arquivo)?;
        Ok(chave)
    }

    /// A tentativa com o segredo: confere a espera, anota o erro antes de conferir e zera a contagem no acerto.
    fn abrir_lido(
        &self,
        arquivo: &mut Arquivo,
        segredo: &str,
        agora_ms: i64,
    ) -> Result<Chave, Erro> {
        let espera = espera_s(arquivo.erros, arquivo.ultimo_erro_ms, agora_ms);
        if espera > 0 {
            if agora_ms < arquivo.ultimo_erro_ms {
                // o relogio do aparelho voltou: a espera recomeca de agora, e nao de um futuro que nao chega
                arquivo.ultimo_erro_ms = agora_ms;
                self.gravar(arquivo)?;
            }
            return Err(Erro::Aguarde(espera));
        }
        // o erro e' anotado antes: fechar o programa no meio da conferencia nao devolve a tentativa
        arquivo.erros = arquivo.erros.saturating_add(1);
        arquivo.ultimo_erro_ms = agora_ms;
        self.gravar(arquivo)?;
        let chave = desembrulhar(&arquivo.segredo, segredo.as_bytes(), Lugar::Segredo)?
            .ok_or(Erro::SegredoErrado)?;
        arquivo.erros = 0;
        arquivo.ultimo_erro_ms = 0;
        self.gravar(arquivo)?;
        Ok(chave)
    }

    fn embrulhar(&self, chave: &Chave, segredo: &[u8], lugar: Lugar) -> Result<Embrulho, Erro> {
        let mut sal = [0u8; TAMANHO_DO_SAL];
        let mut nonce = [0u8; TAMANHO_DO_NONCE];
        getrandom::fill(&mut sal).map_err(|_| Erro::Sorteio)?;
        getrandom::fill(&mut nonce).map_err(|_| Erro::Sorteio)?;
        let derivada = derivar(segredo, &sal, self.custo)?;
        let cifra = Aes256Gcm::new(&Key::<Aes256Gcm>::from(*derivada));
        let cifrada = cifra
            .encrypt(
                &Nonce::from(nonce),
                Payload {
                    msg: chave.bytes(),
                    aad: lugar.rotulo(),
                },
            )
            .map_err(|_| Erro::GuardaIlegivel)?;
        Ok(Embrulho {
            memoria_kib: self.custo.memoria_kib,
            voltas: self.custo.voltas,
            sal: em_hex(&sal),
            nonce: em_hex(&nonce),
            chave: em_hex(&cifrada),
            outros: serde_json::Map::new(),
        })
    }

    fn ler(&self) -> Result<Arquivo, Erro> {
        let bytes = match std::fs::read(&self.arquivo) {
            Ok(bytes) => bytes,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Err(Erro::SemGuarda),
            Err(e) => return Err(e.into()),
        };
        let SoAVersao { versao } =
            serde_json::from_slice(&bytes).map_err(|_| Erro::GuardaIlegivel)?;
        if versao > VERSAO {
            return Err(Erro::VersaoMaisNova);
        }
        if versao != VERSAO {
            return Err(Erro::GuardaIlegivel);
        }
        serde_json::from_slice(&bytes).map_err(|_| Erro::GuardaIlegivel)
    }

    /// O arquivo ao lado do da guarda com o sufixo dado.
    pub(crate) fn ao_lado(&self, sufixo: &str) -> PathBuf {
        let mut nome = self.arquivo.as_os_str().to_owned();
        nome.push(sufixo);
        PathBuf::from(nome)
    }

    /// Prende a trava da guarda ate' o arquivo devolvido sair de uso. Quem le, confere e grava faz tudo com ela
    /// presa: duas chamadas ao mesmo tempo, neste programa ou em outro, passam uma de cada vez, e nenhuma grava em
    /// cima do que a outra acabou de gravar. A trava mora num arquivo vazio e proprio, que fica: apagar o arquivo da
    /// trava abriria a porta para uma segunda trava em outro arquivo com o mesmo nome.
    pub(crate) fn travar(&self) -> Result<std::fs::File, Erro> {
        let trava = std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(self.ao_lado(".trava"))?;
        trava.lock()?;
        Ok(trava)
    }

    /// A trava da guarda que ja' existe. Sem guarda nao ha' o que travar, e a pasta fica como estava.
    pub(crate) fn travar_a_criada(&self) -> Result<std::fs::File, Erro> {
        if !self.existe() {
            return Err(Erro::SemGuarda);
        }
        self.travar()
    }

    /// Grava a guarda num arquivo ao lado e troca pela definitiva de uma vez. Chamada so' com a trava presa: o
    /// arquivo ao lado tem nome fixo. Falha depois de a troca de nome ter valido (so' a pasta nao sincronizou) nao e'
    /// falha: o segredo e a frase gravados ja' sao os que abrem, e quem usa precisa saber disso (a frase nova que
    /// se perdesse aqui nao voltaria).
    fn gravar(&self, arquivo: &Arquivo) -> Result<(), Erro> {
        let texto = em_texto(arquivo)?;
        gravar_inteiro(&texto, &self.arquivo, &self.ao_lado(".novo")).or_else(|erro| {
            match std::fs::read(&self.arquivo) {
                Ok(gravado) if gravado == texto => Ok(()),
                _ => Err(erro),
            }
        })
    }
}

/// Grava o arquivo da guarda em `novo` e troca pelo `destino` de uma vez.
fn gravar_em(arquivo: &Arquivo, destino: &Path, novo: &Path) -> Result<(), Erro> {
    gravar_inteiro(&em_texto(arquivo)?, destino, novo)
}

/// O arquivo da guarda como ele e' gravado.
fn em_texto(arquivo: &Arquivo) -> Result<Vec<u8>, Erro> {
    serde_json::to_vec_pretty(arquivo).map_err(|_| Erro::GuardaIlegivel)
}

/// Grava os bytes em `novo`, sincroniza e troca pelo `destino` de uma vez: uma queda no meio deixa o `destino`
/// como estava.
pub(crate) fn gravar_inteiro(bytes: &[u8], destino: &Path, novo: &Path) -> Result<(), Erro> {
    {
        let mut saida = std::fs::File::create(novo)?;
        saida.write_all(bytes)?;
        saida.sync_all()?;
    }
    trocar_nome(novo, destino)
}

/// Troca o nome de `de` para `para` (o que havia em `para` sai) e, onde a troca so' fica no disco com a pasta
/// sincronizada, sincroniza a pasta.
pub(crate) fn trocar_nome(de: &Path, para: &Path) -> Result<(), Erro> {
    std::fs::rename(de, para)?;
    // no Android e no Linux a troca de nome so' esta' no disco depois que a pasta for sincronizada
    #[cfg(unix)]
    std::fs::File::open(pasta_de(para))?.sync_all()?;
    Ok(())
}

/// A pasta do arquivo; a atual (`.`) quando o caminho e' so' o nome, que o `parent` devolve vazio.
#[cfg_attr(not(unix), allow(dead_code))]
fn pasta_de(arquivo: &Path) -> &Path {
    match arquivo.parent() {
        Some(pasta) if !pasta.as_os_str().is_empty() => pasta,
        _ => Path::new("."),
    }
}

/// Quantos segundos faltam para a proxima tentativa, dados os erros seguidos e a hora do ultimo.
///
/// Os primeiros [`ERROS_SEM_ESPERA`] erros nao esperam. Depois do quinto a espera e' de [`ESPERA_INICIAL_S`] e
/// dobra a cada erro, ate' [`ESPERA_MAXIMA_S`]. Relogio que voltou para antes do ultimo erro conta como tempo
/// nenhum passado.
#[must_use]
pub fn espera_s(erros: u32, ultimo_erro_ms: i64, agora_ms: i64) -> u32 {
    if erros < ERROS_SEM_ESPERA {
        return 0;
    }
    let dobras = (erros - ERROS_SEM_ESPERA).min(16);
    let total_s = (u64::from(ESPERA_INICIAL_S) << dobras).min(u64::from(ESPERA_MAXIMA_S));
    let passado_ms = u64::try_from(agora_ms.saturating_sub(ultimo_erro_ms)).unwrap_or(0);
    let falta_ms = (total_s * 1000).saturating_sub(passado_ms);
    u32::try_from(falta_ms.div_ceil(1000)).unwrap_or(ESPERA_MAXIMA_S)
}

/// Confere se a senha do backup pode ser usada: de [`SENHA_DO_BACKUP_MINIMA`] a [`SENHA_MAXIMA`] caracteres, sem
/// caractere de controle.
///
/// # Errors
/// [`Erro::SegredoFraco`] se a senha for recusada.
pub fn conferir_senha_do_backup(senha: &str) -> Result<(), Erro> {
    let tamanho = senha.chars().count();
    if (SENHA_DO_BACKUP_MINIMA..=SENHA_MAXIMA).contains(&tamanho)
        && !senha.chars().any(char::is_control)
    {
        Ok(())
    } else {
        Err(Erro::SegredoFraco)
    }
}

/// Confere se o segredo pode ser usado.
///
/// PIN: so' digitos, de [`PIN_MINIMO`] a [`PIN_MAXIMO`], sem ser um digito repetido (`000000`) nem uma escada
/// (`123456`, `987654`). Senha: de [`SENHA_MINIMA`] a [`SENHA_MAXIMA`] caracteres, sem caractere de controle.
///
/// # Errors
/// [`Erro::SegredoFraco`] se o segredo for recusado.
pub fn conferir_segredo(segredo: &str, tipo: Tipo) -> Result<(), Erro> {
    let aceito = match tipo {
        Tipo::Pin => {
            let digitos = segredo.as_bytes();
            (PIN_MINIMO..=PIN_MAXIMO).contains(&digitos.len())
                && digitos.iter().all(u8::is_ascii_digit)
                && !passo_constante(digitos)
        }
        Tipo::Senha => {
            (SENHA_MINIMA..=SENHA_MAXIMA).contains(&segredo.chars().count())
                && !segredo.chars().any(char::is_control)
        }
    };
    if aceito {
        Ok(())
    } else {
        Err(Erro::SegredoFraco)
    }
}

/// Os digitos andam sempre o mesmo passo de zero, de mais um ou de menos um: repetidos ou em escada.
fn passo_constante(digitos: &[u8]) -> bool {
    [0i16, 1, -1].iter().any(|passo| {
        digitos
            .windows(2)
            .all(|par| i16::from(par[1]) - i16::from(par[0]) == *passo)
    })
}

/// Palavras da lista que a frase sorteada nao usa e que o completar nao sugere: as que constrangem quem le a frase
/// em voz alta ou a anota num papel. A frase perde cerca de 0,2 bit dos 256 e continua no formato da lista; uma
/// frase que traga alguma delas segue aceita na recuperacao.
const EVITADAS: [&str; 12] = [
    "crioulo", "ereto", "excitar", "libido", "mamilo", "motel", "mulata", "nudez", "orgasmo",
    "sensual", "veado", "vibrador",
];

/// Quantas vezes a frase e' sorteada ate' sair uma sem palavra evitada. Cada sorteio serve em 87% das vezes.
const SORTEIOS_DA_FRASE: usize = 64;

fn evitada(palavra: &str) -> bool {
    EVITADAS.contains(&palavra)
}

/// As palavras da lista da frase que comecam pelo trecho digitado (sem ligar para maiuscula nem acento), na ordem
/// da lista, ate' o limite pedido, fora as evitadas. Serve para completar a palavra enquanto quem usa digita a frase.
#[must_use]
pub fn completar(inicio: &str, limite: usize) -> Vec<&'static str> {
    let inicio = para_busca(inicio.trim());
    if inicio.is_empty() {
        return Vec::new();
    }
    Language::Portuguese
        .word_list()
        .iter()
        .copied()
        .filter(|palavra| palavra.starts_with(&inicio) && !evitada(palavra))
        .take(limite)
        .collect()
}

/// Sorteia a frase e devolve tambem os 32 bytes que ela escreve: sao eles que embrulham a chave. Frase com
/// palavra evitada e' descartada e sorteada de novo.
fn sortear_frase() -> Result<(Frase, Zeroizing<[u8; 32]>), Erro> {
    for _ in 0..SORTEIOS_DA_FRASE {
        let mut semente = Zeroizing::new([0u8; 32]);
        getrandom::fill(semente.as_mut_slice()).map_err(|_| Erro::Sorteio)?;
        let palavras = Mnemonic::from_entropy_in(Language::Portuguese, semente.as_slice())
            .map_err(|_| Erro::Sorteio)?;
        if palavras.words().any(evitada) {
            continue;
        }
        let mut texto = Zeroizing::new(String::with_capacity(PALAVRAS * 9));
        for (i, palavra) in palavras.words().enumerate() {
            if i > 0 {
                texto.push(' ');
            }
            texto.push_str(palavra);
        }
        return Ok((Frase(texto), semente));
    }
    Err(Erro::Sorteio)
}

/// Os 32 bytes que a frase digitada escreve; `None` se nao forem [`PALAVRAS`] palavras da lista com a soma de
/// verificacao certa.
pub(crate) fn semente_da_frase(frase: &str) -> Option<Zeroizing<[u8; 32]>> {
    let dobrada = Zeroizing::new(para_busca(frase));
    let limpa = Zeroizing::new(dobrada.split_whitespace().collect::<Vec<_>>().join(" "));
    let palavras = Mnemonic::parse_in_normalized(Language::Portuguese, &limpa).ok()?;
    if palavras.word_count() != PALAVRAS {
        return None;
    }
    let (mut bytes, tamanho) = palavras.to_entropy_array();
    let mut semente = Zeroizing::new([0u8; 32]);
    let certo = tamanho == semente.len();
    if certo {
        semente.copy_from_slice(&bytes[..32]);
    }
    bytes.zeroize();
    certo.then_some(semente)
}

/// A chave que o segredo vira, pelo Argon2id. A memoria usada na conta e' zerada no fim.
fn derivar(segredo: &[u8], sal: &[u8], custo: Custo) -> Result<Zeroizing<[u8; 32]>, Erro> {
    let parametros = Params::new(custo.memoria_kib, custo.voltas, 1, Some(32))
        .map_err(|_| Erro::GuardaIlegivel)?;
    let mut memoria = vec![Block::new(); parametros.block_count()];
    let mut derivada = Zeroizing::new([0u8; 32]);
    let conta = Argon2::new(Algorithm::Argon2id, Version::V0x13, parametros)
        .hash_password_into_with_memory(segredo, sal, derivada.as_mut_slice(), &mut memoria);
    memoria.zeroize();
    conta.map_err(|_| Erro::GuardaIlegivel)?;
    Ok(derivada)
}

/// A chave do banco tirada do embrulho; `None` se o segredo nao abre.
pub(crate) fn desembrulhar(
    embrulho: &Embrulho,
    segredo: &[u8],
    lugar: Lugar,
) -> Result<Option<Chave>, Erro> {
    let sal: [u8; TAMANHO_DO_SAL] = de_hex(&embrulho.sal).ok_or(Erro::GuardaIlegivel)?;
    let nonce: [u8; TAMANHO_DO_NONCE] = de_hex(&embrulho.nonce).ok_or(Erro::GuardaIlegivel)?;
    let cifrada: [u8; TAMANHO_DO_EMBRULHO] = de_hex(&embrulho.chave).ok_or(Erro::GuardaIlegivel)?;
    // o custo vem do arquivo: fora da faixa que a guarda grava e' arquivo estragado, e nao pedido de memoria
    let custo =
        Custo::novo(embrulho.memoria_kib, embrulho.voltas).map_err(|_| Erro::GuardaIlegivel)?;
    let derivada = derivar(segredo, &sal, custo)?;
    let cifra = Aes256Gcm::new(&Key::<Aes256Gcm>::from(*derivada));
    let aberta = cifra.decrypt(
        &Nonce::from(nonce),
        Payload {
            msg: &cifrada,
            aad: lugar.rotulo(),
        },
    );
    let Ok(aberta) = aberta else {
        return Ok(None);
    };
    let aberta = Zeroizing::new(aberta);
    let bytes: [u8; 32] = aberta
        .as_slice()
        .try_into()
        .map_err(|_| Erro::GuardaIlegivel)?;
    Ok(Some(Chave::de_bytes(bytes)))
}

pub(crate) fn em_hex(bytes: &[u8]) -> String {
    const DIGITOS: &[u8; 16] = b"0123456789abcdef";
    let mut texto = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        texto.push(char::from(DIGITOS[usize::from(b >> 4)]));
        texto.push(char::from(DIGITOS[usize::from(b & 0x0f)]));
    }
    texto
}

/// Os `N` bytes escritos em hexadecimal minusculo; `None` se o texto tiver outro tamanho ou outro caractere.
pub(crate) fn de_hex<const N: usize>(texto: &str) -> Option<[u8; N]> {
    let digito = |b: u8| match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        _ => None,
    };
    let texto = texto.as_bytes();
    if texto.len() != N * 2 {
        return None;
    }
    let mut bytes = [0u8; N];
    let (pares, _) = texto.as_chunks::<2>();
    for (saida, [alto, baixo]) in bytes.iter_mut().zip(pares) {
        *saida = (digito(*alto)? << 4) + digito(*baixo)?;
    }
    Some(bytes)
}

#[cfg(test)]
mod testes {
    use super::{pasta_de, Custo, Guarda, Tipo};
    use crate::Erro;
    use std::path::Path;

    #[test]
    fn a_pasta_do_arquivo_so_com_o_nome_e_a_atual() {
        assert_eq!(pasta_de(Path::new("fin.db.guarda")), Path::new("."));
        assert_eq!(
            pasta_de(Path::new("dados/fin.db.guarda")),
            Path::new("dados")
        );
    }

    /// O que decide e' o que ficou no arquivo: se a guarda nova nao chegou la', quem usa ouve a falha; se ja' estava
    /// la', o segredo e a frase valem.
    #[test]
    fn a_guarda_que_nao_gravou_diz_e_a_que_ja_esta_no_lugar_vale() {
        let pasta = tempfile::tempdir().expect("pasta");
        let piso = Custo::novo(Custo::MEMORIA_MINIMA_KIB, Custo::VOLTAS_MINIMAS).expect("piso");
        let guarda = Guarda::do_banco(&pasta.path().join("fin.db")).com_custo(piso);
        guarda.criar("28041793", Tipo::Pin).expect("criar");
        let mut arquivo = guarda.ler().expect("ler");
        let antes = std::fs::read(&guarda.arquivo).expect("antes");
        // uma pasta com o nome do arquivo ao lado: toda gravacao falha
        std::fs::create_dir(guarda.ao_lado(".novo")).expect("atrapalhar");

        assert_eq!(guarda.gravar(&arquivo), Ok(()));
        arquivo.erros = 3;
        assert!(matches!(guarda.gravar(&arquivo), Err(Erro::Arquivo(_))));
        assert_eq!(std::fs::read(&guarda.arquivo).expect("depois"), antes);
    }
}
