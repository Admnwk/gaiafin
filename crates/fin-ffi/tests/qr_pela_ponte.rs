// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! O QR pela ponte: achar na imagem e ler, sem sessao aberta. Codigos FICTICIOS montados aqui.

use fin_ffi::api::qr::{ler_qr, qr_na_imagem, NotaLida, PixLido, QrLido, QrsDaImagem};
use qrcode::{Color, QrCode};

fn crc16(bytes: &[u8]) -> u16 {
    let mut crc: u16 = 0xFFFF;
    for &b in bytes {
        crc ^= u16::from(b) << 8;
        for _ in 0..8 {
            crc = if crc & 0x8000 == 0 {
                crc << 1
            } else {
                (crc << 1) ^ 0x1021
            };
        }
    }
    crc
}

fn campo(id: &str, valor: &str) -> String {
    format!("{id}{:02}{valor}", valor.chars().count())
}

/// Pix estatico ficticio, com o valor dado (ou sem `54`).
fn pix(valor: Option<&str>) -> String {
    let conta =
        campo("00", "br.gov.bcb.pix") + &campo("01", "00000000-0000-4000-8000-000000000001");
    let mut s = campo("00", "01") + &campo("01", "11") + &campo("26", &conta);
    s += &campo("52", "0000");
    s += &campo("53", "986");
    if let Some(v) = valor {
        s += &campo("54", v);
    }
    s += &campo("58", "BR");
    s += &campo("59", "PADARIA EXEMPLO");
    s += &campo("60", "CIDADE");
    s += &campo("62", &campo("05", "***"));
    s.push_str("6304");
    let crc = crc16(s.as_bytes());
    format!("{s}{crc:04X}")
}

fn digito(base: &str) -> u32 {
    let soma: u32 = base
        .bytes()
        .rev()
        .zip((0u32..).map(|i| 2 + i % 8))
        .map(|(c, p)| (u32::from(c) - 48) * p)
        .sum();
    let r = soma % 11;
    if r < 2 {
        0
    } else {
        11 - r
    }
}

/// Chave ficticia de SP, dezembro de 2026, nota ao consumidor, com o tipo de emissao dado.
fn chave(emissao: char) -> String {
    let base = format!("35261211222333000181650010000001 23{emissao}00000042").replace(' ', "");
    assert_eq!(base.len(), 43);
    format!("{base}{}", digito(&base))
}

const SP: &str = "https://www.nfce.fazenda.sp.gov.br/qrcode?p=";

fn imagem(texto: &str) -> (Vec<u8>, u32, u32) {
    let qr = QrCode::new(texto.as_bytes()).unwrap();
    let w = qr.width();
    let cores = qr.to_colors();
    let (escala, borda) = (4, 4);
    let lado = (w + 2 * borda) * escala;
    let mut px = vec![255u8; lado * lado];
    for y in 0..lado {
        for x in 0..lado {
            let (mx, my) = (
                (x / escala) as isize - borda as isize,
                (y / escala) as isize - borda as isize,
            );
            let dentro = mx >= 0 && my >= 0 && (mx as usize) < w && (my as usize) < w;
            if dentro && cores[my as usize * w + mx as usize] == Color::Dark {
                px[y * lado + x] = 0;
            }
        }
    }
    (px, lado as u32, lado as u32)
}

#[test]
fn imagem_com_pix_e_lida_de_ponta_a_ponta() {
    let texto = pix(Some("42.90"));
    let (px, lado, passo) = imagem(&texto);
    let achado = qr_na_imagem(px, lado, lado, passo).unwrap();
    assert_eq!(
        achado,
        QrsDaImagem {
            textos: vec![texto.clone()],
            ilegiveis: 0
        }
    );
    let lido = ler_qr(achado.textos[0].clone()).unwrap();
    assert_eq!(
        lido,
        QrLido {
            pix: Some(PixLido {
                recebedor: "PADARIA EXEMPLO".into(),
                cidade: "CIDADE".into(),
                valor: Some(4290),
                dinamico: false,
            }),
            nota: None,
        }
    );
    // nome e cidade sao de terceiro: fora do Debug
    let d = format!("{lido:?}");
    assert!(!d.contains("PADARIA") && !d.contains("CIDADE"), "{d}");
    // o que nao identifica aparece (mutacao 21/12: o Debug vazio passava)
    assert!(
        d.contains("PixLido") && d.contains("valor") && d.contains("dinamico"),
        "{d}"
    );
}

#[test]
fn pix_sem_valor() {
    let lido = ler_qr(pix(None)).unwrap();
    assert!(lido.nota.is_none());
    assert_eq!(lido.pix.unwrap().valor, None);
}

#[test]
fn nota_online_e_em_contingencia() {
    let k = chave('1');
    let lido = ler_qr(format!("{SP}{k}|3|1")).unwrap();
    assert_eq!(
        lido,
        QrLido {
            pix: None,
            nota: Some(NotaLida {
                chave: k.clone(),
                uf: "SP".into(),
                mes: "2026-12".into(),
                emitente: "11222333000181".into(),
                consumidor: true,
                contingencia: false,
                data: None,
                valor: None,
            }),
        }
    );
    let d = format!("{lido:?}");
    assert!(!d.contains(&k) && !d.contains("11222333000181"), "{d}");
    assert!(
        d.contains("NotaLida") && d.contains("\"SP\"") && d.contains("contingencia"),
        "{d}"
    );

    let k = chave('9');
    let n = ler_qr(format!("{SP}{k}|3|1|05|47.30|2|52998224725|QQ=="))
        .unwrap()
        .nota
        .unwrap();
    assert!(n.contingencia);
    assert_eq!(n.data.as_deref(), Some("2026-12-05"));
    assert_eq!(n.valor, Some(4730));
}

#[test]
fn recusas_viram_codigo() {
    let codigo = |t: String| ler_qr(t).unwrap_err().codigo;
    assert_eq!(codigo("ola".into()), "qr.desconhecido");
    assert_eq!(codigo("x".repeat(9000)), "qr.grande");
    let mut ruim = pix(Some("1.00"));
    ruim.replace_range(ruim.len() - 4.., "0000");
    assert_eq!(codigo(ruim), "qr.pix_conferencia");
    let k = chave('1');
    assert_eq!(
        codigo(format!("https://golpe.exemplo.com.br/qrcode?p={k}|3|1")),
        "qr.nota_endereco"
    );
    assert_eq!(codigo(format!("{SP}{k}|3|2")), "qr.nota_estado");
    assert_eq!(
        codigo(format!(
            "https://www.homologacao.nfce.fazenda.sp.gov.br/qrcode?p={k}|3|2"
        )),
        "qr.nota_teste"
    );
}

#[test]
fn imagem_errada_vira_codigo() {
    assert_eq!(
        qr_na_imagem(vec![0; 10], 4, 4, 4).unwrap_err().codigo,
        "qr.imagem_tamanho"
    );
    assert_eq!(
        qr_na_imagem(vec![], 0, 4, 4).unwrap_err().codigo,
        "qr.imagem_tamanho"
    );
    assert_eq!(
        qr_na_imagem(vec![], 10_000, 10_000, 10_000)
            .unwrap_err()
            .codigo,
        "qr.imagem_grande"
    );
    let vazia = qr_na_imagem(vec![255; 100], 10, 10, 10).unwrap();
    assert_eq!(
        vazia,
        QrsDaImagem {
            textos: vec![],
            ilegiveis: 0
        }
    );
}
