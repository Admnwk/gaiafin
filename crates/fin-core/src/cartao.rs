// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! O cartao de credito: a compra parcelada e as faturas.
//!
//! A fatura nao e' guardada: e' a soma dos lancamentos do cartao que entram nela. Pagar a fatura e' transferir para
//! a conta do cartao; o que foi pago cobre as faturas da mais velha para a mais nova, e o que sobra de uma fatura
//! paga em parte continua devido nela. O pagamento marcado para depois do dia consultado conta a' parte: a fatura so'
//! esta' paga quando o dinheiro chegou.

use crate::banco::{novo_id, Banco};
use crate::operacoes::proximo_relogio;
use crate::registros::mudar_na;
use crate::tabelas::{listar, vivo_no_espaco};
use crate::Erro;
use fin_tipos::{
    Campos, CamposLancamento, Ciclo, Conta, Data, Dinheiro, Id, Invalido, Lancamento, Mes,
    Transferencia,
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
    /// Quanto do total saiu do cartao por transferencia (o saque): nao esta' entre os lancamentos dela.
    pub transferido: Dinheiro,
    /// Quanto dos pagamentos feitos ate' o dia consultado ficou com esta fatura.
    pub pago: Dinheiro,
    /// Quanto dos pagamentos marcados para depois do dia consultado vai ficar com esta fatura.
    pub agendado: Dinheiro,
    /// Quanto falta pagar ou agendar (zero ou mais).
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
    /// O limite menos tudo o que esta' devido, parcelas futuras incluidas; `None` sem limite informado. O pagamento
    /// marcado para depois ainda nao liberou limite.
    pub disponivel: Option<Dinheiro>,
    /// As faturas com lancamento e a fatura aberta do dia, da mais velha para a mais nova.
    pub faturas: Vec<Fatura>,
}

/// O lancado no cartao por fatura, e por dia o que nao tem fatura gravada. Sai inteiro do indice, sem ir a' linha.
pub(crate) const SOMAS_DAS_FATURAS: &str = "SELECT fatura, min(data), sum(valor) FROM lancamento
     WHERE conta_id = ?1 AND excluido = 0
     GROUP BY fatura, CASE WHEN fatura IS NULL THEN data END";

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
        self.cartao_com(conta, hoje, &BTreeMap::new())
    }

    /// O cartao com o que ainda vai entrar em cada fatura (`previsto`, positivo = a pagar): as contas fixas lancadas
    /// nele. O credito e os pagamentos cobrem tambem o previsto, na ordem das faturas. O que saiu do cartao por
    /// transferencia (o saque) e' como uma compra: entra na fatura do dia dele.
    pub(crate) fn cartao_com(
        &self,
        conta: Id,
        hoje: Data,
        previsto: &BTreeMap<Mes, Dinheiro>,
    ) -> Result<Cartao, Erro> {
        let conta: Conta = self.obter(conta)?;
        let ciclo = conta.ciclo().ok_or(Erro::Fatura)?;
        let mut por_fatura: BTreeMap<Mes, Dinheiro> = BTreeMap::new();
        por_fatura.insert(ciclo.fatura_da_compra(hoje)?, Dinheiro::ZERO);
        for (fatura, data, valor) in self.somas_das_faturas(conta.id)? {
            let mes = match fatura {
                Some(mes) => mes,
                None => ciclo.fatura_da_compra(data)?,
            };
            let total = por_fatura.entry(mes).or_insert(Dinheiro::ZERO);
            // a compra entra negativa na conta e positiva na fatura
            *total = total.subtrair(valor)?;
        }
        for (mes, valor) in previsto {
            let total = por_fatura.entry(*mes).or_insert(Dinheiro::ZERO);
            *total = total.somar(*valor)?;
        }
        let mut transferidos: BTreeMap<Mes, Dinheiro> = BTreeMap::new();
        for (data, valor) in self.saidas_por_transferencia(conta.id)? {
            let mes = ciclo.fatura_da_compra(data)?;
            for soma in [&mut por_fatura, &mut transferidos] {
                let total = soma.entry(mes).or_insert(Dinheiro::ZERO);
                *total = total.somar(valor)?;
            }
        }
        let (entrou, vai_entrar) = self.entradas_por_transferencia(conta.id, hoje)?;
        // o que cobre faturas: os pagamentos e o saldo inicial (negativo e' divida de antes do primeiro lancamento)
        let credito = Dinheiro::soma([entrou, conta.saldo_inicial])?;
        let pagos = cobrir(&por_fatura, credito)?;
        let cobertos = cobrir(&por_fatura, credito.somar(vai_entrar)?)?;
        let mut faturas = Vec::with_capacity(por_fatura.len());
        for ((mes, valor), (pago, coberto)) in
            por_fatura.into_iter().zip(pagos.into_iter().zip(cobertos))
        {
            let devido = valor.max(Dinheiro::ZERO);
            let restante = devido.subtrair(coberto)?;
            let fechamento = ciclo.fechamento(mes)?;
            let vencimento = ciclo.vencimento(mes);
            let situacao = if hoje < fechamento {
                SituacaoDaFatura::Aberta
            } else if pago == devido {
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
                transferido: transferidos.get(&mes).copied().unwrap_or(Dinheiro::ZERO),
                pago,
                agendado: coberto.subtrair(pago)?,
                restante,
                situacao,
            });
        }
        let disponivel = match conta.limite {
            Some(limite) => Some(
                limite
                    .somar(self.saldo(conta.id, None)?)?
                    .subtrair(vai_entrar)?,
            ),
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

    /// O lancado no cartao, somado por fatura; o sem fatura gravada, por dia.
    fn somas_das_faturas(&self, conta: Id) -> Result<Vec<(Option<Mes>, Data, Dinheiro)>, Erro> {
        let mut consulta = self.con.prepare(SOMAS_DAS_FATURAS)?;
        let mut linhas = consulta.query([conta.to_string()])?;
        let mut somas = Vec::new();
        while let Some(l) = linhas.next()? {
            let fatura: Option<String> = l.get(0)?;
            let data: String = l.get(1)?;
            somas.push((
                fatura.map(|mes| Mes::de_iso(&mes)).transpose()?,
                Data::de_iso(&data)?,
                Dinheiro::de_centavos(l.get(2)?),
            ));
        }
        Ok(somas)
    }

    /// Os pagamentos do cartao feitos ate' o dia `hoje` e os marcados para depois. Uma leitura so': o pagamento que outra
    /// janela muda de dia no meio nao se conta duas vezes nem some.
    fn entradas_por_transferencia(
        &self,
        conta: Id,
        hoje: Data,
    ) -> Result<(Dinheiro, Dinheiro), Erro> {
        let (feitas, marcadas): (i64, i64) = self.con.query_row(
            "SELECT coalesce(sum(CASE WHEN data <= ?2 THEN valor END), 0),
                    coalesce(sum(CASE WHEN data > ?2 THEN valor END), 0)
             FROM transferencia WHERE destino_id = ?1 AND excluido = 0",
            (conta.to_string(), hoje.to_string()),
            |l| Ok((l.get(0)?, l.get(1)?)),
        )?;
        Ok((
            Dinheiro::de_centavos(feitas),
            Dinheiro::de_centavos(marcadas),
        ))
    }

    /// O dia e o valor de cada transferencia que sai do cartao.
    fn saidas_por_transferencia(&self, conta: Id) -> Result<Vec<(Data, Dinheiro)>, Erro> {
        let saidas: Vec<Transferencia> = listar(
            &self.con,
            "origem_id = ?1 ORDER BY data, id",
            [conta.to_string()],
        )?;
        Ok(saidas.into_iter().map(|t| (t.data, t.valor)).collect())
    }
}

/// Quanto do credito fica com cada fatura, da mais velha para a mais nova. A fatura negativa (estorno maior que a
/// compra) vira credito para as seguintes.
fn cobrir(
    por_fatura: &BTreeMap<Mes, Dinheiro>,
    mut credito: Dinheiro,
) -> Result<Vec<Dinheiro>, Invalido> {
    let mut cobertos = Vec::with_capacity(por_fatura.len());
    for valor in por_fatura.values() {
        let coberto = credito.clamp(Dinheiro::ZERO, (*valor).max(Dinheiro::ZERO));
        credito = credito
            .subtrair(coberto)?
            .subtrair((*valor).min(Dinheiro::ZERO))?;
        cobertos.push(coberto);
    }
    Ok(cobertos)
}
