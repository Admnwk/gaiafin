// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A data de um lancamento: um dia do calendario, sem hora e sem fuso.
//!
//! E' a data de quem usa o programa (o dia em que a compra foi feita, no lugar onde a pessoa esta'), e por isso
//! quem a informa e' o aplicativo. O nucleo nunca a tira do relogio do aparelho.

use crate::{Invalido, Mes};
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

    /// O mes da data.
    #[must_use]
    pub const fn mes_inteiro(self) -> Mes {
        Mes::de_data(self.ano, self.mes)
    }

    /// Quantos dias se passaram de 1970-01-01 ate' a data (negativo antes dela).
    ///
    /// Conta do calendario civil em eras de 400 anos (H. Hinnant, "chrono-Compatible Low-Level Date
    /// Algorithms", `days_from_civil`).
    #[must_use]
    pub fn dias_corridos(self) -> i64 {
        let ano = i64::from(self.ano) - i64::from(self.mes <= 2);
        let era = ano.div_euclid(400);
        let ano_da_era = ano - era * 400;
        let mes = i64::from(self.mes);
        let dia_do_ano =
            (153 * (mes + if mes > 2 { -3 } else { 9 }) + 2) / 5 + i64::from(self.dia) - 1;
        let dia_da_era = ano_da_era * 365 + ano_da_era / 4 - ano_da_era / 100 + dia_do_ano;
        era * 146_097 + dia_da_era - 719_468
    }

    /// A data que fica `dias` corridos depois de 1970-01-01 (o inverso de [`Data::dias_corridos`]).
    ///
    /// # Errors
    /// [`Invalido::Data`] se o ano sair do aceito.
    pub fn de_dias_corridos(dias: i64) -> Result<Self, Invalido> {
        let z = dias.checked_add(719_468).ok_or(Invalido::Data)?;
        let era = z.div_euclid(146_097);
        let dia_da_era = z - era * 146_097;
        let ano_da_era =
            (dia_da_era - dia_da_era / 1460 + dia_da_era / 36_524 - dia_da_era / 146_096) / 365;
        let dia_do_ano = dia_da_era - (365 * ano_da_era + ano_da_era / 4 - ano_da_era / 100);
        let m = (5 * dia_do_ano + 2) / 153;
        let dia = dia_do_ano - (153 * m + 2) / 5 + 1;
        let mes = if m < 10 { m + 3 } else { m - 9 };
        let ano = ano_da_era + era * 400 + i64::from(mes <= 2);
        let ano = u16::try_from(ano).map_err(|_| Invalido::Data)?;
        // mes de 1 a 12 e dia de 1 a 31 por construcao
        Self::nova(ano, mes as u8, dia as u8)
    }

    /// A data `dias` dias depois (antes, se negativo).
    ///
    /// # Errors
    /// [`Invalido::Data`] se o ano sair do aceito.
    pub fn somar_dias(self, dias: i64) -> Result<Self, Invalido> {
        let total = self
            .dias_corridos()
            .checked_add(dias)
            .ok_or(Invalido::Data)?;
        Self::de_dias_corridos(total)
    }

    /// Quantos dias ha' desta data ate' a outra (negativo se a outra vier antes).
    #[must_use]
    pub fn dias_ate(self, outra: Self) -> i64 {
        outra.dias_corridos() - self.dias_corridos()
    }

    /// O dia da semana: 0 e' domingo, 6 e' sabado. As telas usam o calendario do aparelho; este e' o do nucleo, conferido
    /// dia a dia, para regra que dependa dele.
    #[must_use]
    pub fn dia_da_semana(self) -> u8 {
        // 1970-01-01 foi uma quinta-feira; o resto fica entre 0 e 6
        (self.dias_corridos() + 4).rem_euclid(7) as u8
    }

    /// A data `meses` meses depois (antes, se negativo), no mesmo dia; dia que nao existe no mes de chegada cai no
    /// ultimo dia dele (31 de janeiro mais um mes da' 28 ou 29 de fevereiro).
    ///
    /// # Errors
    /// [`Invalido::Data`] se o ano sair do aceito.
    pub fn somar_meses(self, meses: i32) -> Result<Self, Invalido> {
        Ok(self.mes_inteiro().somar(meses)?.dia(self.dia))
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
pub(crate) fn numero(trecho: &[u8]) -> Result<u16, Invalido> {
    trecho.iter().try_fold(0u16, |v, b| {
        if b.is_ascii_digit() {
            Ok(v * 10 + u16::from(b - b'0'))
        } else {
            Err(Invalido::Data)
        }
    })
}
