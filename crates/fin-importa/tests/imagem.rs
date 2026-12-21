// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! QR Code numa imagem de luminancia: o QR de teste e' montado aqui, com texto ficticio.

use fin_importa::{qr_na_imagem, ImagemRecusada, QrNaImagem, IMAGEM_MAXIMA};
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

fn lido() -> QrNaImagem {
    QrNaImagem {
        textos: vec![TEXTO.to_string()],
        ilegiveis: 0,
    }
}

#[test]
fn le_o_qr_e_respeita_o_passo() {
    let (px, lado, passo) = imagem(TEXTO, 6, 4, 0, false);
    assert_eq!(qr_na_imagem(&px, lado, lado, passo).unwrap(), lido());
    let (px, lado, passo) = imagem(TEXTO, 6, 4, 13, false);
    assert_eq!(qr_na_imagem(&px, lado, lado, passo).unwrap(), lido());
}

#[test]
fn imagem_pequena() {
    // 1 pixel por modulo: ~37 px de lado.
    let (px, lado, passo) = imagem(TEXTO, 1, 4, 0, false);
    assert!(lado < 60);
    assert_eq!(qr_na_imagem(&px, lado, lado, passo).unwrap(), lido());
}

#[test]
fn qr_claro_em_fundo_escuro() {
    let (px, lado, passo) = imagem(TEXTO, 6, 4, 0, true);
    assert_eq!(qr_na_imagem(&px, lado, lado, passo).unwrap(), lido());
}

#[test]
fn sem_qr_e_vazio() {
    let px = vec![200u8; 400 * 300];
    assert_eq!(
        qr_na_imagem(&px, 400, 300, 400).unwrap(),
        QrNaImagem::default()
    );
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
    // no limite exato passa do tamanho (e cai na conferencia dos bytes, que aqui faltam); um a mais e' grande
    // (mutacao E6a 21/12)
    assert_eq!(
        qr_na_imagem(&px, IMAGEM_MAXIMA, 1, IMAGEM_MAXIMA),
        Err(ImagemRecusada::Tamanho)
    );
    assert_eq!(
        qr_na_imagem(&px, IMAGEM_MAXIMA + 1, 1, IMAGEM_MAXIMA + 1),
        Err(ImagemRecusada::Grande)
    );
}

#[test]
fn qr_achado_mas_ilegivel_e_contado() {
    let (mut px, lado, passo) = imagem(TEXTO, 6, 4, 0, false);
    // Apaga o miolo (os padroes de posicao, nos cantos, ficam): o QR e' achado e nao e' lido.
    let (a, b) = (lado * 35 / 100, lado * 65 / 100);
    for y in a..b {
        for x in a..b {
            px[y * passo + x] = 255;
        }
    }
    let lida = qr_na_imagem(&px, lado, lado, passo).unwrap();
    assert!(lida.textos.is_empty());
    assert_eq!(lida.ilegiveis, 1);
}

#[test]
fn ruido_nao_vira_qr_ilegivel() {
    // Ruido determinista (gerador congruente linear) e listras: nada de QR, nada de ilegivel.
    let (w, h) = (320usize, 240usize);
    let mut x: u32 = 12345;
    let ruido: Vec<u8> = (0..w * h)
        .map(|_| {
            x = x.wrapping_mul(1_103_515_245).wrapping_add(12_345);
            (x >> 16) as u8
        })
        .collect();
    assert_eq!(
        qr_na_imagem(&ruido, w, h, w).unwrap(),
        QrNaImagem::default()
    );
    let listras: Vec<u8> = (0..w * h)
        .map(|i| if (i % w) / 7 % 2 == 0 { 0 } else { 255 })
        .collect();
    assert_eq!(
        qr_na_imagem(&listras, w, h, w).unwrap(),
        QrNaImagem::default()
    );
}
