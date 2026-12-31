// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Duas janelas do programa abertas no mesmo banco: a edicao de uma nao desfaz, calada, a da outra.
//! Um teste so', porque a sessao da ponte e' uma so' no programa.

use fin_core::banco::{Banco, Chave};
use fin_core::tipos::{CamposCategoria, CamposConta, CamposLancamento, Dinheiro, Id};
use fin_ffi::api::{
    chave_para_o_aparelho, criar_espaco, criar_guarda, fechar, movimentos, salvar_categoria,
    salvar_conta, salvar_lancamento, DadosDaCategoria, DadosDaConta, DadosDoLancamento, Falha,
    FiltroDeMovimentos, NaturezaDaCategoria, TipoDeConta, TipoDeEspaco, TipoDeSegredo,
};

fn id(texto: &str) -> Id {
    Id::de_texto(texto).expect("id")
}

fn codigo<T: std::fmt::Debug>(resultado: Result<T, Falha>) -> String {
    resultado.expect_err("tem de falhar").codigo
}

#[test]
fn a_edicao_de_uma_janela_nao_desfaz_a_da_outra() {
    let pasta = tempfile::tempdir().expect("pasta");
    criar_guarda(
        pasta.path().to_string_lossy().to_string(),
        "28041793".to_string(),
        TipoDeSegredo::Pin,
    )
    .expect("criar");
    let casa = criar_espaco("Casa".to_string(), TipoDeEspaco::Pessoal)
        .expect("espaco")
        .id;
    let conta = salvar_conta(
        casa.clone(),
        None,
        DadosDaConta {
            nome: "Corrente".to_string(),
            tipo: TipoDeConta::Corrente,
            saldo_inicial: 0,
            arquivada: false,
            cor: None,
            icone: None,
            dia_fechamento: None,
            dia_vencimento: None,
            limite: None,
            conta_pagamento: None,
        },
    )
    .expect("conta");
    let form = |valor: i64, descricao: &str| DadosDoLancamento {
        conta: conta.id.clone(),
        categoria: None,
        valor,
        data: "2026-12-10".to_string(),
        descricao: descricao.to_string(),
    };
    let lido = salvar_lancamento(casa.clone(), None, form(-5000, "mercado")).expect("lancamento");
    let feira = salvar_categoria(
        casa.clone(),
        None,
        DadosDaCategoria {
            nome: "Feira".to_string(),
            natureza: NaturezaDaCategoria::Despesa,
            pai: None,
            arquivada: false,
            cor: None,
            icone: None,
        },
    )
    .expect("categoria");

    let chave: [u8; 32] = chave_para_o_aparelho()
        .expect("chave")
        .try_into()
        .expect("32 bytes");
    let mut outra = Banco::abrir(&pasta.path().join("gaiafin.db"), &Chave::de_bytes(chave))
        .expect("a outra janela");
    let mut na_outra = |valor: i64| {
        outra
            .alterar(
                id(&lido.id),
                CamposLancamento {
                    valor: Some(Dinheiro::de_centavos(valor)),
                    ..Default::default()
                },
            )
            .expect("alterar na outra");
    };
    na_outra(-8000);

    // a tela aberta antes muda so' a descricao: o valor da outra janela fica
    let salvo = salvar_lancamento(
        casa.clone(),
        Some(lido.clone()),
        form(-5000, "mercado do bairro"),
    )
    .expect("so' a descricao");
    assert_eq!(
        (salvo.valor, salvo.descricao.as_str()),
        (-8000, "mercado do bairro")
    );
    // a mesma mudanca nos dois lugares nao e' conflito; mudancas diferentes no mesmo campo sao, e nada se grava
    assert!(salvar_lancamento(
        casa.clone(),
        Some(lido.clone()),
        form(-8000, "mercado do bairro")
    )
    .is_ok());
    assert_eq!(
        codigo(salvar_lancamento(
            casa.clone(),
            Some(lido.clone()),
            form(-6000, "outra coisa")
        )),
        "registro.mudou"
    );
    let gravados = movimentos(casa.clone(), FiltroDeMovimentos::default()).expect("movimentos");
    assert_eq!(gravados, std::slice::from_ref(&salvo));

    // o mesmo na conta e na categoria
    outra
        .alterar(
            id(&conta.id),
            CamposConta {
                saldo_inicial: Some(Dinheiro::de_centavos(700)),
                ..Default::default()
            },
        )
        .expect("conta na outra");
    let renomeada = salvar_conta(
        casa.clone(),
        Some(conta.clone()),
        DadosDaConta {
            nome: "Banco".to_string(),
            ..conta.dados.clone()
        },
    )
    .expect("conta");
    assert_eq!(
        (renomeada.dados.nome.as_str(), renomeada.dados.saldo_inicial),
        ("Banco", 700)
    );
    outra
        .alterar(
            id(&feira.id),
            CamposCategoria {
                nome: Some("Sacolao".to_string()),
                ..Default::default()
            },
        )
        .expect("categoria na outra");
    assert_eq!(
        codigo(salvar_categoria(
            casa,
            Some(feira.clone()),
            DadosDaCategoria {
                nome: "Hortifruti".to_string(),
                ..feira.dados.clone()
            }
        )),
        "registro.mudou"
    );
    fechar();
}
