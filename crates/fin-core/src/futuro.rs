// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! O futuro do espaco: o saldo das contas que nao sao cartao, dia a dia, com o que ja' esta' marcado para vir.
//!
//! Entra no saldo projetado: os lancamentos e as transferencias de data futura, as contas fixas previstas (as
//! saidas atrasadas, de qualquer mes, contam no proprio dia consultado; as entradas atrasadas nao contam) e as
//! faturas dos cartoes no dia do vencimento. O que esta'
//! no cartao pesa no dia em que a fatura vence, nao no dia da compra; conta fixa lancada no cartao entra na
//! fatura dela, e o credito do cartao cobre essa fatura antes de sair dinheiro da conta.

use crate::banco::Banco;
use crate::Erro;
use fin_tipos::{Conta, Data, Dinheiro, Id, Invalido, Mes, TipoConta};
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
        // por dia: (entradas, saidas)
        let mut dias: BTreeMap<Data, (Dinheiro, Dinheiro)> = BTreeMap::new();
        let mut somar = |dia: Data, valor: Dinheiro| -> Result<(), Invalido> {
            let par = dias.entry(dia.max(hoje)).or_default();
            // valor zero nunca chega aqui; pelo sinal, `>`/`>=` contra zero seriam o mesmo programa
            if valor.centavos().is_positive() {
                par.0 = par.0.somar(valor)?;
            } else {
                par.1 = par.1.somar(valor)?;
            }
            Ok(())
        };
        let amanha = hoje.somar_dias(1)?;

        for l in self.lancamentos(espaco, amanha, ate)? {
            if caixa(&l.conta) {
                somar(l.data, l.valor)?;
            }
        }
        // o que as contas fixas previstas e as saidas marcadas poem nas faturas, por cartao e fatura (positivo = a pagar)
        let mut nas_faturas: HashMap<Id, BTreeMap<Mes, Dinheiro>> = HashMap::new();
        for t in self.transferencias(espaco, amanha, ate)? {
            if let Some(ciclo) = contas.get(&t.origem).and_then(Conta::ciclo) {
                let mes = ciclo.fatura_da_compra(t.data)?;
                let devido = nas_faturas
                    .entry(t.origem)
                    .or_default()
                    .entry(mes)
                    .or_default();
                *devido = devido.somar(t.valor)?;
            }
            match (caixa(&t.origem), caixa(&t.destino)) {
                (true, false) => somar(t.data, t.valor.oposto()?)?,
                (false, true) => somar(t.data, t.valor)?,
                _ => {}
            }
        }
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
                    somar(prevista.data, fixa.valor)?;
                }
                Some(conta) => {
                    if let Some(ciclo) = conta.ciclo() {
                        let mes = ciclo.fatura_da_compra(prevista.data)?;
                        let devido = nas_faturas
                            .entry(conta.id)
                            .or_default()
                            .entry(mes)
                            .or_default();
                        *devido = devido.subtrair(fixa.valor)?;
                    }
                }
                None => {}
            }
        }
        for conta in contas.values().filter(|c| c.ciclo().is_some()) {
            let previsto = nas_faturas.remove(&conta.id).unwrap_or_default(); // CALADO-OK: cartao sem conta fixa nao tem previsto
                                                                              // a fatura com credito nao vira entrada de caixa: o credito so' abate as faturas (`restante` nunca e'
                                                                              // negativo)
            for fatura in self.cartao_com(conta.id, hoje, &previsto)?.faturas {
                if fatura.restante.centavos().is_positive() && fatura.vencimento <= ate {
                    somar(fatura.vencimento, fatura.restante.oposto()?)?;
                }
            }
        }

        let mut saldo = inicial;
        let mut projecao = Vec::with_capacity(usize::try_from(hoje.dias_ate(ate) + 1).unwrap_or(0)); // CALADO-OK: so' a capacidade inicial do vetor; o laco nao depende dela
        let mut dia = hoje;
        while dia <= ate {
            let (entradas, saidas) = dias.get(&dia).copied().unwrap_or_default(); // CALADO-OK: dia sem nada marcado soma zero
            saldo = saldo.somar(entradas)?.somar(saidas)?;
            projecao.push(DiaProjetado {
                data: dia,
                entradas,
                saidas,
                saldo,
            });
            dia = dia.somar_dias(1)?;
        }
        Ok(projecao)
    }
}
