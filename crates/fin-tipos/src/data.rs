// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A data de um lancamento: um dia do calendario, sem hora e sem fuso.
//!
//! E' a data de quem usa o programa (o dia em que a compra foi feita, no lugar onde a pessoa esta'), e por isso
//! quem a informa e' o aplicativo. O nucleo nunca a tira do relogio do aparelho.

use crate::Invalido;
use std::fmt;

/// Um dia do calendario gregoriano, entre os anos [`Data::ANO_MINIMO`] e [`Data::ANO_MAXIMO`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Data {
    ano: u16,
    mes: u8,
    dia: u8,
}

impl Data {
    /// O primeiro ano aceito.
    pub const ANO_MINIMO: u16 = 1900;
    /// O ultimo ano aceito.
    pub const ANO_MAXIMO: u16 = 2999;

    /// A data do ano, mes (1 a 12) e dia informados.
    ///
    /// # Errors
    /// [`Invalido::Data`] se o dia nao existir no calendario ou o ano estiver fora do aceito.
    pub fn nova(ano: u16, mes: u8, dia: u8) -> Result<Self, Invalido> {
        let ano_aceito = (Self::ANO_MINIMO..=Self::ANO_MAXIMO).contains(&ano);
        if ano_aceito && (1..=Self::dias_do_mes(ano, mes)).contains(&dia) {
            Ok(Self { ano, mes, dia })
        } else {
            Err(Invalido::Data)
        }
    }

    /// Le a data no formato `AAAA-MM-DD`, exatamente assim.
    ///
    /// # Errors
    /// [`Invalido::Data`] se o texto tiver outro formato ou a data nao existir.
    pub fn de_iso(texto: &str) -> Result<Self, Invalido> {
        let b = texto.as_bytes();
        if b.len() != 10 || b[4] != b'-' || b[7] != b'-' {
            return Err(Invalido::Data);
        }
        let ano = numero(&b[..4])?;
        let mes = u8::try_from(numero(&b[5..7])?).map_err(|_| Invalido::Data)?;
        let dia = u8::try_from(numero(&b[8..])?).map_err(|_| Invalido::Data)?;
        Self::nova(ano, mes, dia)
    }

    /// O ano.
    #[must_use]
    pub const fn ano(self) -> u16 {
        self.ano
    }

    /// O mes, de 1 a 12.
    #[must_use]
    pub const fn mes(self) -> u8 {
        self.mes
    }

    /// O dia do mes.
    #[must_use]
    pub const fn dia(self) -> u8 {
        self.dia
    }

    /// O ano tem 29 de fevereiro: divisivel por 4, menos os seculos que nao sao divisiveis por 400.
    #[must_use]
    pub const fn bissexto(ano: u16) -> bool {
        ano.is_multiple_of(4) && (!ano.is_multiple_of(100) || ano.is_multiple_of(400))
    }

    /// Quantos dias tem o mes (1 a 12) naquele ano; zero se o mes nao existir.
    #[must_use]
    pub const fn dias_do_mes(ano: u16, mes: u8) -> u8 {
        match mes {
            1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
            4 | 6 | 9 | 11 => 30,
            2 if Self::bissexto(ano) => 29,
            2 => 28,
            _ => 0,
        }
    }
}

/// Escreve a data no formato `AAAA-MM-DD`.
impl fmt::Display for Data {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:04}-{:02}-{:02}", self.ano, self.mes, self.dia)
    }
}

crate::id::serde_por_texto!(Data, Data::de_iso);

/// O numero formado pelos digitos do trecho (no maximo quatro).
fn numero(trecho: &[u8]) -> Result<u16, Invalido> {
    trecho.iter().try_fold(0u16, |v, b| {
        if b.is_ascii_digit() {
            Ok(v * 10 + u16::from(b - b'0'))
        } else {
            Err(Invalido::Data)
        }
    })
}
