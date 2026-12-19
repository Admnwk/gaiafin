// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! O valor ou a regra recusada. Nunca leva o valor recusado: so' o que aconteceu.

/// O que os tipos de valor e os registros recusam.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum Invalido {
    /// O texto nao e' um valor em dinheiro.
    #[error("o texto nao e' um valor em dinheiro")]
    Dinheiro,
    /// A conta passou do maior valor que o programa guarda.
    #[error("a conta passou do maior valor que o programa guarda")]
    Estouro,
    /// Divisao por zero, por numero negativo ou em partes demais.
    #[error("divisor fora do aceito")]
    Divisor,
    /// A data nao existe no calendario ou esta' fora dos anos aceitos.
    #[error("a data nao existe no calendario")]
    Data,
    /// O identificador nao tem o formato esperado.
    #[error("o identificador nao tem o formato esperado")]
    Id,
    /// Texto vazio onde nao pode, longo demais ou com caractere de controle.
    #[error("texto vazio, longo demais ou com caractere de controle")]
    Texto,
    /// Falta um campo obrigatorio para criar o registro.
    #[error("falta campo obrigatorio para criar o registro")]
    Incompleto,
    /// Lancamento de valor zero.
    #[error("lancamento de valor zero")]
    ValorZero,
    /// Transferencia de valor zero ou negativo.
    #[error("a transferencia precisa de valor positivo")]
    ValorNaoPositivo,
    /// Valor acima do limite de um registro.
    #[error("valor acima do limite de um registro")]
    ForaDoLimite,
    /// A origem e o destino da transferencia sao a mesma conta.
    #[error("origem e destino sao a mesma conta")]
    MesmaConta,
    /// Os dias do cartao estao fora de 1 a 31 ou sao o mesmo.
    #[error("dias de fechamento e vencimento do cartao fora do aceito")]
    Ciclo,
    /// A regra da conta fixa nao fecha: intervalo, dia ou fim fora do aceito.
    #[error("regra da conta fixa fora do aceito")]
    Recorrencia,
    /// Limite ou conta de pagamento em conta que nao e' cartao, limite que nao e' positivo ou cartao que paga a si
    /// mesmo.
    #[error("campo de cartao fora do aceito")]
    Cartao,
    /// Parcela, numero de parcelas e grupo da compra nao fecham.
    #[error("parcelas fora do aceito")]
    Parcela,
    /// Conta fixa sem competencia, ou competencia sem conta fixa.
    #[error("conta fixa e competencia vem juntas")]
    Competencia,
    /// Teto que nao e' positivo.
    #[error("teto que nao e' positivo")]
    Teto,
    /// Meta com alvo que nao e' positivo ou com prazo antes do inicio.
    #[error("meta com alvo ou prazo fora do aceito")]
    Meta,
    /// Identidade de banco sem a chave da linha do extrato.
    #[error("identidade do extrato sem a chave da linha")]
    Identidade,
}

impl Invalido {
    /// O codigo estavel da recusa, para quem mostra escolher o texto.
    #[must_use]
    pub const fn codigo(&self) -> &'static str {
        match self {
            Self::Dinheiro => "valor.ilegivel",
            Self::Estouro => "valor.estouro",
            Self::Divisor => "valor.divisor",
            Self::Data => "data.invalida",
            Self::Id => "id.invalido",
            Self::Texto => "texto.invalido",
            Self::Incompleto => "registro.incompleto",
            Self::ValorZero => "lancamento.valor_zero",
            Self::ValorNaoPositivo => "transferencia.valor",
            Self::ForaDoLimite => "valor.fora_do_limite",
            Self::MesmaConta => "transferencia.mesma_conta",
            Self::Ciclo => "cartao.ciclo",
            Self::Recorrencia => "recorrencia.regra",
            Self::Cartao => "cartao.campos",
            Self::Parcela => "lancamento.parcela",
            Self::Competencia => "lancamento.competencia",
            Self::Teto => "teto.valor",
            Self::Meta => "meta.campos",
            Self::Identidade => "lancamento.identidade",
        }
    }
}
