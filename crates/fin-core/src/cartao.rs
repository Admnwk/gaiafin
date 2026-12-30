// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! O cartao de credito: a compra parcelada e as faturas.
//!
//! A fatura nao e' guardada: e' a soma dos lancamentos do cartao que entram nela. Pagar a fatura e' transferir para
//! a conta do cartao; o que foi pago cobre as faturas da mais velha para a mais nova, e o que sobra de uma fatura
//! paga em parte continua devido nela.

use crate::banco::{novo_id, Banco};
use crate::operacoes::proximo_relogio;
use crate::registros::mudar_na;
use crate::tabelas::{listar, vivo_no_espaco};
use crate::Erro;
use fin_tipos::{
    Campos, CamposLancamento, Ciclo, Conta, Data, Dinheiro, Id, Invalido, Lancamento, Mes,
};
use rusqlite::TransactionBehavior;
use std::collections::BTreeMap;

/// Em que pe' esta' a fatura no dia consultado.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SituacaoDaFatura {
    /// Ainda recebe compras: o fechamento nao chegou.
    Aberta,
    /// Fechou e ainda nao venceu, com valor a pagar.
    Fechada,
    /// Fechou e nao ha' nada a pagar.
    Paga,
    /// Venceu com valor a pagar.
    Vencida,
}

/// Uma fatura do cartao.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fatura {
    /// O mes do vencimento: o nome da fatura.
    pub mes: Mes,
    /// O dia em que fecha (as compras dela vao ate' a vespera).
    pub fechamento: Data,
    /// O dia em que vence.
    pub vencimento: Data,
    /// O total da fatura: compras menos estornos. Negativo quando os estornos passam das compras.
    pub valor: Dinheiro,
    /// Quanto dos pagamentos ficou com esta fatura.
    pub pago: Dinheiro,
    /// Quanto falta pagar (zero ou mais).
    pub restante: Dinheiro,
    /// Em que pe' ela esta'.
    pub situacao: SituacaoDaFatura,
}

/// O cartao e as faturas dele, no dia consultado.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cartao {
    /// A conta do cartao.
    pub conta: Conta,
    /// Os dias do fechamento e do vencimento.
    pub ciclo: Ciclo,
    /// O limite menos tudo o que esta' devido, parcelas futuras incluidas; `None` sem limite informado.
    pub disponivel: Option<Dinheiro>,
    /// As faturas com lancamento e a fatura aberta do dia, da mais velha para a mais nova.
    pub faturas: Vec<Fatura>,
}

impl Banco {
    /// Lanca uma compra em `parcelas` parcelas, numa transacao so'. O valor e' repartido sem perder centavo (as
    /// primeiras parcelas levam a sobra); a parcela `k` fica com a data da compra mais `k` meses e, no cartao, com
    /// a fatura da compra mais `k` meses. As parcelas dividem o mesmo grupo.
    ///
    /// # Errors
    /// [`Invalido::Parcela`] se `parcelas` estiver fora de 2 a [`Lancamento::PARCELAS_MAXIMAS`] ou se o valor
    /// nao der um centavo por parcela;
    /// [`Invalido::Incompleto`] sem conta, valor ou data; os mesmos erros de [`Banco::criar`].
    pub fn parcelar(
        &mut self,
        espaco: Id,
        campos: CamposLancamento,
        parcelas: u16,
    ) -> Result<Vec<Lancamento>, Erro> {
        if !(2..=Lancamento::PARCELAS_MAXIMAS).contains(&parcelas) {
            return Err(Invalido::Parcela.into());
        }
        let (Some(conta), Some(valor), Some(data)) = (campos.conta, campos.valor, campos.data)
        else {
            return Err(Invalido::Incompleto.into());
        };
        // cada parcela leva ao menos um centavo: R$ 0,02 em 3 teria uma parcela zero (o zero inteiro e' do registro)
        if valor.centavos() != 0 && valor.centavos().unsigned_abs() < u64::from(parcelas) {
            return Err(Invalido::Parcela.into());
        }
        let agora = (self.relogio)();
        let tx = self
            .con
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let conta: Conta = vivo_no_espaco(&tx, conta, espaco)?;
        let primeira_fatura = match (campos.fatura, conta.ciclo()) {
            (Some(fatura), _) => fatura,
            (None, Some(ciclo)) => Some(ciclo.fatura_da_compra(data)?),
            (None, None) => None,
        };
        let grupo = novo_id(proximo_relogio(&tx, agora)?)?;
        let mut criadas = Vec::with_capacity(usize::from(parcelas));
        for (k, parte) in (0..parcelas).zip(valor.repartir(u32::from(parcelas))?) {
            let fatura = primeira_fatura.map(|f| f.somar(i32::from(k))).transpose()?;
            let parcela = CamposLancamento {
                valor: Some(parte),
                data: Some(data.somar_meses(i32::from(k))?),
                fatura: Some(fatura),
                grupo: Some(grupo),
                parcela: Some(k + 1),
                parcelas: Some(parcelas),
                ..campos.clone()
            };
            criadas.push(mudar_na(&tx, agora, None, Some(espaco), parcela)?);
        }
        tx.commit()?;
        Ok(criadas)
    }

    /// Exclui as parcelas vivas de uma compra parcelada, numa transacao so', e devolve as que excluiu (para quem
    /// quiser desfazer, uma a uma, com [`Banco::restaurar`]).
    ///
    /// # Errors
    /// [`Erro::NaoEncontrado`] se nenhuma parcela viva tiver o grupo; [`Erro::Banco`] se a gravacao falhar.
    pub fn excluir_compra(&mut self, grupo: Id) -> Result<Vec<Lancamento>, Erro> {
        let agora = (self.relogio)();
        let tx = self
            .con
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let vivas: Vec<Lancamento> =
            listar(&tx, "grupo_id = ?1 ORDER BY parcela", [grupo.to_string()])?;
        if vivas.is_empty() {
            return Err(Erro::NaoEncontrado);
        }
        let mut excluidas = Vec::with_capacity(vivas.len());
        for parcela in vivas {
            excluidas.push(mudar_na::<Lancamento>(
                &tx,
                agora,
                Some(parcela.id),
                None,
                CamposLancamento::so_a_marca(true),
            )?);
        }
        tx.commit()?;
        Ok(excluidas)
    }

    /// Desfaz [`Banco::excluir_compra`]: restaura as parcelas informadas numa transacao so'. Se uma nao puder voltar
    /// (a conta foi excluida, por exemplo), nenhuma volta.
    ///
    /// # Errors
    /// [`Erro::NaoEncontrado`] se uma parcela nao existir; [`Erro::Referencia`] se a conta ou a categoria de que
    /// ela depende nao existirem mais; [`Erro::Banco`] se a gravacao falhar.
    pub fn restaurar_compra(&mut self, parcelas: &[Id]) -> Result<Vec<Lancamento>, Erro> {
        let agora = (self.relogio)();
        let tx = self
            .con
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let mut restauradas = Vec::with_capacity(parcelas.len());
        for &id in parcelas {
            restauradas.push(mudar_na::<Lancamento>(
                &tx,
                agora,
                Some(id),
                None,
                CamposLancamento::so_a_marca(false),
            )?);
        }
        tx.commit()?;
        Ok(restauradas)
    }

    /// As parcelas vivas de uma compra, da primeira para a ultima.
    ///
    /// # Errors
    /// [`Erro::Banco`] se a leitura falhar.
    pub fn parcelas(&self, grupo: Id) -> Result<Vec<Lancamento>, Erro> {
        listar(
            &self.con,
            "grupo_id = ?1 ORDER BY parcela",
            [grupo.to_string()],
        )
    }

    /// O cartao no dia `hoje`: as faturas com o que cada uma deve, o que ja' foi pago e em que pe' esta', e o
    /// limite disponivel.
    ///
    /// Lancamento de cartao sem fatura gravada (feito antes de o cartao ter os dias) entra na fatura da data dele.
    ///
    /// # Errors
    /// [`Erro::NaoEncontrado`] se a conta nao existir; [`Erro::Fatura`] se ela nao for cartao com os dois dias;
    /// [`Erro::Invalido`] se uma soma nao couber.
    pub fn cartao(&self, conta: Id, hoje: Data) -> Result<Cartao, Erro> {
        let conta: Conta = self.obter(conta)?;
        let ciclo = conta.ciclo().ok_or(Erro::Fatura)?;
        let lancamentos: Vec<Lancamento> =
            listar(&self.con, "conta_id = ?1", [conta.id.to_string()])?;
        let mut por_fatura: BTreeMap<Mes, Dinheiro> = BTreeMap::new();
        por_fatura.insert(ciclo.fatura_da_compra(hoje)?, Dinheiro::ZERO);
        for l in &lancamentos {
            let mes = match l.fatura {
                Some(mes) => mes,
                None => ciclo.fatura_da_compra(l.data)?,
            };
            let total = por_fatura.entry(mes).or_insert(Dinheiro::ZERO);
            // a compra entra negativa na conta e positiva na fatura
            *total = total.subtrair(l.valor)?;
        }
        let entrou = self.soma_de_transferencias("destino_id", conta.id)?;
        let saiu = self.soma_de_transferencias("origem_id", conta.id)?;
        // o que cobre faturas: os pagamentos e o saldo inicial (negativo e' divida de antes do primeiro lancamento)
        let mut credito = Dinheiro::soma([entrou, conta.saldo_inicial])?.subtrair(saiu)?;
        let mut faturas = Vec::with_capacity(por_fatura.len());
        for (mes, valor) in por_fatura {
            let devido = valor.max(Dinheiro::ZERO);
            let pago = credito.clamp(Dinheiro::ZERO, devido);
            // a fatura negativa (estorno maior que a compra) vira credito para as seguintes
            credito = credito
                .subtrair(pago)?
                .subtrair(valor.min(Dinheiro::ZERO))?;
            let restante = devido.subtrair(pago)?;
            let fechamento = ciclo.fechamento(mes)?;
            let vencimento = ciclo.vencimento(mes);
            let situacao = if hoje < fechamento {
                SituacaoDaFatura::Aberta
            } else if restante == Dinheiro::ZERO {
                SituacaoDaFatura::Paga
            } else if hoje <= vencimento {
                SituacaoDaFatura::Fechada
            } else {
                SituacaoDaFatura::Vencida
            };
            faturas.push(Fatura {
                mes,
                fechamento,
                vencimento,
                valor,
                pago,
                restante,
                situacao,
            });
        }
        let disponivel = match conta.limite {
            Some(limite) => Some(limite.somar(self.saldo(conta.id, None)?)?),
            None => None,
        };
        Ok(Cartao {
            conta,
            ciclo,
            disponivel,
            faturas,
        })
    }

    /// Os lancamentos vivos de uma fatura do cartao, do dia mais recente para o mais antigo; no mesmo dia, do
    /// ultimo criado para o primeiro. O sem fatura gravada entra na da data dele, como em [`Banco::cartao`].
    ///
    /// # Errors
    /// [`Erro::NaoEncontrado`] se a conta nao existir; [`Erro::Fatura`] se ela nao for cartao com os dois dias.
    pub fn lancamentos_da_fatura(&self, conta: Id, mes: Mes) -> Result<Vec<Lancamento>, Erro> {
        let conta: Conta = self.obter(conta)?;
        let ciclo = conta.ciclo().ok_or(Erro::Fatura)?;
        let candidatos: Vec<Lancamento> = listar(
            &self.con,
            "conta_id = ?1 AND (fatura = ?2 OR fatura IS NULL) ORDER BY data DESC, id DESC",
            (conta.id.to_string(), mes.to_string()),
        )?;
        let mut da_fatura = Vec::with_capacity(candidatos.len());
        for l in candidatos {
            if l.fatura.is_some() || ciclo.fatura_da_compra(l.data)? == mes {
                da_fatura.push(l);
            }
        }
        Ok(da_fatura)
    }

    /// A soma das transferencias vivas em que a conta e' a origem ou o destino.
    fn soma_de_transferencias(&self, coluna: &str, conta: Id) -> Result<Dinheiro, Erro> {
        let centavos: i64 = self.con.query_row(
            &format!(
                "SELECT coalesce(sum(valor), 0) FROM transferencia WHERE {coluna} = ?1 AND excluido = 0"
            ),
            [conta.to_string()],
            |l| l.get(0),
        )?;
        Ok(Dinheiro::de_centavos(centavos))
    }
}
