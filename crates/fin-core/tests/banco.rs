// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! O banco cifrado: o que abre, o que e' recusado e o que fica no disco.

use fin_core::banco::{em_claro, Banco, Chave, ESQUEMA};
use fin_core::diagnostico::autoteste;
use fin_core::Erro;

fn pasta() -> tempfile::TempDir {
    tempfile::tempdir().expect("pasta temporaria")
}

#[test]
fn grava_fecha_e_le_com_a_mesma_chave() {
    let pasta = pasta();
    let caminho = pasta.path().join("banco.db");
    let chave = Chave::de_bytes([7u8; 32]);
    {
        let banco = Banco::abrir(&caminho, &chave).expect("criar");
        assert_eq!(banco.esquema().expect("esquema"), ESQUEMA);
        assert_eq!(banco.ler_meta("saudacao").expect("ler"), None);
        banco.gravar_meta("saudacao", "bom dia").expect("gravar");
        banco.gravar_meta("saudacao", "boa noite").expect("trocar");
    }
    let banco = Banco::abrir(&caminho, &chave).expect("reabrir");
    assert_eq!(
        banco.ler_meta("saudacao").expect("ler"),
        Some("boa noite".to_string())
    );
    assert!(!banco.versao_da_cifra().expect("cifra").trim().is_empty());
}

#[test]
fn o_arquivo_no_disco_nao_e_legivel() {
    let pasta = pasta();
    let caminho = pasta.path().join("banco.db");
    {
        let banco = Banco::abrir(&caminho, &Chave::de_bytes([1u8; 32])).expect("criar");
        banco
            .gravar_meta("segredo", "texto-que-nao-pode-aparecer-no-disco")
            .expect("gravar");
    }
    assert!(!em_claro(&caminho).expect("ler o inicio"));
    let bytes = std::fs::read(&caminho).expect("ler o arquivo");
    assert!(bytes.len() >= 4096, "o arquivo foi gravado");
    let trecho = b"texto-que-nao-pode-aparecer-no-disco";
    assert!(
        !bytes.windows(trecho.len()).any(|j| j == trecho),
        "o valor gravado aparece em claro no arquivo"
    );
    assert!(
        !bytes.windows(4).any(|j| j == b"meta"),
        "o nome da tabela aparece em claro no arquivo"
    );
}

#[test]
fn outra_chave_nao_abre() {
    let pasta = pasta();
    let caminho = pasta.path().join("banco.db");
    drop(Banco::abrir(&caminho, &Chave::de_bytes([1u8; 32])).expect("criar"));
    let erro = Banco::abrir(&caminho, &Chave::de_bytes([2u8; 32])).expect_err("tem de recusar");
    assert_eq!(erro, Erro::ChaveErrada);
    assert_eq!(erro.codigo(), "banco.chave_errada");
}

#[test]
fn banco_em_claro_e_recusado_e_fica_intacto() {
    let pasta = pasta();
    let caminho = pasta.path().join("claro.db");
    // um banco sem chave, como qualquer programa gravaria
    {
        let con = rusqlite::Connection::open(&caminho).expect("abrir em claro");
        con.execute_batch("CREATE TABLE t (x TEXT); INSERT INTO t VALUES ('visivel');")
            .expect("gravar em claro");
    }
    assert!(em_claro(&caminho).expect("ler o inicio"));
    let antes = std::fs::read(&caminho).expect("ler");
    let erro = Banco::abrir(&caminho, &Chave::de_bytes([1u8; 32])).expect_err("tem de recusar");
    assert_eq!(erro, Erro::NaoCifrado);
    assert_eq!(std::fs::read(&caminho).expect("ler"), antes);
}

#[test]
fn banco_de_programa_mais_novo_e_recusado() {
    let pasta = pasta();
    let caminho = pasta.path().join("banco.db");
    let chave = Chave::de_bytes([9u8; 32]);
    drop(Banco::abrir(&caminho, &chave).expect("criar"));
    {
        // a mesma chave, pela biblioteca do banco, para simular um programa mais novo
        let con = rusqlite::Connection::open(&caminho).expect("abrir");
        let hex: String = [9u8; 32].iter().map(|b| format!("{b:02x}")).collect();
        con.pragma_update(None, "key", format!("x'{hex}'"))
            .expect("chave");
        con.pragma_update(None, "user_version", ESQUEMA + 1)
            .expect("versao");
    }
    assert_eq!(
        Banco::abrir(&caminho, &chave).expect_err("tem de recusar"),
        Erro::VersaoMaisNova
    );
}

#[test]
fn chave_sorteada_nunca_repete_e_nao_aparece_no_debug() {
    let a = Chave::sortear().expect("sortear");
    let b = Chave::sortear().expect("sortear");
    let pasta = pasta();
    let caminho = pasta.path().join("banco.db");
    drop(Banco::abrir(&caminho, &a).expect("criar"));
    assert_eq!(
        Banco::abrir(&caminho, &b).expect_err("tem de recusar"),
        Erro::ChaveErrada
    );
    assert_eq!(format!("{a:?}"), "Chave(..)");
}

#[test]
fn o_erro_do_banco_nao_leva_o_caminho() {
    let pasta = pasta();
    // uma pasta no lugar do arquivo: o banco nao consegue abrir
    let erro = Banco::abrir(pasta.path(), &Chave::de_bytes([1u8; 32])).expect_err("tem de falhar");
    let texto = format!("{erro} {erro:?}");
    let nome_da_pasta = pasta
        .path()
        .file_name()
        .and_then(|n| n.to_str())
        .expect("nome da pasta");
    assert!(
        !texto.contains(nome_da_pasta),
        "o erro traz o caminho: {texto}"
    );
}

#[test]
fn autoteste_passa_e_nao_deixa_arquivo() {
    let pasta = pasta();
    let r = autoteste(pasta.path()).expect("autoteste");
    assert!(r.passou(), "{r:?}");
    assert_eq!(r.esquema, ESQUEMA);
    assert_eq!(r.linha, "gravado e lido pelo núcleo");
    assert!(r.arquivo_ilegivel && r.outra_chave_recusada);
    assert_eq!(
        std::fs::read_dir(pasta.path()).expect("listar").count(),
        0,
        "o banco descartavel ficou na pasta"
    );
}
