// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A regra de uma conta fixa (aluguel, salario, assinatura) e as datas que ela gera.
//!
//! Cada ocorrencia tem uma competencia: o mes (mensal), o ano (anual) ou o dia (semanal) a que ela se refere. A
//! competencia nao leva o dia do vencimento: mudar o dia da conta fixa muda a data da mesma ocorrencia, sem criar
//! outra. Dia que o mes nao tem cai no ultimo dia dele.

use crate::data::numero;
use crate::{Data, Invalido, Mes};
use serde::{Deserialize, Serialize};
use std::fmt;

/// De quanto em quanto tempo a conta fixa volta.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Frequencia {
    /// Toda semana, no dia da semana do inicio.
    #[serde(rename = "semanal")]
    Semanal,
    /// Todo mes.
    #[serde(rename = "mensal")]
    Mensal,
    /// Todo ano, no mes do inicio.
    #[serde(rename = "anual")]
    Anual,
}

impl Frequencia {
    /// Todas as opcoes.
    pub const TODAS: &'static [Self] = &[Self::Semanal, Self::Mensal, Self::Anual];

    /// O texto que e' gravado.
    #[must_use]
    pub const fn texto(self) -> &'static str {
        match self {
            Self::Semanal => "semanal",
            Self::Mensal => "mensal",
            Self::Anual => "anual",
        }
    }

    /// A opcao a partir do texto gravado; `None` se nao for nenhuma.
    #[must_use]
    pub fn de_texto(texto: &str) -> Option<Self> {
        Self::TODAS.iter().copied().find(|f| f.texto() == texto)
    }
}

/// A que periodo uma ocorrencia se refere.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Competencia {
    /// O ano, numa conta anual (`AAAA`).
    Ano(u16),
    /// O mes, numa conta mensal (`AAAA-MM`).
    Mes(Mes),
    /// O dia, numa conta semanal (`AAAA-MM-DD`).
    Dia(Data),
}

impl Competencia {
    /// Le a competencia: `AAAA`, `AAAA-MM` ou `AAAA-MM-DD`.
    ///
    /// # Errors
    /// [`Invalido::Data`] se o texto nao for nenhum dos tres ou o periodo nao existir.
    pub fn de_texto(texto: &str) -> Result<Self, Invalido> {
        match texto.len() {
            4 => {
                let ano = numero(texto.as_bytes())?;
                Mes::novo(ano, 1).map(|_| Self::Ano(ano))
            }
            7 => Mes::de_iso(texto).map(Self::Mes),
            10 => Data::de_iso(texto).map(Self::Dia),
            _ => Err(Invalido::Data),
        }
    }
}

/// Escreve a competencia como `AAAA`, `AAAA-MM` ou `AAAA-MM-DD`.
impl fmt::Display for Competencia {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Ano(ano) => write!(f, "{ano:04}"),
            Self::Mes(mes) => mes.fmt(f),
            Self::Dia(dia) => dia.fmt(f),
        }
    }
}

crate::id::serde_por_texto!(Competencia, Competencia::de_texto);

/// Uma vez em que a conta fixa acontece.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Ocorrencia {
    /// A que periodo ela se refere.
    pub competencia: Competencia,
    /// O dia em que ela cai.
    pub data: Data,
}

/// A regra de repeticao.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Regra {
    /// De quanto em quanto tempo.
    pub frequencia: Frequencia,
    /// A cada quantos periodos (1 = todo periodo; 2 com mensal = a cada dois meses).
    pub intervalo: u8,
    /// O dia do mes, na mensal e na anual; `None` usa o dia do inicio. A semanal nao usa.
    pub dia: Option<u8>,
    /// A primeira ocorrencia e' a primeira data da regra nesse dia ou depois.
    pub inicio: Data,
    /// A ultima ocorrencia e' a ultima data da regra nesse dia ou antes; `None` e' sem fim.
    pub fim: Option<Data>,
}

impl Regra {
    /// O maior intervalo aceito.
    pub const INTERVALO_MAXIMO: u8 = 12;
    /// Quantas ocorrencias, no maximo, uma consulta devolve.
    pub const OCORRENCIAS_MAXIMAS: usize = 1000;

    /// Confere a regra.
    ///
    /// # Errors
    /// [`Invalido::Recorrencia`] se o intervalo estiver fora de 1 a [`Regra::INTERVALO_MAXIMO`], o dia fora de 1
    /// a 31 ou o fim antes do inicio.
    pub fn conferir(&self) -> Result<(), Invalido> {
        let intervalo_ok = (1..=Self::INTERVALO_MAXIMO).contains(&self.intervalo);
        let dia_ok = self.dia.is_none_or(|d| (1..=31).contains(&d));
        let fim_ok = self.fim.is_none_or(|fim| fim >= self.inicio);
        if intervalo_ok && dia_ok && fim_ok {
            Ok(())
        } else {
            Err(Invalido::Recorrencia)
        }
    }

    /// Quantos meses (mensal e anual) ou dias (semanal) ha' entre uma ocorrencia e a seguinte.
    fn passo(&self) -> i64 {
        let intervalo = i64::from(self.intervalo);
        match self.frequencia {
            Frequencia::Semanal => 7 * intervalo,
            Frequencia::Mensal => intervalo,
            Frequencia::Anual => 12 * intervalo,
        }
    }

    /// As duas regras passam pelas mesmas competencias (fora o que o inicio e o fim cortam): a mesma frequencia, o
    /// mesmo intervalo e o inicio num periodo que a outra tambem conta. O dia do vencimento nao entra nisso.
    #[must_use]
    pub fn mesma_sequencia(&self, outra: &Self) -> bool {
        if self.frequencia != outra.frequencia || self.intervalo != outra.intervalo {
            return false;
        }
        let distancia = match self.frequencia {
            Frequencia::Semanal => self.inicio.dias_ate(outra.inicio),
            Frequencia::Mensal => self
                .inicio
                .mes_inteiro()
                .meses_ate(outra.inicio.mes_inteiro()),
            Frequencia::Anual => {
                (i64::from(outra.inicio.ano()) - i64::from(self.inicio.ano())) * 12
            }
        };
        distancia.checked_rem_euclid(self.passo()) == Some(0)
    }

    /// A `k`-esima data da regra contando do inicio (pode cair antes dele, no mes do inicio) e a competencia dela.
    fn candidata(&self, k: i64) -> Result<Ocorrencia, Invalido> {
        let avanco = k.checked_mul(self.passo()).ok_or(Invalido::Data)?;
        if self.frequencia == Frequencia::Semanal {
            let data = self.inicio.somar_dias(avanco)?;
            return Ok(Ocorrencia {
                competencia: Competencia::Dia(data),
                data,
            });
        }
        let avanco = i32::try_from(avanco).map_err(|_| Invalido::Data)?;
        let mes = self.inicio.mes_inteiro().somar(avanco)?;
        let data = mes.dia(self.dia.unwrap_or(self.inicio.dia()));
        let competencia = match self.frequencia {
            Frequencia::Anual => Competencia::Ano(mes.ano()),
            _ => Competencia::Mes(mes),
        };
        Ok(Ocorrencia { competencia, data })
    }

    /// A ocorrencia esta' dentro do inicio e do fim.
    fn vale(&self, data: Data) -> bool {
        data >= self.inicio && self.fim.is_none_or(|fim| data <= fim)
    }

    /// As ocorrencias entre as duas datas (as duas entram), da primeira para a ultima; no maximo
    /// [`Regra::OCORRENCIAS_MAXIMAS`].
    ///
    /// # Errors
    /// [`Invalido::Recorrencia`] se a regra nao passar em [`Regra::conferir`].
    pub fn ocorrencias(&self, de: Data, ate: Data) -> Result<Vec<Ocorrencia>, Invalido> {
        self.conferir()?;
        // ate' a candidata `k`, nenhuma cai no periodo pedido: as datas so' crescem com `k`
        let distancia = match self.frequencia {
            Frequencia::Semanal => self.inicio.dias_ate(de),
            _ => self.inicio.mes_inteiro().meses_ate(de.mes_inteiro()),
        };
        let mut k = distancia.div_euclid(self.passo()).max(0);
        let mut ocorrencias = Vec::new();
        while ocorrencias.len() < Self::OCORRENCIAS_MAXIMAS {
            let Ok(candidata) = self.candidata(k) else {
                break;
            };
            if candidata.data > ate || self.fim.is_some_and(|fim| candidata.data > fim) {
                break;
            }
            if candidata.data >= de && self.vale(candidata.data) {
                ocorrencias.push(candidata);
            }
            k += 1;
        }
        Ok(ocorrencias)
    }

    /// A ocorrencia da competencia, se a regra tiver uma nela.
    #[must_use]
    pub fn ocorrencia(&self, competencia: Competencia) -> Option<Ocorrencia> {
        self.conferir().ok()?;
        let distancia = match (self.frequencia, competencia) {
            (Frequencia::Semanal, Competencia::Dia(dia)) => self.inicio.dias_ate(dia),
            (Frequencia::Mensal, Competencia::Mes(mes)) => self.inicio.mes_inteiro().meses_ate(mes),
            (Frequencia::Anual, Competencia::Ano(ano)) => {
                (i64::from(ano) - i64::from(self.inicio.ano())) * 12
            }
            _ => return None,
        };
        if distancia.rem_euclid(self.passo()) != 0 {
            return None;
        }
        let candidata = self.candidata(distancia / self.passo()).ok()?;
        self.vale(candidata.data).then_some(candidata)
    }
}
