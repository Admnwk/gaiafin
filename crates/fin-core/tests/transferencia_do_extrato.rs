// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A linha do extrato que e' transferencia entre contas do espaco (o pagamento da fatura, a TED para a reserva):
//! transferir o item, casar com a transferencia ja' feita, parear os itens dos dois extratos. A identidade da
//! linha fica no lado da conta dela e a mesma linha nao volta no proximo arquivo.

mod comum;

use comum::{bancada, c, cartao, conta, dia, espaco, id_que_nao_existe, lancamento, transferencia};
use fin_core::tipos::{
    CamposLancamento, CamposTransferencia, Id, Invalido, Lancamento, Transferencia,
};
use fin_core::{Erro, Formato, SituacaoDaFatura};
use fin_importa::Linha;

const DA_CORRENTE: &[u8] = b"<OFX>corrente</OFX>";
const DO_CARTAO: &[u8] = b"<OFX>cartao</OFX>";

fn linha(data: &str, centavos: i64, descricao: &str, fitid: Option<&str>) -> Linha {
    Linha {
        data: dia(data),
        valor: c(centavos),
        descricao: descricao.to_string(),
        fitid: fitid.map(str::to_string),
        numero: None,
    }
}

fn importar(
    banco: &mut fin_core::banco::Banco,
    espaco: Id,
    conta: Id,
    arquivo: &[u8],
    linhas: &[Linha],
) -> fin_core::Importacao {
    banco
        .importar(espaco, conta, Formato::Ofx, arquivo, linhas, &[])
        .expect("importar")
}

/// O item pendente da conta com esse valor.
fn item(
    banco: &fin_core::banco::Banco,
    espaco: Id,
    conta: Id,
    centavos: i64,
) -> fin_core::ItemDaCaixa {
    banco
        .caixa(espaco)
        .expect("caixa")
        .into_iter()
        .find(|i| i.conta == conta && i.valor == c(centavos))
        .expect("item")
}

#[test]
fn pagamento_da_fatura_na_corrente_vira_transferencia_paga_o_cartao_e_nao_volta() {
    let mut b = bancada();
    let casa = espaco(&mut b.banco, "Casa");
    let corrente = conta(&mut b.banco, casa.id, "Corrente");
    let cartao = cartao(&mut b.banco, casa.id, 5, 12, None);
    lancamento(&mut b.banco, casa.id, cartao.id, -50_000, "2026-11-20");
    let pagamento = vec![linha("2026-12-12", -50_000, "PAGAMENTO FATURA", Some("P1"))];
    importar(&mut b.banco, casa.id, corrente.id, DA_CORRENTE, &pagamento);
    let pago = item(&b.banco, casa.id, corrente.id, -50_000);
    assert_eq!((pago.transferencias.len(), pago.pares.len()), (0, 0));

    // para a propria conta ou para conta que nao existe, nao
    assert_eq!(
        b.banco.transferir_item(pago.id, corrente.id, None, None),
        Err(Erro::Invalido(Invalido::MesmaConta))
    );
    assert_eq!(
        b.banco
            .transferir_item(pago.id, id_que_nao_existe(), None, None),
        Err(Erro::Referencia)
    );
    assert_eq!(b.banco.itens_na_caixa(casa.id), Ok(1));

    let feita = b
        .banco
        .transferir_item(pago.id, cartao.id, None, None)
        .expect("transferir");
    assert_eq!(
        (feita.origem, feita.destino, feita.valor, feita.data),
        (corrente.id, cartao.id, c(50_000), dia("2026-12-12"))
    );
    assert_eq!(feita.descricao, "PAGAMENTO FATURA");
    assert_eq!(
        (feita.fitid_origem.as_deref(), feita.chave_origem.as_deref()),
        (Some("P1"), Some("2026-12-12|-50000|pagamento fatura"))
    );
    assert_eq!((feita.fitid_destino, feita.chave_destino), (None, None));
    assert_eq!(b.banco.itens_na_caixa(casa.id), Ok(0));
    assert_eq!(
        b.banco.transferir_item(pago.id, cartao.id, None, None),
        Err(Erro::NaoEncontrado)
    );
    // nenhum gasto na corrente: o saldo dela caiu pela transferencia, e a fatura esta' paga
    let do_mes = b
        .banco
        .lancamentos(casa.id, dia("2026-12-01"), dia("2026-12-31"))
        .expect("lancamentos");
    assert!(do_mes.is_empty());
    assert_eq!(b.banco.saldo(corrente.id, None), Ok(c(-50_000)));
    let faturas = b
        .banco
        .cartao(cartao.id, dia("2026-12-13"))
        .expect("cartao")
        .faturas;
    let dezembro = faturas
        .iter()
        .find(|f| f.mes.to_string() == "2026-12")
        .expect("fatura de dezembro");
    assert_eq!(dezembro.situacao, SituacaoDaFatura::Paga);

    // o mesmo extrato de novo: a linha ja' foi vista
    let de_novo = importar(&mut b.banco, casa.id, corrente.id, DA_CORRENTE, &pagamento);
    assert_eq!((de_novo.novas, de_novo.repetidas), (0, 1));

    // o extrato do cartao traz o outro lado: a transferencia e' oferecida e casar da' a identidade ao destino
    let recebido = vec![linha(
        "2026-12-13",
        50_000,
        "PAGAMENTO RECEBIDO",
        Some("K1"),
    )];
    importar(&mut b.banco, casa.id, cartao.id, DO_CARTAO, &recebido);
    let do_cartao = item(&b.banco, casa.id, cartao.id, 50_000);
    assert_eq!(do_cartao.transferencias, vec![feita.id]);
    assert!(do_cartao.candidatos.is_empty());
    let casada = b
        .banco
        .casar_transferencia(do_cartao.id, feita.id)
        .expect("casar");
    assert_eq!(casada.id, feita.id);
    assert_eq!(
        (
            casada.fitid_destino.as_deref(),
            casada.chave_destino.as_deref()
        ),
        (Some("K1"), Some("2026-12-13|50000|pagamento recebido"))
    );
    assert_eq!(casada.chave_origem, feita.chave_origem);
    assert_eq!(
        (casada.valor, casada.data, casada.descricao.as_str()),
        (feita.valor, feita.data, feita.descricao.as_str())
    );
    let do_cartao_de_novo = importar(&mut b.banco, casa.id, cartao.id, DO_CARTAO, &recebido);
    assert_eq!(
        (do_cartao_de_novo.novas, do_cartao_de_novo.repetidas),
        (0, 1)
    );
}

#[test]
fn entrada_transferida_poe_a_conta_do_item_no_destino_com_o_dia_e_o_texto_trocados() {
    let mut b = bancada();
    let casa = espaco(&mut b.banco, "Casa");
    let corrente = conta(&mut b.banco, casa.id, "Corrente");
    let reserva = conta(&mut b.banco, casa.id, "Reserva");
    importar(
        &mut b.banco,
        casa.id,
        reserva.id,
        DA_CORRENTE,
        &[linha("2026-12-05", 30_000, "TED RECEBIDA", None)],
    );
    let ted = item(&b.banco, casa.id, reserva.id, 30_000);
    let feita = b
        .banco
        .transferir_item(
            ted.id,
            corrente.id,
            Some(dia("2026-12-04")),
            Some("Guardar".to_string()),
        )
        .expect("transferir");
    assert_eq!(
        (feita.origem, feita.destino, feita.valor),
        (corrente.id, reserva.id, c(30_000))
    );
    assert_eq!(
        (feita.data, feita.descricao.as_str()),
        (dia("2026-12-04"), "Guardar")
    );
    // sem FITID a chave basta; o lado da origem fica livre
    assert_eq!(
        (feita.fitid_destino, feita.chave_destino.as_deref()),
        (None, Some("2026-12-05|30000|ted recebida"))
    );
    assert_eq!((feita.fitid_origem, feita.chave_origem), (None, None));
}

#[test]
fn os_dois_extratos_na_caixa_viram_uma_transferencia_so() {
    let mut b = bancada();
    let casa = espaco(&mut b.banco, "Casa");
    let corrente = conta(&mut b.banco, casa.id, "Corrente");
    let cartao = cartao(&mut b.banco, casa.id, 5, 12, None);
    let reserva = conta(&mut b.banco, casa.id, "Reserva");
    let pagamento = vec![
        linha("2026-12-12", -50_000, "PAGAMENTO FATURA", Some("P1")),
        linha("2026-12-12", 50_000, "ESTORNO", Some("P2")),
    ];
    let recebido = vec![linha(
        "2026-12-13",
        50_000,
        "PAGAMENTO RECEBIDO",
        Some("K1"),
    )];
    importar(&mut b.banco, casa.id, corrente.id, DA_CORRENTE, &pagamento);
    importar(&mut b.banco, casa.id, cartao.id, DO_CARTAO, &recebido);
    // fora da janela e de valor errado: nao sao par
    importar(
        &mut b.banco,
        casa.id,
        reserva.id,
        b"reserva",
        &[
            linha("2026-12-20", 50_000, "LONGE", None),
            linha("2026-12-12", 49_999, "QUASE", None),
        ],
    );
    let saida = item(&b.banco, casa.id, corrente.id, -50_000);
    let estorno = item(&b.banco, casa.id, corrente.id, 50_000);
    let entrada = item(&b.banco, casa.id, cartao.id, 50_000);
    assert_eq!(saida.pares, vec![entrada.id]);
    assert_eq!(entrada.pares, vec![saida.id]);
    // a entrada da mesma conta nao e' par da saida dela
    assert!(estorno.pares.is_empty());

    for (um, dois) in [
        (saida.id, estorno.id),
        (saida.id, saida.id),
        (estorno.id, entrada.id),
    ] {
        assert_eq!(b.banco.parear_itens(um, dois), Err(Erro::NaoCasa));
    }
    assert_eq!(
        b.banco.parear_itens(saida.id, id_que_nao_existe()),
        Err(Erro::NaoEncontrado)
    );

    // a ordem dos itens nao importa: a saida e' a origem
    let feita = b.banco.parear_itens(entrada.id, saida.id).expect("parear");
    assert_eq!(
        (feita.origem, feita.destino, feita.valor, feita.data),
        (corrente.id, cartao.id, c(50_000), dia("2026-12-12"))
    );
    assert_eq!(feita.descricao, "PAGAMENTO FATURA");
    assert_eq!(
        (
            feita.fitid_origem.as_deref(),
            feita.chave_origem.as_deref(),
            feita.fitid_destino.as_deref(),
            feita.chave_destino.as_deref(),
        ),
        (
            Some("P1"),
            Some("2026-12-12|-50000|pagamento fatura"),
            Some("K1"),
            Some("2026-12-13|50000|pagamento recebido"),
        )
    );
    // os dois sairam da caixa juntos; o estorno e os da reserva ficaram
    assert_eq!(b.banco.itens_na_caixa(casa.id), Ok(3));
    assert_eq!(
        b.banco.parear_itens(entrada.id, saida.id),
        Err(Erro::NaoEncontrado)
    );
    let de_novo = importar(&mut b.banco, casa.id, corrente.id, DA_CORRENTE, &pagamento);
    assert_eq!((de_novo.novas, de_novo.repetidas), (0, 2));
    let do_cartao = importar(&mut b.banco, casa.id, cartao.id, DO_CARTAO, &recebido);
    assert_eq!((do_cartao.novas, do_cartao.repetidas), (0, 1));

    // a saida primeiro da' a mesma coisa: ela continua a origem
    importar(
        &mut b.banco,
        casa.id,
        corrente.id,
        b"volta",
        &[linha("2026-12-20", -50_000, "VOLTA", None)],
    );
    let volta = item(&b.banco, casa.id, corrente.id, -50_000);
    let longe = item(&b.banco, casa.id, reserva.id, 50_000);
    let feita = b.banco.parear_itens(volta.id, longe.id).expect("parear");
    assert_eq!(
        (feita.origem, feita.destino, feita.descricao.as_str()),
        (corrente.id, reserva.id, "VOLTA")
    );
}

#[test]
fn casar_com_transferencia_so_o_lado_livre_da_conta_com_o_valor_da_linha() {
    let mut b = bancada();
    let casa = espaco(&mut b.banco, "Casa");
    let corrente = conta(&mut b.banco, casa.id, "Corrente");
    let reserva = conta(&mut b.banco, casa.id, "Reserva");
    let guardar = transferencia(
        &mut b.banco,
        casa.id,
        corrente.id,
        reserva.id,
        10_000,
        "2026-12-10",
    );
    let mais_longe = transferencia(
        &mut b.banco,
        casa.id,
        corrente.id,
        reserva.id,
        10_000,
        "2026-12-07",
    );
    let fora = transferencia(
        &mut b.banco,
        casa.id,
        corrente.id,
        reserva.id,
        10_000,
        "2026-12-14",
    );
    let outro_valor = transferencia(
        &mut b.banco,
        casa.id,
        corrente.id,
        reserva.id,
        10_001,
        "2026-12-10",
    );
    let excluida = transferencia(
        &mut b.banco,
        casa.id,
        corrente.id,
        reserva.id,
        10_000,
        "2026-12-10",
    );
    b.banco
        .excluir::<Transferencia>(excluida.id)
        .expect("excluir");
    // o lado da origem ja' tem a chave de outra linha (sem FITID): tomado
    let com_chave = transferencia(
        &mut b.banco,
        casa.id,
        corrente.id,
        reserva.id,
        10_000,
        "2026-12-10",
    );
    b.banco
        .alterar(
            com_chave.id,
            CamposTransferencia {
                chave_origem: Some("2026-12-10|-10000|outra".to_string()),
                ..Default::default()
            },
        )
        .expect("chave na origem");
    importar(
        &mut b.banco,
        casa.id,
        corrente.id,
        DA_CORRENTE,
        &[
            linha("2026-12-10", -10_000, "TED ENVIADA", Some("T1")),
            linha("2026-12-10", -10_000, "TED ENVIADA", Some("T2")),
            linha("2026-12-10", 10_000, "TED RECEBIDA", Some("T3")),
        ],
    );
    let caixa = b.banco.caixa(casa.id).expect("caixa");
    let saidas: Vec<&fin_core::ItemDaCaixa> =
        caixa.iter().filter(|i| i.valor == c(-10_000)).collect();
    let recebida = caixa
        .iter()
        .find(|i| i.valor == c(10_000))
        .expect("recebida");
    // as duas saidas veem as mesmas, da mais perto para a mais longe; a de 4 dias (casar nao confere o dia, como
    // no lancamento: so' nao e' oferecida) e a excluida nao
    for s in &saidas {
        assert_eq!(s.transferencias, vec![guardar.id, mais_longe.id]);
        assert!(!s.transferencias.contains(&fora.id));
    }
    // na entrada a corrente e' a origem dessas: nao servem
    assert!(recebida.transferencias.is_empty());
    for (item, t) in [
        (recebida.id, guardar.id),
        (saidas[0].id, outro_valor.id),
        (saidas[0].id, excluida.id),
        (saidas[0].id, com_chave.id),
    ] {
        assert_eq!(
            b.banco.casar_transferencia(item, t),
            Err(Erro::NaoCasa),
            "{t}"
        );
    }
    assert_eq!(
        b.banco
            .casar_transferencia(saidas[0].id, id_que_nao_existe()),
        Err(Erro::NaoEncontrado)
    );
    b.banco
        .casar_transferencia(saidas[0].id, guardar.id)
        .expect("casar");
    // o lado tomado sai da lista da outra saida e nao casa de novo
    let restante = item(&b.banco, casa.id, corrente.id, -10_000);
    assert_eq!(restante.transferencias, vec![mais_longe.id]);
    assert_eq!(
        b.banco.casar_transferencia(restante.id, guardar.id),
        Err(Erro::NaoCasa)
    );
}

#[test]
fn a_identidade_e_de_um_vivo_so_na_conta_entre_lancamento_e_transferencia() {
    let mut b = bancada();
    let casa = espaco(&mut b.banco, "Casa");
    let corrente = conta(&mut b.banco, casa.id, "Corrente");
    let reserva = conta(&mut b.banco, casa.id, "Reserva");
    importar(
        &mut b.banco,
        casa.id,
        corrente.id,
        DA_CORRENTE,
        &[
            linha("2026-12-10", -2_000, "LANCADA", Some("L1")),
            linha("2026-12-11", -3_000, "TRANSFERIDA", Some("L2")),
        ],
    );
    let lancada = b
        .banco
        .confirmar_item(
            item(&b.banco, casa.id, corrente.id, -2_000).id,
            CamposLancamento::default(),
        )
        .expect("confirmar");
    let transferida = b
        .banco
        .transferir_item(
            item(&b.banco, casa.id, corrente.id, -3_000).id,
            reserva.id,
            None,
            None,
        )
        .expect("transferir");
    // a transferencia digitada nao recebe a identidade do lancamento, nem o digitado a da transferencia
    let digitada = transferencia(
        &mut b.banco,
        casa.id,
        corrente.id,
        reserva.id,
        2_000,
        "2026-12-10",
    );
    assert_eq!(
        b.banco.alterar(
            digitada.id,
            CamposTransferencia {
                fitid_origem: lancada.fitid.clone(),
                chave_origem: Some("outra".to_string()),
                ..Default::default()
            }
        ),
        Err(Erro::JaImportada)
    );
    // so' a chave (a linha sem FITID) tambem confere
    assert_eq!(
        b.banco.alterar(
            digitada.id,
            CamposTransferencia {
                chave_origem: lancada.chave.clone(),
                ..Default::default()
            }
        ),
        Err(Erro::JaImportada)
    );
    let digitado = lancamento(&mut b.banco, casa.id, corrente.id, -3_000, "2026-12-11");
    assert_eq!(
        b.banco.alterar(
            digitado.id,
            CamposLancamento {
                chave: transferida.chave_origem.clone(),
                ..Default::default()
            }
        ),
        Err(Erro::JaImportada)
    );
    // na outra conta a mesma chave pode (cada conta tem o seu extrato)
    assert!(b
        .banco
        .alterar(
            digitada.id,
            CamposTransferencia {
                chave_destino: transferida.chave_origem.clone(),
                ..Default::default()
            }
        )
        .is_ok());
    // a transferencia excluida libera a identidade; restaurar com ela em uso, nao
    b.banco
        .excluir::<Transferencia>(transferida.id)
        .expect("excluir");
    b.banco
        .alterar(
            digitado.id,
            CamposLancamento {
                chave: transferida.chave_origem.clone(),
                ..Default::default()
            },
        )
        .expect("agora pode");
    assert_eq!(
        b.banco.restaurar::<Transferencia>(transferida.id),
        Err(Erro::JaImportada)
    );
    // mudar a conta do lado para onde a identidade ja' esta' em uso tambem nao
    let na_reserva = transferencia(
        &mut b.banco,
        casa.id,
        reserva.id,
        corrente.id,
        500,
        "2026-12-11",
    );
    let com_lado = b
        .banco
        .alterar(
            na_reserva.id,
            CamposTransferencia {
                chave_origem: lancada.chave.clone(),
                ..Default::default()
            },
        )
        .expect("na reserva a chave esta' livre");
    let outra = conta(&mut b.banco, casa.id, "Outra");
    assert_eq!(
        b.banco.alterar(
            com_lado.id,
            CamposTransferencia {
                origem: Some(corrente.id),
                destino: Some(outra.id),
                ..Default::default()
            }
        ),
        Err(Erro::JaImportada)
    );
    let _: Lancamento = b.banco.obter(lancada.id).expect("lancada fica");
}

#[test]
fn a_mesma_linha_transferida_em_dois_aparelhos_chega_sem_travar_e_se_exclui() {
    let mut a = bancada();
    let casa = espaco(&mut a.banco, "Casa");
    let corrente = conta(&mut a.banco, casa.id, "Corrente");
    let reserva = conta(&mut a.banco, casa.id, "Reserva");
    let mut b = bancada();
    b.banco
        .receber(&a.banco.operacoes().expect("operacoes"))
        .expect("receber");
    let ted = vec![linha("2026-12-10", -7_000, "TED", Some("D1"))];
    let transferir = |banco: &mut fin_core::banco::Banco| -> Transferencia {
        importar(banco, casa.id, corrente.id, DA_CORRENTE, &ted);
        let pendente = item(banco, casa.id, corrente.id, -7_000);
        banco
            .transferir_item(pendente.id, reserva.id, None, None)
            .expect("transferir")
    };
    let em_a = transferir(&mut a.banco);
    let em_b = transferir(&mut b.banco);
    assert_eq!(em_a.chave_origem, em_b.chave_origem);
    a.banco
        .receber(&b.banco.operacoes().expect("operacoes de b"))
        .expect("a duplicata nao trava");
    assert_eq!(a.banco.obter::<Transferencia>(em_b.id), Ok(em_b.clone()));
    // restaurar a viva nao e' restaurar: nao confere
    a.banco
        .restaurar::<Transferencia>(em_b.id)
        .expect("restaurar a viva");
    // excluir trazendo a identidade junto nao confere: a excluida nao ocupa a identidade
    a.banco
        .alterar(
            em_b.id,
            CamposTransferencia {
                excluido: Some(true),
                fitid_origem: em_b.fitid_origem.clone(),
                chave_origem: em_b.chave_origem.clone(),
                ..Default::default()
            },
        )
        .expect("excluir a duplicata");
    // restaurar a excluida com a outra viva nao passa
    assert_eq!(
        a.banco.restaurar::<Transferencia>(em_b.id),
        Err(Erro::JaImportada)
    );
}

#[test]
fn a_transferencia_do_extrato_viaja_com_a_identidade() {
    let mut a = bancada();
    let casa = espaco(&mut a.banco, "Casa");
    let corrente = conta(&mut a.banco, casa.id, "Corrente");
    let reserva = conta(&mut a.banco, casa.id, "Reserva");
    let ted = vec![linha("2026-12-10", -7_000, "TED", Some("V1"))];
    importar(&mut a.banco, casa.id, corrente.id, DA_CORRENTE, &ted);
    let feita = a
        .banco
        .transferir_item(
            item(&a.banco, casa.id, corrente.id, -7_000).id,
            reserva.id,
            None,
            None,
        )
        .expect("transferir");
    let mut b = bancada();
    b.banco
        .receber(&a.banco.operacoes().expect("operacoes"))
        .expect("receber");
    assert_eq!(b.banco.obter::<Transferencia>(feita.id), Ok(feita));
    // no outro aparelho a mesma linha ja' foi vista
    let la = importar(&mut b.banco, casa.id, corrente.id, DA_CORRENTE, &ted);
    assert_eq!((la.novas, la.repetidas), (0, 1));
}
