// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Contas de calendario: dias corridos, dia da semana, somar dias e meses, e o mes inteiro.
//!
//! Os numeros esperados foram tirados de outra implementacao do calendario gregoriano, nao deste codigo.

use fin_tipos::{Data, Invalido, Mes};

fn d(texto: &str) -> Data {
    Data::de_iso(texto).expect("data do teste")
}

fn m(texto: &str) -> Mes {
    Mes::de_iso(texto).expect("mes do teste")
}

#[test]
fn dias_corridos_e_dia_da_semana_conferem_com_o_calendario() {
    for (data, dias, semana) in [
        ("1970-01-01", 0, 4),
        ("2000-03-01", 11_017, 3),
        ("1900-01-01", -25_567, 1),
        ("2999-12-31", 376_199, 2),
        ("2026-12-14", 20_801, 1),
        ("2024-02-29", 19_782, 4),
    ] {
        assert_eq!(d(data).dias_corridos(), dias, "{data}");
        assert_eq!(d(data).dia_da_semana(), semana, "{data}");
        assert_eq!(Data::de_dias_corridos(dias), Ok(d(data)), "{data}");
    }
}

#[test]
fn todo_dia_aceito_vai_e_volta_e_o_seguinte_e_mais_um() {
    let mut dia = d("1900-01-01");
    let mut dias = dia.dias_corridos();
    let mut semana = dia.dia_da_semana();
    while dia < d("2999-12-31") {
        let seguinte = dia.somar_dias(1).expect("dia seguinte");
        assert!(seguinte > dia);
        assert_eq!(seguinte.dias_corridos(), dias + 1, "{seguinte}");
        assert_eq!(seguinte.dia_da_semana(), (semana + 1) % 7, "{seguinte}");
        assert_eq!(Data::de_dias_corridos(dias + 1), Ok(seguinte));
        dia = seguinte;
        dias += 1;
        semana = (semana + 1) % 7;
    }
    assert_eq!(dias, 376_199);
}

#[test]
fn somar_dias_vira_mes_e_ano_e_para_nos_anos_aceitos() {
    assert_eq!(d("2026-12-31").somar_dias(1), Ok(d("2027-01-01")));
    assert_eq!(d("2027-01-01").somar_dias(-1), Ok(d("2026-12-31")));
    assert_eq!(d("2024-02-28").somar_dias(1), Ok(d("2024-02-29")));
    assert_eq!(d("2026-02-28").somar_dias(1), Ok(d("2026-03-01")));
    assert_eq!(d("2026-01-01").somar_dias(365), Ok(d("2027-01-01")));
    assert_eq!(d("2024-01-01").somar_dias(365), Ok(d("2024-12-31")));
    assert_eq!(d("2026-05-05").somar_dias(0), Ok(d("2026-05-05")));
    assert_eq!(d("2999-12-31").somar_dias(1), Err(Invalido::Data));
    assert_eq!(d("1900-01-01").somar_dias(-1), Err(Invalido::Data));
    assert_eq!(d("2026-01-01").somar_dias(i64::MAX), Err(Invalido::Data));
    assert_eq!(Data::de_dias_corridos(-800_000), Err(Invalido::Data));
    assert_eq!(Data::de_dias_corridos(i64::MIN / 2), Err(Invalido::Data));
    // perto do maximo do i64 a conta do calendario nao pode estourar
    assert_eq!(Data::de_dias_corridos(i64::MAX), Err(Invalido::Data));
    let ate_o_maximo = i64::MAX - d("2026-01-01").dias_corridos();
    assert_eq!(
        d("2026-01-01").somar_dias(ate_o_maximo),
        Err(Invalido::Data)
    );
}

#[test]
fn dias_ate_conta_para_frente_e_para_tras() {
    assert_eq!(d("2026-12-14").dias_ate(d("2026-12-25")), 11);
    assert_eq!(d("2026-12-25").dias_ate(d("2026-12-14")), -11);
    assert_eq!(d("2024-02-01").dias_ate(d("2024-03-01")), 29);
    assert_eq!(d("2026-02-01").dias_ate(d("2026-03-01")), 28);
    assert_eq!(d("2026-03-01").dias_ate(d("2026-03-01")), 0);
}

#[test]
fn somar_meses_cai_no_ultimo_dia_quando_o_dia_nao_existe() {
    for (de, meses, ate) in [
        ("2026-01-31", 1, "2026-02-28"),
        ("2024-01-31", 1, "2024-02-29"),
        ("2026-03-31", -1, "2026-02-28"),
        ("2026-05-31", 1, "2026-06-30"),
        ("2026-12-15", 1, "2027-01-15"),
        ("2027-01-15", -1, "2026-12-15"),
        ("2026-01-15", -13, "2024-12-15"),
        ("2024-02-29", 12, "2025-02-28"),
        ("2024-02-29", 48, "2028-02-29"),
        ("2026-08-31", 0, "2026-08-31"),
    ] {
        assert_eq!(d(de).somar_meses(meses), Ok(d(ate)), "{de} {meses:+}");
    }
    assert_eq!(d("2999-12-01").somar_meses(1), Err(Invalido::Data));
    assert_eq!(d("1900-01-31").somar_meses(-1), Err(Invalido::Data));
    assert_eq!(d("2026-01-01").somar_meses(i32::MAX), Err(Invalido::Data));
    assert_eq!(d("2026-01-01").somar_meses(i32::MIN), Err(Invalido::Data));
}

#[test]
fn mes_le_escreve_e_recusa() {
    let mes = m("2026-12");
    assert_eq!((mes.ano(), mes.mes()), (2026, 12));
    assert_eq!(mes.to_string(), "2026-12");
    assert_eq!(
        Mes::novo(1900, 1).map(|m| m.to_string()),
        Ok("1900-01".into())
    );
    assert_eq!(d("2026-07-19").mes_inteiro(), m("2026-07"));
    for texto in [
        "2026-13", "2026-00", "2026-1", "2026/01", "20260-1", "1899-12", "3000-01", "2026-1a", "",
        "2026-012",
    ] {
        assert_eq!(Mes::de_iso(texto), Err(Invalido::Data), "{texto:?}");
    }
    assert_eq!(Mes::novo(2026, 0), Err(Invalido::Data));
    assert_eq!(Mes::novo(2026, 13), Err(Invalido::Data));
    let json = serde_json::to_string(&mes).expect("json");
    assert_eq!(json, "\"2026-12\"");
    assert_eq!(serde_json::from_str::<Mes>(&json).expect("volta"), mes);
    assert!(serde_json::from_str::<Mes>("\"2026-13\"").is_err());
}

#[test]
fn mes_soma_compara_e_da_os_dias() {
    assert_eq!(m("2026-12").somar(1), Ok(m("2027-01")));
    assert_eq!(m("2026-01").somar(-1), Ok(m("2025-12")));
    assert_eq!(m("2026-05").somar(24), Ok(m("2028-05")));
    assert_eq!(m("2026-05").somar(-13), Ok(m("2025-04")));
    assert_eq!(m("2026-05").somar(0), Ok(m("2026-05")));
    assert_eq!(m("2999-12").somar(1), Err(Invalido::Data));
    assert_eq!(m("1900-01").somar(-1), Err(Invalido::Data));
    assert_eq!(m("2026-11").meses_ate(m("2027-02")), 3);
    assert_eq!(m("2027-02").meses_ate(m("2026-11")), -3);
    assert!(m("2026-12") < m("2027-01"));
    assert!(m("2027-01") < m("2027-02"));
    assert_eq!(m("2026-02").dia(31), d("2026-02-28"));
    assert_eq!(m("2024-02").dia(30), d("2024-02-29"));
    assert_eq!(m("2026-04").dia(31), d("2026-04-30"));
    assert_eq!(m("2026-04").dia(0), d("2026-04-01"));
    assert_eq!(m("2026-04").dia(15), d("2026-04-15"));
    assert_eq!(m("2026-02").primeiro_dia(), d("2026-02-01"));
    assert_eq!(m("2026-02").ultimo_dia(), d("2026-02-28"));
    assert_eq!(m("2026-12").ultimo_dia(), d("2026-12-31"));
}
