// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! O identificador de um registro: 128 bits, sorteado no aparelho, sem depender de servidor nem de contador.
//!
//! E' o UUID da versao 7 do RFC 9562 (<https://www.rfc-editor.org/rfc/rfc9562>, secao 5.7): os 48 primeiros bits
//! sao os milissegundos desde 1970, e por isso os identificadores saem em ordem de criacao.

use crate::Invalido;
use std::fmt;

/// O identificador de um registro.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Id([u8; 16]);

impl Id {
    /// Monta o identificador a partir dos milissegundos desde 1970 e de dez bytes sorteados.
    ///
    /// Dos milissegundos entram os 48 bits de baixo. Dos bytes sorteados, seis bits sao trocados pela versao
    /// (os quatro de cima do primeiro byte viram `0111`) e pela variante (os dois de cima do terceiro viram `10`),
    /// como pedem as secoes 4.1 e 4.2 do RFC 9562.
    #[must_use]
    pub fn v7(milissegundos: u64, sorteio: [u8; 10]) -> Self {
        let mut bytes = [0u8; 16];
        bytes[..6].copy_from_slice(&milissegundos.to_be_bytes()[2..]);
        bytes[6..].copy_from_slice(&sorteio);
        bytes[6] = 0x70 | (bytes[6] & 0x0f);
        bytes[8] = 0x80 | (bytes[8] & 0x3f);
        Self(bytes)
    }

    /// Le o identificador no formato de 36 caracteres (`xxxxxxxx-xxxx-xxxx-xxxx-xxxxxxxxxxxx`), com as letras
    /// em maiusculas ou minusculas.
    ///
    /// # Errors
    /// [`Invalido::Id`] se o texto tiver outro formato.
    pub fn de_texto(texto: &str) -> Result<Self, Invalido> {
        let b = texto.as_bytes();
        if b.len() != 36 {
            return Err(Invalido::Id);
        }
        let mut bytes = [0u8; 16];
        let mut lidos = 0usize;
        for (i, c) in b.iter().enumerate() {
            if matches!(i, 8 | 13 | 18 | 23) {
                if *c != b'-' {
                    return Err(Invalido::Id);
                }
                continue;
            }
            let valor = match c {
                b'0'..=b'9' => c - b'0',
                b'a'..=b'f' => c - b'a' + 10,
                b'A'..=b'F' => c - b'A' + 10,
                _ => return Err(Invalido::Id),
            };
            bytes[lidos / 2] = (bytes[lidos / 2] << 4) | valor;
            lidos += 1;
        }
        Ok(Self(bytes))
    }

    /// Os 16 bytes do identificador.
    #[must_use]
    pub const fn bytes(&self) -> &[u8; 16] {
        &self.0
    }
}

/// Escreve o identificador nos 36 caracteres do formato usual, com as letras em minusculas.
impl fmt::Display for Id {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (i, byte) in self.0.iter().enumerate() {
            if matches!(i, 4 | 6 | 8 | 10) {
                f.write_str("-")?;
            }
            write!(f, "{byte:02x}")?;
        }
        Ok(())
    }
}

impl fmt::Debug for Id {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Id({self})")
    }
}

/// Grava o tipo como o texto que ele escreve e le de volta pela funcao informada.
macro_rules! serde_por_texto {
    ($tipo:ty, $ler:path) => {
        impl serde::Serialize for $tipo {
            fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
                s.collect_str(self)
            }
        }

        impl<'de> serde::Deserialize<'de> for $tipo {
            fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
                let texto = <String as serde::Deserialize>::deserialize(d)?;
                $ler(&texto).map_err(serde::de::Error::custom)
            }
        }
    };
}
pub(crate) use serde_por_texto;

serde_por_texto!(Id, Id::de_texto);
