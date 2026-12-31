// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Dinheiro em centavos, em numero inteiro. Nenhuma conta de valor passa por ponto flutuante.
//!
//! Soma e subtracao conferem o estouro. Onde a conta nao fecha em centavo inteiro ha' dois caminhos, e quem chama
//! escolhe: [`Dinheiro::fracao`] arredonda para o centavo mais proximo (o meio exato vai para o par, a regra da
//! ABNT NBR 5891); [`Dinheiro::repartir`] nao arredonda nada e distribui os centavos que sobram, de modo que as
//! partes somadas dao o total.

use crate::Invalido;
use serde::{Deserialize, Serialize};
use std::fmt::{self, Write};

/// Um valor em centavos de real. Negativo e' saida; positivo e' entrada.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize,
)]
#[serde(transparent)]
pub struct Dinheiro(i64);

impl Dinheiro {
    /// Nenhum centavo.
    pub const ZERO: Self = Self(0);

    /// O maior valor, para mais ou para menos, de um registro: R$ 9.999.999.999,99.
    pub const LIMITE: Self = Self(999_999_999_999);

    /// Em quantas partes, no maximo, [`Dinheiro::repartir`] divide um valor.
    pub const PARTES_MAXIMAS: u32 = 1200;

    /// O valor a partir dos centavos.
    #[must_use]
    pub const fn de_centavos(centavos: i64) -> Self {
        Self(centavos)
    }

    /// O valor em centavos.
    #[must_use]
    pub const fn centavos(self) -> i64 {
        self.0
    }

    /// O valor cabe num registro (entre menos e mais [`Dinheiro::LIMITE`]).
    #[must_use]
    pub const fn dentro_do_limite(self) -> bool {
        self.0 >= -Self::LIMITE.0 && self.0 <= Self::LIMITE.0
    }

    /// A soma dos dois valores.
    ///
    /// # Errors
    /// [`Invalido::Estouro`] se o resultado nao couber.
    pub fn somar(self, outro: Self) -> Result<Self, Invalido> {
        self.0
            .checked_add(outro.0)
            .map(Self)
            .ok_or(Invalido::Estouro)
    }

    /// Este valor menos o outro.
    ///
    /// # Errors
    /// [`Invalido::Estouro`] se o resultado nao couber.
    pub fn subtrair(self, outro: Self) -> Result<Self, Invalido> {
        self.0
            .checked_sub(outro.0)
            .map(Self)
            .ok_or(Invalido::Estouro)
    }

    /// O valor com o sinal trocado.
    ///
    /// # Errors
    /// [`Invalido::Estouro`] se o resultado nao couber.
    pub fn oposto(self) -> Result<Self, Invalido> {
        self.0.checked_neg().map(Self).ok_or(Invalido::Estouro)
    }

    /// A soma de todos os valores; [`Dinheiro::ZERO`] se nao houver nenhum.
    ///
    /// # Errors
    /// [`Invalido::Estouro`] se alguma soma parcial nao couber.
    pub fn soma<I: IntoIterator<Item = Self>>(valores: I) -> Result<Self, Invalido> {
        valores.into_iter().try_fold(Self::ZERO, Self::somar)
    }

    /// O valor vezes `numerador / denominador`, arredondado para o centavo mais proximo; o meio exato vai para o
    /// centavo par (ABNT NBR 5891). Dez por cento de um valor e' `valor.fracao(10, 100)`.
    ///
    /// # Errors
    /// [`Invalido::Divisor`] se o denominador for zero ou negativo; [`Invalido::Estouro`] se o resultado nao couber.
    pub fn fracao(self, numerador: i64, denominador: i64) -> Result<Self, Invalido> {
        if denominador <= 0 {
            return Err(Invalido::Divisor);
        }
        let denominador = i128::from(denominador);
        let produto = i128::from(self.0) * i128::from(numerador);
        // divisao para baixo: o resto fica entre zero e o denominador, tambem com valor negativo
        let piso = produto.div_euclid(denominador);
        let dobro_do_resto = produto.rem_euclid(denominador) * 2;
        let sobe = dobro_do_resto > denominador || (dobro_do_resto == denominador && piso % 2 != 0);
        let arredondado = if sobe { piso + 1 } else { piso };
        i64::try_from(arredondado)
            .map(Self)
            .map_err(|_| Invalido::Estouro)
    }

    /// Divide o valor em partes que, somadas, dao exatamente o total. Os centavos que sobram da divisao vao um a
    /// um para as primeiras partes: R$ 100,00 em 3 da' 33,34 + 33,33 + 33,33.
    ///
    /// # Errors
    /// [`Invalido::Divisor`] com zero partes ou com mais de [`Dinheiro::PARTES_MAXIMAS`].
    pub fn repartir(self, partes: u32) -> Result<Vec<Self>, Invalido> {
        if partes == 0 || partes > Self::PARTES_MAXIMAS {
            return Err(Invalido::Divisor);
        }
        let divisor = i64::from(partes);
        let base = self.0 / divisor;
        // a sobra tem o sinal do total; cada parte que a recebe se afasta do zero em um centavo
        let com_sobra = (self.0 % divisor).unsigned_abs();
        let passo = self.0.signum();
        Ok((0..u64::from(partes))
            .map(|i| Self(if i < com_sobra { base + passo } else { base }))
            .collect())
    }

    /// Le um valor escrito como no Brasil: `84,90`, `1.234,56`, `84`, `-7,5`, `R$ 10,00`.
    ///
    /// A virgula separa os centavos (um ou dois digitos) e o ponto separa os milhares (grupos de tres). Sem
    /// virgula, um ponto so' seguido de um ou dois digitos tambem separa os centavos (`84.90`). Mais de dois
    /// digitos de centavos sao recusados: o valor nao e' arredondado na leitura.
    ///
    /// # Errors
    /// [`Invalido::Dinheiro`] se o texto nao for um valor; [`Invalido::Estouro`] se nao couber.
    pub fn de_texto(texto: &str) -> Result<Self, Invalido> {
        let (sinal_antes, resto) = tirar_sinal(texto.trim());
        let resto = resto.strip_prefix("R$").map_or(resto, str::trim_start);
        let (sinal_depois, numero) = tirar_sinal(resto);
        let negativo = match (sinal_antes, sinal_depois) {
            (Some(_), Some(_)) => return Err(Invalido::Dinheiro),
            (antes, depois) => antes.or(depois).unwrap_or(false),
        };
        let (inteiro, decimal) = separar(numero);
        let reais = ler_inteiro(inteiro)?;
        let centavos = ler_decimal(decimal)?;
        let total = reais
            .checked_mul(100)
            .and_then(|r| r.checked_add(centavos))
            .ok_or(Invalido::Estouro)?;
        Ok(Self(if negativo { -total } else { total }))
    }
}

/// Escreve o valor como no Brasil, com ponto nos milhares e virgula nos centavos: `-1.234,56`.
impl fmt::Display for Dinheiro {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let total = self.0.unsigned_abs();
        let inteiro = (total / 100).to_string();
        if self.0 < 0 {
            f.write_char('-')?;
        }
        for (i, digito) in inteiro.chars().enumerate() {
            if i > 0 && (inteiro.len() - i).is_multiple_of(3) {
                f.write_char('.')?;
            }
            f.write_char(digito)?;
        }
        write!(f, ",{:02}", total % 100)
    }
}

/// Tira o sinal do comeco do texto: `Some(true)` para menos, `Some(false)` para mais, `None` sem sinal.
fn tirar_sinal(texto: &str) -> (Option<bool>, &str) {
    if let Some(resto) = texto.strip_prefix('-') {
        (Some(true), resto.trim_start())
    } else if let Some(resto) = texto.strip_prefix('+') {
        (Some(false), resto.trim_start())
    } else {
        (None, texto)
    }
}

/// Separa a parte inteira da parte dos centavos (`None` quando o texto nao traz centavos).
fn separar(numero: &str) -> (&str, Option<&str>) {
    if let Some((inteiro, decimal)) = numero.split_once(',') {
        return (inteiro, Some(decimal));
    }
    match numero.rsplit_once('.') {
        Some((inteiro, decimal)) if !inteiro.contains('.') && decimal.len() <= 2 => {
            (inteiro, Some(decimal))
        }
        _ => (numero, None),
    }
}

/// O numero formado so' por digitos.
fn digitos(texto: &str) -> Result<i64, Invalido> {
    if texto.is_empty() || !texto.bytes().all(|b| b.is_ascii_digit()) {
        return Err(Invalido::Dinheiro);
    }
    texto
        .bytes()
        .try_fold(0i64, |v, b| {
            v.checked_mul(10)?.checked_add(i64::from(b - b'0'))
        })
        .ok_or(Invalido::Estouro)
}

/// A parte inteira: so' digitos, ou grupos de milhar separados por ponto (o primeiro com um a tres digitos, sem zero
/// na frente, e os outros com tres). `0.500` nao e' milhar: e' o meio escrito com ponto, e lido como quinhentos seria
/// mil vezes o valor.
fn ler_inteiro(inteiro: &str) -> Result<i64, Invalido> {
    if !inteiro.contains('.') {
        return digitos(inteiro);
    }
    let mut grupos = inteiro.split('.');
    let primeiro = grupos.next().unwrap_or_default();
    if primeiro.is_empty() || primeiro.len() > 3 || primeiro.starts_with('0') {
        return Err(Invalido::Dinheiro);
    }
    let mut juntos = String::from(primeiro);
    for grupo in grupos {
        if grupo.len() != 3 {
            return Err(Invalido::Dinheiro);
        }
        juntos.push_str(grupo);
    }
    digitos(&juntos)
}

/// Os centavos: um digito sao dezenas de centavo (`,5` e' cinquenta), dois sao os centavos.
fn ler_decimal(decimal: Option<&str>) -> Result<i64, Invalido> {
    let Some(decimal) = decimal else {
        return Ok(0);
    };
    let valor = digitos(decimal)?;
    match decimal.len() {
        1 => Ok(valor * 10),
        2 => Ok(valor),
        _ => Err(Invalido::Dinheiro),
    }
}
