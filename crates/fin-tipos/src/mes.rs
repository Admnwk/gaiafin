// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Um mes do calendario: a fatura do cartao e a competencia de uma conta fixa sao um mes, nao um dia.

use crate::data::numero;
use crate::{Data, Invalido};
use std::fmt;

/// Um mes de um ano, entre os anos aceitos por [`Data`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Mes {
    ano: u16,
    mes: u8,
}

impl Mes {
    /// O mes (1 a 12) do ano informado.
    ///
    /// # Errors
    /// [`Invalido::Data`] se o mes nao existir ou o ano estiver fora do aceito.
    pub fn novo(ano: u16, mes: u8) -> Result<Self, Invalido> {
        Data::nova(ano, mes, 1).map(Data::mes_inteiro)
    }

    /// O mes de uma data que ja' existe.
    pub(crate) const fn de_data(ano: u16, mes: u8) -> Self {
        Self { ano, mes }
    }

    /// Le o mes no formato `AAAA-MM`, exatamente assim.
    ///
    /// # Errors
    /// [`Invalido::Data`] se o texto tiver outro formato ou o mes nao existir.
    pub fn de_iso(texto: &str) -> Result<Self, Invalido> {
        let b = texto.as_bytes();
        if b.len() != 7 || b[4] != b'-' {
            return Err(Invalido::Data);
        }
        let mes = u8::try_from(numero(&b[5..])?).map_err(|_| Invalido::Data)?;
        Self::novo(numero(&b[..4])?, mes)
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

    /// Quantos meses ha' contando a partir do mes 1 do ano 0: serve para somar e comparar.
    const fn indice(self) -> i64 {
        self.ano as i64 * 12 + self.mes as i64 - 1
    }

    /// O mes `meses` meses depois (antes, se negativo).
    ///
    /// # Errors
    /// [`Invalido::Data`] se o ano sair do aceito.
    pub fn somar(self, meses: i32) -> Result<Self, Invalido> {
        let indice = self.indice() + i64::from(meses);
        let ano = u16::try_from(indice.div_euclid(12)).map_err(|_| Invalido::Data)?;
        // o resto da divisao por 12 fica entre 0 e 11
        Self::novo(ano, indice.rem_euclid(12) as u8 + 1)
    }

    /// Quantos meses ha' deste mes ate' o outro (negativo se o outro vier antes).
    #[must_use]
    pub const fn meses_ate(self, outro: Self) -> i64 {
        outro.indice() - self.indice()
    }

    /// O dia do mes; dia que o mes nao tem cai no ultimo (31 em abril e' 30) e dia zero cai no primeiro.
    #[must_use]
    pub fn dia(self, dia: u8) -> Data {
        let ultimo = Data::dias_do_mes(self.ano, self.mes);
        Data::nova(self.ano, self.mes, dia.clamp(1, ultimo))
            .unwrap_or_else(|_| unreachable!("o mes existe e o dia foi limitado a ele"))
    }

    /// O primeiro dia do mes.
    #[must_use]
    pub fn primeiro_dia(self) -> Data {
        self.dia(1)
    }

    /// O ultimo dia do mes.
    #[must_use]
    pub fn ultimo_dia(self) -> Data {
        self.dia(31)
    }
}

/// Escreve o mes no formato `AAAA-MM`.
impl fmt::Display for Mes {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:04}-{:02}", self.ano, self.mes)
    }
}

crate::id::serde_por_texto!(Mes, Mes::de_iso);
