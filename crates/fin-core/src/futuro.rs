// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! O futuro do espaco: o saldo das contas que nao sao cartao, dia a dia, com o que ja' esta' marcado para vir.
//!
//! Entra no saldo projetado: os lancamentos e as transferencias de data futura, as contas fixas previstas (as
//! saidas atrasadas, de qualquer mes, contam no proprio dia consultado; as entradas atrasadas nao contam) e as
//! faturas dos cartoes no dia do vencimento. O que esta'
//! no cartao pesa no dia em que a fatura vence, nao no dia da compra; conta fixa lancada no cartao entra na
//! fatura dela.

use crate::banco::Banco;
use crate::Erro;
use fin_tipos::{Conta, Data, Dinheiro, Id, Mes, TipoConta};
use std::collections::{BTreeMap, HashMap};

/// Um dia do futuro.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DiaProjetado {
    /// O dia.
    pub data: Data,
    /// O que entra no dia.
    pub entradas: Dinheiro,
    /// O que sai no dia (zero ou negativo).
    pub saidas: Dinheiro,
    /// O saldo no fim do dia.
    pub saldo: Dinheiro,
}

/// Quantos dias, no maximo, a projecao alcanca.
pub const PROJECAO_MAXIMA_DIAS: i64 = 400;

impl Banco {
    /// O saldo projetado das contas do espaco que nao sao cartao, de `hoje` (o primeiro dia, com o saldo de hoje
    /// e o que esta' atrasado) ate' `ate`, no maximo [`PROJECAO_MAXIMA_DIAS`] dias depois. Vazio se `ate` vier
    /// antes de `hoje`.
    ///
    /// # Errors
    /// [`Erro::Invalido`] se uma soma nao couber; [`Erro::Banco`] se a leitura falhar.
    pub fn projecao(&self, espaco: Id, hoje: Data, ate: Data) -> Result<Vec<DiaProjetado>, Erro> {
        if ate < hoje {
            return Ok(Vec::new());
        }
        let ate = ate.min(hoje.somar_dias(PROJECAO_MAXIMA_DIAS)?);
        let contas: HashMap<Id, Conta> = self
            .contas(espaco)?
            .into_iter()
            .map(|c| (c.id, c))
            .collect();
        let caixa = |id: &Id| contas.get(id).is_some_and(|c| c.tipo != TipoConta::Cartao);

        let mut inicial = Dinheiro::ZERO;
        for conta in contas.values().filter(|c| c.tipo != TipoConta::Cartao) {
            inicial = inicial.somar(self.saldo(conta.id, Some(hoje))?)?;
        }
        // por dia: (entradas, saidas) em centavos
        let mut dias: BTreeMap<Data, (i64, i64)> = BTreeMap::new();
        let mut somar = |dia: Data, valor: i64| {
            let par = dias.entry(dia.max(hoje)).or_insert((0, 0));
            // valor zero nunca chega aqui; pelo sinal, `>`/`>=` contra zero seriam o mesmo programa
            if valor.is_positive() {
                par.0 += valor;
            } else {
                par.1 += valor;
            }
        };
        let amanha = hoje.somar_dias(1)?;

        for l in self.lancamentos(espaco, amanha, ate)? {
            if caixa(&l.conta) {
                somar(l.data, l.valor.centavos());
            }
        }
        for t in self.transferencias(espaco, amanha, ate)? {
            match (caixa(&t.origem), caixa(&t.destino)) {
                (true, false) => somar(t.data, -t.valor.centavos()),
                (false, true) => somar(t.data, t.valor.centavos()),
                _ => {}
            }
        }
        // o que as contas fixas previstas poem nas faturas, por cartao e fatura (positivo = a pagar)
        let mut nas_faturas: BTreeMap<(Id, Mes), i64> = BTreeMap::new();
        // todas as atrasadas, nao so' as deste mes: a conta esquecida ha' tres meses ainda vai sair do caixa
        let desde = Data::nova(Data::ANO_MINIMO, 1, 1)?;
        for prevista in self.previstas(espaco, desde, ate, hoje)? {
            let fixa = &prevista.recorrencia;
            // entrada atrasada (o salario que nao foi confirmado) nao pesa: pode ter caido sem ser lancada ou nao
            // ter caido; o saldo previsto erra para menos, nunca para mais. Ela segue na agenda para confirmar.
            if prevista.atrasada && fixa.valor.centavos().is_positive() {
                continue;
            }
            match contas.get(&fixa.conta) {
                Some(conta) if conta.tipo != TipoConta::Cartao => {
                    somar(prevista.data, fixa.valor.centavos());
                }
                Some(conta) => {
                    if let Some(ciclo) = conta.ciclo() {
                        let mes = ciclo.fatura_da_compra(prevista.data)?;
                        *nas_faturas.entry((conta.id, mes)).or_insert(0) -= fixa.valor.centavos();
                    }
                }
                None => {}
            }
        }
        for conta in contas.values().filter(|c| c.ciclo().is_some()) {
            let cartao = self.cartao(conta.id, hoje)?;
            for fatura in &cartao.faturas {
                nas_faturas
                    .entry((conta.id, fatura.mes))
                    .and_modify(|extra| *extra += fatura.restante.centavos())
                    .or_insert(fatura.restante.centavos());
            }
            for ((id, mes), devido) in nas_faturas.range((conta.id, Mes::novo(1900, 1)?)..) {
                if *id != conta.id {
                    break;
                }
                let vencimento = cartao.ciclo.vencimento(*mes);
                // fatura com credito (devido negativo) nao vira entrada de caixa: o credito so' abate a fatura
                if devido.is_positive() && vencimento <= ate {
                    somar(vencimento, -devido);
                }
            }
        }

        let mut saldo = inicial.centavos();
        let mut projecao = Vec::with_capacity(usize::try_from(hoje.dias_ate(ate) + 1).unwrap_or(0)); // CALADO-OK: so' a capacidade inicial do vetor; o laco nao depende dela
        let mut dia = hoje;
        while dia <= ate {
            let (entradas, saidas) = dias.get(&dia).copied().unwrap_or((0, 0));
            saldo += entradas + saidas;
            projecao.push(DiaProjetado {
                data: dia,
                entradas: Dinheiro::de_centavos(entradas),
                saidas: Dinheiro::de_centavos(saidas),
                saldo: Dinheiro::de_centavos(saldo),
            });
            dia = dia.somar_dias(1)?;
        }
        Ok(projecao)
    }
}
