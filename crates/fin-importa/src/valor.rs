// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! O valor escrito no arquivo -> centavos. Nada e' arredondado: casa decimal alem da segunda so' passa se for
//! zero (`10.5000`); `10.505` nao e' lido.

use crate::molde::Decimal;
use fin_tipos::Dinheiro;

/// O valor do OFX (`TRNAMT`, `BALAMT`): sinal opcional, ponto OU virgula decimal, sem separador de milhar.
pub(crate) fn de_ofx(texto: &str) -> Option<Dinheiro> {
    let (negativo, numero) = tirar_sinal(texto.trim());
    let (inteiro, decimal) = match numero.find(['.', ',']) {
        Some(i) => (&numero[..i], &numero[i + 1..]),
        None => (numero, ""),
    };
    montar(negativo, inteiro, decimal)
}

/// O valor de uma celula de planilha, com o separador decimal do molde. Aceita, alem do sinal na frente:
/// `R$`, milhar agrupado de tres em tres, `D`/`C` no fim (debito/credito), `-` no fim e parenteses.
pub(crate) fn de_planilha(texto: &str, decimal: Decimal) -> Option<Dinheiro> {
    let mut resto = texto.trim();
    let mut negativos = 0u8;
    let mut credito = false;
    if let Some(dentro) = resto.strip_prefix('(').and_then(|r| r.strip_suffix(')')) {
        negativos += 1;
        resto = dentro.trim();
    }
    if let Some(antes) = resto.strip_suffix(['D', 'd']) {
        negativos += 1;
        resto = antes.trim_end();
    } else if let Some(antes) = resto.strip_suffix(['C', 'c']) {
        credito = true;
        resto = antes.trim_end();
    }
    let (sinal, depois) = tirar_sinal(resto);
    negativos += u8::from(sinal);
    let explicito = sinal || resto.starts_with('+');
    resto = depois.trim_start();
    resto = resto.strip_prefix("R$").map_or(resto, str::trim_start);
    if !explicito {
        let (sinal, depois) = tirar_sinal(resto);
        negativos += u8::from(sinal);
        resto = depois;
    }
    if let Some(antes) = resto.strip_suffix('-') {
        negativos += 1;
        resto = antes;
    }
    if negativos > 1 || (credito && negativos > 0) {
        return None;
    }
    let (separador, milhar) = match decimal {
        Decimal::Virgula => (',', '.'),
        Decimal::Ponto => ('.', ','),
    };
    let (inteiro, centavos) = match resto.split_once(separador) {
        Some((i, c)) => (i, c),
        None => (resto, ""),
    };
    let inteiro = sem_milhar(inteiro, milhar)?;
    montar(negativos == 1, &inteiro, centavos)
}

fn tirar_sinal(texto: &str) -> (bool, &str) {
    if let Some(resto) = texto.strip_prefix('-') {
        (true, resto)
    } else {
        (false, texto.strip_prefix('+').unwrap_or(texto))
    }
}

/// O inteiro sem o separador de milhar, conferindo os grupos: o primeiro com 1 a 3 digitos e sem zero na frente
/// (`0.500` nao e' quinhentos), os outros com 3.
fn sem_milhar(inteiro: &str, milhar: char) -> Option<String> {
    if !inteiro.contains(milhar) {
        return Some(inteiro.to_string());
    }
    let mut grupos = inteiro.split(milhar);
    let primeiro = grupos.next()?;
    if !(1..=3).contains(&primeiro.len()) || primeiro.starts_with('0') {
        return None;
    }
    let mut junto = primeiro.to_string();
    for grupo in grupos {
        if grupo.len() != 3 {
            return None;
        }
        junto.push_str(grupo);
    }
    Some(junto)
}

/// Junta inteiro e decimal (so' digitos) em centavos; recusa vazio, casa extra que nao e' zero e o que passa do
/// maior valor de um registro.
fn montar(negativo: bool, inteiro: &str, decimal: &str) -> Option<Dinheiro> {
    let digitos = |t: &str| t.bytes().all(|b| b.is_ascii_digit());
    if (inteiro.is_empty() && decimal.is_empty()) || !digitos(inteiro) || !digitos(decimal) {
        return None;
    }
    let (centavos, sobra) = decimal.split_at(decimal.len().min(2));
    if sobra.bytes().any(|b| b != b'0') {
        return None;
    }
    let reais: i64 = if inteiro.is_empty() {
        0
    } else {
        inteiro.parse().ok()?
    };
    let centavos: i64 = format!("{centavos:0<2}").parse().ok()?;
    let total = reais.checked_mul(100)?.checked_add(centavos)?;
    let valor = Dinheiro::de_centavos(if negativo { -total } else { total });
    valor.dentro_do_limite().then_some(valor)
}

#[cfg(test)]
mod testes {
    use super::*;

    fn c(v: Option<Dinheiro>) -> Option<i64> {
        v.map(Dinheiro::centavos)
    }

    #[test]
    fn ofx() {
        assert_eq!(c(de_ofx("-25.90")), Some(-2590));
        assert_eq!(c(de_ofx(" +7.5 ")), Some(750));
        assert_eq!(c(de_ofx("-45,90")), Some(-4590));
        assert_eq!(c(de_ofx("10.5000")), Some(1050));
        assert_eq!(c(de_ofx(".5")), Some(50));
        assert_eq!(c(de_ofx("3500")), Some(350_000));
        assert_eq!(c(de_ofx("12.")), Some(1200));
        assert_eq!(c(de_ofx("0.00")), Some(0));
        for ruim in [
            "-10.505", "", "-", ".", "1.234,56", "1,2.3", "1e3", "R$ 1", "--1", "+-1", "1 0",
        ] {
            assert_eq!(de_ofx(ruim), None, "{ruim}");
        }
        assert_eq!(c(de_ofx("9999999999.99")), Some(999_999_999_999));
        assert_eq!(de_ofx("10000000000.00"), None);
        assert_eq!(de_ofx("99999999999999999999"), None);
    }

    #[test]
    fn planilha_virgula() {
        let v = |t| c(de_planilha(t, Decimal::Virgula));
        assert_eq!(v("-1.234,56"), Some(-123_456));
        assert_eq!(v("2.000,00"), Some(200_000));
        assert_eq!(v("-29,9"), Some(-2990));
        assert_eq!(v("150,00 D"), Some(-15000));
        assert_eq!(v("150,00d"), Some(-15000));
        assert_eq!(v("20,00 C"), Some(2000));
        assert_eq!(v("R$ 10,00"), Some(1000));
        assert_eq!(v("-R$ 10,00"), Some(-1000));
        assert_eq!(v("R$ -10,00"), Some(-1000));
        assert_eq!(v("10,00-"), Some(-1000));
        assert_eq!(v("(1.000,00)"), Some(-100_000));
        assert_eq!(v("1.234"), Some(123_400));
        assert_eq!(v("1.234.567,8"), Some(123_456_780));
        assert_eq!(v("+5"), Some(500));
        for ruim in [
            "1,234",
            "29.9",
            "1.23,00",
            "1234.567,00",
            ".123,00",
            "0.500",
            "00.500,00",
            "",
            "abc",
            "-10,00 D",
            "-10,00 C",
            "(10,00) D",
            "10,00 D-",
            "--1",
            "+-1",
            "+R$ -1",
            "1 234,56",
            "1,2,3",
        ] {
            assert_eq!(de_planilha(ruim, Decimal::Virgula), None, "{ruim}");
        }
    }

    #[test]
    fn planilha_ponto() {
        let v = |t| c(de_planilha(t, Decimal::Ponto));
        assert_eq!(v("1,234.56"), Some(123_456));
        assert_eq!(v("-30.00"), Some(-3000));
        assert_eq!(v("4.5"), Some(450));
        assert_eq!(de_planilha("1.234,56", Decimal::Ponto), None);
        assert_eq!(de_planilha("4.505", Decimal::Ponto), None);
    }
}
