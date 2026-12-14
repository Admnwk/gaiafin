// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A data de calendario: o que existe, o que nao existe, a leitura e a escrita.

use fin_tipos::{Data, Invalido};

#[test]
fn aceita_so_dia_que_existe() {
    for (ano, mes, dia) in [
        (2024, 2, 29),
        (2000, 2, 29),
        (2400, 2, 29),
        (2026, 2, 28),
        (2026, 1, 31),
        (2026, 4, 30),
        (2026, 12, 31),
        (2026, 1, 1),
        (1900, 1, 1),
        (2999, 12, 31),
    ] {
        let data = Data::nova(ano, mes, dia).expect("data que existe");
        assert_eq!((data.ano(), data.mes(), data.dia()), (ano, mes, dia));
    }
    for (ano, mes, dia) in [
        // 29 de fevereiro fora de ano bissexto; os seculos so' contam se divisiveis por 400
        (2023, 2, 29),
        (1900, 2, 29),
        (2100, 2, 29),
        (2024, 2, 30),
        (2026, 4, 31),
        (2026, 6, 31),
        (2026, 9, 31),
        (2026, 11, 31),
        (2026, 1, 32),
        (2026, 1, 0),
        (2026, 0, 10),
        (2026, 13, 1),
        (1899, 12, 31),
        (3000, 1, 1),
        (0, 1, 1),
    ] {
        assert_eq!(
            Data::nova(ano, mes, dia),
            Err(Invalido::Data),
            "{ano}-{mes}-{dia}"
        );
    }
}

#[test]
fn dias_de_cada_mes_e_ano_bissexto() {
    let dias: Vec<u8> = (1..=12).map(|m| Data::dias_do_mes(2026, m)).collect();
    assert_eq!(dias, [31, 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31]);
    assert_eq!(Data::dias_do_mes(2024, 2), 29);
    assert_eq!(Data::dias_do_mes(2026, 0), 0);
    assert_eq!(Data::dias_do_mes(2026, 13), 0);
    for (ano, esperado) in [
        (2024, true),
        (2023, false),
        (2026, false),
        (1900, false),
        (2000, true),
        (2100, false),
        (2400, true),
    ] {
        assert_eq!(Data::bissexto(ano), esperado, "{ano}");
    }
}

#[test]
fn le_e_escreve_no_formato_ano_mes_dia() {
    let data = Data::de_iso("2026-12-14").expect("ler");
    assert_eq!((data.ano(), data.mes(), data.dia()), (2026, 12, 14));
    assert_eq!(data.to_string(), "2026-12-14");
    assert_eq!(
        Data::nova(2026, 1, 5).expect("data").to_string(),
        "2026-01-05"
    );
    assert_eq!(Data::de_iso("1900-01-01"), Data::nova(1900, 1, 1));
    for texto in [
        "",
        "2026-1-5",
        "26-12-14",
        "2026/12/14",
        "2026-12/14",
        "14/12/2026",
        "2026-12-14 ",
        " 2026-12-14",
        "2026-12-1a",
        "2026-1a-14",
        "20a6-12-14",
        "2026-12-145",
        "+026-12-14",
        "2026-02-30",
        "2026-13-01",
        "2026-12-00",
        "20261214",
        "2026-12-14T00:00:00",
    ] {
        assert_eq!(Data::de_iso(texto), Err(Invalido::Data), "`{texto}`");
    }
}

#[test]
fn a_ordem_e_a_do_calendario() {
    let d = |t: &str| Data::de_iso(t).expect("data");
    assert!(d("2025-12-31") < d("2026-01-01"));
    assert!(d("2026-01-01") < d("2026-01-02"));
    assert!(d("2026-01-31") < d("2026-02-01"));
    assert!(d("2026-02-01") < d("2026-10-01"));
    assert_eq!(d("2026-03-03"), d("2026-03-03"));
}

#[test]
fn na_operacao_gravada_e_o_texto_da_data() {
    let data = Data::nova(2026, 12, 14).expect("data");
    assert_eq!(
        serde_json::to_string(&data).expect("gravar"),
        "\"2026-12-14\""
    );
    assert_eq!(
        serde_json::from_str::<Data>("\"2026-12-14\"").expect("ler"),
        data
    );
    assert!(serde_json::from_str::<Data>("\"2026-02-30\"").is_err());
    assert!(serde_json::from_str::<Data>("20261214").is_err());
}
