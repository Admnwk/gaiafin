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
use rusqlite::OptionalExtension;

/// O que entrou e o que saiu num periodo. Transferencia entre contas nao e' entrada nem saida.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Totais {
    /// A soma dos lancamentos de valor positivo.
    pub entradas: Dinheiro,
    /// A soma dos lancamentos de valor negativo (um valor negativo ou zero).
    pub saidas: Dinheiro,
}

/// Onde o dinheiro do espaco esta': o saldo de cada conta e a soma deles.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Posicao {
    /// Cada conta do espaco com o saldo dela, da mais antiga para a mais nova.
    pub contas: Vec<(Conta, Dinheiro)>,
    /// A soma dos saldos. Conta de cartao com fatura aberta tem saldo negativo e diminui a soma.
    pub total: Dinheiro,
}

/// O que quem usa o espaco costuma escolher.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Habitos {
    /// A conta do ultimo lancamento criado, se ela ainda estiver em uso.
    pub conta: Option<Id>,
    /// As categorias de despesa mais usadas, da mais frequente para a menos.
    pub despesas: Vec<Id>,
    /// As categorias de receita mais usadas, da mais frequente para a menos.
    pub receitas: Vec<Id>,
}

impl Habitos {
    /// Quantos lancamentos recentes de cada sinal sao olhados.
    pub const JANELA: u32 = 60;
    /// Quantas categorias, no maximo, cada lista traz.
    pub const CATEGORIAS: u32 = 8;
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

/// As tres somas do saldo de uma conta ate' um dia. Cada uma sai inteira do indice dela, sem ir a' linha: elas rodam a
/// cada gravacao, para todas as contas.
pub(crate) const LANCADO: &str = "SELECT coalesce(sum(valor), 0) FROM lancamento
     WHERE conta_id = ?1 AND excluido = 0 AND (?2 IS NULL OR data <= ?2)";
pub(crate) const ENTROU: &str = "SELECT coalesce(sum(valor), 0) FROM transferencia
     WHERE destino_id = ?1 AND excluido = 0 AND (?2 IS NULL OR data <= ?2)";
pub(crate) const SAIU: &str = "SELECT coalesce(sum(valor), 0) FROM transferencia
     WHERE origem_id = ?1 AND excluido = 0 AND (?2 IS NULL OR data <= ?2)";

/// A conta do ultimo lancamento criado no espaco. `CROSS JOIN`: os lancamentos vem primeiro, do mais novo para tras, e a
/// leitura para no que serve.
pub(crate) const CONTA_DO_ULTIMO: &str = "SELECT l.conta_id FROM lancamento l
     CROSS JOIN conta a ON a.id = l.conta_id AND a.excluido = 0 AND a.arquivada = 0
     WHERE l.espaco_id = ?1 AND l.excluido = 0
     ORDER BY l.id DESC LIMIT 1";

/// As categorias mais usadas nos ultimos lancamentos com o `sinal` pedido.
pub(crate) fn mais_usadas(sinal: &str) -> String {
    format!(
        "SELECT r.categoria_id FROM
            (SELECT categoria_id, id FROM lancamento
             WHERE espaco_id = ?1 AND excluido = 0 AND {sinal} AND categoria_id IS NOT NULL
             ORDER BY id DESC LIMIT ?2) r
         JOIN categoria c ON c.id = r.categoria_id AND c.excluido = 0 AND c.arquivada = 0
         GROUP BY r.categoria_id
         ORDER BY count(*) DESC, max(r.id) DESC
         LIMIT ?3"
    )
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
        self.saldo_da(&conta, ate)
    }

    /// A posicao do espaco: o saldo de cada conta (as arquivadas tambem, porque o dinheiro delas continua
    /// existindo) e a soma de todos. Com `ate`, so' conta o que aconteceu ate' aquele dia (ele entra).
    ///
    /// # Errors
    /// [`Erro::Invalido`] se uma soma nao couber; [`Erro::Banco`] se a leitura falhar.
    pub fn posicao(&self, espaco: Id, ate: Option<Data>) -> Result<Posicao, Erro> {
        let mut contas = Vec::new();
        for conta in self.contas(espaco)? {
            let saldo = self.saldo_da(&conta, ate)?;
            contas.push((conta, saldo));
        }
        let total = Dinheiro::soma(contas.iter().map(|(_, saldo)| *saldo))?;
        Ok(Posicao { contas, total })
    }

    /// Os habitos de quem usa o espaco, tirados dos ultimos lancamentos: servem para o aplicativo sugerir a conta
    /// e as categorias antes de alguem escolher.
    ///
    /// # Errors
    /// [`Erro::Banco`] se a leitura falhar.
    pub fn habitos(&self, espaco: Id) -> Result<Habitos, Erro> {
        let conta: Option<String> = self
            .con
            .query_row(CONTA_DO_ULTIMO, [espaco.to_string()], |l| l.get(0))
            .optional()?;
        let conta = match conta {
            Some(texto) => Some(Id::de_texto(&texto)?),
            None => None,
        };
        Ok(Habitos {
            conta,
            despesas: self.categorias_mais_usadas(espaco, "valor < 0")?,
            receitas: self.categorias_mais_usadas(espaco, "valor > 0")?,
        })
    }

    /// As categorias vivas e em uso mais frequentes nos ultimos [`Habitos::JANELA`] lancamentos do sinal pedido;
    /// no empate, a usada por ultimo vem antes.
    fn categorias_mais_usadas(&self, espaco: Id, sinal: &str) -> Result<Vec<Id>, Erro> {
        let mut consulta = self.con.prepare(&mais_usadas(sinal))?;
        let linhas = consulta.query_map(
            (espaco.to_string(), Habitos::JANELA, Habitos::CATEGORIAS),
            |l| l.get::<_, String>(0),
        )?;
        let mut categorias = Vec::new();
        for texto in linhas {
            categorias.push(Id::de_texto(&texto?)?);
        }
        Ok(categorias)
    }

    /// O saldo de uma conta ja' lida.
    fn saldo_da(&self, conta: &Conta, ate: Option<Data>) -> Result<Dinheiro, Erro> {
        let ate = ate.map(|dia| dia.to_string());
        let soma = |sql: &str| -> Result<Dinheiro, Erro> {
            let centavos: i64 = self
                .con
                .query_row(sql, (conta.id.to_string(), &ate), |l| l.get(0))?;
            Ok(Dinheiro::de_centavos(centavos))
        };
        let lancado = soma(LANCADO)?;
        let entrou = soma(ENTROU)?;
        let saiu = soma(SAIU)?;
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
