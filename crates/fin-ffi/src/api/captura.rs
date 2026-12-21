// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Os avisos do aplicativo do banco: quais aplicativos sao lidos (e em que conta) e a entrega dos avisos que o
//! aparelho guardou enquanto o aplicativo estava trancado.

use super::{com_banco, data_de, id_de, Falha};
use fin_core::tipos::Instante;

/// Um aplicativo cujos avisos sao lidos.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FonteDeCaptura {
    /// O identificador do aplicativo no aparelho.
    pub pacote: String,
    /// A conta em que os avisos caem.
    pub conta: String,
    /// O nome do aplicativo, como o aparelho mostra.
    pub rotulo: String,
    /// Desligada, os avisos dele sao ignorados.
    pub ligada: bool,
}

impl From<fin_core::FonteDeCaptura> for FonteDeCaptura {
    fn from(f: fin_core::FonteDeCaptura) -> Self {
        Self {
            pacote: f.pacote,
            conta: f.conta.to_string(),
            rotulo: f.rotulo,
            ligada: f.ligada,
        }
    }
}

/// Os aplicativos que ja' tiveram a conta escolhida, ligados ou nao, pelo rotulo.
///
/// # Errors
/// `sessao.fechada` sem sessao aberta; ou a [`Falha`] com o codigo do erro do nucleo.
pub fn fontes_de_captura() -> Result<Vec<FonteDeCaptura>, Falha> {
    com_banco(|banco| {
        Ok(banco
            .fontes_de_captura()?
            .into_iter()
            .map(FonteDeCaptura::from)
            .collect())
    })
}

/// Liga (ou desliga) um aplicativo, na conta escolhida.
///
/// # Errors
/// `sessao.fechada` sem sessao aberta; `texto.invalido` se o pacote nao tiver a forma de identificador de aplicativo
/// ou o rotulo for vazio ou grande demais; `registro.referencia` se a conta nao existir.
pub fn guardar_fonte(
    pacote: String,
    conta: String,
    rotulo: String,
    ligada: bool,
) -> Result<FonteDeCaptura, Falha> {
    com_banco(|banco| {
        Ok(banco
            .guardar_fonte(&pacote, id_de(&conta)?, &rotulo, ligada)?
            .into())
    })
}

/// Um aviso que o aparelho guardou.
#[derive(Clone, PartialEq, Eq)]
pub struct AvisoDoAparelho {
    /// O identificador do aplicativo que avisou.
    pub pacote: String,
    /// A chave que o aparelho deu ao aviso.
    pub chave: String,
    /// Quando o aparelho mostrou o aviso, em milissegundos desde 1970 (UTC).
    pub quando_ms: i64,
    /// O dia LOCAL desse momento, `AAAA-MM-DD` (o fuso e' do aparelho).
    pub data: String,
    /// O titulo.
    pub titulo: String,
    /// O texto.
    pub texto: String,
}

/// O texto pode ter nome de pessoa e valores: o `Debug` mostra so' o pacote e o dia.
impl std::fmt::Debug for AvisoDoAparelho {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AvisoDoAparelho")
            .field("pacote", &self.pacote)
            .field("data", &self.data)
            .finish_non_exhaustive()
    }
}

/// O que aconteceu com o lote.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResumoDosAvisos {
    /// Viraram itens da caixa.
    pub novos: u32,
    /// Ja' tinham entrado antes.
    pub repetidos: u32,
    /// De aplicativo desligado, sem conta escolhida, ou com a conta excluida.
    pub sem_fonte: u32,
    /// Sem dinheiro entrando ou saindo (propaganda, compra recusada).
    pub nao_lidos: u32,
    /// A chave de cada aviso com o dia fora de `AAAA-MM-DD` (defeito de quem montou o aviso no aparelho): nao
    /// entraram; a tela avisa quantos e o registro do aplicativo guarda as chaves para investigar.
    pub com_dia_ilegivel: Vec<String>,
}

/// Entrega um lote de avisos: os que o leitor entende, de aplicativo ligado, viram itens da caixa. O lote entra
/// inteiro ou nada entra: o aparelho so' apaga a fila depois do `Ok`. O aviso com o dia ilegivel fica de fora e
/// vai para [`ResumoDosAvisos::com_dia_ilegivel`], pela chave (um aviso estragado nao prende a fila inteira; o
/// dia LOCAL nao sai do momento sem o fuso do aparelho).
///
/// # Errors
/// `sessao.fechada` sem sessao aberta; ou a [`Falha`] com o codigo do erro do nucleo.
pub fn receber_avisos(avisos: Vec<AvisoDoAparelho>) -> Result<ResumoDosAvisos, Falha> {
    com_banco(|banco| {
        let mut ilegiveis = Vec::new();
        let mut bons = Vec::with_capacity(avisos.len());
        for a in avisos {
            match data_de(&a.data) {
                Ok(data) => bons.push(fin_core::Aviso {
                    data,
                    pacote: a.pacote,
                    chave: a.chave,
                    quando: Instante::de_ms(a.quando_ms),
                    titulo: a.titulo,
                    texto: a.texto,
                }),
                Err(_) => ilegiveis.push(a.chave),
            }
        }
        let r = banco.receber_avisos(&bons)?;
        Ok(ResumoDosAvisos {
            novos: r.novos,
            repetidos: r.repetidos,
            sem_fonte: r.sem_fonte,
            nao_lidos: r.nao_lidos,
            com_dia_ilegivel: ilegiveis,
        })
    })
}
