// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Dinheiro em centavos: vetores de soma, de arredondamento, de divisao em partes, de leitura e de escrita.
//!
//! Os resultados esperados foram escritos a mao a partir da regra (o meio exato vai para o centavo par, ABNT NBR
//! 5891), nao tirados da saida do codigo.

use fin_tipos::{Dinheiro, Invalido};

fn c(centavos: i64) -> Dinheiro {
    Dinheiro::de_centavos(centavos)
}

// ---------------------------------------------------------------- soma

#[test]
fn soma_e_subtrai_em_centavos_exatos() {
    // 0,10 + 0,20 = 0,30: a conta que o ponto flutuante erra
    assert_eq!(c(10).somar(c(20)), Ok(c(30)));
    assert_eq!(c(1000).subtrair(c(1)), Ok(c(999)));
    assert_eq!(c(0).subtrair(c(5)), Ok(c(-5)));
    assert_eq!(c(-250).somar(c(100)), Ok(c(-150)));
    assert_eq!(c(750).oposto(), Ok(c(-750)));
    assert_eq!(c(-750).oposto(), Ok(c(750)));
    assert_eq!(c(1234).centavos(), 1234);
    assert_eq!(Dinheiro::ZERO, c(0));
    assert_eq!(Dinheiro::default(), c(0));
}

#[test]
fn soma_de_uma_lista() {
    assert_eq!(Dinheiro::soma([]), Ok(c(0)));
    assert_eq!(Dinheiro::soma([c(3333), c(3333), c(3333)]), Ok(c(9999)));
    // 1,00 - 2,50 + 0,01 = -1,49
    assert_eq!(Dinheiro::soma([c(100), c(-250), c(1)]), Ok(c(-149)));
    // dez vezes 0,10 da' 1,00 exato
    assert_eq!(Dinheiro::soma(std::iter::repeat_n(c(10), 10)), Ok(c(100)));
}

#[test]
fn estouro_e_erro_e_nao_valor_errado() {
    let maior = c(i64::MAX);
    let menor = c(i64::MIN);
    assert_eq!(maior.somar(c(1)), Err(Invalido::Estouro));
    assert_eq!(menor.somar(c(-1)), Err(Invalido::Estouro));
    assert_eq!(menor.subtrair(c(1)), Err(Invalido::Estouro));
    assert_eq!(maior.subtrair(c(-1)), Err(Invalido::Estouro));
    assert_eq!(menor.oposto(), Err(Invalido::Estouro));
    assert_eq!(maior.oposto(), Ok(c(-i64::MAX)));
    assert_eq!(maior.somar(c(0)), Ok(maior));
    // a soma parcial estoura, mesmo que o total coubesse
    assert_eq!(Dinheiro::soma([maior, c(1), c(-1)]), Err(Invalido::Estouro));
    assert_eq!(Dinheiro::soma([maior, c(-1), c(1)]), Ok(maior));
}

#[test]
fn o_limite_de_um_registro() {
    assert_eq!(Dinheiro::LIMITE, c(999_999_999_999));
    assert!(Dinheiro::LIMITE.dentro_do_limite());
    assert!(c(-999_999_999_999).dentro_do_limite());
    assert!(c(0).dentro_do_limite());
    assert!(!c(1_000_000_000_000).dentro_do_limite());
    assert!(!c(-1_000_000_000_000).dentro_do_limite());
}

// ---------------------------------------------------------------- arredondamento

#[test]
fn fracao_arredonda_o_meio_exato_para_o_centavo_par() {
    // (centavos, numerador, denominador, esperado)
    let vetores: &[(i64, i64, i64, i64)] = &[
        // meio exato: vai para o par
        (125, 1, 10, 12), // 12,5 -> 12
        (135, 1, 10, 14), // 13,5 -> 14
        (115, 1, 10, 12), // 11,5 -> 12
        (105, 1, 10, 10), // 10,5 -> 10
        (5, 1, 2, 2),     // 2,5 -> 2
        (15, 1, 2, 8),    // 7,5 -> 8
        (1, 1, 2, 0),     // 0,5 -> 0
        (3, 1, 2, 2),     // 1,5 -> 2
        // fora do meio: o mais proximo
        (124, 1, 10, 12),
        (126, 1, 10, 13),
        (10_000, 1, 3, 3333), // 3333,33...
        (20_000, 1, 3, 6667), // 6666,66...
        (1, 1, 3, 0),
        (2, 1, 3, 1),
        // conta exata
        (19_990, 10, 100, 1999),
        (700, 1, 1, 700),
        (700, 0, 5, 0),
        (0, 7, 9, 0),
        // percentual com meio exato: 15% de 84,90 = 12,735 -> 12,74; 15% de 84,70 = 12,705 -> 12,70
        (8490, 15, 100, 1274),
        (8470, 15, 100, 1270),
    ];
    for &(centavos, numerador, denominador, esperado) in vetores {
        assert_eq!(
            c(centavos).fracao(numerador, denominador),
            Ok(c(esperado)),
            "{centavos} x {numerador}/{denominador}"
        );
        // o negativo e' o espelho: o arredondamento nao puxa para um lado
        assert_eq!(
            c(-centavos).fracao(numerador, denominador),
            Ok(c(-esperado)),
            "-{centavos} x {numerador}/{denominador}"
        );
        assert_eq!(
            c(centavos).fracao(-numerador, denominador),
            Ok(c(-esperado)),
            "{centavos} x -{numerador}/{denominador}"
        );
    }
}

#[test]
fn fracao_recusa_divisor_ruim_e_resultado_que_nao_cabe() {
    assert_eq!(c(100).fracao(1, 0), Err(Invalido::Divisor));
    assert_eq!(c(100).fracao(1, -1), Err(Invalido::Divisor));
    assert_eq!(c(100).fracao(1, i64::MIN), Err(Invalido::Divisor));
    assert_eq!(c(i64::MAX).fracao(2, 1), Err(Invalido::Estouro));
    assert_eq!(c(i64::MIN).fracao(-1, 1), Err(Invalido::Estouro));
    // a conta intermediaria passa do limite do tipo e o resultado cabe
    assert_eq!(c(i64::MAX).fracao(3, 3), Ok(c(i64::MAX)));
    assert_eq!(c(i64::MIN).fracao(7, 7), Ok(c(i64::MIN)));
    assert_eq!(c(i64::MAX).fracao(1, i64::MAX), Ok(c(1)));
}

// ---------------------------------------------------------------- divisao em partes

fn partes(centavos: i64, n: u32) -> Vec<i64> {
    c(centavos)
        .repartir(n)
        .expect("repartir")
        .into_iter()
        .map(Dinheiro::centavos)
        .collect()
}

#[test]
fn repartir_distribui_a_sobra_nas_primeiras_partes() {
    assert_eq!(partes(10_000, 3), [3334, 3333, 3333]);
    assert_eq!(partes(-10_000, 3), [-3334, -3333, -3333]);
    assert_eq!(partes(2, 3), [1, 1, 0]);
    assert_eq!(partes(-2, 3), [-1, -1, 0]);
    assert_eq!(partes(100, 4), [25, 25, 25, 25]);
    assert_eq!(partes(0, 3), [0, 0, 0]);
    assert_eq!(partes(7, 1), [7]);
    // 10,00 em 12: 0,83 x 12 = 9,96; sobram 4 centavos para as quatro primeiras
    assert_eq!(
        partes(1000, 12),
        [84, 84, 84, 84, 83, 83, 83, 83, 83, 83, 83, 83]
    );
    assert_eq!(partes(i64::MAX, 2), [i64::MAX / 2 + 1, i64::MAX / 2]);
    assert_eq!(partes(i64::MIN, 2), [i64::MIN / 2, i64::MIN / 2]);
}

#[test]
fn as_partes_somadas_dao_o_total_e_diferem_no_maximo_um_centavo() {
    for total in (-2500..=2500).chain([999_999_999_999, -999_999_999_999, 1_000_003]) {
        for n in 1..=13u32 {
            let p = partes(total, n);
            assert_eq!(p.len(), n as usize);
            assert_eq!(p.iter().sum::<i64>(), total, "{total} em {n}");
            let maior = p.iter().max().expect("ha' partes");
            let menor = p.iter().min().expect("ha' partes");
            assert!(maior - menor <= 1, "{total} em {n}: {p:?}");
            // as maiores (em modulo) vem primeiro
            assert!(
                p.windows(2).all(|j| j[0].abs() >= j[1].abs()),
                "{total} em {n}: {p:?}"
            );
        }
    }
}

#[test]
fn repartir_recusa_zero_partes_e_partes_demais() {
    assert_eq!(c(100).repartir(0), Err(Invalido::Divisor));
    assert_eq!(Dinheiro::PARTES_MAXIMAS, 1200);
    assert_eq!(c(100).repartir(1201), Err(Invalido::Divisor));
    assert_eq!(c(100).repartir(u32::MAX), Err(Invalido::Divisor));
    let muitas = partes(100_000, 1200);
    assert_eq!(muitas.len(), 1200);
    assert_eq!(muitas.iter().sum::<i64>(), 100_000);
}

// ---------------------------------------------------------------- leitura

#[test]
fn le_o_valor_escrito_como_no_brasil() {
    let vetores: &[(&str, i64)] = &[
        ("84,90", 8490),
        ("84,9", 8490),
        ("84", 8400),
        ("0,05", 5),
        ("0", 0),
        ("-0", 0),
        ("007,00", 700),
        ("1.234,56", 123_456),
        ("1.234", 123_400),
        ("12.345", 1_234_500),
        ("123.456", 12_345_600),
        ("1.234.567,89", 123_456_789),
        ("1.234.567", 123_456_700),
        ("1234567,8", 123_456_780),
        // um ponto so' com um ou dois digitos depois: separa os centavos
        ("84.90", 8490),
        ("84.9", 8490),
        ("0.05", 5),
        // sinal e simbolo da moeda
        ("-7,5", -750),
        ("+10", 1000),
        ("- 10", -1000),
        ("R$ 10,00", 1000),
        ("R$10", 1000),
        ("-R$ 10,00", -1000),
        ("R$ -10,00", -1000),
        ("R$ +1.000,00", 100_000),
        ("  12,00  ", 1200),
        // espaco que nao quebra a linha, como os programas escrevem depois do simbolo
        ("R$\u{a0}1.234,56", 123_456),
        ("92233720368547758,07", i64::MAX),
        ("-92233720368547758,07", -i64::MAX),
    ];
    for &(texto, esperado) in vetores {
        assert_eq!(Dinheiro::de_texto(texto), Ok(c(esperado)), "`{texto}`");
    }
}

#[test]
fn recusa_o_que_nao_e_valor_sem_arredondar_nada() {
    let ruins = [
        "",
        " ",
        "abc",
        "R$",
        "-",
        "+",
        // mais de dois digitos de centavos: nao arredonda, recusa
        "12,345",
        "0,125",
        "0.500",
        "R$ 0.500",
        "00.500",
        "0.500,00",
        "0.500.000",
        "12,",
        ",50",
        "12.",
        ".5",
        ".",
        ",",
        "1,2,3",
        "1,5.0",
        // milhar mal formado
        "1.23.456",
        "1234.567,00",
        "1234.567",
        "12.3456",
        "1..234",
        ".123.456",
        "1.234.56",
        "1.50,00",
        // dois sinais, sinal no fim, simbolo repetido
        "--5",
        "-+5",
        "- R$ -5",
        "+R$ +5",
        "5-",
        "R$ R$ 5",
        // outras escritas
        "1e3",
        "1 000,00",
        "10,0a",
        "1O,00",
        "\u{ff11}\u{ff12}",
        "10,00 reais",
    ];
    for texto in ruins {
        assert_eq!(
            Dinheiro::de_texto(texto),
            Err(Invalido::Dinheiro),
            "`{texto}`"
        );
    }
}

#[test]
fn valor_que_nao_cabe_e_estouro() {
    for texto in [
        "92233720368547758,08",
        "-92233720368547758,08",
        "92233720368547759",
        "99999999999999999999",
        "9.999.999.999.999.999.999,00",
    ] {
        assert_eq!(
            Dinheiro::de_texto(texto),
            Err(Invalido::Estouro),
            "`{texto}`"
        );
    }
}

// ---------------------------------------------------------------- escrita

#[test]
fn escreve_com_ponto_nos_milhares_e_virgula_nos_centavos() {
    let vetores: &[(i64, &str)] = &[
        (0, "0,00"),
        (5, "0,05"),
        (-5, "-0,05"),
        (50, "0,50"),
        (100, "1,00"),
        (8490, "84,90"),
        (99_999, "999,99"),
        (100_000, "1.000,00"),
        (-123_456, "-1.234,56"),
        (12_345_678, "123.456,78"),
        (123_456_789, "1.234.567,89"),
        (999_999_999_999, "9.999.999.999,99"),
        (i64::MAX, "92.233.720.368.547.758,07"),
        (i64::MIN, "-92.233.720.368.547.758,08"),
    ];
    for &(centavos, esperado) in vetores {
        assert_eq!(c(centavos).to_string(), esperado);
    }
}

#[test]
fn o_que_e_escrito_e_lido_de_volta_igual() {
    let valores = (-100_500..=100_500).step_by(7).chain([
        i64::MAX,
        -i64::MAX,
        999_999_999_999,
        100_000_000,
        -1,
    ]);
    for centavos in valores {
        let texto = c(centavos).to_string();
        assert_eq!(Dinheiro::de_texto(&texto), Ok(c(centavos)), "`{texto}`");
    }
}

#[test]
fn compara_pela_quantidade_de_centavos() {
    assert!(c(-1) < c(0) && c(0) < c(1));
    assert!(c(999) < c(1000));
    assert_eq!([c(5), c(-3), c(0)].iter().max().copied(), Some(c(5)));
}

#[test]
fn na_operacao_gravada_e_o_numero_de_centavos() {
    assert_eq!(serde_json::to_string(&c(-8490)).expect("gravar"), "-8490");
    assert_eq!(
        serde_json::from_str::<Dinheiro>("123456").expect("ler"),
        c(123_456)
    );
    // numero com casas decimais nao e' centavo inteiro
    assert!(serde_json::from_str::<Dinheiro>("84.9").is_err());
}
