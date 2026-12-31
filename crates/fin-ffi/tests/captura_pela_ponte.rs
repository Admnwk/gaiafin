// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Os avisos do banco, chamados como o aplicativo chama: ligar o aplicativo numa conta, entregar a fila e ver o
//! item na caixa com a origem. Avisos FICTICIOS.

use fin_ffi::api::captura::{
    fontes_de_captura, guardar_fonte, receber_avisos, AvisoDoAparelho, ResumoDosAvisos,
};
use fin_ffi::api::importacao::{
    caixa, confirmar_itens, importar_arquivo, juntar_ao_extrato, DestinoDaConta, OrigemDoItem,
};
use fin_ffi::api::{
    criar_espaco, criar_guarda, fechar, salvar_conta, DadosDaConta, Falha, TipoDeConta,
    TipoDeEspaco, TipoDeSegredo,
};
use std::sync::{Mutex, MutexGuard, PoisonError};

const PIN: &str = "28041793";
const PACOTE: &str = "com.exemplo.banco";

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

fn aviso(chave: &str, data: &str, texto: &str) -> AvisoDoAparelho {
    AvisoDoAparelho {
        pacote: PACOTE.to_string(),
        chave: chave.to_string(),
        quando_ms: 1_797_000_000_000,
        data: data.to_string(),
        titulo: "Compra aprovada".to_string(),
        texto: texto.to_string(),
    }
}

fn codigo<T: std::fmt::Debug>(resultado: Result<T, Falha>) -> String {
    resultado.expect_err("tem de falhar").codigo
}

#[test]
fn ligar_entregar_e_ver_na_caixa() {
    let (_b, espaco, conta) = bancada();
    assert_eq!(fontes_de_captura(), Ok(vec![]));
    let fonte =
        guardar_fonte(PACOTE.into(), conta.clone(), "Banco Exemplo".into(), true).expect("ligar");
    assert_eq!(
        (fonte.pacote.as_str(), fonte.conta.as_str(), fonte.ligada),
        (PACOTE, conta.as_str(), true)
    );
    assert_eq!(fontes_de_captura(), Ok(vec![fonte]));

    let resumo = receber_avisos(vec![
        aviso("k1", "2026-12-10", "Compra de R$ 12,90 em PADARIA EXEMPLO"),
        aviso("k2", "2026-12-10", "Seu saldo é R$ 1.000,00"),
        aviso("k1", "2026-12-10", "Compra de R$ 12,90 em PADARIA EXEMPLO"),
    ])
    .expect("receber");
    assert_eq!(
        resumo,
        ResumoDosAvisos {
            novos: 1,
            repetidos: 1,
            sem_fonte: 0,
            nao_lidos: 1,
            com_dia_ilegivel: vec![],
        }
    );
    let itens = caixa(espaco).expect("caixa");
    assert_eq!(itens.len(), 1);
    assert_eq!(
        (itens[0].origem, itens[0].importacao.clone(), itens[0].valor),
        (OrigemDoItem::Aviso, None, -1290)
    );
    assert_eq!(itens[0].descricao, "PADARIA EXEMPLO");
}

#[test]
fn dia_ilegivel_fica_de_fora_contado_e_o_resto_entra_e_pacote_estranho_e_recusado() {
    let (_b, espaco, conta) = bancada();
    guardar_fonte(PACOTE.into(), conta.clone(), "Banco".into(), true).expect("ligar");
    assert_eq!(
        receber_avisos(vec![
            aviso("k1", "2026-12-10", "Compra de R$ 1,00 em LOJA"),
            aviso("k2", "2026-02-30", "Compra de R$ 2,00 em LOJA"),
            aviso("k3", "2026-12-11", "Compra de R$ 3,00 em LOJA"),
        ]),
        Ok(ResumoDosAvisos {
            novos: 2,
            repetidos: 0,
            sem_fonte: 0,
            nao_lidos: 0,
            com_dia_ilegivel: vec!["k2".to_string()],
        })
    );
    assert_eq!(caixa(espaco).expect("caixa").len(), 2);
    assert_eq!(
        codigo(guardar_fonte(
            "com exemplo".into(),
            conta.clone(),
            "Banco".into(),
            true
        )),
        "texto.invalido"
    );
    assert_eq!(
        codigo(guardar_fonte(
            PACOTE.into(),
            "0190a1b2-c3d4-7e5f-8a9b-0c1d2e3f4a5b".into(),
            "Banco".into(),
            true
        )),
        "registro.referencia"
    );
}

#[test]
fn debug_do_aviso_do_aparelho_mostra_so_o_pacote_e_o_dia() {
    let aviso = AvisoDoAparelho {
        pacote: PACOTE.to_string(),
        chave: "chave-secreta".to_string(),
        quando_ms: 1_797_000_000_000,
        data: "2026-12-10".to_string(),
        titulo: "Titulo com nome".to_string(),
        texto: "Pix recebido de FULANO DE TAL R$ 9,99".to_string(),
    };
    let visto = format!("{aviso:?}");
    assert!(visto.contains(PACOTE), "{visto}");
    assert!(visto.contains("2026-12-10"), "{visto}");
    for escondido in ["FULANO", "9,99", "chave-secreta", "Titulo com nome"] {
        assert!(!visto.contains(escondido), "{escondido} em {visto}");
    }
}

#[test]
fn o_aviso_e_a_linha_do_extrato_do_mesmo_gasto_viram_um_lancamento() {
    let (_b, espaco, conta) = bancada();
    guardar_fonte(PACOTE.into(), conta.clone(), "Banco".into(), true).expect("ligar");
    let extrato = "OFXHEADER:100\nDATA:OFXSGML\n\n<OFX><BANKMSGSRSV1><STMTTRNRS><STMTRS><CURDEF>BRL<BANKACCTFROM>\
         <BANKID>001<ACCTID>12345<ACCTTYPE>CHECKING</BANKACCTFROM><BANKTRANLIST><STMTTRN><TRNTYPE>DEBIT\
         <DTPOSTED>20261210<TRNAMT>-12.90<FITID>P1<MEMO>PADARIA</STMTTRN></BANKTRANLIST></STMTRS></STMTTRNRS>\
         </BANKMSGSRSV1></OFX>";
    importar_arquivo(
        espaco.clone(),
        extrato.as_bytes().to_vec(),
        None,
        vec![DestinoDaConta {
            indice: 0,
            conta,
            como_reais: false,
        }],
    )
    .expect("importar");
    receber_avisos(vec![aviso(
        "k1",
        "2026-12-10",
        "Compra de R$ 12,90 em PADARIA EXEMPLO",
    )])
    .expect("receber");
    let itens = caixa(espaco.clone()).expect("caixa");
    let do_aviso = itens
        .iter()
        .find(|i| i.origem == OrigemDoItem::Aviso)
        .expect("aviso");
    let linha = &do_aviso.no_extrato[0];
    assert_eq!(
        (
            do_aviso.no_extrato.len(),
            linha.descricao.as_str(),
            linha.valor
        ),
        (1, "PADARIA", -1290)
    );
    assert_eq!(
        codigo(juntar_ao_extrato(linha.id.clone(), do_aviso.id.clone())),
        "importar.nao_casa"
    );
    juntar_ao_extrato(do_aviso.id.clone(), linha.id.clone()).expect("juntar");
    let resta = caixa(espaco).expect("caixa");
    assert_eq!(resta.len(), 1);
    assert_eq!(
        confirmar_itens(vec![resta[0].id.clone()])
            .expect("confirmar")
            .len(),
        1
    );
}
