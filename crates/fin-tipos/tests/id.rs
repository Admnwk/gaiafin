// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! O identificador: o exemplo do RFC 9562, a ordem de criacao, a leitura e a escrita.

use fin_tipos::{Id, Invalido};

/// O exemplo do apendice A.6 do RFC 9562 (<https://www.rfc-editor.org/rfc/rfc9562>): os milissegundos
/// 1645557742000 (0x017F22E279B0), `rand_a` 0xCC3 e `rand_b` com os bits `01` seguidos de 0x8C4DC0C0C07398F.
const DO_RFC: &str = "017F22E2-79B0-7CC3-98C4-DC0C0C07398F";
const MS_DO_RFC: u64 = 1_645_557_742_000;

#[test]
fn monta_o_exemplo_do_rfc() {
    // os dez bytes sorteados: 0x0CC3 (os quatro bits de cima dao lugar a versao) e 0x18C4DC0C0C07398F (os dois
    // de cima dao lugar a variante)
    let sorteio = [0x0C, 0xC3, 0x18, 0xC4, 0xDC, 0x0C, 0x0C, 0x07, 0x39, 0x8F];
    let id = Id::v7(MS_DO_RFC, sorteio);
    assert_eq!(id.to_string(), DO_RFC.to_lowercase());
    assert_eq!(Id::de_texto(DO_RFC), Ok(id));
    assert_eq!(MS_DO_RFC, 0x017F_22E2_79B0);
}

#[test]
fn a_versao_e_a_variante_tomam_o_lugar_dos_bits_sorteados() {
    let limpo = [0x0C, 0xC3, 0x18, 0xC4, 0xDC, 0x0C, 0x0C, 0x07, 0x39, 0x8F];
    // os mesmos bytes com os seis bits que nao entram ligados de outro jeito
    for (primeiro, terceiro) in [(0xFC, 0xD8), (0x8C, 0x58), (0x7C, 0x98), (0x0C, 0x18)] {
        let mut sorteio = limpo;
        sorteio[0] = primeiro;
        sorteio[2] = terceiro;
        assert_eq!(
            Id::v7(MS_DO_RFC, sorteio).to_string(),
            DO_RFC.to_lowercase()
        );
    }
    // tudo zero e tudo um: so' a versao 7 e a variante 10 ficam fixas
    assert_eq!(
        Id::v7(0, [0x00; 10]).to_string(),
        "00000000-0000-7000-8000-000000000000"
    );
    assert_eq!(
        Id::v7(u64::MAX, [0xFF; 10]).to_string(),
        "ffffffff-ffff-7fff-bfff-ffffffffffff"
    );
}

#[test]
fn dos_milissegundos_entram_os_48_bits_de_baixo() {
    let id = Id::v7(0xFFFF_0000_0000_0001, [0x00; 10]);
    assert_eq!(id.to_string(), "00000000-0001-7000-8000-000000000000");
    assert_eq!(
        Id::v7(0x0000_0123_4567_89AB, [0x00; 10]).bytes()[..6],
        [0x01, 0x23, 0x45, 0x67, 0x89, 0xAB]
    );
}

#[test]
fn a_ordem_e_a_de_criacao() {
    let antes = Id::v7(1_645_557_742_000, [0xFF; 10]);
    let depois = Id::v7(1_645_557_742_001, [0x00; 10]);
    assert!(antes < depois);
    assert!(antes.to_string() < depois.to_string());
    // no mesmo milissegundo decide o sorteio
    assert!(Id::v7(5, [0x01; 10]) < Id::v7(5, [0x02; 10]));
}

#[test]
fn le_maiusculas_e_minusculas_e_escreve_minusculas() {
    let minusculo = "017f22e2-79b0-7cc3-98c4-dc0c0c07398f";
    let id = Id::de_texto(minusculo).expect("ler");
    assert_eq!(Id::de_texto(DO_RFC), Ok(id));
    assert_eq!(Id::de_texto("017F22e2-79B0-7cc3-98C4-dc0C0c07398F"), Ok(id));
    assert_eq!(id.to_string(), minusculo);
    assert_eq!(format!("{id:?}"), format!("Id({minusculo})"));
    assert_eq!(
        id.bytes(),
        &[
            0x01, 0x7f, 0x22, 0xe2, 0x79, 0xb0, 0x7c, 0xc3, 0x98, 0xc4, 0xdc, 0x0c, 0x0c, 0x07,
            0x39, 0x8f
        ]
    );
    // todos os digitos, nos dois tamanhos de letra
    let todos = Id::de_texto("01234567-89ab-cdef-ABCD-EF0123456789").expect("ler");
    assert_eq!(todos.to_string(), "01234567-89ab-cdef-abcd-ef0123456789");
}

#[test]
fn recusa_outro_formato() {
    for texto in [
        "",
        "017f22e279b07cc398c4dc0c0c07398f",
        "017f22e2-79b0-7cc3-98c4-dc0c0c07398",
        "017f22e2-79b0-7cc3-98c4-dc0c0c07398f0",
        "017f22e27-9b0-7cc3-98c4-dc0c0c07398f",
        "017f22e2-79b07-cc3-98c4-dc0c0c07398f",
        "017f22e2-79b0-7cc39-8c4-dc0c0c07398f",
        "017f22e2-79b0-7cc3-98c4d-c0c0c07398f",
        "017f22e2079b0-7cc3-98c4-dc0c0c07398f",
        "017f22e2-79b0-7cc3-98c4-dc0c0c07398g",
        "g17f22e2-79b0-7cc3-98c4-dc0c0c07398f",
        "017f22e2-79b0-7cc3-98c4-dc0c0c0739/f",
        "017f22e2-79b0-7cc3-98c4-dc0c0c0739:f",
        "017f22e2-79b0-7cc3-98c4-dc0c0c0739@f",
        "017f22e2-79b0-7cc3-98c4-dc0c0c0739Gf",
        "017f22e2-79b0-7cc3-98c4-dc0c0c0739`f",
        "{017f22e2-79b0-7cc3-98c4-dc0c0c0739}",
        " 17f22e2-79b0-7cc3-98c4-dc0c0c07398f",
    ] {
        assert_eq!(Id::de_texto(texto), Err(Invalido::Id), "`{texto}`");
    }
}

#[test]
fn na_operacao_gravada_e_o_texto_do_identificador() {
    let id = Id::de_texto(DO_RFC).expect("ler");
    let json = serde_json::to_string(&id).expect("gravar");
    assert_eq!(json, "\"017f22e2-79b0-7cc3-98c4-dc0c0c07398f\"");
    assert_eq!(serde_json::from_str::<Id>(&json).expect("ler"), id);
    assert!(serde_json::from_str::<Id>("\"nao e' identificador\"").is_err());
    assert!(serde_json::from_str::<Id>("7").is_err());
}
