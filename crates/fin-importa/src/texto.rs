// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Bytes do arquivo -> texto, e o texto do banco -> descricao.

use fin_tipos::texto::DESCRICAO_MAXIMA;

/// A faixa 0x80..0x9F do Windows-1252 (o resto do byte alto e' igual ao Latin-1). `None` = byte sem letra
/// nessa tabela, que fica como o caractere de controle do Latin-1 (e a descricao o tira).
const CP1252_ALTO: [Option<char>; 32] = [
    Some('\u{20AC}'),
    None,
    Some('\u{201A}'),
    Some('\u{0192}'),
    Some('\u{201E}'),
    Some('\u{2026}'),
    Some('\u{2020}'),
    Some('\u{2021}'),
    Some('\u{02C6}'),
    Some('\u{2030}'),
    Some('\u{0160}'),
    Some('\u{2039}'),
    Some('\u{0152}'),
    None,
    Some('\u{017D}'),
    None,
    None,
    Some('\u{2018}'),
    Some('\u{2019}'),
    Some('\u{201C}'),
    Some('\u{201D}'),
    Some('\u{2022}'),
    Some('\u{2013}'),
    Some('\u{2014}'),
    Some('\u{02DC}'),
    Some('\u{2122}'),
    Some('\u{0161}'),
    Some('\u{203A}'),
    Some('\u{0153}'),
    None,
    Some('\u{017E}'),
    Some('\u{0178}'),
];

/// O texto do arquivo: UTF-8 (sem a marca BOM do comeco) quando os bytes formam UTF-8 valido; senao,
/// Windows-1252, que e' o que banco brasileiro manda fora do UTF-8 (e cobre o Latin-1 nas letras acentuadas).
///
/// Errar aqui nao quebra a leitura, estraga o acento da descricao: e' a descricao que quem usa le para
/// reconhecer o lancamento.
#[must_use]
pub fn decodificar(bytes: &[u8]) -> String {
    let sem_bom = bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(bytes);
    match std::str::from_utf8(sem_bom) {
        Ok(texto) => texto.to_string(),
        Err(_) => sem_bom.iter().map(|&b| de_cp1252(b)).collect(),
    }
}

fn de_cp1252(b: u8) -> char {
    if (0x80..0xA0).contains(&b) {
        if let Some(letra) = CP1252_ALTO[usize::from(b - 0x80)] {
            return letra;
        }
    }
    char::from(b)
}

/// A descricao pronta: caracteres de controle viram espaco, espacos seguidos viram um so', sem espaco nas
/// pontas, cortada em [`DESCRICAO_MAXIMA`] caracteres. Devolve tambem se houve corte.
pub(crate) fn descricao(texto: &str) -> (String, bool) {
    let mut limpa = String::with_capacity(texto.len());
    for palavra in texto
        .split(|c: char| c.is_whitespace() || c.is_control())
        .filter(|p| !p.is_empty())
    {
        if !limpa.is_empty() {
            limpa.push(' ');
        }
        limpa.push_str(palavra);
    }
    if limpa.chars().count() > DESCRICAO_MAXIMA {
        let cortada: String = limpa.chars().take(DESCRICAO_MAXIMA).collect();
        (cortada.trim_end().to_string(), true)
    } else {
        (limpa, false)
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn utf8_sem_bom_e_cp1252() {
        assert_eq!(decodificar("Pão".as_bytes()), "Pão");
        assert_eq!(decodificar(b"\xEF\xBB\xBFabc"), "abc");
        assert_eq!(
            decodificar(b"P\xE3o \x96 \x80 \x9F"),
            "Pão \u{2013} \u{20AC} \u{0178}"
        );
        assert_eq!(decodificar(b"a\x81b\x7Fc\xA0"), "a\u{81}b\u{7F}c\u{A0}");
    }

    #[test]
    fn descricao_junta_espacos_e_corta() {
        assert_eq!(
            descricao("  A \t B\r\n\u{85}C  "),
            ("A B C".to_string(), false)
        );
        assert_eq!(descricao(""), (String::new(), false));
        let exata = "x".repeat(DESCRICAO_MAXIMA);
        assert_eq!(descricao(&exata), (exata.clone(), false));
        let longa = format!("{} y", "x".repeat(DESCRICAO_MAXIMA - 1));
        assert_eq!(descricao(&longa), ("x".repeat(DESCRICAO_MAXIMA - 1), true));
    }
}
