// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Achar e ler os QR Codes de uma imagem (o quadro da camera, o print, a foto da galeria).
//!
//! A imagem chega como luminancia, um byte por pixel (0 = preto, 255 = branco), linha a linha: o plano Y do quadro
//! da camera ja' e' isso, e a foto o aplicativo converte antes. Se nada for achado, tenta-se a imagem invertida (QR
//! claro em fundo escuro). Nao se amplia: o detector le o QR com 1 pixel por modulo (teste `imagem_pequena`).

use thiserror::Error;

/// A maior imagem aceita, em pixels (cerca de 7700 x 5200); acima disso e' recusada antes de ler.
pub const IMAGEM_MAXIMA: usize = 40_000_000;

/// Por que a imagem nao foi lida.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum ImagemRecusada {
    /// Largura, altura e passo nao batem com os bytes recebidos.
    #[error("a imagem chegou com o tamanho errado")]
    Tamanho,
    /// Acima de [`IMAGEM_MAXIMA`] pixels.
    #[error("a imagem e' grande demais")]
    Grande,
}

/// O que a imagem tem.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct QrNaImagem {
    /// Os textos dos QR Codes lidos, cada um uma vez, na ordem em que foram achados.
    pub textos: Vec<String>,
    /// Quantos QR Codes foram achados e nao deram para ler (danificados, cortados, fora de foco): quem usa fica
    /// sabendo que havia um QR, em vez de ouvir "nenhum QR".
    pub ilegiveis: u32,
}

/// Os QR Codes achados na imagem.
///
/// `passo` e' quantos bytes tem cada linha nos dados (o quadro da camera pode ter bytes de sobra no fim da linha):
/// pelo menos a `largura`.
///
/// # Errors
/// [`ImagemRecusada`] se as medidas nao baterem com os dados ou a imagem passar de [`IMAGEM_MAXIMA`].
pub fn qr_na_imagem(
    luminancia: &[u8],
    largura: usize,
    altura: usize,
    passo: usize,
) -> Result<QrNaImagem, ImagemRecusada> {
    if largura == 0 || altura == 0 || passo < largura {
        return Err(ImagemRecusada::Tamanho);
    }
    let pixels = largura.checked_mul(altura).ok_or(ImagemRecusada::Grande)?;
    if pixels > IMAGEM_MAXIMA {
        return Err(ImagemRecusada::Grande);
    }
    let precisa = passo
        .checked_mul(altura - 1)
        .and_then(|n| n.checked_add(largura))
        .ok_or(ImagemRecusada::Tamanho)?;
    if luminancia.len() < precisa {
        return Err(ImagemRecusada::Tamanho);
    }
    let pixel = |x: usize, y: usize| luminancia[y * passo + x];
    let direta = ler(largura, altura, pixel);
    if !direta.textos.is_empty() {
        return Ok(direta);
    }
    // A invertida so' traz texto: a contagem de ilegiveis e' a da imagem como veio (grade achada so' na imagem
    // invertida de uma foto comum nao avisa "QR danificado").
    let invertida = ler(largura, altura, |x, y| 255 - pixel(x, y));
    Ok(QrNaImagem {
        ilegiveis: if invertida.textos.is_empty() {
            direta.ilegiveis
        } else {
            0
        },
        textos: invertida.textos,
    })
}

fn ler<F: FnMut(usize, usize) -> u8>(largura: usize, altura: usize, pixel: F) -> QrNaImagem {
    let mut preparada = rqrr::PreparedImage::prepare_from_greyscale(largura, altura, pixel);
    let mut lida = QrNaImagem::default();
    for grade in preparada.detect_grids() {
        let mut bytes = Vec::new();
        if grade.decode_to(&mut bytes).is_ok() {
            let texto = String::from_utf8_lossy(&bytes).into_owned();
            if !lida.textos.contains(&texto) {
                lida.textos.push(texto);
            }
        } else {
            lida.ilegiveis = lida.ilegiveis.saturating_add(1);
        }
    }
    lida
}
