// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! O cartao: a fatura de cada lancamento, a compra parcelada e as faturas com o que foi pago. Os valores esperados
//! foram somados a mao.

mod comum;

use comum::{
    bancada, c, campos_do_lancamento, cartao, conta, dia, espaco, lancamento, transferencia,
};
use fin_core::tipos::{
    CamposConta, CamposLancamento, CamposObjetivo, Conta, Id, Invalido, Lancamento, Mes, Objetivo,
    TipoConta,
};
use fin_core::{Erro, SituacaoDaFatura};

fn m(texto: &str) -> Mes {
    Mes::de_iso(texto).expect("mes")
}

/// (mes, valor, pago, restante, situacao) de cada fatura, em centavos.
fn resumo(
    banco: &fin_core::banco::Banco,
    cartao: Id,
    hoje: &str,
) -> Vec<(String, i64, i64, i64, SituacaoDaFatura)> {
    banco
        .cartao(cartao, dia(hoje))
        .expect("cartao")
        .faturas
        .iter()
        .map(|f| {
            (
                f.mes.to_string(),
                f.valor.centavos(),
                f.pago.centavos(),
                f.restante.centavos(),
                f.situacao,
            )
        })
        .collect()
}

#[test]
fn lancamento_no_cartao_recebe_a_fatura_da_data() {
    let mut b = bancada();
    let casa = espaco(&mut b.banco, "Casa");
    let visa = cartao(&mut b.banco, casa.id, 28, 5, None);
    let compra = lancamento(&mut b.banco, casa.id, visa.id, -10_000, "2026-12-10");
    assert_eq!(compra.fatura, Some(m("2027-01")));
    let no_fechamento = lancamento(&mut b.banco, casa.id, visa.id, -5000, "2026-12-28");
    assert_eq!(no_fechamento.fatura, Some(m("2027-02")));

    // mudar so' a descricao nao mexe na fatura; mudar a data recalcula
    let descrita: Lancamento = b
        .banco
        .alterar(
            compra.id,
            CamposLancamento {
                descricao: Some("mercado".to_string()),
                ..Default::default()
            },
        )
        .expect("descrever");
    assert_eq!(descrita.fatura, Some(m("2027-01")));
    let adiada: Lancamento = b
        .banco
        .alterar(
            compra.id,
            CamposLancamento {
                data: Some(dia("2026-12-29")),
                ..Default::default()
            },
        )
        .expect("adiar");
    assert_eq!(adiada.fatura, Some(m("2027-02")));

    // fatura trazida pela mudanca e' respeitada, na criacao e na alteracao
    let escolhida: Lancamento = b
        .banco
        .criar(
            casa.id,
            CamposLancamento {
                fatura: Some(Some(m("2027-03"))),
                ..campos_do_lancamento(visa.id, -100, "2026-12-01")
            },
        )
        .expect("escolher");
    assert_eq!(escolhida.fatura, Some(m("2027-03")));
    let trocada: Lancamento = b
        .banco
        .alterar(
            escolhida.id,
            CamposLancamento {
                data: Some(dia("2026-12-02")),
                fatura: Some(Some(m("2027-04"))),
                ..Default::default()
            },
        )
        .expect("trocar");
    assert_eq!(trocada.fatura, Some(m("2027-04")));

    // mudar os dias do cartao nao embaralha o que ja' foi gravado
    b.banco
        .alterar::<CamposConta>(
            visa.id,
            CamposConta {
                dia_fechamento: Some(Some(10)),
                dia_vencimento: Some(Some(20)),
                ..Default::default()
            },
        )
        .expect("novos dias");
    assert_eq!(
        b.banco
            .obter::<Lancamento>(no_fechamento.id)
            .expect("ler")
            .fatura,
        Some(m("2027-02"))
    );
    let depois = lancamento(&mut b.banco, casa.id, visa.id, -100, "2026-12-10");
    assert_eq!(depois.fatura, Some(m("2027-01")));
}

#[test]
fn sair_do_cartao_tira_a_fatura_e_fatura_fora_do_cartao_e_recusada() {
    let mut b = bancada();
    let casa = espaco(&mut b.banco, "Casa");
    let visa = cartao(&mut b.banco, casa.id, 10, 17, None);
    let corrente = conta(&mut b.banco, casa.id, "Corrente");
    let compra = lancamento(&mut b.banco, casa.id, visa.id, -10_000, "2026-12-09");
    assert_eq!(compra.fatura, Some(m("2026-12")));
    let movida: Lancamento = b
        .banco
        .alterar(
            compra.id,
            CamposLancamento {
                conta: Some(corrente.id),
                ..Default::default()
            },
        )
        .expect("mover");
    assert_eq!(movida.fatura, None);
    let na_corrente = lancamento(&mut b.banco, casa.id, corrente.id, -100, "2026-12-09");
    assert_eq!(na_corrente.fatura, None);
    assert_eq!(
        b.banco.criar::<CamposLancamento>(
            casa.id,
            CamposLancamento {
                fatura: Some(Some(m("2026-12"))),
                ..campos_do_lancamento(corrente.id, -100, "2026-12-09")
            },
        ),
        Err(Erro::Fatura)
    );
    // de volta ao cartao, a fatura volta
    let de_volta: Lancamento = b
        .banco
        .alterar(
            compra.id,
            CamposLancamento {
                conta: Some(visa.id),
                ..Default::default()
            },
        )
        .expect("voltar");
    assert_eq!(de_volta.fatura, Some(m("2026-12")));

    // cartao sem os dias: sem fatura, e a consulta das faturas avisa
    let sem_dias: Conta = b
        .banco
        .criar(
            casa.id,
            CamposConta {
                nome: Some("Sem dias".to_string()),
                tipo: Some(fin_core::tipos::TipoConta::Cartao),
                ..Default::default()
            },
        )
        .expect("cartao sem dias");
    let solta = lancamento(&mut b.banco, casa.id, sem_dias.id, -100, "2026-12-09");
    assert_eq!(solta.fatura, None);
    assert_eq!(
        b.banco.cartao(sem_dias.id, dia("2026-12-14")).map(|_| ()),
        Err(Erro::Fatura)
    );
    assert_eq!(
        b.banco.cartao(corrente.id, dia("2026-12-14")).map(|_| ()),
        Err(Erro::Fatura)
    );
}

/// (valor, data, fatura, parcela, parcelas) de uma parcela.
type Parcela = (i64, String, Option<String>, Option<u16>, Option<u16>);

#[test]
fn compra_parcelada_reparte_sem_perder_centavo_e_vira_mes_e_ano() {
    let mut b = bancada();
    let casa = espaco(&mut b.banco, "Casa");
    let visa = cartao(&mut b.banco, casa.id, 28, 5, None);
    let parcelas = b
        .banco
        .parcelar(
            casa.id,
            CamposLancamento {
                descricao: Some("geladeira".to_string()),
                ..campos_do_lancamento(visa.id, -100_001, "2026-11-30")
            },
            3,
        )
        .expect("parcelar");
    let resumo: Vec<Parcela> = parcelas
        .iter()
        .map(|p| {
            (
                p.valor.centavos(),
                p.data.to_string(),
                p.fatura.map(|f| f.to_string()),
                p.parcela,
                p.parcelas,
            )
        })
        .collect();
    assert_eq!(
        resumo,
        [
            (
                -33_334,
                "2026-11-30".into(),
                Some("2027-01".into()),
                Some(1),
                Some(3)
            ),
            (
                -33_334,
                "2026-12-30".into(),
                Some("2027-02".into()),
                Some(2),
                Some(3)
            ),
            (
                -33_333,
                "2027-01-30".into(),
                Some("2027-03".into()),
                Some(3),
                Some(3)
            ),
        ]
    );
    let grupo = parcelas[0].grupo.expect("grupo");
    assert!(parcelas.iter().all(|p| p.grupo == Some(grupo)));
    assert!(parcelas.iter().all(|p| p.descricao == "geladeira"));
    assert!(parcelas.iter().all(|p| p.id != grupo));
    assert_eq!(b.banco.parcelas(grupo), Ok(parcelas.clone()));
    assert_eq!(b.banco.saldo(visa.id, None), Ok(c(-100_001)));
    // a parcela de data futura nao entra no saldo de hoje
    assert_eq!(
        b.banco.saldo(visa.id, Some(dia("2026-12-14"))),
        Ok(c(-33_334))
    );

    // fora do cartao: sem fatura, e o dia 31 cai no ultimo dia do mes
    let corrente = conta(&mut b.banco, casa.id, "Corrente");
    let carne = b
        .banco
        .parcelar(
            casa.id,
            campos_do_lancamento(corrente.id, -1000, "2026-12-31"),
            4,
        )
        .expect("carne");
    let datas: Vec<String> = carne.iter().map(|p| p.data.to_string()).collect();
    assert_eq!(
        datas,
        ["2026-12-31", "2027-01-31", "2027-02-28", "2027-03-31"]
    );
    assert!(carne.iter().all(|p| p.fatura.is_none()));
    assert!(carne.iter().all(|p| p.valor == c(-250)));

    // fatura escolhida para a primeira parcela: as outras seguem dela
    let escolhida = b
        .banco
        .parcelar(
            casa.id,
            CamposLancamento {
                fatura: Some(Some(m("2027-06"))),
                ..campos_do_lancamento(visa.id, -200, "2026-12-01")
            },
            2,
        )
        .expect("escolhida");
    let faturas: Vec<String> = escolhida
        .iter()
        .map(|p| p.fatura.expect("fatura").to_string())
        .collect();
    assert_eq!(faturas, ["2027-06", "2027-07"]);
}

#[test]
fn compra_parcelada_recusada_nao_deixa_nada() {
    let mut b = bancada();
    let casa = espaco(&mut b.banco, "Casa");
    let visa = cartao(&mut b.banco, casa.id, 28, 5, None);
    for parcelas in [0, 1, 121] {
        assert_eq!(
            b.banco.parcelar(
                casa.id,
                campos_do_lancamento(visa.id, -100, "2026-12-01"),
                parcelas
            ),
            Err(Erro::Invalido(Invalido::Parcela)),
            "{parcelas}"
        );
    }
    // R$ 0,02 em 3: a terceira parcela seria zero; o erro fala das parcelas, nao de valor zero
    assert_eq!(
        b.banco
            .parcelar(casa.id, campos_do_lancamento(visa.id, -2, "2026-12-01"), 3),
        Err(Erro::Invalido(Invalido::Parcela))
    );
    for incompleto in [
        CamposLancamento {
            conta: None,
            ..campos_do_lancamento(visa.id, -100, "2026-12-01")
        },
        CamposLancamento {
            valor: None,
            ..campos_do_lancamento(visa.id, -100, "2026-12-01")
        },
        CamposLancamento {
            data: None,
            ..campos_do_lancamento(visa.id, -100, "2026-12-01")
        },
    ] {
        assert_eq!(
            b.banco.parcelar(casa.id, incompleto, 2),
            Err(Erro::Invalido(Invalido::Incompleto))
        );
    }
    assert_eq!(
        b.banco.parcelar(
            casa.id,
            campos_do_lancamento(comum::id_que_nao_existe(), -100, "2026-12-01"),
            2
        ),
        Err(Erro::Referencia)
    );
    // a ultima parcela cairia depois do ultimo ano aceito: nenhuma entra
    assert!(b
        .banco
        .parcelar(
            casa.id,
            campos_do_lancamento(visa.id, -100, "2999-11-01"),
            3
        )
        .is_err());
    // descricao ruim e' recusada antes de gravar
    assert_eq!(
        b.banco.parcelar(
            casa.id,
            CamposLancamento {
                descricao: Some("a\u{7}".to_string()),
                ..campos_do_lancamento(visa.id, -100, "2026-12-01")
            },
            2
        ),
        Err(Erro::Invalido(Invalido::Texto))
    );
    assert_eq!(
        b.banco
            .lancamentos(casa.id, dia("1900-01-01"), dia("2999-12-31")),
        Ok(vec![])
    );
    assert_eq!(b.banco.operacoes().map(|o| o.len()), Ok(2));
}

#[test]
fn excluir_a_compra_exclui_as_parcelas_e_cada_uma_volta() {
    let mut b = bancada();
    let casa = espaco(&mut b.banco, "Casa");
    let visa = cartao(&mut b.banco, casa.id, 28, 5, None);
    let parcelas = b
        .banco
        .parcelar(
            casa.id,
            campos_do_lancamento(visa.id, -9000, "2026-12-01"),
            3,
        )
        .expect("parcelar");
    let grupo = parcelas[0].grupo.expect("grupo");
    // uma parcela excluida antes nao volta junto
    b.banco
        .excluir::<Lancamento>(parcelas[2].id)
        .expect("excluir uma");
    let excluidas = b.banco.excluir_compra(grupo).expect("excluir a compra");
    assert_eq!(excluidas.len(), 2);
    assert!(excluidas.iter().all(|p| p.excluido));
    assert_eq!(b.banco.parcelas(grupo), Ok(vec![]));
    assert_eq!(b.banco.saldo(visa.id, None), Ok(c(0)));
    assert_eq!(b.banco.excluir_compra(grupo), Err(Erro::NaoEncontrado));
    for p in &excluidas {
        b.banco.restaurar::<Lancamento>(p.id).expect("restaurar");
    }
    assert_eq!(b.banco.saldo(visa.id, None), Ok(c(-6000)));
    assert_eq!(b.banco.parcelas(grupo).map(|p| p.len()), Ok(2));
}

#[test]
fn restaurar_a_compra_traz_todas_ou_nenhuma() {
    let mut b = bancada();
    let casa = espaco(&mut b.banco, "Casa");
    let visa = cartao(&mut b.banco, casa.id, 28, 5, None);
    let parcelas = b
        .banco
        .parcelar(
            casa.id,
            campos_do_lancamento(visa.id, -9000, "2026-12-01"),
            3,
        )
        .expect("parcelar");
    let grupo = parcelas[0].grupo.expect("grupo");
    let ids: Vec<Id> = b
        .banco
        .excluir_compra(grupo)
        .expect("excluir a compra")
        .iter()
        .map(|p| p.id)
        .collect();
    let operacoes = b.banco.operacoes().map(|o| o.len());

    // a terceira nao e' parcela: as duas primeiras, ja' restauradas na transacao, voltam a ficar excluidas
    let com_uma_que_falha = [ids[0], ids[1], visa.id];
    assert_eq!(
        b.banco.restaurar_compra(&com_uma_que_falha),
        Err(Erro::NaoEncontrado)
    );
    assert_eq!(b.banco.parcelas(grupo), Ok(vec![]));
    assert_eq!(b.banco.saldo(visa.id, None), Ok(c(0)));
    assert_eq!(b.banco.operacoes().map(|o| o.len()), operacoes);

    let voltaram = b.banco.restaurar_compra(&ids).expect("restaurar a compra");
    assert_eq!(voltaram.len(), 3);
    assert!(voltaram.iter().all(|p| !p.excluido));
    assert_eq!(b.banco.parcelas(grupo).map(|p| p.len()), Ok(3));
    assert_eq!(b.banco.saldo(visa.id, None), Ok(c(-9000)));
}

#[test]
fn as_parcelas_chegam_iguais_em_outro_aparelho() {
    let mut origem = bancada();
    let casa = espaco(&mut origem.banco, "Casa");
    let visa = cartao(&mut origem.banco, casa.id, 28, 5, None);
    origem
        .banco
        .parcelar(
            casa.id,
            campos_do_lancamento(visa.id, -9000, "2026-12-01"),
            3,
        )
        .expect("parcelar");
    let operacoes = origem.banco.operacoes().expect("operacoes");
    let mut destino = bancada();
    assert_eq!(destino.banco.receber(&operacoes), Ok(5));
    let todos = |b: &fin_core::banco::Banco| {
        b.lancamentos(casa.id, dia("1900-01-01"), dia("2999-12-31"))
            .expect("lancamentos")
    };
    assert_eq!(todos(&destino.banco), todos(&origem.banco));
}

#[test]
fn pagamento_cobre_as_faturas_da_mais_velha_para_a_mais_nova() {
    let mut b = bancada();
    let casa = espaco(&mut b.banco, "Casa");
    let visa = cartao(&mut b.banco, casa.id, 28, 5, Some(500_000));
    let corrente = conta(&mut b.banco, casa.id, "Corrente");
    lancamento(&mut b.banco, casa.id, visa.id, -10_000, "2026-12-10");
    lancamento(&mut b.banco, casa.id, visa.id, -5000, "2026-12-28");
    b.banco
        .parcelar(
            casa.id,
            campos_do_lancamento(visa.id, -100_001, "2026-12-20"),
            3,
        )
        .expect("parcelar");
    // estorno: entra positivo e abate da fatura dele
    lancamento(&mut b.banco, casa.id, visa.id, 2000, "2027-01-02");
    use SituacaoDaFatura::{Aberta, Fechada, Paga, Vencida};
    assert_eq!(
        resumo(&b.banco, visa.id, "2026-12-14"),
        [
            ("2027-01".into(), 43_334, 0, 43_334, Aberta),
            ("2027-02".into(), 36_334, 0, 36_334, Aberta),
            ("2027-03".into(), 33_333, 0, 33_333, Aberta),
        ]
    );
    transferencia(
        &mut b.banco,
        casa.id,
        corrente.id,
        visa.id,
        40_000,
        "2027-01-04",
    );
    // na vespera o pagamento de 04/01 esta' so' marcado: nao falta agendar nada dele, mas nada foi pago
    let antes = b.banco.cartao(visa.id, dia("2027-01-03")).expect("cartao");
    let primeira = &antes.faturas[0];
    assert_eq!(
        (primeira.pago, primeira.agendado, primeira.restante),
        (c(0), c(40_000), c(3334))
    );
    assert_eq!(antes.disponivel, Some(c(500_000 - 115_001 + 2000)));
    assert_eq!(
        resumo(&b.banco, visa.id, "2027-01-04"),
        [
            ("2027-01".into(), 43_334, 40_000, 3334, Fechada),
            ("2027-02".into(), 36_334, 0, 36_334, Aberta),
            ("2027-03".into(), 33_333, 0, 33_333, Aberta),
        ]
    );
    assert_eq!(resumo(&b.banco, visa.id, "2027-01-06")[0].4, Vencida);
    let cartao = b.banco.cartao(visa.id, dia("2027-01-06")).expect("cartao");
    assert_eq!(cartao.ciclo.dia_do_fechamento(), 28);
    assert_eq!(cartao.faturas[0].fechamento, dia("2026-12-28"));
    assert_eq!(cartao.faturas[0].vencimento, dia("2027-01-05"));
    // limite menos tudo o que esta' devido, parcelas futuras incluidas: 5.000,00 - 1.133,35 + 20,00 + 400,00
    assert_eq!(
        cartao.disponivel,
        Some(c(500_000 - 115_001 + 2000 + 40_000))
    );

    // o resto da primeira e um pedaco da segunda
    transferencia(
        &mut b.banco,
        casa.id,
        corrente.id,
        visa.id,
        4334,
        "2027-01-06",
    );
    assert_eq!(
        resumo(&b.banco, visa.id, "2027-01-06"),
        [
            ("2027-01".into(), 43_334, 43_334, 0, Paga),
            ("2027-02".into(), 36_334, 1000, 35_334, Aberta),
            ("2027-03".into(), 33_333, 0, 33_333, Aberta),
        ]
    );
    // o dinheiro que sai do cartao para a conta e' divida nova, na fatura do dia dele: a que estava paga segue paga
    transferencia(
        &mut b.banco,
        casa.id,
        visa.id,
        corrente.id,
        1001,
        "2027-01-07",
    );
    assert_eq!(
        resumo(&b.banco, visa.id, "2027-01-07"),
        [
            ("2027-01".into(), 43_334, 43_334, 0, Paga),
            ("2027-02".into(), 37_335, 1000, 36_335, Aberta),
            ("2027-03".into(), 33_333, 0, 33_333, Aberta),
        ]
    );
}

#[test]
fn divida_de_antes_e_credito_de_estorno_contam_na_ordem() {
    let mut b = bancada();
    let casa = espaco(&mut b.banco, "Casa");
    let visa: Conta = b
        .banco
        .criar(
            casa.id,
            CamposConta {
                nome: Some("Cartao".to_string()),
                tipo: Some(fin_core::tipos::TipoConta::Cartao),
                dia_fechamento: Some(Some(10)),
                dia_vencimento: Some(Some(17)),
                saldo_inicial: Some(c(-300)),
                ..Default::default()
            },
        )
        .expect("cartao");
    let corrente = conta(&mut b.banco, casa.id, "Corrente");
    lancamento(&mut b.banco, casa.id, visa.id, -100, "2026-12-01");
    transferencia(
        &mut b.banco,
        casa.id,
        corrente.id,
        visa.id,
        200,
        "2026-12-02",
    );
    use SituacaoDaFatura::{Aberta, Fechada, Paga};
    // o pagamento foi todo para a divida de antes: a fatura de dezembro continua devendo tudo
    assert_eq!(
        resumo(&b.banco, visa.id, "2026-12-12"),
        [
            ("2026-12".into(), 100, 0, 100, Fechada),
            ("2027-01".into(), 0, 0, 0, Aberta),
        ]
    );
    // fatura de janeiro so' com estorno: o credito paga primeiro os 1,00 que faltam da divida de antes e o resto
    // passa para a seguinte
    lancamento(&mut b.banco, casa.id, visa.id, 500, "2026-12-20");
    lancamento(&mut b.banco, casa.id, visa.id, -1000, "2027-01-20");
    assert_eq!(
        resumo(&b.banco, visa.id, "2026-12-12"),
        [
            ("2026-12".into(), 100, 0, 100, Fechada),
            ("2027-01".into(), -500, 0, 0, Aberta),
            ("2027-02".into(), 1000, 400, 600, Aberta),
        ]
    );
    // cartao com credito sobrando de antes: paga sozinho a primeira fatura
    let credito: Conta = b
        .banco
        .alterar(
            visa.id,
            CamposConta {
                saldo_inicial: Some(c(10_000)),
                ..Default::default()
            },
        )
        .expect("credito");
    assert_eq!(credito.saldo_inicial, c(10_000));
    let faturas = resumo(&b.banco, visa.id, "2027-03-01");
    assert_eq!(faturas.len(), 4, "{faturas:?}");
    assert!(faturas.iter().all(|f| f.3 == 0), "{faturas:?}");
    assert!(faturas[..3].iter().all(|f| f.4 == Paga), "{faturas:?}");
    assert_eq!(faturas[3].4, Aberta);
}

#[test]
fn a_fatura_muda_de_situacao_no_dia_do_fechamento_e_no_dia_seguinte_ao_vencimento() {
    use SituacaoDaFatura::{Aberta, Fechada, Vencida};
    let mut b = bancada();
    let casa = espaco(&mut b.banco, "Casa");
    let visa = cartao(&mut b.banco, casa.id, 28, 5, None);
    lancamento(&mut b.banco, casa.id, visa.id, -10_000, "2026-12-10");
    for (hoje, situacao) in [
        ("2026-12-27", Aberta),
        ("2026-12-28", Fechada),
        ("2027-01-05", Fechada),
        ("2027-01-06", Vencida),
    ] {
        let faturas = resumo(&b.banco, visa.id, hoje);
        assert_eq!(
            faturas[0],
            ("2027-01".into(), 10_000, 0, 10_000, situacao),
            "{hoje}"
        );
    }
}

#[test]
fn os_lancamentos_da_fatura_sao_so_os_dela_do_mais_novo_para_o_mais_velho() {
    let mut b = bancada();
    let casa = espaco(&mut b.banco, "Casa");
    let visa = cartao(&mut b.banco, casa.id, 28, 5, None);
    let outro = cartao(&mut b.banco, casa.id, 28, 5, None);
    let corrente = conta(&mut b.banco, casa.id, "Corrente");
    let velho = lancamento(&mut b.banco, casa.id, visa.id, -100, "2026-12-10");
    let novo = lancamento(&mut b.banco, casa.id, visa.id, -200, "2026-12-27");
    let depois = lancamento(&mut b.banco, casa.id, visa.id, -300, "2026-12-28");
    lancamento(&mut b.banco, casa.id, outro.id, -400, "2026-12-10");
    lancamento(&mut b.banco, casa.id, corrente.id, -500, "2026-12-10");
    let da = |mes: &str| -> Vec<Id> {
        b.banco
            .lancamentos_da_fatura(visa.id, m(mes))
            .expect("fatura")
            .iter()
            .map(|l| l.id)
            .collect()
    };
    assert_eq!(da("2027-01"), [novo.id, velho.id]);
    assert_eq!(da("2027-02"), [depois.id]);
    assert!(da("2026-12").is_empty());
    assert_eq!(
        b.banco.lancamentos_da_fatura(corrente.id, m("2027-01")),
        Err(Erro::Fatura)
    );
}

#[test]
fn a_fatura_escolhida_vale_mais_que_a_data_e_a_nao_gravada_sai_da_data() {
    let mut b = bancada();
    let casa = espaco(&mut b.banco, "Casa");
    let visa: Conta = b
        .banco
        .criar(
            casa.id,
            CamposConta {
                nome: Some("Visa".to_string()),
                tipo: Some(fin_core::tipos::TipoConta::Cartao),
                ..Default::default()
            },
        )
        .expect("cartao sem os dias");
    let sem_fatura = lancamento(&mut b.banco, casa.id, visa.id, -100, "2026-12-10");
    assert_eq!(sem_fatura.fatura, None);
    let _: Conta = b
        .banco
        .alterar(
            visa.id,
            CamposConta {
                dia_fechamento: Some(Some(28)),
                dia_vencimento: Some(Some(5)),
                ..Default::default()
            },
        )
        .expect("os dias");
    let movida = lancamento(&mut b.banco, casa.id, visa.id, -200, "2026-12-11");
    let movida: Lancamento = b
        .banco
        .alterar(
            movida.id,
            CamposLancamento {
                fatura: Some(Some(m("2027-03"))),
                ..Default::default()
            },
        )
        .expect("mover");
    let da = |mes: &str| -> Vec<Id> {
        b.banco
            .lancamentos_da_fatura(visa.id, m(mes))
            .expect("fatura")
            .iter()
            .map(|l| l.id)
            .collect()
    };
    assert_eq!(da("2027-01"), [sem_fatura.id]);
    assert!(da("2027-02").is_empty());
    assert_eq!(da("2027-03"), [movida.id]);
}

#[test]
fn faturas_sem_lancamento_trazem_so_a_aberta_do_dia() {
    let mut b = bancada();
    let casa = espaco(&mut b.banco, "Casa");
    let visa = cartao(&mut b.banco, casa.id, 10, 17, Some(100_000));
    assert_eq!(
        resumo(&b.banco, visa.id, "2026-12-10"),
        [("2027-01".into(), 0, 0, 0, SituacaoDaFatura::Aberta)]
    );
    let cartao = b.banco.cartao(visa.id, dia("2026-12-09")).expect("cartao");
    assert_eq!(cartao.faturas[0].mes, m("2026-12"));
    assert_eq!(cartao.disponivel, Some(c(100_000)));
    assert_eq!(cartao.conta, visa);
    let sem_limite = comum::cartao(&mut b.banco, casa.id, 10, 17, None);
    assert_eq!(
        b.banco
            .cartao(sem_limite.id, dia("2026-12-09"))
            .expect("cartao")
            .disponivel,
        None
    );
    assert_eq!(
        b.banco
            .cartao(comum::id_que_nao_existe(), dia("2026-12-09"))
            .map(|_| ()),
        Err(Erro::NaoEncontrado)
    );
}

#[test]
fn cartao_paga_por_conta_viva_que_nao_e_cartao() {
    let mut b = bancada();
    let casa = espaco(&mut b.banco, "Casa");
    let outra_casa = espaco(&mut b.banco, "Outra");
    let visa = cartao(&mut b.banco, casa.id, 10, 17, None);
    let master = cartao(&mut b.banco, casa.id, 12, 20, None);
    let corrente = conta(&mut b.banco, casa.id, "Corrente");
    let de_fora = conta(&mut b.banco, outra_casa.id, "De fora");
    let pagar_com = |b: &mut fin_core::banco::Banco, conta: Id| {
        b.alterar::<CamposConta>(
            visa.id,
            CamposConta {
                conta_pagamento: Some(Some(conta)),
                ..Default::default()
            },
        )
    };
    assert_eq!(
        pagar_com(&mut b.banco, corrente.id).map(|c| c.conta_pagamento),
        Ok(Some(corrente.id))
    );
    assert_eq!(
        pagar_com(&mut b.banco, master.id).map(|_| ()),
        Err(Erro::Referencia)
    );
    assert_eq!(
        pagar_com(&mut b.banco, de_fora.id).map(|_| ()),
        Err(Erro::Referencia)
    );
    assert_eq!(
        pagar_com(&mut b.banco, visa.id).map(|_| ()),
        Err(Erro::Invalido(Invalido::Cartao))
    );
}

#[test]
fn a_conta_que_paga_um_cartao_vivo_nao_se_exclui() {
    let mut b = bancada();
    let casa = espaco(&mut b.banco, "Casa");
    let corrente = conta(&mut b.banco, casa.id, "Corrente");
    let visa = cartao(&mut b.banco, casa.id, 10, 17, None);
    b.banco
        .alterar::<CamposConta>(
            visa.id,
            CamposConta {
                conta_pagamento: Some(Some(corrente.id)),
                ..Default::default()
            },
        )
        .expect("pagar com a corrente");
    assert_eq!(
        b.banco.excluir::<Conta>(corrente.id).map(|_| ()),
        Err(Erro::EmUso)
    );
    // o cartao continua alteravel
    assert!(b
        .banco
        .alterar::<CamposConta>(
            visa.id,
            CamposConta {
                nome: Some("Visa nova".to_string()),
                ..Default::default()
            },
        )
        .is_ok());
    // sem o cartao, a conta sai
    b.banco.excluir::<Conta>(visa.id).expect("excluir o cartao");
    assert!(b.banco.excluir::<Conta>(corrente.id).is_ok());
}

#[test]
fn pagamento_marcado_para_depois_nao_paga_a_fatura_vencida() {
    use SituacaoDaFatura::{Aberta, Paga, Vencida};
    let mut b = bancada();
    let casa = espaco(&mut b.banco, "Casa").id;
    let corrente = conta(&mut b.banco, casa, "Corrente").id;
    let visa = cartao(&mut b.banco, casa, 10, 20, Some(100_000)).id;
    lancamento(&mut b.banco, casa, visa, -5000, "2026-12-05");
    lancamento(&mut b.banco, casa, visa, -3000, "2026-12-15");
    transferencia(&mut b.banco, casa, corrente, visa, 6000, "2027-02-05");
    // venceu em 20/12; o dinheiro so' sai em 05/02: ate' la' ela esta' vencida, com o pagamento marcado
    let ver = |hoje: &str| {
        let cartao = b.banco.cartao(visa, dia(hoje)).expect("cartao");
        let faturas: Vec<_> = cartao
            .faturas
            .iter()
            .take(2)
            .map(|f| (f.pago, f.agendado, f.restante, f.situacao))
            .collect();
        (faturas, cartao.disponivel)
    };
    assert_eq!(
        ver("2026-12-31"),
        (
            vec![
                (c(0), c(5000), c(0), Vencida),
                (c(0), c(1000), c(2000), Aberta)
            ],
            Some(c(92_000))
        )
    );
    assert_eq!(
        ver("2027-02-05"),
        (
            vec![
                (c(5000), c(0), c(0), Paga),
                (c(1000), c(0), c(2000), Vencida)
            ],
            Some(c(98_000))
        )
    );
}

#[test]
fn o_que_sai_do_cartao_por_transferencia_entra_na_fatura_do_dia_dele() {
    let mut b = bancada();
    let casa = espaco(&mut b.banco, "Casa").id;
    let corrente = conta(&mut b.banco, casa, "Corrente").id;
    let visa = cartao(&mut b.banco, casa, 10, 20, None).id;
    lancamento(&mut b.banco, casa, visa, -10_000, "2026-12-05");
    transferencia(&mut b.banco, casa, corrente, visa, 10_000, "2026-12-30");
    transferencia(&mut b.banco, casa, visa, corrente, 3000, "2027-01-01");
    // na vespera do saque ou depois dele: dezembro segue paga, e janeiro deve o saque
    for hoje in ["2026-12-31", "2027-01-01", "2027-01-25"] {
        let faturas: Vec<_> = b
            .banco
            .cartao(visa, dia(hoje))
            .expect("cartao")
            .faturas
            .iter()
            .take(2)
            .map(|f| {
                let mes = f.mes.to_string();
                (mes, f.valor, f.transferido, f.pago, f.restante)
            })
            .collect();
        assert_eq!(
            faturas,
            [
                ("2026-12".to_string(), c(10_000), c(0), c(10_000), c(0)),
                ("2027-01".to_string(), c(3000), c(3000), c(0), c(3000))
            ],
            "{hoje}"
        );
    }
}

#[test]
fn a_compra_do_cartao_que_virou_corrente_ainda_se_edita_exclui_e_restaura() {
    let mut b = bancada();
    let casa = espaco(&mut b.banco, "Casa").id;
    let visa = cartao(&mut b.banco, casa, 10, 17, None).id;
    let editada = lancamento(&mut b.banco, casa, visa, -5000, "2026-12-05");
    let excluida = lancamento(&mut b.banco, casa, visa, -700, "2026-12-06");
    assert_eq!(editada.fatura, Some(m("2026-12")));
    b.banco
        .alterar::<CamposConta>(
            visa,
            CamposConta {
                tipo: Some(TipoConta::Corrente),
                dia_fechamento: Some(None),
                dia_vencimento: Some(None),
                ..Default::default()
            },
        )
        .expect("virar corrente");
    // a fatura nao diz mais nada: sai na primeira edicao, e o resto da compra fica
    let nova: Lancamento = b
        .banco
        .alterar(
            editada.id,
            CamposLancamento {
                descricao: Some("Padaria".to_string()),
                ..Default::default()
            },
        )
        .expect("editar");
    assert_eq!((nova.fatura, nova.valor), (None, editada.valor));
    b.banco
        .excluir::<Lancamento>(excluida.id)
        .expect("excluir a compra");
    let de_volta: Lancamento = b.banco.restaurar(excluida.id).expect("restaurar");
    assert_eq!((de_volta.fatura, de_volta.excluido), (None, false));
    // a fatura pedida de proposito fora do cartao continua recusada
    assert_eq!(
        b.banco.alterar::<CamposLancamento>(
            editada.id,
            CamposLancamento {
                fatura: Some(Some(m("2026-12"))),
                ..Default::default()
            },
        ),
        Err(Erro::Fatura)
    );
}

#[test]
fn a_conta_que_guarda_meta_ou_paga_cartao_nao_vira_cartao() {
    let mut b = bancada();
    let casa = espaco(&mut b.banco, "Casa").id;
    let visa = cartao(&mut b.banco, casa, 10, 17, None).id;
    let pagadora = conta(&mut b.banco, casa, "Corrente").id;
    let reserva = conta(&mut b.banco, casa, "Reserva").id;
    b.banco
        .alterar::<CamposConta>(
            visa,
            CamposConta {
                conta_pagamento: Some(Some(pagadora)),
                ..Default::default()
            },
        )
        .expect("a corrente paga o cartao");
    let meta: Objetivo = b
        .banco
        .criar(
            casa,
            CamposObjetivo {
                nome: Some("Viagem".to_string()),
                alvo: Some(c(100_000)),
                inicio: Some(m("2026-12")),
                prazo: Some(m("2027-12")),
                conta: Some(reserva),
                ..Default::default()
            },
        )
        .expect("meta");
    let virar = |b: &mut fin_core::banco::Banco, conta: Id| {
        b.alterar::<CamposConta>(
            conta,
            CamposConta {
                tipo: Some(TipoConta::Cartao),
                dia_fechamento: Some(Some(5)),
                dia_vencimento: Some(Some(12)),
                ..Default::default()
            },
        )
        .map(|_| ())
    };
    assert_eq!(virar(&mut b.banco, pagadora), Err(Erro::TipoDaConta));
    assert_eq!(virar(&mut b.banco, reserva), Err(Erro::TipoDaConta));
    assert_eq!(Erro::TipoDaConta.codigo(), "conta.tipo");
    // outro tipo que nao e' cartao pode, e o cartao que ja' e' cartao continua alteravel
    assert!(b
        .banco
        .alterar::<CamposConta>(
            reserva,
            CamposConta {
                tipo: Some(TipoConta::Poupanca),
                ..Default::default()
            },
        )
        .is_ok());
    assert_eq!(virar(&mut b.banco, visa), Ok(()));
    // sem a meta e sem o cartao, as duas podem
    b.banco
        .excluir::<Objetivo>(meta.id)
        .expect("excluir a meta");
    b.banco.excluir::<Conta>(visa).expect("excluir o cartao");
    assert_eq!(virar(&mut b.banco, reserva), Ok(()));
    assert_eq!(virar(&mut b.banco, pagadora), Ok(()));
}
