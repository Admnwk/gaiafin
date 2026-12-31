// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! O saldo projetado: o que esta' marcado para vir, dia a dia. Os valores esperados foram somados a mao.

mod comum;

use comum::{bancada, c, cartao, conta, dia, espaco, lancamento, transferencia};
use fin_core::tipos::{CamposConta, CamposRecorrencia, Conta, Frequencia, Id, TipoConta};
use fin_core::PROJECAO_MAXIMA_DIAS;

fn fixa(
    banco: &mut fin_core::banco::Banco,
    espaco: Id,
    conta: Id,
    centavos: i64,
    dia_do_mes: u8,
    inicio: &str,
) {
    banco
        .criar::<CamposRecorrencia>(
            espaco,
            CamposRecorrencia {
                conta: Some(conta),
                valor: Some(c(centavos)),
                frequencia: Some(Frequencia::Mensal),
                dia: Some(Some(dia_do_mes)),
                inicio: Some(dia(inicio)),
                ..Default::default()
            },
        )
        .expect("fixa");
}

#[test]
fn o_futuro_soma_agendados_fixas_e_faturas_no_vencimento() {
    let mut b = bancada();
    let casa = espaco(&mut b.banco, "Casa").id;
    let corrente: Conta = b
        .banco
        .criar(
            casa,
            CamposConta {
                nome: Some("Corrente".to_string()),
                tipo: Some(TipoConta::Corrente),
                saldo_inicial: Some(c(100_000)),
                ..Default::default()
            },
        )
        .expect("corrente");
    let poupanca = conta(&mut b.banco, casa, "Poupanca");
    let visa = cartao(&mut b.banco, casa, 28, 5, None);

    // agendado na corrente e transferencia entre contas de caixa (nao muda o total)
    lancamento(&mut b.banco, casa, corrente.id, -20_000, "2026-12-20");
    transferencia(
        &mut b.banco,
        casa,
        corrente.id,
        poupanca.id,
        5000,
        "2026-12-18",
    );
    // aluguel: as de novembro e dezembro estao atrasadas e contam hoje; a de janeiro, no dia 5
    fixa(&mut b.banco, casa, corrente.id, -50_000, 5, "2026-11-05");
    // assinatura no cartao: a de 15/12 entra na fatura de janeiro; a de 15/01 vence em fevereiro, fora do periodo
    fixa(&mut b.banco, casa, visa.id, -3990, 15, "2026-12-15");
    // compra no cartao e pagamento agendado de parte da fatura
    lancamento(&mut b.banco, casa, visa.id, -10_000, "2026-12-10");
    transferencia(&mut b.banco, casa, corrente.id, visa.id, 5000, "2027-01-04");
    // compra de hoje para tras na corrente ja' esta' no saldo de hoje
    lancamento(&mut b.banco, casa, corrente.id, -1000, "2026-12-14");

    let projecao = b
        .banco
        .projecao(casa, dia("2026-12-14"), dia("2027-01-05"))
        .expect("projecao");
    assert_eq!(projecao.len(), 23);
    assert_eq!(projecao[0].data, dia("2026-12-14"));
    assert_eq!(projecao[22].data, dia("2027-01-05"));
    let no = |data: &str| {
        projecao
            .iter()
            .find(|d| d.data == dia(data))
            .map(|d| {
                (
                    d.entradas.centavos(),
                    d.saidas.centavos(),
                    d.saldo.centavos(),
                )
            })
            .expect("dia")
    };
    // 1.000,00 - 10,00 de hoje; menos os dois alugueis atrasados (o de novembro tambem: ninguem pagou)
    assert_eq!(no("2026-12-14"), (0, -100_000, -1000));
    assert_eq!(no("2026-12-15"), (0, 0, -1000));
    assert_eq!(no("2026-12-18"), (0, 0, -1000));
    assert_eq!(no("2026-12-20"), (0, -20_000, -21_000));
    assert_eq!(no("2027-01-04"), (0, -5000, -26_000));
    // aluguel de janeiro e o resto da fatura: 100,00 - 50,00 pagos + 39,90 da assinatura
    assert_eq!(no("2027-01-05"), (0, -50_000 - 8990, -26_000 - 58_990));
    // o saldo de cada dia e' o do anterior mais o que entrou e saiu
    for par in projecao.windows(2) {
        assert_eq!(
            par[1].saldo.centavos(),
            par[0].saldo.centavos() + par[1].entradas.centavos() + par[1].saidas.centavos()
        );
    }
}

#[test]
fn salario_entra_e_cartao_sem_dias_fica_de_fora() {
    let mut b = bancada();
    let casa = espaco(&mut b.banco, "Casa").id;
    let corrente = conta(&mut b.banco, casa, "Corrente");
    let sem_dias: Conta = b
        .banco
        .criar(
            casa,
            CamposConta {
                nome: Some("Sem dias".to_string()),
                tipo: Some(TipoConta::Cartao),
                ..Default::default()
            },
        )
        .expect("cartao");
    fixa(&mut b.banco, casa, corrente.id, 300_000, 31, "2026-01-31");
    fixa(&mut b.banco, casa, sem_dias.id, -100, 20, "2026-12-01");
    lancamento(&mut b.banco, casa, sem_dias.id, -7000, "2026-12-20");
    // transferencia do cartao para a conta (saque) entra no caixa
    transferencia(
        &mut b.banco,
        casa,
        sem_dias.id,
        corrente.id,
        2000,
        "2026-12-22",
    );
    b.banco
        .confirmar(
            b.banco.recorrencias(casa).expect("fixas")[0].id,
            fin_core::tipos::Competencia::Mes(fin_core::tipos::Mes::novo(2026, 11).expect("mes")),
            Default::default(),
        )
        .expect("novembro pago");
    let projecao = b
        .banco
        .projecao(casa, dia("2026-12-14"), dia("2027-01-31"))
        .expect("projecao");
    let fim = projecao.last().expect("fim");
    // 3.000,00 de novembro ja' no saldo; dezembro e janeiro previstos; o saque de 20,00
    assert_eq!(fim.saldo, c(300_000 + 300_000 + 300_000 + 2000));
    let entradas: i64 = projecao.iter().map(|d| d.entradas.centavos()).sum();
    let saidas: i64 = projecao.iter().map(|d| d.saidas.centavos()).sum();
    assert_eq!((entradas, saidas), (602_000, 0));
    let dez31 = projecao
        .iter()
        .find(|d| d.data == dia("2026-12-31"))
        .expect("31");
    assert_eq!(dez31.entradas, c(300_000));
}

#[test]
fn limites_do_periodo() {
    let mut b = bancada();
    let casa = espaco(&mut b.banco, "Casa").id;
    let corrente = conta(&mut b.banco, casa, "Corrente");
    lancamento(&mut b.banco, casa, corrente.id, 1000, "2026-12-01");
    assert_eq!(
        b.banco.projecao(casa, dia("2026-12-14"), dia("2026-12-13")),
        Ok(vec![])
    );
    let um = b
        .banco
        .projecao(casa, dia("2026-12-14"), dia("2026-12-14"))
        .expect("um dia");
    assert_eq!(um.len(), 1);
    assert_eq!(um[0].saldo, c(1000));
    let longe = b
        .banco
        .projecao(casa, dia("2026-12-14"), dia("2999-12-31"))
        .expect("longe");
    assert_eq!(
        longe.len(),
        usize::try_from(PROJECAO_MAXIMA_DIAS + 1).expect("cabe")
    );
    assert_eq!(
        longe.last().map(|d| d.data),
        Some(
            dia("2026-12-14")
                .somar_dias(PROJECAO_MAXIMA_DIAS)
                .expect("dia")
        )
    );
}

#[test]
fn credito_na_fatura_nao_vira_entrada_de_caixa() {
    let mut b = bancada();
    let casa = espaco(&mut b.banco, "Casa").id;
    conta(&mut b.banco, casa, "Corrente");
    let visa = cartao(&mut b.banco, casa, 28, 5, None);
    // estorno mensal no cartao: a de 15/12 abate a fatura de janeiro (vence 05/01, dentro do periodo), que fica
    // com credito; nao ha o que pagar nem o que receber no caixa
    fixa(&mut b.banco, casa, visa.id, 2000, 15, "2026-12-15");
    let dias = b
        .banco
        .projecao(casa, dia("2026-12-14"), dia("2027-01-31"))
        .expect("projecao");
    assert_eq!(dias.len(), 49);
    let mexeu: Vec<_> = dias
        .iter()
        .filter(|d| d.entradas != c(0) || d.saidas != c(0) || d.saldo != c(0))
        .map(|d| d.data.to_string())
        .collect();
    assert_eq!(mexeu, Vec::<String>::new());
}

#[test]
fn entrada_atrasada_nao_pesa_e_saida_atrasada_pesa() {
    let mut b = bancada();
    let casa = espaco(&mut b.banco, "Casa").id;
    let corrente = conta(&mut b.banco, casa, "Corrente");
    // salario todo dia 5 e luz todo dia 10, desde outubro, nunca confirmados
    fixa(&mut b.banco, casa, corrente.id, 300_000, 5, "2026-10-05");
    fixa(&mut b.banco, casa, corrente.id, -20_000, 10, "2026-10-10");
    let projecao = b
        .banco
        .projecao(casa, dia("2026-12-14"), dia("2027-01-31"))
        .expect("projecao");
    // hoje: as tres luzes atrasadas saem; os tres salarios atrasados nao entram
    let hoje = projecao.first().expect("hoje");
    assert_eq!(
        (
            hoje.entradas.centavos(),
            hoje.saidas.centavos(),
            hoje.saldo.centavos()
        ),
        (0, -60_000, -60_000)
    );
    // o de janeiro, que ainda nao venceu, entra no dia dele
    let jan5 = projecao
        .iter()
        .find(|d| d.data == dia("2027-01-05"))
        .expect("05/01");
    assert_eq!(jan5.entradas, c(300_000));
}

/// (dia, saida) de cada dia com saida, em centavos.
fn saidas(b: &comum::Bancada, casa: Id, hoje: &str, ate: &str) -> Vec<(String, i64)> {
    b.banco
        .projecao(casa, dia(hoje), dia(ate))
        .expect("projecao")
        .iter()
        .filter(|d| d.saidas != c(0))
        .map(|d| (d.data.to_string(), d.saidas.centavos()))
        .collect()
}

#[test]
fn o_credito_do_cartao_cobre_a_conta_fixa_antes_de_sair_dinheiro() {
    let mut b = bancada();
    let casa = espaco(&mut b.banco, "Casa").id;
    let corrente = conta(&mut b.banco, casa, "Corrente").id;
    let visa = cartao(&mut b.banco, casa, 10, 20, None).id;
    transferencia(&mut b.banco, casa, corrente, visa, 12_000, "2026-12-01");
    fixa(&mut b.banco, casa, visa, -5000, 5, "2027-01-05");
    // R$ 120 de credito cobrem janeiro, fevereiro e R$ 20 de marco
    assert_eq!(
        saidas(&b, casa, "2026-12-31", "2027-04-30"),
        [
            ("2027-03-20".to_string(), -3000),
            ("2027-04-20".to_string(), -5000)
        ]
    );
}

#[test]
fn o_pagamento_marcado_sai_no_dia_dele_e_nao_de_novo_no_vencimento() {
    let mut b = bancada();
    let casa = espaco(&mut b.banco, "Casa").id;
    let corrente = conta(&mut b.banco, casa, "Corrente").id;
    let visa = cartao(&mut b.banco, casa, 10, 20, None).id;
    lancamento(&mut b.banco, casa, visa, -5000, "2026-12-05");
    transferencia(&mut b.banco, casa, corrente, visa, 4000, "2027-01-15");
    assert_eq!(
        saidas(&b, casa, "2026-12-31", "2027-02-28"),
        [
            ("2026-12-31".to_string(), -1000),
            ("2027-01-15".to_string(), -4000)
        ]
    );
}

#[test]
fn a_saida_marcada_do_cartao_volta_a_sair_do_caixa_na_fatura_dela() {
    let mut b = bancada();
    let casa = espaco(&mut b.banco, "Casa").id;
    let corrente = conta(&mut b.banco, casa, "Corrente").id;
    let visa = cartao(&mut b.banco, casa, 10, 20, None).id;
    transferencia(&mut b.banco, casa, visa, corrente, 3000, "2027-01-05");
    // na vespera do saque, no dia e depois, o fim e' o mesmo: o que entrou sai na fatura
    for hoje in ["2027-01-04", "2027-01-05", "2027-01-06"] {
        let dias = b
            .banco
            .projecao(casa, dia(hoje), dia("2027-02-28"))
            .expect("projecao");
        assert_eq!(dias.last().map(|d| d.saldo), Some(c(0)), "{hoje}");
        assert_eq!(
            saidas(&b, casa, hoje, "2027-02-28"),
            [("2027-01-20".to_string(), -3000)],
            "{hoje}"
        );
    }
}
