// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! As notas lidas pelo QR, chamadas como o aplicativo chama: lembrar a nota no lancamento salvo e reconhecer a
//! nota e a loja depois. Chave e CNPJ FICTICIOS.

use fin_ffi::api::qr::{lembrar_nota, nota_conhecida, NotaConhecida};
use fin_ffi::api::{
    criar_espaco, criar_guarda, excluir, fechar, salvar_conta, salvar_lancamento, DadosDaConta,
    DadosDoLancamento, TipoDeConta, TipoDeEspaco, TipoDeRegistro, TipoDeSegredo,
};
use std::sync::{Mutex, MutexGuard, PoisonError};

const PIN: &str = "28041793";
const CNPJ: &str = "11222333000181";
const CHAVE: &str = "35261211222333000181650010000001231000000042";

/// A sessao da ponte e' uma so' no programa: os testes que a usam rodam um de cada vez.
static UM_DE_CADA_VEZ: Mutex<()> = Mutex::new(());

struct Bancada {
    _pasta: tempfile::TempDir,
    _vez: MutexGuard<'static, ()>,
}

impl Drop for Bancada {
    fn drop(&mut self) {
        fechar();
    }
}

fn bancada() -> (Bancada, String, String) {
    let vez = UM_DE_CADA_VEZ
        .lock()
        .unwrap_or_else(PoisonError::into_inner);
    fechar();
    let pasta = tempfile::tempdir().expect("pasta temporaria");
    criar_guarda(
        pasta.path().to_string_lossy().to_string(),
        PIN.to_string(),
        TipoDeSegredo::Pin,
    )
    .expect("criar");
    let espaco = criar_espaco("Casa".to_string(), TipoDeEspaco::Pessoal)
        .expect("espaco")
        .id;
    let conta = salvar_conta(
        espaco.clone(),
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
    .expect("conta")
    .id;
    (
        Bancada {
            _pasta: pasta,
            _vez: vez,
        },
        espaco,
        conta,
    )
}

fn gasto(espaco: &str, conta: &str, descricao: &str) -> String {
    salvar_lancamento(
        espaco.to_string(),
        None,
        DadosDoLancamento {
            conta: conta.to_string(),
            categoria: None,
            valor: -4290,
            data: "2026-12-14".to_string(),
            descricao: descricao.to_string(),
        },
    )
    .expect("lancar")
    .id
}

#[test]
fn nota_lembrada_e_reconhecida_e_a_loja_ensina() {
    let (_b, espaco, conta) = bancada();
    let consultar =
        |chave: &str| nota_conhecida(espaco.clone(), chave.to_string(), CNPJ.to_string());
    assert_eq!(consultar(CHAVE), Ok(NotaConhecida::default()));
    let id = gasto(&espaco, &conta, "Padaria");
    lembrar_nota(espaco.clone(), CHAVE.into(), CNPJ.into(), id.clone()).expect("lembrar");
    assert_eq!(
        consultar(CHAVE),
        Ok(NotaConhecida {
            lancamento: Some(id.clone()),
            lancada_em: Some("2026-12-14".into()),
            descricao_da_loja: Some("Padaria".into()),
            categoria_da_loja: None,
        })
    );
    let outra = CHAVE.replace("0042", "0043");
    let n = consultar(&outra).unwrap();
    assert_eq!(
        (n.lancamento, n.descricao_da_loja.as_deref()),
        (None, Some("Padaria"))
    );
    excluir(TipoDeRegistro::Lancamento, id).expect("excluir");
    assert_eq!(consultar(CHAVE), Ok(NotaConhecida::default()));
}

#[test]
fn recusas_viram_codigo() {
    let (_b, espaco, conta) = bancada();
    let id = gasto(&espaco, &conta, "Padaria");
    let falha = nota_conhecida(espaco.clone(), "123".into(), CNPJ.into()).unwrap_err();
    assert_eq!(falha.codigo, "texto.invalido");
    let falha =
        lembrar_nota(espaco.clone(), CHAVE.into(), CNPJ.into(), espaco.clone()).unwrap_err();
    assert_eq!(falha.codigo, "registro.referencia");
    fechar();
    let falha = lembrar_nota(espaco, CHAVE.into(), CNPJ.into(), id).unwrap_err();
    assert_eq!(falha.codigo, "sessao.fechada");
}
