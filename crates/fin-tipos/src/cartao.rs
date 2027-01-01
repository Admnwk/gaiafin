// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! O ciclo do cartao de credito: em que fatura cai uma compra, quando a fatura fecha e quando ela vence.
//!
//! A fatura e' chamada pelo mes em que vence. A compra feita antes do dia do fechamento entra na fatura que fecha
//! naquele mes; a feita no dia do fechamento ou depois entra na seguinte. Por isso o dia do fechamento e' o melhor
//! dia de compra: e' o que da' mais tempo ate' pagar. Dia que o mes nao tem cai no ultimo dia dele; se com isso ela
//! venceria no proprio dia em que fecha, fecha na vespera.

use crate::{Data, Invalido, Mes};

/// Os dois dias do cartao: o do fechamento e o do vencimento da fatura.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Ciclo {
    fechamento: u8,
    vencimento: u8,
}

impl Ciclo {
    /// O ciclo com os dias (1 a 31) do fechamento e do vencimento. Vencimento antes do fechamento no calendario
    /// quer dizer que a fatura vence no mes seguinte ao do fechamento.
    ///
    /// # Errors
    /// [`Invalido::Ciclo`] se um dia estiver fora de 1 a 31 ou os dois forem o mesmo.
    pub fn novo(fechamento: u8, vencimento: u8) -> Result<Self, Invalido> {
        let dia = 1..=31;
        if dia.contains(&fechamento) && dia.contains(&vencimento) && fechamento != vencimento {
            Ok(Self {
                fechamento,
                vencimento,
            })
        } else {
            Err(Invalido::Ciclo)
        }
    }

    /// O dia do fechamento: tambem o melhor dia de compra.
    #[must_use]
    pub const fn dia_do_fechamento(self) -> u8 {
        self.fechamento
    }

    /// O dia do vencimento.
    #[must_use]
    pub const fn dia_do_vencimento(self) -> u8 {
        self.vencimento
    }

    /// A fatura vence no mes seguinte ao do fechamento.
    const fn vence_no_mes_seguinte(self) -> bool {
        self.vencimento < self.fechamento
    }

    /// O dia em que o cartao fecha no mes.
    fn fecha_no(self, mes: Mes) -> Data {
        let (fecha, vence) = (mes.dia(self.fechamento), mes.dia(self.vencimento));
        // a que vence no mes seguinte tem um mes inteiro: os dois dias cairem no mesmo numero nao muda nada nela
        if fecha == vence && !self.vence_no_mes_seguinte() {
            // so' acontece no ultimo dia do mes, com os dois dias no fim dele: a vespera e' sempre do mesmo mes
            mes.dia(fecha.dia() - 1)
        } else {
            fecha
        }
    }

    /// A fatura em que entra uma compra feita no dia informado.
    ///
    /// # Errors
    /// [`Invalido::Data`] se a fatura cair fora dos anos aceitos.
    pub fn fatura_da_compra(self, compra: Data) -> Result<Mes, Invalido> {
        let mes = compra.mes_inteiro();
        let fecha_em = if compra < self.fecha_no(mes) {
            mes
        } else {
            mes.somar(1)?
        };
        fecha_em.somar(i32::from(self.vence_no_mes_seguinte()))
    }

    /// O dia em que a fatura fecha: as compras dela vao do fechamento da anterior ate' a vespera deste.
    ///
    /// # Errors
    /// [`Invalido::Data`] se o dia cair fora dos anos aceitos.
    pub fn fechamento(self, fatura: Mes) -> Result<Data, Invalido> {
        let fecha_em = fatura.somar(-i32::from(self.vence_no_mes_seguinte()))?;
        Ok(self.fecha_no(fecha_em))
    }

    /// O dia em que a fatura vence.
    #[must_use]
    pub fn vencimento(self, fatura: Mes) -> Data {
        fatura.dia(self.vencimento)
    }
}
