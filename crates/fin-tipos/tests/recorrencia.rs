// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A regra da conta fixa: as datas que ela gera, a competencia de cada uma e as viradas de mes e de ano.

use fin_tipos::{Competencia, Data, Frequencia, Invalido, Mes, Ocorrencia, Regra};

fn d(texto: &str) -> Data {
    Data::de_iso(texto).expect("data do teste")
}

fn m(texto: &str) -> Mes {
    Mes::de_iso(texto).expect("mes do teste")
}

fn regra(frequencia: Frequencia, intervalo: u8, dia: Option<u8>, inicio: &str) -> Regra {
    Regra {
        frequencia,
        intervalo,
        dia,
        inicio: d(inicio),
        fim: None,
    }
}

fn datas(r: &Regra, de: &str, ate: &str) -> Vec<String> {
    r.ocorrencias(d(de), d(ate))
        .expect("ocorrencias")
        .iter()
        .map(|o| o.data.to_string())
        .collect()
}

fn competencias(r: &Regra, de: &str, ate: &str) -> Vec<String> {
    r.ocorrencias(d(de), d(ate))
        .expect("ocorrencias")
        .iter()
        .map(|o| o.competencia.to_string())
        .collect()
}

#[test]
fn mensal_no_dia_31_cai_no_ultimo_dia_de_cada_mes() {
    let r = regra(Frequencia::Mensal, 1, Some(31), "2026-01-31");
    assert_eq!(
        datas(&r, "2026-01-01", "2026-06-30"),
        [
            "2026-01-31",
            "2026-02-28",
            "2026-03-31",
            "2026-04-30",
            "2026-05-31",
            "2026-06-30"
        ]
    );
    assert_eq!(
        competencias(&r, "2026-01-01", "2026-03-31"),
        ["2026-01", "2026-02", "2026-03"]
    );
}

#[test]
fn mensal_comeca_na_primeira_data_no_inicio_ou_depois() {
    let r = regra(Frequencia::Mensal, 1, Some(10), "2026-03-20");
    assert_eq!(
        datas(&r, "2026-01-01", "2026-05-31"),
        ["2026-04-10", "2026-05-10"]
    );
    // sem dia, usa o do inicio
    let r = regra(Frequencia::Mensal, 1, None, "2026-03-20");
    assert_eq!(
        datas(&r, "2026-01-01", "2026-04-30"),
        ["2026-03-20", "2026-04-20"]
    );
}

#[test]
fn a_cada_dois_meses_atravessa_a_virada_do_ano() {
    let r = regra(Frequencia::Mensal, 2, Some(5), "2026-11-05");
    assert_eq!(
        datas(&r, "2026-11-01", "2027-06-30"),
        ["2026-11-05", "2027-01-05", "2027-03-05", "2027-05-05"]
    );
    assert_eq!(
        competencias(&r, "2026-11-01", "2027-02-28"),
        ["2026-11", "2027-01"]
    );
    // pedido que comeca no meio: nada antes do pedido entra
    assert_eq!(
        datas(&r, "2027-01-06", "2027-05-05"),
        ["2027-03-05", "2027-05-05"]
    );
}

#[test]
fn pedido_muito_depois_do_inicio_traz_so_o_periodo_pedido() {
    let r = regra(Frequencia::Mensal, 1, Some(15), "2020-01-15");
    assert_eq!(datas(&r, "2026-12-01", "2026-12-31"), ["2026-12-15"]);
    assert_eq!(datas(&r, "2026-12-16", "2027-01-14"), Vec::<String>::new());
    let r = regra(Frequencia::Mensal, 3, Some(15), "2020-01-15");
    assert_eq!(
        datas(&r, "2026-11-01", "2027-04-30"),
        ["2027-01-15", "2027-04-15"]
    );
    // pedido antes do inicio
    assert_eq!(
        datas(&r, "2019-01-01", "2020-04-30"),
        ["2020-01-15", "2020-04-15"]
    );
}

#[test]
fn anual_no_29_de_fevereiro() {
    let r = regra(Frequencia::Anual, 1, None, "2024-02-29");
    assert_eq!(
        datas(&r, "2024-01-01", "2028-12-31"),
        [
            "2024-02-29",
            "2025-02-28",
            "2026-02-28",
            "2027-02-28",
            "2028-02-29"
        ]
    );
    assert_eq!(
        competencias(&r, "2024-01-01", "2025-12-31"),
        ["2024", "2025"]
    );
    let r = regra(Frequencia::Anual, 2, Some(10), "2026-12-20");
    assert_eq!(
        datas(&r, "2026-01-01", "2031-12-31"),
        ["2028-12-10", "2030-12-10"]
    );
}

#[test]
fn semanal_conta_do_dia_do_inicio_e_atravessa_o_ano() {
    let r = regra(Frequencia::Semanal, 1, None, "2026-12-28");
    assert_eq!(
        datas(&r, "2026-12-01", "2027-01-18"),
        ["2026-12-28", "2027-01-04", "2027-01-11", "2027-01-18"]
    );
    assert_eq!(
        competencias(&r, "2026-12-28", "2027-01-04"),
        ["2026-12-28", "2027-01-04"]
    );
    let r = regra(Frequencia::Semanal, 2, Some(3), "2026-12-28");
    assert_eq!(
        datas(&r, "2027-01-05", "2027-02-10"),
        ["2027-01-11", "2027-01-25", "2027-02-08"]
    );
}

#[test]
fn fim_entra_e_nada_passa_dele() {
    let mut r = regra(Frequencia::Mensal, 1, Some(5), "2026-01-05");
    r.fim = Some(d("2026-03-05"));
    assert_eq!(
        datas(&r, "2026-01-01", "2026-12-31"),
        ["2026-01-05", "2026-02-05", "2026-03-05"]
    );
    r.fim = Some(d("2026-03-04"));
    assert_eq!(
        datas(&r, "2026-01-01", "2026-12-31"),
        ["2026-01-05", "2026-02-05"]
    );
    r.fim = Some(d("2026-01-05"));
    assert_eq!(datas(&r, "2026-01-01", "2026-12-31"), ["2026-01-05"]);
}

#[test]
fn regra_fora_do_aceito_e_recusada() {
    let base = regra(Frequencia::Mensal, 1, Some(5), "2026-01-05");
    let mut casos = Vec::new();
    for intervalo in [0, 13] {
        casos.push(Regra { intervalo, ..base });
    }
    for dia in [0, 32] {
        casos.push(Regra {
            dia: Some(dia),
            ..base
        });
    }
    casos.push(Regra {
        fim: Some(d("2026-01-04")),
        ..base
    });
    for r in casos {
        assert_eq!(r.conferir(), Err(Invalido::Recorrencia), "{r:?}");
        assert_eq!(
            r.ocorrencias(d("2026-01-01"), d("2026-12-31")),
            Err(Invalido::Recorrencia)
        );
        assert_eq!(r.ocorrencia(Competencia::Mes(m("2026-01"))), None);
    }
    for r in [
        Regra {
            intervalo: 12,
            ..base
        },
        Regra {
            dia: Some(31),
            ..base
        },
        Regra {
            dia: Some(1),
            ..base
        },
        Regra {
            fim: Some(d("2026-01-05")),
            ..base
        },
    ] {
        assert_eq!(r.conferir(), Ok(()), "{r:?}");
    }
}

#[test]
fn consulta_longa_para_no_maximo() {
    let r = regra(Frequencia::Semanal, 1, None, "1900-01-01");
    let todas = r
        .ocorrencias(d("1900-01-01"), d("2999-12-31"))
        .expect("ocorrencias");
    assert_eq!(todas.len(), Regra::OCORRENCIAS_MAXIMAS);
    // a ultima candidata cairia depois de 2999: para sem erro
    let r = regra(Frequencia::Anual, 1, None, "2990-06-10");
    assert_eq!(
        r.ocorrencias(d("2990-01-01"), d("2999-12-31"))
            .expect("anual")
            .len(),
        10
    );
}

#[test]
fn ocorrencia_pela_competencia() {
    let r = regra(Frequencia::Mensal, 2, Some(5), "2026-11-05");
    let em = |c: Competencia| r.ocorrencia(c).map(|o| o.data.to_string());
    assert_eq!(
        em(Competencia::Mes(m("2027-01"))),
        Some("2027-01-05".into())
    );
    assert_eq!(em(Competencia::Mes(m("2026-12"))), None);
    assert_eq!(em(Competencia::Mes(m("2026-09"))), None);
    assert_eq!(em(Competencia::Ano(2027)), None);
    assert_eq!(em(Competencia::Dia(d("2027-01-05"))), None);

    let r = regra(Frequencia::Mensal, 1, Some(10), "2026-03-20");
    assert_eq!(r.ocorrencia(Competencia::Mes(m("2026-03"))), None);
    assert_eq!(
        r.ocorrencia(Competencia::Mes(m("2026-04"))),
        Some(Ocorrencia {
            competencia: Competencia::Mes(m("2026-04")),
            data: d("2026-04-10"),
        })
    );
    let mut com_fim = r;
    com_fim.fim = Some(d("2026-05-09"));
    assert_eq!(com_fim.ocorrencia(Competencia::Mes(m("2026-05"))), None);

    let r = regra(Frequencia::Semanal, 1, None, "2026-12-28");
    assert!(r.ocorrencia(Competencia::Dia(d("2027-01-04"))).is_some());
    assert_eq!(r.ocorrencia(Competencia::Dia(d("2027-01-05"))), None);
    assert_eq!(r.ocorrencia(Competencia::Dia(d("2026-12-21"))), None);
    assert_eq!(r.ocorrencia(Competencia::Mes(m("2027-01"))), None);

    let r = regra(Frequencia::Anual, 1, None, "2024-02-29");
    assert_eq!(
        r.ocorrencia(Competencia::Ano(2028)).map(|o| o.data),
        Some(d("2028-02-29"))
    );
    assert_eq!(r.ocorrencia(Competencia::Ano(2023)), None);
    assert_eq!(r.ocorrencia(Competencia::Mes(m("2028-02"))), None);
    let r = regra(Frequencia::Anual, 2, None, "2024-02-29");
    assert_eq!(r.ocorrencia(Competencia::Ano(2025)), None);
    assert!(r.ocorrencia(Competencia::Ano(2026)).is_some());
}

#[test]
fn mudar_o_dia_nao_muda_a_competencia() {
    let antes = regra(Frequencia::Mensal, 1, Some(10), "2026-01-10");
    let depois = Regra {
        dia: Some(25),
        ..antes
    };
    let a = antes
        .ocorrencias(d("2026-05-01"), d("2026-05-31"))
        .expect("antes");
    let b = depois
        .ocorrencias(d("2026-05-01"), d("2026-05-31"))
        .expect("depois");
    assert_eq!(a[0].competencia, b[0].competencia);
    assert_ne!(a[0].data, b[0].data);
}

#[test]
fn competencia_le_escreve_e_recusa() {
    for texto in ["2026", "2026-05", "2026-05-31"] {
        let c = Competencia::de_texto(texto).expect(texto);
        assert_eq!(c.to_string(), texto);
        let json = serde_json::to_string(&c).expect("json");
        assert_eq!(
            serde_json::from_str::<Competencia>(&json).expect("volta"),
            c
        );
    }
    assert_eq!(Competencia::de_texto("0026"), Err(Invalido::Data));
    for texto in [
        "",
        "202",
        "20261",
        "2026-5",
        "2026-13",
        "2026-02-30",
        "3000",
        "2026-05-311",
        "abcd",
    ] {
        assert!(Competencia::de_texto(texto).is_err(), "{texto:?}");
    }
    assert_eq!(Frequencia::de_texto("mensal"), Some(Frequencia::Mensal));
    assert_eq!(Frequencia::de_texto("diaria"), None);
    for f in Frequencia::TODAS {
        assert_eq!(Frequencia::de_texto(f.texto()), Some(*f));
    }
}

#[test]
fn a_mesma_sequencia_e_a_que_passa_pelas_mesmas_competencias() {
    use Frequencia::{Anual, Mensal, Semanal};
    let base = |f, n, inicio| regra(f, n, None, inicio);
    // (de, para, a mesma)
    let casos = [
        (
            base(Mensal, 1, "2026-01-05"),
            base(Mensal, 1, "2026-04-20"),
            true,
        ),
        (
            base(Mensal, 1, "2026-01-05"),
            base(Semanal, 1, "2026-01-05"),
            false,
        ),
        (
            base(Mensal, 1, "2026-01-05"),
            base(Mensal, 2, "2026-01-05"),
            false,
        ),
        // de dois em dois meses: pular dois da' na mesma, pular um nao; para tras tambem
        (
            base(Mensal, 2, "2026-01-05"),
            base(Mensal, 2, "2026-05-05"),
            true,
        ),
        (
            base(Mensal, 2, "2026-05-05"),
            base(Mensal, 2, "2025-11-05"),
            true,
        ),
        (
            base(Mensal, 2, "2026-01-05"),
            base(Mensal, 2, "2025-12-05"),
            false,
        ),
        // a semanal e' o dia da semana
        (
            base(Semanal, 1, "2026-01-05"),
            base(Semanal, 1, "2026-01-19"),
            true,
        ),
        (
            base(Semanal, 1, "2026-01-05"),
            base(Semanal, 1, "2025-12-29"),
            true,
        ),
        (
            base(Semanal, 1, "2026-01-05"),
            base(Semanal, 1, "2026-01-06"),
            false,
        ),
        (
            base(Semanal, 2, "2026-01-05"),
            base(Semanal, 2, "2026-01-12"),
            false,
        ),
        // a anual e' o ano: mudar o mes muda a data da mesma ocorrencia
        (
            base(Anual, 1, "2026-01-05"),
            base(Anual, 1, "2026-07-05"),
            true,
        ),
        (
            base(Anual, 2, "2026-01-05"),
            base(Anual, 2, "2028-07-05"),
            true,
        ),
        (
            base(Anual, 2, "2026-01-05"),
            base(Anual, 2, "2027-01-05"),
            false,
        ),
    ];
    for (de, para, mesma) in casos {
        assert_eq!(de.mesma_sequencia(&para), mesma, "{de:?} {para:?}");
        assert_eq!(para.mesma_sequencia(&de), mesma, "{para:?} {de:?}");
    }
    // o dia do vencimento e o fim nao mudam a sequencia
    let com_dia = regra(Mensal, 1, Some(20), "2026-01-05");
    assert!(com_dia.mesma_sequencia(&base(Mensal, 1, "2026-01-05")));
}
