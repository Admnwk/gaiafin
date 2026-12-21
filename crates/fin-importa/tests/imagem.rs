// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! QR Code numa imagem de luminancia: o QR de teste e' montado aqui, com texto ficticio.

use fin_importa::{qr_na_imagem, ImagemRecusada, IMAGEM_MAXIMA};
use qrcode::{Color, QrCode};

/// A imagem do QR: `escala` pixels por modulo, `borda` modulos de margem clara, `passo` bytes por linha.
fn imagem(
    texto: &str,
    escala: usize,
    borda: usize,
    passo_extra: usize,
    invertida: bool,
) -> (Vec<u8>, usize, usize) {
    let qr = QrCode::new(texto.as_bytes()).unwrap();
    let w = qr.width();
    let cores = qr.to_colors();
    let lado = (w + 2 * borda) * escala;
    let passo = lado + passo_extra;
    let (escuro, claro) = if invertida {
        (255u8, 0u8)
    } else {
        (0u8, 255u8)
    };
    let mut px = vec![77u8; passo * lado];
    for y in 0..lado {
        for x in 0..lado {
            let (mx, my) = (
                (x / escala) as isize - borda as isize,
                (y / escala) as isize - borda as isize,
            );
            let dentro = mx >= 0 && my >= 0 && (mx as usize) < w && (my as usize) < w;
            let e = dentro && cores[my as usize * w + mx as usize] == Color::Dark;
            px[y * passo + x] = if e { escuro } else { claro };
        }
    }
    (px, lado, passo)
}

const TEXTO: &str = "000201010211exemplo-ficticio";

#[test]
fn le_o_qr_e_respeita_o_passo() {
    let (px, lado, passo) = imagem(TEXTO, 6, 4, 0, false);
    assert_eq!(
        qr_na_imagem(&px, lado, lado, passo).unwrap(),
        vec![TEXTO.to_string()]
    );
    let (px, lado, passo) = imagem(TEXTO, 6, 4, 13, false);
    assert_eq!(
        qr_na_imagem(&px, lado, lado, passo).unwrap(),
        vec![TEXTO.to_string()]
    );
}

#[test]
fn imagem_pequena() {
    // 1 pixel por modulo: ~37 px de lado.
    let (px, lado, passo) = imagem(TEXTO, 1, 4, 0, false);
    assert!(lado < 60);
    assert_eq!(
        qr_na_imagem(&px, lado, lado, passo).unwrap(),
        vec![TEXTO.to_string()]
    );
}

#[test]
fn qr_claro_em_fundo_escuro() {
    let (px, lado, passo) = imagem(TEXTO, 6, 4, 0, true);
    assert_eq!(
        qr_na_imagem(&px, lado, lado, passo).unwrap(),
        vec![TEXTO.to_string()]
    );
}

#[test]
fn sem_qr_e_vazio() {
    let px = vec![200u8; 400 * 300];
    assert!(qr_na_imagem(&px, 400, 300, 400).unwrap().is_empty());
}

#[test]
fn medidas_erradas_e_grande() {
    let px = vec![0u8; 100];
    assert_eq!(qr_na_imagem(&px, 10, 11, 10), Err(ImagemRecusada::Tamanho));
    assert_eq!(qr_na_imagem(&px, 10, 10, 9), Err(ImagemRecusada::Tamanho));
    assert_eq!(qr_na_imagem(&px, 0, 10, 10), Err(ImagemRecusada::Tamanho));
    assert_eq!(
        qr_na_imagem(&px, usize::MAX, 2, usize::MAX),
        Err(ImagemRecusada::Grande)
    );
    assert_eq!(
        qr_na_imagem(&px, IMAGEM_MAXIMA, 2, IMAGEM_MAXIMA),
        Err(ImagemRecusada::Grande)
    );
}
