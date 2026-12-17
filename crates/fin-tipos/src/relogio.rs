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
///
/// O contador que [`Relogio::proximo`] usa vai so' ate' [`Relogio::CONTADOR_MAXIMO`]: o identificador de um
/// registro leva o contador em 12 bits, e passar dele embaralharia a ordem dos identificadores do mesmo
/// milissegundo. Um valor guardado com o contador maior (de antes dessa regra) continua valendo.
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

    /// O maior contador que [`Relogio::proximo`] usa: os 12 bits que cabem no identificador de um registro.
    pub const CONTADOR_MAXIMO: u16 = (1 << 12) - 1;

    /// O relogio no milissegundo e no contador informados. Milissegundo negativo vira zero e o que passar de
    /// [`Relogio::MS_MAXIMO`] fica nele.
    #[must_use]
    pub fn novo(milissegundos: i64, contador: u16) -> Self {
        let ms = milissegundos.clamp(0, Self::MS_MAXIMO);
        Self((ms << Self::BITS_DO_CONTADOR) + i64::from(contador))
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
    /// adiante; senao, este valor mais um. Passado de [`Relogio::CONTADOR_MAXIMO`], vai para o milissegundo
    /// seguinte com o contador em zero.
    #[must_use]
    pub fn proximo(self, agora_ms: i64) -> Self {
        let agora = Self::novo(agora_ms, 0);
        if agora.0 > self.0 {
            return agora;
        }
        let seguinte = if self.contador() >= Self::CONTADOR_MAXIMO {
            Self::novo(self.milissegundos().saturating_add(1), 0)
        } else {
            Self(self.0.saturating_add(1))
        };
        // no fim do numero o milissegundo seguinte nao cabe: segue contando ate' o fim, sem andar para tras
        if seguinte.0 > self.0 {
            seguinte
        } else {
            Self(self.0.saturating_add(1))
        }
    }
}
