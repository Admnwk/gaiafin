// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! O caminho que o banco escolhe para as consultas que rodam a cada gravacao ou a cada letra digitada. O tempo muda de
//! aparelho para aparelho; o caminho nao: a consulta que passa a ler a conta inteira aparece aqui antes de aparecer no
//! celular de quem tem anos de lancamentos.

use crate::banco::{Banco, Chave};
use crate::cartao::SOMAS_DAS_FATURAS;
use crate::consultas::{mais_usadas, CONTA_DO_ULTIMO, ENTROU, LANCADO, SAIU};
use crate::importacao::OUTRO_VALOR;
use crate::rascunho::{ultimo_uso, ULTIMO_COM_A_DESCRICAO};
use crate::tabelas::IDENTIDADE_EM_USO;

/// O caminho da consulta, um passo por linha.
fn caminho(sql: &str) -> Vec<String> {
    let pasta = tempfile::tempdir().expect("pasta temporaria");
    let banco =
        Banco::abrir(&pasta.path().join("banco.db"), &Chave::de_bytes([7u8; 32])).expect("criar");
    let mut consulta = banco
        .con
        .prepare(&format!("EXPLAIN QUERY PLAN {sql}"))
        .expect("preparar");
    let mut linhas = consulta.raw_query();
    let mut passos = Vec::new();
    while let Some(linha) = linhas.next().expect("ler") {
        passos.push(linha.get::<_, String>(3).expect("passo"));
    }
    passos
}

/// Os passos que leem tabela ou indice.
fn leituras(sql: &str) -> Vec<String> {
    caminho(sql)
        .into_iter()
        .filter(|passo| passo.starts_with("SCAN") || passo.starts_with("SEARCH"))
        .collect()
}

#[test]
fn a_identidade_do_extrato_se_procura_pelo_indice_dela() {
    let lidas = leituras(IDENTIDADE_EM_USO);
    let indices = [
        "INDEX lancamento_fitid (conta_id=? AND fitid=?)",
        "INDEX lancamento_chave (conta_id=? AND chave=?)",
        "INDEX transferencia_fitid_origem (origem_id=? AND fitid_origem=?)",
        "INDEX transferencia_chave_origem (origem_id=? AND chave_origem=?)",
        "INDEX transferencia_fitid_destino (destino_id=? AND fitid_destino=?)",
        "INDEX transferencia_chave_destino (destino_id=? AND chave_destino=?)",
    ];
    assert_eq!(lidas.len(), indices.len(), "{lidas:#?}");
    for (lida, indice) in lidas.iter().zip(indices) {
        assert!(lida.contains(indice), "{lida} sem {indice}");
    }
}

#[test]
fn o_numero_reaproveitado_pelo_banco_nao_varre_a_caixa() {
    let lidas = leituras(OUTRO_VALOR);
    assert!(
        lidas.iter().all(|lida| lida.starts_with("SEARCH")),
        "{lidas:#?}"
    );
    for indice in ["caixa_fitid", "caixa_lancamento", "caixa_transferencia"] {
        assert!(
            lidas.iter().any(|lida| lida.contains(indice)),
            "{indice}: {lidas:#?}"
        );
    }
}

#[test]
fn as_somas_da_conta_saem_so_do_indice() {
    for (sql, indice) in [
        (LANCADO, "COVERING INDEX lancamento_saldo"),
        (ENTROU, "COVERING INDEX transferencia_destino"),
        (SAIU, "COVERING INDEX transferencia_origem"),
        (SOMAS_DAS_FATURAS, "COVERING INDEX lancamento_saldo"),
    ] {
        let lidas = leituras(sql);
        assert_eq!(lidas.len(), 1, "{lidas:#?}");
        assert!(
            lidas[0].starts_with("SEARCH") && lidas[0].contains(indice),
            "{lidas:#?} sem {indice}"
        );
    }
}

#[test]
fn a_linha_digitada_e_os_habitos_nao_leem_o_banco_inteiro() {
    for (sql, indice) in [
        (
            ULTIMO_COM_A_DESCRICAO.to_string(),
            "lancamento_busca (espaco_id=? AND busca=?)",
        ),
        (
            ultimo_uso("categoria_id"),
            "lancamento_categoria (categoria_id=?)",
        ),
        (
            ultimo_uso("conta_id"),
            "COVERING INDEX lancamento_saldo (conta_id=?)",
        ),
        (
            CONTA_DO_ULTIMO.to_string(),
            "lancamento_criacao (espaco_id=?)",
        ),
        (
            mais_usadas("valor < 0"),
            "COVERING INDEX lancamento_criacao (espaco_id=?)",
        ),
        (
            mais_usadas("valor > 0"),
            "COVERING INDEX lancamento_criacao (espaco_id=?)",
        ),
    ] {
        let lidas = leituras(&sql);
        assert!(
            lidas.iter().any(|lida| lida.contains(indice)),
            "{sql}: {lidas:#?} sem {indice}"
        );
    }
    // a do ultimo lancamento para na primeira que serve: sem ordenar antes
    for sql in [
        ULTIMO_COM_A_DESCRICAO.to_string(),
        CONTA_DO_ULTIMO.to_string(),
        ultimo_uso("categoria_id"),
    ] {
        let passos = caminho(&sql);
        assert!(
            !passos.iter().any(|passo| passo.contains("TEMP B-TREE")),
            "{sql}: {passos:#?}"
        );
    }
}
