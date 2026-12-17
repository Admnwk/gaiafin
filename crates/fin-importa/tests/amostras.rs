// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Os leitores contra as amostras de `tests/amostras`: extratos ficticios com os defeitos que banco de verdade
//! manda. Cada `x.ofx`/`x.csv` tem ao lado o `x.json` com o que tem de sair, escrito a mao. A regra conferida em
//! todas: nenhuma linha some calada (lida ou nas nao lidas, com o texto cru).

use fin_importa::{adivinhar_molde, e_ofx, ler_csv, ler_ofx, Leitura, Molde};
use serde_json::Value;
use std::path::PathBuf;

fn pasta() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("amostras")
}

fn amostra(nome: &str) -> (Vec<u8>, Value) {
    let bytes = std::fs::read(pasta().join(nome)).expect("amostra");
    let json = nome.rsplit_once('.').expect("extensao").0;
    let texto = std::fs::read_to_string(pasta().join(format!("{json}.json"))).expect("esperado");
    (bytes, serde_json::from_str(&texto).expect("json"))
}

/// A leitura sem o texto cru das nao lidas (conferido a parte: nunca vazio).
fn sem_texto(leitura: &Leitura) -> Value {
    for nao_lida in &leitura.nao_lidas {
        assert!(
            !nao_lida.texto.is_empty(),
            "nao lida {} sem o texto cru",
            nao_lida.onde
        );
    }
    let mut valor = serde_json::to_value(leitura).expect("serializa");
    for nao_lida in valor["nao_lidas"].as_array_mut().expect("lista") {
        nao_lida.as_object_mut().expect("objeto").remove("texto");
    }
    valor
}

/// Quantas transacoes (`<STMTTRN>`) o arquivo tem: cada uma tem de estar nas lidas ou nas nao lidas.
fn transacoes_no_arquivo(bytes: &[u8]) -> usize {
    String::from_utf8_lossy(bytes)
        .to_ascii_uppercase()
        .matches("<STMTTRN>")
        .count()
}

fn conferir_ofx(nome: &str) -> Leitura {
    let (bytes, esperado) = amostra(nome);
    assert!(e_ofx(&bytes), "{nome} e' OFX");
    let leitura = ler_ofx(&bytes).expect("le");
    assert_eq!(sem_texto(&leitura), esperado, "{nome}");
    let lidas: usize = leitura.contas.iter().map(|c| c.linhas.len()).sum();
    assert_eq!(
        lidas + leitura.nao_lidas.len(),
        transacoes_no_arquivo(&bytes),
        "{nome}: alguma sumiu"
    );
    leitura
}

#[test]
fn ofx1_sgml_cp1252_sem_fechamento() {
    conferir_ofx("ofx1_sem_fechamento.ofx");
}

#[test]
fn ofx2_xml_com_defeitos() {
    let leitura = conferir_ofx("ofx2_xml.ofx");
    let textos: Vec<&str> = leitura.nao_lidas.iter().map(|n| n.texto.as_str()).collect();
    assert!(textos[0].contains("<FITID>B3</FITID>"), "{}", textos[0]);
    assert!(textos[2].contains("20261332"), "{}", textos[2]);
}

#[test]
fn ofx_duas_contas_nao_se_misturam() {
    conferir_ofx("ofx_duas_contas.ofx");
}

fn conferir_csv(nome: &str) {
    let (bytes, esperado) = amostra(nome);
    assert!(!e_ofx(&bytes), "{nome} nao e' OFX");
    let molde: Molde = serde_json::from_value(esperado["molde"].clone()).expect("molde");
    let sugestao = adivinhar_molde(&bytes).expect("palpite");
    assert_eq!(sugestao.molde, molde, "{nome}: palpite do molde");
    assert_eq!(
        serde_json::to_value(&sugestao.campos).expect("campos"),
        esperado["campos"],
        "{nome}"
    );
    let leitura = ler_csv(&bytes, &molde).expect("le");
    assert_eq!(sem_texto(&leitura), esperado["leitura"], "{nome}");
}

#[test]
fn csv_virgula_com_bom_cabecalho_deslocado_e_saldos() {
    conferir_csv("csv_virgula.csv");
}

#[test]
fn csv_cp1252_debito_e_credito() {
    conferir_csv("csv_debito_credito.csv");
}

#[test]
fn amostras_tem_os_bytes_de_banco() {
    let (ofx1, _) = amostra("ofx1_sem_fechamento.ofx");
    assert!(ofx1.windows(2).any(|w| w == b"\r\n"), "CRLF preservado");
    assert!(std::str::from_utf8(&ofx1).is_err(), "cp1252 preservado");
    let (csv, _) = amostra("csv_virgula.csv");
    assert!(csv.starts_with(b"\xEF\xBB\xBF"), "BOM preservado");
    let (csv2, _) = amostra("csv_debito_credito.csv");
    assert!(std::str::from_utf8(&csv2).is_err(), "cp1252 preservado");
}
