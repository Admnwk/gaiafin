// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! O ciclo do cartao: a fatura de cada compra, o fechamento e o vencimento, nas viradas de mes e de ano.

use fin_tipos::{Ciclo, Data, Invalido, Mes};

fn d(texto: &str) -> Data {
    Data::de_iso(texto).expect("data do teste")
}

fn m(texto: &str) -> Mes {
    Mes::de_iso(texto).expect("mes do teste")
}

fn ciclo(fechamento: u8, vencimento: u8) -> Ciclo {
    Ciclo::novo(fechamento, vencimento).expect("ciclo do teste")
}

#[test]
fn ciclo_recusa_dia_fora_e_dias_iguais() {
    for (fechamento, vencimento) in [(0, 5), (5, 0), (32, 5), (5, 32), (5, 5), (31, 31)] {
        assert_eq!(
            Ciclo::novo(fechamento, vencimento),
            Err(Invalido::Ciclo),
            "{fechamento} {vencimento}"
        );
    }
    let c = ciclo(31, 1);
    assert_eq!((c.dia_do_fechamento(), c.dia_do_vencimento()), (31, 1));
    assert_eq!(ciclo(1, 31).dia_do_vencimento(), 31);
}

#[test]
fn vence_no_mesmo_mes_do_fechamento() {
    let c = ciclo(10, 17);
    for (compra, fatura) in [
        ("2026-03-01", "2026-03"),
        ("2026-03-09", "2026-03"),
        // no dia do fechamento a compra ja' vai para a fatura seguinte
        ("2026-03-10", "2026-04"),
        ("2026-03-31", "2026-04"),
        ("2026-12-09", "2026-12"),
        ("2026-12-10", "2027-01"),
    ] {
        assert_eq!(c.fatura_da_compra(d(compra)), Ok(m(fatura)), "{compra}");
    }
    assert_eq!(c.fechamento(m("2026-04")), Ok(d("2026-04-10")));
    assert_eq!(c.vencimento(m("2026-04")), d("2026-04-17"));
    assert_eq!(c.fechamento(m("2027-01")), Ok(d("2027-01-10")));
}

#[test]
fn vence_no_mes_seguinte_ao_fechamento_e_vira_o_ano() {
    let c = ciclo(28, 5);
    for (compra, fatura) in [
        ("2026-03-27", "2026-04"),
        ("2026-03-28", "2026-05"),
        ("2026-12-27", "2027-01"),
        ("2026-12-28", "2027-02"),
        ("2026-12-31", "2027-02"),
        ("2027-01-01", "2027-02"),
        ("2026-11-28", "2027-01"),
    ] {
        assert_eq!(c.fatura_da_compra(d(compra)), Ok(m(fatura)), "{compra}");
    }
    assert_eq!(c.fechamento(m("2027-01")), Ok(d("2026-12-28")));
    assert_eq!(c.vencimento(m("2027-01")), d("2027-01-05"));
    assert_eq!(c.fechamento(m("2027-03")), Ok(d("2027-02-28")));
}

#[test]
fn fechamento_em_dia_que_o_mes_nao_tem_cai_no_ultimo() {
    let c = ciclo(31, 10);
    assert_eq!(c.fatura_da_compra(d("2026-02-27")), Ok(m("2026-03")));
    assert_eq!(c.fatura_da_compra(d("2026-02-28")), Ok(m("2026-04")));
    assert_eq!(c.fatura_da_compra(d("2024-02-28")), Ok(m("2024-03")));
    assert_eq!(c.fatura_da_compra(d("2024-02-29")), Ok(m("2024-04")));
    assert_eq!(c.fatura_da_compra(d("2026-04-29")), Ok(m("2026-05")));
    assert_eq!(c.fatura_da_compra(d("2026-04-30")), Ok(m("2026-06")));
    assert_eq!(c.fechamento(m("2026-03")), Ok(d("2026-02-28")));
    assert_eq!(c.fechamento(m("2026-05")), Ok(d("2026-04-30")));
}

/// Os dois dias caem no ultimo do mes: a fatura fecha na vespera, para nao vencer no dia em que fecha. A compra da
/// vespera ja' e' da seguinte.
#[test]
fn no_mes_curto_a_fatura_nao_vence_no_dia_em_que_fecha() {
    for (fecha, vence, mes, fechamento, vencimento) in [
        (30, 31, "2026-02", "2026-02-27", "2026-02-28"),
        (29, 30, "2026-02", "2026-02-27", "2026-02-28"),
        (28, 31, "2026-02", "2026-02-27", "2026-02-28"),
        (30, 31, "2028-02", "2028-02-28", "2028-02-29"),
        (30, 31, "2026-04", "2026-04-29", "2026-04-30"),
        // cabe no mes: nada muda
        (28, 31, "2028-02", "2028-02-28", "2028-02-29"),
        (30, 31, "2026-03", "2026-03-30", "2026-03-31"),
    ] {
        let c = ciclo(fecha, vence);
        assert_eq!(
            (c.fechamento(m(mes)), c.vencimento(m(mes))),
            (Ok(d(fechamento)), d(vencimento)),
            "{fecha}/{vence} {mes}"
        );
    }
    // vence so' no mes seguinte: fecha no ultimo dia, sem antecipar
    let longo = ciclo(31, 30);
    assert_eq!(longo.fechamento(m("2026-05")), Ok(d("2026-04-30")));
    assert_eq!(longo.vencimento(m("2026-05")), d("2026-05-30"));
    assert_eq!(longo.fatura_da_compra(d("2026-04-29")), Ok(m("2026-05")));
    assert_eq!(ciclo(30, 29).fechamento(m("2026-03")), Ok(d("2026-02-28")));
    let c = ciclo(30, 31);
    assert_eq!(c.fatura_da_compra(d("2026-02-26")), Ok(m("2026-02")));
    assert_eq!(c.fatura_da_compra(d("2026-02-27")), Ok(m("2026-03")));
}

#[test]
fn fora_dos_anos_aceitos_e_recusado() {
    assert_eq!(
        ciclo(10, 5).fatura_da_compra(d("2999-12-20")),
        Err(Invalido::Data)
    );
    assert_eq!(ciclo(10, 5).fechamento(m("1900-01")), Err(Invalido::Data));
    assert_eq!(ciclo(10, 17).fechamento(m("1900-01")), Ok(d("1900-01-10")));
}

/// Em todo ciclo possivel e todo dia de tres anos, a compra cai entre o fechamento da fatura anterior (entra) e o
/// da propria (nao entra), e a fatura vence depois de fechar.
#[test]
fn toda_compra_cai_dentro_do_periodo_da_sua_fatura() {
    for fechamento in 1..=31 {
        for vencimento in (1..=31).filter(|v| *v != fechamento) {
            let c = ciclo(fechamento, vencimento);
            // 2028 e' bissexto
            let mut dia = d("2026-01-01");
            while dia <= d("2028-12-31") {
                let fatura = c.fatura_da_compra(dia).expect("fatura");
                let abre = c
                    .fechamento(fatura.somar(-1).expect("anterior"))
                    .expect("abre");
                let fecha = c.fechamento(fatura).expect("fecha");
                assert!(
                    abre <= dia && dia < fecha,
                    "{fechamento}/{vencimento} {dia}"
                );
                let vence = c.vencimento(fatura);
                assert!(vence > fecha, "{fechamento}/{vencimento} {fatura}");
                assert!(
                    fecha.dias_ate(vence) <= 31,
                    "{fechamento}/{vencimento} {fatura}"
                );
                dia = dia.somar_dias(1).expect("dia seguinte");
            }
        }
    }
}
