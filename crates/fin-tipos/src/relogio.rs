// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! O instante de um registro e o relogio que ordena as operacoes.

use serde::{Deserialize, Serialize};

/// Um instante: milissegundos desde 1970, sem fuso. Quem mostra converte para a hora local.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct Instante(i64);

impl Instante {
    /// O instante a partir dos milissegundos desde 1970.
    #[must_use]
    pub const fn de_ms(milissegundos: i64) -> Self {
        Self(milissegundos)
    }

    /// Os milissegundos desde 1970.
    #[must_use]
    pub const fn ms(self) -> i64 {
        self.0
    }
}

/// O relogio das operacoes: os milissegundos desde 1970 e um contador para as operacoes do mesmo milissegundo,
/// num numero so' (os 16 bits de baixo sao o contador).
///
/// Ele nunca anda para tras nem repete: se o relogio do aparelho atrasar ou parar, [`Relogio::proximo`] segue
/// contando a partir do ultimo valor usado. Assim a ordem das operacoes nao depende de o aparelho estar certo.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize,
)]
#[serde(transparent)]
pub struct Relogio(i64);

impl Relogio {
    /// Os bits de baixo guardados para o contador.
    const BITS_DO_CONTADOR: u32 = 16;

    /// O maior milissegundo que cabe: 47 bits, para o numero inteiro seguir positivo.
    pub const MS_MAXIMO: i64 = (1 << 47) - 1;

    /// O relogio no milissegundo e no contador informados. Milissegundo negativo vira zero e o que passar de
    /// [`Relogio::MS_MAXIMO`] fica nele.
    #[must_use]
    pub const fn novo(milissegundos: i64, contador: u16) -> Self {
        let ms = if milissegundos < 0 {
            0
        } else if milissegundos > Self::MS_MAXIMO {
            Self::MS_MAXIMO
        } else {
            milissegundos
        };
        Self((ms << Self::BITS_DO_CONTADOR) | contador as i64)
    }

    /// O relogio a partir do numero guardado.
    #[must_use]
    pub const fn de_inteiro(valor: i64) -> Self {
        Self(valor)
    }

    /// O numero que e' guardado.
    #[must_use]
    pub const fn inteiro(self) -> i64 {
        self.0
    }

    /// Os milissegundos desde 1970.
    #[must_use]
    pub const fn milissegundos(self) -> i64 {
        self.0 >> Self::BITS_DO_CONTADOR
    }

    /// O contador dentro do milissegundo.
    #[must_use]
    pub const fn contador(self) -> u16 {
        (self.0 & 0xffff) as u16
    }

    /// O instante deste relogio.
    #[must_use]
    pub const fn instante(self) -> Instante {
        Instante::de_ms(self.milissegundos())
    }

    /// O valor seguinte, sempre maior que este: o relogio do aparelho com o contador em zero, se ele estiver
    /// adiante; senao, este valor mais um (o contador cheio passa para o milissegundo seguinte).
    #[must_use]
    pub const fn proximo(self, agora_ms: i64) -> Self {
        let agora = Self::novo(agora_ms, 0);
        if agora.0 > self.0 {
            agora
        } else {
            Self(self.0.saturating_add(1))
        }
    }
}
