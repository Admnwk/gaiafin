// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! O QR Code de um Pix ou de uma nota fiscal: achar na imagem (o quadro da camera, a foto da galeria) e ler.
//!
//! Nao usa o banco: funciona com o aplicativo trancado ou aberto. Nada e' lancado aqui; o aplicativo leva o que foi
//! lido para a tela de lancar, ja' preenchida, e quem usa confere e salva.

use super::{com_banco, id_de, Falha};
use fin_importa::{ImagemRecusada, Modelo, Qr, QrRecusado};

/// Os QR Codes achados numa imagem.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QrsDaImagem {
    /// Os textos dos QR Codes lidos, cada um uma vez, na ordem em que foram achados.
    pub textos: Vec<String>,
    /// Quantos QR Codes foram achados e nao deram para ler (cortados, fora de foco).
    pub ilegiveis: u32,
}

/// Os QR Codes de uma imagem em luminancia: um byte por pixel (0 = preto), linha a linha, `passo` bytes por linha
/// (pelo menos a `largura`; o quadro da camera pode trazer bytes de sobra no fim da linha).
///
/// # Errors
/// `qr.imagem_tamanho` se as medidas nao baterem com os bytes; `qr.imagem_grande` acima do limite de pixels.
pub fn qr_na_imagem(
    luminancia: Vec<u8>,
    largura: u32,
    altura: u32,
    passo: u32,
) -> Result<QrsDaImagem, Falha> {
    let achado = fin_importa::qr_na_imagem(
        &luminancia,
        largura as usize,
        altura as usize,
        passo as usize,
    )
    .map_err(|e| {
        Falha::da_ponte(match e {
            ImagemRecusada::Tamanho => "qr.imagem_tamanho",
            ImagemRecusada::Grande => "qr.imagem_grande",
        })
    })?;
    Ok(QrsDaImagem {
        textos: achado.textos,
        ilegiveis: achado.ilegiveis,
    })
}

/// Um Pix lido.
#[derive(Clone, PartialEq, Eq)]
pub struct PixLido {
    /// O nome de quem recebe.
    pub recebedor: String,
    /// A cidade de quem recebe.
    pub cidade: String,
    /// O valor em centavos, quando o QR traz.
    pub valor: Option<i64>,
    /// Cobranca da internet: o valor pode estar so' la' (quem usa digita).
    pub dinamico: bool,
}

/// Nome e cidade de quem recebe sao dado de terceiro: o `Debug` nao mostra.
impl std::fmt::Debug for PixLido {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PixLido")
            .field("valor", &self.valor)
            .field("dinamico", &self.dinamico)
            .finish_non_exhaustive()
    }
}

/// Uma nota fiscal lida.
#[derive(Clone, PartialEq, Eq)]
pub struct NotaLida {
    /// A chave de acesso (44 posicoes).
    pub chave: String,
    /// A sigla do estado.
    pub uf: String,
    /// O mes da emissao, `AAAA-MM`.
    pub mes: String,
    /// O CNPJ do emitente (14 posicoes).
    pub emitente: String,
    /// Nota ao consumidor (a do caixa da loja); senao, nota fiscal comum.
    pub consumidor: bool,
    /// Emitida em contingencia: so' entao o QR traz dia e valor.
    pub contingencia: bool,
    /// O dia da emissao, `AAAA-MM-DD`, quando o QR traz.
    pub data: Option<String>,
    /// O valor total em centavos, quando o QR traz.
    pub valor: Option<i64>,
}

/// A chave e o emitente identificam uma compra: o `Debug` mostra so' o que nao identifica.
impl std::fmt::Debug for NotaLida {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("NotaLida")
            .field("uf", &self.uf)
            .field("mes", &self.mes)
            .field("consumidor", &self.consumidor)
            .field("contingencia", &self.contingencia)
            .field("data", &self.data)
            .field("valor", &self.valor)
            .finish_non_exhaustive()
    }
}

/// O que o QR diz: exatamente um dos dois vem preenchido (struct, nao enum com dado: o aplicativo nao gera
/// classes seladas).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QrLido {
    /// Um Pix a pagar.
    pub pix: Option<PixLido>,
    /// Uma nota fiscal.
    pub nota: Option<NotaLida>,
}

/// Le o texto de um QR Code.
///
/// # Errors
/// `qr.<motivo>` com o motivo da recusa (o texto do QR nunca vai no erro): `qr.grande`, `qr.desconhecido`,
/// `qr.pix_conferencia`, `qr.pix_formato`, `qr.pix_sem_arranjo`, `qr.pix_valor`, `qr.nota_endereco`,
/// `qr.nota_formato`, `qr.nota_chave`, `qr.nota_estado`, `qr.nota_teste`, `qr.nota_valor`.
pub fn ler_qr(texto: String) -> Result<QrLido, Falha> {
    let lido = fin_importa::ler_qr(&texto).map_err(|e| Falha::da_ponte(codigo_da_recusa(e)))?;
    Ok(match lido {
        Qr::Pix(p) => QrLido {
            pix: Some(PixLido {
                recebedor: p.recebedor,
                cidade: p.cidade,
                valor: p.valor.map(|v| v.centavos()),
                dinamico: p.dinamico,
            }),
            nota: None,
        },
        Qr::Nota(n) => QrLido {
            pix: None,
            nota: Some(NotaLida {
                chave: n.chave,
                uf: n.uf.to_string(),
                mes: n.mes.to_string(),
                emitente: n.emitente,
                consumidor: n.modelo == Modelo::Consumidor,
                contingencia: n.contingencia,
                data: n.data.map(|d| d.to_string()),
                valor: n.valor.map(|v| v.centavos()),
            }),
        },
    })
}

/// O codigo estavel de cada motivo de recusa (o texto de tela fica no aplicativo).
const fn codigo_da_recusa(e: QrRecusado) -> &'static str {
    match e {
        QrRecusado::Grande => "qr.grande",
        QrRecusado::Desconhecido => "qr.desconhecido",
        QrRecusado::PixConferencia => "qr.pix_conferencia",
        QrRecusado::PixFormato => "qr.pix_formato",
        QrRecusado::PixSemArranjo => "qr.pix_sem_arranjo",
        QrRecusado::PixValor => "qr.pix_valor",
        QrRecusado::NotaEndereco => "qr.nota_endereco",
        QrRecusado::NotaFormato => "qr.nota_formato",
        QrRecusado::NotaChave => "qr.nota_chave",
        QrRecusado::NotaEstado => "qr.nota_estado",
        QrRecusado::NotaTeste => "qr.nota_teste",
        QrRecusado::NotaValor => "qr.nota_valor",
    }
}

/// O que o aparelho ja' sabe de uma nota lida.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct NotaConhecida {
    /// O lancamento ja' feito com esta mesma nota.
    pub lancamento: Option<String>,
    /// O dia dele, `AAAA-MM-DD`.
    pub lancada_em: Option<String>,
    /// A descricao do ultimo lancamento de uma nota desta loja.
    pub descricao_da_loja: Option<String>,
    /// A categoria dele.
    pub categoria_da_loja: Option<String>,
}

/// O que se sabe da nota (pela chave) e da loja (pelo CNPJ do emitente) no espaco.
///
/// # Errors
/// `sessao.fechada` sem sessao aberta; `texto.invalido` se a chave ou o CNPJ estiverem fora da forma.
pub fn nota_conhecida(espaco: String, chave: String, cnpj: String) -> Result<NotaConhecida, Falha> {
    com_banco(|banco| {
        let n = banco.nota_conhecida(id_de(&espaco)?, &chave, &cnpj)?;
        let (lancamento, lancada_em) = match n.lancamento {
            Some(l) => (Some(l.id.to_string()), Some(l.data.to_string())),
            None => (None, None),
        };
        let (descricao_da_loja, categoria_da_loja) = match n.loja {
            Some(l) => (Some(l.descricao), l.categoria.map(|c| c.to_string())),
            None => (None, None),
        };
        Ok(NotaConhecida {
            lancamento,
            lancada_em,
            descricao_da_loja,
            categoria_da_loja,
        })
    })
}

/// Lembra que a nota foi lancada no lancamento dado (a loja aprende a descricao e a categoria dele).
///
/// # Errors
/// `sessao.fechada` sem sessao aberta; `texto.invalido` se a chave ou o CNPJ estiverem fora da forma;
/// `registro.referencia` se o lancamento nao existir, estiver excluido ou for de outro espaco.
pub fn lembrar_nota(
    espaco: String,
    chave: String,
    cnpj: String,
    lancamento: String,
) -> Result<(), Falha> {
    com_banco(|banco| banco.lembrar_nota(id_de(&espaco)?, &chave, &cnpj, id_de(&lancamento)?))
}
