// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! As leituras: as listas de registros vivos, o saldo de uma conta e os totais de um periodo.
//!
//! Registro excluido nao aparece em lista nem entra em soma. As somas sao feitas em centavos inteiros e conferem
//! o estouro.

use crate::banco::Banco;
use crate::tabelas::listar;
use crate::Erro;
use fin_tipos::{
    Categoria, Conta, Data, Dinheiro, Espaco, Id, Invalido, Lancamento, Transferencia,
};

/// O que entrou e o que saiu num periodo. Transferencia entre contas nao e' entrada nem saida.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Totais {
    /// A soma dos lancamentos de valor positivo.
    pub entradas: Dinheiro,
    /// A soma dos lancamentos de valor negativo (um valor negativo ou zero).
    pub saidas: Dinheiro,
}

impl Totais {
    /// As entradas menos as saidas: o que sobrou (positivo) ou faltou (negativo) no periodo.
    ///
    /// # Errors
    /// [`Invalido::Estouro`] se a soma nao couber.
    pub fn resultado(&self) -> Result<Dinheiro, Invalido> {
        self.entradas.somar(self.saidas)
    }
}

impl Banco {
    /// Os espacos, do mais antigo para o mais novo.
    ///
    /// # Errors
    /// [`Erro::Banco`] se a leitura falhar.
    pub fn espacos(&self) -> Result<Vec<Espaco>, Erro> {
        listar(&self.con, "1 = 1 ORDER BY id", ())
    }

    /// As contas do espaco (as arquivadas tambem), da mais antiga para a mais nova.
    ///
    /// # Errors
    /// [`Erro::Banco`] se a leitura falhar.
    pub fn contas(&self, espaco: Id) -> Result<Vec<Conta>, Erro> {
        listar(
            &self.con,
            "espaco_id = ?1 ORDER BY id",
            [espaco.to_string()],
        )
    }

    /// As categorias do espaco (as arquivadas tambem), da mais antiga para a mais nova.
    ///
    /// # Errors
    /// [`Erro::Banco`] se a leitura falhar.
    pub fn categorias(&self, espaco: Id) -> Result<Vec<Categoria>, Erro> {
        listar(
            &self.con,
            "espaco_id = ?1 ORDER BY id",
            [espaco.to_string()],
        )
    }

    /// Os lancamentos do espaco entre as duas datas (as duas entram), do dia mais recente para o mais antigo; no
    /// mesmo dia, do ultimo criado para o primeiro.
    ///
    /// # Errors
    /// [`Erro::Banco`] se a leitura falhar.
    pub fn lancamentos(&self, espaco: Id, de: Data, ate: Data) -> Result<Vec<Lancamento>, Erro> {
        listar(
            &self.con,
            "espaco_id = ?1 AND data BETWEEN ?2 AND ?3 ORDER BY data DESC, id DESC",
            (espaco.to_string(), de.to_string(), ate.to_string()),
        )
    }

    /// As transferencias do espaco entre as duas datas (as duas entram), na mesma ordem dos lancamentos.
    ///
    /// # Errors
    /// [`Erro::Banco`] se a leitura falhar.
    pub fn transferencias(
        &self,
        espaco: Id,
        de: Data,
        ate: Data,
    ) -> Result<Vec<Transferencia>, Erro> {
        listar(
            &self.con,
            "espaco_id = ?1 AND data BETWEEN ?2 AND ?3 ORDER BY data DESC, id DESC",
            (espaco.to_string(), de.to_string(), ate.to_string()),
        )
    }

    /// O saldo da conta: o saldo inicial, mais os lancamentos, mais o que entrou por transferencia, menos o que
    /// saiu por transferencia. Com `ate`, so' conta o que aconteceu ate' aquele dia (ele entra).
    ///
    /// # Errors
    /// [`Erro::NaoEncontrado`] se a conta nao existir ou estiver excluida; [`Erro::Invalido`] se a soma nao couber.
    pub fn saldo(&self, conta: Id, ate: Option<Data>) -> Result<Dinheiro, Erro> {
        let conta: Conta = self.obter(conta)?;
        let ate = ate.map(|dia| dia.to_string());
        let soma = |sql: &str| -> Result<Dinheiro, Erro> {
            let centavos: i64 = self
                .con
                .query_row(sql, (conta.id.to_string(), &ate), |l| l.get(0))?;
            Ok(Dinheiro::de_centavos(centavos))
        };
        let lancado = soma(
            "SELECT coalesce(sum(valor), 0) FROM lancamento
             WHERE conta_id = ?1 AND excluido = 0 AND (?2 IS NULL OR data <= ?2)",
        )?;
        let entrou = soma(
            "SELECT coalesce(sum(valor), 0) FROM transferencia
             WHERE destino_id = ?1 AND excluido = 0 AND (?2 IS NULL OR data <= ?2)",
        )?;
        let saiu = soma(
            "SELECT coalesce(sum(valor), 0) FROM transferencia
             WHERE origem_id = ?1 AND excluido = 0 AND (?2 IS NULL OR data <= ?2)",
        )?;
        Ok(Dinheiro::soma([conta.saldo_inicial, lancado, entrou])?.subtrair(saiu)?)
    }

    /// O que entrou e o que saiu do espaco entre as duas datas (as duas entram).
    ///
    /// # Errors
    /// [`Erro::Banco`] se a leitura falhar.
    pub fn totais(&self, espaco: Id, de: Data, ate: Data) -> Result<Totais, Erro> {
        let (entradas, saidas): (i64, i64) = self.con.query_row(
            "SELECT coalesce(sum(CASE WHEN valor > 0 THEN valor END), 0),
                    coalesce(sum(CASE WHEN valor < 0 THEN valor END), 0)
             FROM lancamento
             WHERE espaco_id = ?1 AND excluido = 0 AND data BETWEEN ?2 AND ?3",
            (espaco.to_string(), de.to_string(), ate.to_string()),
            |l| Ok((l.get(0)?, l.get(1)?)),
        )?;
        Ok(Totais {
            entradas: Dinheiro::de_centavos(entradas),
            saidas: Dinheiro::de_centavos(saidas),
        })
    }
}
