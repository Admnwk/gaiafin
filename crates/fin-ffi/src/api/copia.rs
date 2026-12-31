// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! O backup pela ponte: fazer, conferir, ler o resumo, restaurar e a senha do backup.
//!
//! A ponte so' entrega e recebe os bytes do arquivo: quem grava e le e' o aplicativo (no Android pela pasta que
//! quem usa escolheu no seletor do sistema, no computador direto no disco). Frase, senha e segredo sao zerados
//! assim que usados.

use super::{
    abrir_sessao, agora_ms, com_banco, encerrar, guarda_da, sessao, Falha, Sessao, TipoDeSegredo,
    BANCO,
};
use fin_core::banco::{Banco, Chave};
use fin_core::copia::{self, Abertura, Quem};
use fin_core::Erro;
use std::path::Path;
use zeroize::Zeroize;

/// O que o cabecalho de um backup diz.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ResumoDoBackup {
    /// Quando o backup foi feito, em milissegundos desde 1970.
    pub criado_ms: i64,
    /// A versao do desenho das tabelas do banco de dentro.
    pub esquema: u32,
    /// O backup tem senha propria (alem da frase).
    pub tem_senha: bool,
}

impl From<copia::Resumo> for ResumoDoBackup {
    fn from(r: copia::Resumo) -> Self {
        Self {
            criado_ms: r.criado_ms,
            esquema: r.esquema,
            tem_senha: r.tem_senha,
        }
    }
}

/// Com o que abrir o backup.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AberturaDoBackup {
    /// A frase de recuperacao de quem fez o backup.
    Frase,
    /// A senha propria do backup.
    Senha,
}

/// A chave do banco aberto, para fazer ou conferir o backup.
fn chave_da_sessao() -> Result<Chave, Falha> {
    let sessao = sessao();
    let sessao = sessao
        .as_ref()
        .ok_or_else(|| Falha::da_ponte("sessao.fechada"))?;
    let chave = sessao
        .chave
        .as_ref()
        .ok_or_else(|| Falha::da_ponte("sessao.demonstracao"))?;
    Ok(Chave::de_bytes(*chave.expor()))
}

/// Faz o backup do banco aberto e devolve os bytes do arquivo.
///
/// # Errors
/// `sessao.fechada`, `sessao.demonstracao`; os codigos do nucleo (`backup.grande`, ...).
pub fn fazer_backup(pasta: String) -> Result<Vec<u8>, Falha> {
    let mut atual = sessao();
    let sessao = atual
        .as_mut()
        .ok_or_else(|| Falha::da_ponte("sessao.fechada"))?;
    let chave = sessao
        .chave
        .as_ref()
        .ok_or_else(|| Falha::da_ponte("sessao.demonstracao"))?;
    Ok(copia::gerar(&sessao.banco, chave, &guarda_da(&pasta))?)
}

/// A marca do banco aberto: muda a cada escrita aceita. O backup automatico so' grava se ela mudou desde o
/// ultimo backup.
///
/// # Errors
/// `sessao.fechada`; `banco.falha` se a leitura falhar.
pub fn marca_do_banco() -> Result<i64, Falha> {
    com_banco(|banco| banco.marca())
}

/// Confere o backup relido do lugar onde foi gravado, com a chave do banco aberto: so' depois disso ele conta
/// como feito. `rascunho` e' a pasta temporaria do aplicativo.
///
/// # Errors
/// `sessao.fechada`, `sessao.demonstracao`; `backup.ilegivel` se o arquivo nao conferir.
pub fn conferir_backup(rascunho: String, bytes: Vec<u8>) -> Result<ResumoDoBackup, Falha> {
    let chave = chave_da_sessao()?;
    Ok(copia::conferir(&bytes, &chave, Path::new(&rascunho))?.into())
}

/// O que o cabecalho do backup diz, sem abrir (para mostrar a quem escolheu o arquivo).
///
/// # Errors
/// `backup.nao_e_backup`, `backup.ilegivel`, `banco.versao_mais_nova`, `backup.grande`.
pub fn resumo_do_backup(bytes: Vec<u8>) -> Result<ResumoDoBackup, Falha> {
    Ok(copia::resumo(&bytes)?.into())
}

fn abrir_o_backup(
    bytes: &[u8],
    abertura: AberturaDoBackup,
    texto: &str,
) -> Result<copia::Aberto, Erro> {
    copia::abrir(
        bytes,
        match abertura {
            AberturaDoBackup::Frase => Abertura::Frase(texto),
            AberturaDoBackup::Senha => Abertura::Senha(texto),
        },
    )
}

/// Primeira abertura: restaura o backup, grava o PIN ou a senha novos e deixa a sessao aberta.
///
/// # Errors
/// `guarda.frase_errada`, `backup.senha_errada`, `backup.sem_senha`, `guarda.segredo_fraco`, `guarda.ja_existe`;
/// os outros codigos do nucleo.
pub fn restaurar_backup_na_primeira_vez(
    pasta: String,
    bytes: Vec<u8>,
    abertura: AberturaDoBackup,
    texto: String,
    segredo: String,
    tipo: TipoDeSegredo,
) -> Result<(), Falha> {
    let (mut texto, mut segredo) = (texto, segredo);
    let restaurado = abrir_o_backup(&bytes, abertura, &texto).and_then(|aberto| {
        copia::restaurar(
            aberto,
            &guarda_da(&pasta),
            Quem::Novo {
                segredo: &segredo,
                tipo: tipo.into(),
            },
        )
    });
    texto.zeroize();
    segredo.zeroize();
    abrir_sessao(&pasta, restaurado?)
}

/// Confere, sem mudar nada, se a restauracao por cima pode comecar: o PIN ou a senha atuais e a abertura do backup. O
/// aplicativo so' guarda o backup dos dados de agora depois disto: a tentativa recusada nao mexe na pasta. Devolve se a
/// frase de recuperacao e a senha do backup passam a ser as do backup (ele e' de outro banco); no do mesmo banco
/// continuam as de agora.
///
/// # Errors
/// Os de [`restaurar_backup_por_cima`].
pub fn conferir_restauracao(
    pasta: String,
    bytes: Vec<u8>,
    abertura: AberturaDoBackup,
    texto: String,
    segredo: String,
) -> Result<bool, Falha> {
    let (mut texto, mut segredo) = (texto, segredo);
    let conferida = chave_da_sessao().and_then(|chave| {
        guarda_da(&pasta).abrir(&segredo, agora_ms())?;
        let aberto = abrir_o_backup(&bytes, abertura, &texto)?;
        Ok(!aberto.e_do_banco(&chave))
    });
    texto.zeroize();
    segredo.zeroize();
    conferida
}

/// Restaura o backup no lugar do banco aberto. O PIN ou a senha atuais confirmam e continuam abrindo. Antes de
/// chamar, o aplicativo guarda um backup do banco atual. A sessao reabre no banco restaurado; se a restauracao
/// falhar, reabre no banco que havia.
///
/// # Errors
/// `guarda.segredo_errado`, `guarda.aguarde` (a sessao continua aberta, nada mudou); os de
/// [`restaurar_backup_na_primeira_vez`] fora `guarda.ja_existe`.
pub fn restaurar_backup_por_cima(
    pasta: String,
    bytes: Vec<u8>,
    abertura: AberturaDoBackup,
    texto: String,
    segredo: String,
) -> Result<(), Falha> {
    let (mut texto, mut segredo) = (texto, segredo);
    let feito = restaurar_por_cima(&pasta, &bytes, abertura, &texto, &segredo);
    texto.zeroize();
    segredo.zeroize();
    feito
}

fn restaurar_por_cima(
    pasta: &str,
    bytes: &[u8],
    abertura: AberturaDoBackup,
    texto: &str,
    segredo: &str,
) -> Result<(), Falha> {
    // a trava da sessao fica presa do comeco ao fim, como em `trocar_sessao`: dois toques em Restaurar passam um de
    // cada vez, e nenhuma chamada usa o banco no meio da troca
    let mut atual = sessao();
    let anterior = {
        let aberta = atual
            .as_ref()
            .ok_or_else(|| Falha::da_ponte("sessao.fechada"))?;
        let chave = aberta
            .chave
            .as_ref()
            .ok_or_else(|| Falha::da_ponte("sessao.demonstracao"))?;
        Chave::de_bytes(*chave.expor())
    };
    let guarda = guarda_da(pasta);
    // tudo que pode ser recusado e' conferido com a sessao aberta: o segredo e o backup
    guarda.abrir(segredo, agora_ms())?;
    let aberto = abrir_o_backup(bytes, abertura, texto)?;
    encerrar(atual.take());
    let caminho = Path::new(pasta).join(BANCO);
    match copia::restaurar(
        aberto,
        &guarda,
        Quem::Atual {
            segredo,
            agora_ms: agora_ms(),
        },
    ) {
        Ok(chave) => {
            *atual = Some(Sessao::do_banco(
                Banco::abrir_existente(&caminho, &chave)?,
                chave,
            ));
            Ok(())
        }
        Err(e) => {
            // a troca que ficou no meio termina antes de reabrir; reabre o banco que havia e, se ele nao abrir
            // mais (a troca chegou a acontecer), a sessao fica fechada e o PIN abre de novo. O erro e' o da causa.
            // se nem isso der, a sessao fica fechada: o banco pode estar sem o registro auxiliar dele.
            // CALADO-OK: quem usa ve o erro da restauracao e, sem sessao, a tela de desbloqueio
            if copia::terminar_restauracao(&guarda).is_ok() {
                if let Ok(banco) = Banco::abrir_existente(&caminho, &anterior) {
                    *atual = Some(Sessao::do_banco(banco, anterior));
                }
            }
            Err(e.into())
        }
    }
}

/// Ha' senha do backup definida.
///
/// # Errors
/// Os codigos da guarda.
pub fn tem_senha_do_backup(pasta: String) -> Result<bool, Falha> {
    Ok(guarda_da(&pasta).tem_senha_do_backup()?)
}

/// Define, troca ou (com `None`) tira a senha do backup. Pede o PIN ou a senha atuais.
///
/// # Errors
/// `guarda.segredo_fraco` se a senha for curta; os de [`super::abrir_com_segredo`] para o segredo.
pub fn definir_senha_do_backup(
    pasta: String,
    segredo: String,
    senha: Option<String>,
) -> Result<(), Falha> {
    let (mut segredo, mut senha) = (segredo, senha);
    let feito = guarda_da(&pasta).definir_senha_do_backup(&segredo, senha.as_deref(), agora_ms());
    segredo.zeroize();
    if let Some(senha) = senha.as_mut() {
        senha.zeroize();
    }
    Ok(feito?)
}

/// A senha do backup pode ser usada (tamanho e sem caractere de controle).
#[flutter_rust_bridge::frb(sync)]
#[must_use]
pub fn senha_do_backup_aceita(senha: String) -> bool {
    let mut senha = senha;
    let aceita = fin_core::guarda::conferir_senha_do_backup(&senha).is_ok();
    senha.zeroize();
    aceita
}
