// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A linha do extrato que e' transferencia, chamada como o aplicativo chama: as sugestoes da caixa (transferencia
//! ja' feita, item da outra conta), transferir, casar com transferencia e parear.

use fin_ffi::api::importacao::{
    caixa, casar_transferencia, importar_arquivo, itens_na_caixa, parear_itens, transferir_item,
    DestinoDaConta, ItemDaCaixa,
};
use fin_ffi::api::{
    criar_espaco, criar_guarda, fechar, salvar_conta, salvar_transferencia, DadosDaConta,
    DadosDaTransferencia, Falha, TipoDeConta, TipoDeEspaco, TipoDeSegredo,
};
use std::sync::{Mutex, MutexGuard, PoisonError};

const PIN: &str = "28041793";

/// Um OFX com a corrente e o cartao: o pagamento da fatura sai de uma e entra no outro.
const OS_DOIS_LADOS: &str = "OFXHEADER:100
DATA:OFXSGML
VERSION:102

<OFX>
<BANKMSGSRSV1><STMTTRNRS><STMTRS><CURDEF>BRL
<BANKACCTFROM><BANKID>0777<ACCTID>111-1<ACCTTYPE>CHECKING</BANKACCTFROM>
<BANKTRANLIST>
<STMTTRN><TRNTYPE>DEBIT<DTPOSTED>20261210<TRNAMT>-500.00<FITID>C1<MEMO>PAGAMENTO FATURA</STMTTRN>
<STMTTRN><TRNTYPE>DEBIT<DTPOSTED>20261211<TRNAMT>-80.00<FITID>C2<MEMO>TED RESERVA</STMTTRN>
</BANKTRANLIST>
</STMTRS></STMTTRNRS></BANKMSGSRSV1>
<CREDITCARDMSGSRSV1><CCSTMTTRNRS><CCSTMTRS><CURDEF>BRL
<CCACCTFROM><ACCTID>CARTAO-1</CCACCTFROM>
<BANKTRANLIST>
<STMTTRN><TRNTYPE>CREDIT<DTPOSTED>20261211<TRNAMT>500.00<FITID>K1<MEMO>PAGAMENTO RECEBIDO</STMTTRN>
<STMTTRN><TRNTYPE>CREDIT<DTPOSTED>20261212<TRNAMT>20.00<FITID>K2<MEMO>ESTORNO</STMTTRN>
</BANKTRANLIST>
</CCSTMTRS></CCSTMTTRNRS></CREDITCARDMSGSRSV1>
</OFX>
";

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

fn bancada() -> (Bancada, String) {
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
    (
        Bancada {
            _pasta: pasta,
            _vez: vez,
        },
        espaco,
    )
}

fn codigo<T: std::fmt::Debug>(resultado: Result<T, Falha>) -> String {
    resultado.expect_err("tem de falhar").codigo
}

fn conta(espaco: &str, nome: &str, tipo: TipoDeConta) -> String {
    let cartao = tipo == TipoDeConta::Cartao;
    salvar_conta(
        espaco.to_string(),
        None,
        DadosDaConta {
            nome: nome.to_string(),
            tipo,
            saldo_inicial: 0,
            arquivada: false,
            cor: None,
            icone: None,
            dia_fechamento: cartao.then_some(3),
            dia_vencimento: cartao.then_some(10),
            limite: None,
            conta_pagamento: None,
        },
    )
    .expect("conta")
    .id
}

fn importar(espaco: &str, corrente: &str, cartao: &str) {
    importar_arquivo(
        espaco.to_string(),
        OS_DOIS_LADOS.as_bytes().to_vec(),
        None,
        vec![
            DestinoDaConta {
                indice: 0,
                conta: corrente.to_string(),
                como_reais: false,
            },
            DestinoDaConta {
                indice: 1,
                conta: cartao.to_string(),
                como_reais: false,
            },
        ],
    )
    .expect("importar");
}

fn item(espaco: &str, descricao: &str) -> ItemDaCaixa {
    caixa(espaco.to_string())
        .expect("caixa")
        .into_iter()
        .find(|i| i.descricao == descricao)
        .expect("item")
}

#[test]
fn os_dois_extratos_viram_par_e_a_transferencia_feita_e_oferecida() {
    let (_b, espaco) = bancada();
    let corrente = conta(&espaco, "Corrente", TipoDeConta::Corrente);
    let cartao = conta(&espaco, "Cartao", TipoDeConta::Cartao);
    let reserva = conta(&espaco, "Reserva", TipoDeConta::Poupanca);
    let guardar = salvar_transferencia(
        espaco.clone(),
        None,
        DadosDaTransferencia {
            origem: corrente.clone(),
            destino: reserva.clone(),
            valor: 8_000,
            data: "2026-12-11".to_string(),
            descricao: "guardar".to_string(),
        },
    )
    .expect("transferencia digitada");
    importar(&espaco, &corrente, &cartao);
    assert_eq!(itens_na_caixa(espaco.clone()), Ok(4));

    let pagamento = item(&espaco, "PAGAMENTO FATURA");
    let recebido = item(&espaco, "PAGAMENTO RECEBIDO");
    let ted = item(&espaco, "TED RESERVA");
    // o par vem com o que a tela mostra; a transferencia, como movimento
    assert_eq!(pagamento.pares.len(), 1);
    let par = &pagamento.pares[0];
    assert_eq!(
        (
            par.id.as_str(),
            par.conta.as_str(),
            par.data.as_str(),
            par.valor,
            par.descricao.as_str()
        ),
        (
            recebido.id.as_str(),
            cartao.as_str(),
            "2026-12-11",
            50_000,
            "PAGAMENTO RECEBIDO"
        )
    );
    assert_eq!(recebido.pares[0].id, pagamento.id);
    assert!(pagamento.transferencias.is_empty());
    assert_eq!(ted.transferencias, vec![guardar.clone()]);
    assert!(ted.pares.is_empty());

    // o que nao forma par nao junta
    let estorno = item(&espaco, "ESTORNO");
    assert_eq!(
        codigo(parear_itens(pagamento.id.clone(), estorno.id.clone())),
        "importar.nao_casa"
    );
    let feita = parear_itens(recebido.id.clone(), pagamento.id.clone()).expect("parear");
    assert!(feita.transferencia);
    assert_eq!(
        (
            feita.conta.as_str(),
            feita.destino.as_deref(),
            feita.valor,
            feita.data.as_str()
        ),
        (
            corrente.as_str(),
            Some(cartao.as_str()),
            50_000,
            "2026-12-10"
        )
    );
    assert_eq!(
        codigo(parear_itens(recebido.id, pagamento.id)),
        "registro.nao_encontrado"
    );

    // a TED casa com a transferencia digitada, que fica como estava
    assert_eq!(
        codigo(casar_transferencia(estorno.id.clone(), guardar.id.clone())),
        "importar.nao_casa"
    );
    let casada = casar_transferencia(ted.id.clone(), guardar.id.clone()).expect("casar");
    assert_eq!(casada, guardar);

    // o estorno vira transferencia do cartao para a corrente, com o dia e o texto escolhidos
    assert_eq!(
        codigo(transferir_item(
            estorno.id.clone(),
            cartao.clone(),
            None,
            None
        )),
        "transferencia.mesma_conta"
    );
    assert_eq!(
        codigo(transferir_item(
            estorno.id.clone(),
            espaco.clone(), // identificador valido que nao e' de conta
            None,
            None
        )),
        "registro.referencia"
    );
    assert_eq!(
        codigo(transferir_item(
            estorno.id.clone(),
            corrente.clone(),
            Some("12/12/2026".to_string()),
            None
        )),
        "data.invalida"
    );
    let devolvido = transferir_item(
        estorno.id.clone(),
        corrente.clone(),
        Some("2026-12-13".to_string()),
        Some("Devolucao".to_string()),
    )
    .expect("transferir");
    assert_eq!(
        (
            devolvido.conta.as_str(),
            devolvido.destino.as_deref(),
            devolvido.valor,
            devolvido.data.as_str(),
            devolvido.descricao.as_str()
        ),
        (
            corrente.as_str(),
            Some(cartao.as_str()),
            2_000,
            "2026-12-13",
            "Devolucao"
        )
    );
    assert_eq!(itens_na_caixa(espaco.clone()), Ok(0));

    // o mesmo arquivo de novo: nada volta
    importar(&espaco, &corrente, &cartao);
    assert_eq!(itens_na_caixa(espaco), Ok(0));
}
