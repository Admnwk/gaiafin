// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! O plano do mes lido do banco: os tetos que valem, o gasto por categoria, a renda prevista e as metas. A conta
//! em si e' a de [`PlanoDoMes::calcular`], conferida pelos vetores.

use crate::banco::Banco;
use crate::tabelas::listar;
use crate::Erro;
use fin_tipos::{
    Categoria, Data, Dinheiro, EntradaDoPlano, GastoDaCategoria, Id, Mes, MetaDoPlano, Natureza,
    Objetivo, PlanoDoMes, Teto,
};
use std::collections::HashMap;

/// O gasto de uma categoria mae no mes, ainda por virar [`GastoDaCategoria`].
#[derive(Default)]
struct Soma {
    lancado: i64,
    previsto: i64,
}

impl Banco {
    /// Os tetos vivos do espaco, do mais antigo para o mais novo.
    ///
    /// # Errors
    /// [`Erro::Banco`] se a leitura falhar.
    pub fn tetos(&self, espaco: Id) -> Result<Vec<Teto>, Erro> {
        listar(
            &self.con,
            "espaco_id = ?1 ORDER BY desde, alterado_em, id",
            [espaco.to_string()],
        )
    }

    /// As metas vivas do espaco, pelo prazo.
    ///
    /// # Errors
    /// [`Erro::Banco`] se a leitura falhar.
    pub fn metas(&self, espaco: Id) -> Result<Vec<Objetivo>, Erro> {
        listar(
            &self.con,
            "espaco_id = ?1 ORDER BY prazo, nome, id",
            [espaco.to_string()],
        )
    }

    /// O plano do mes de `hoje`.
    ///
    /// Teto: em cada categoria (e no global) vale o de maior `desde` ate' o mes; no mesmo `desde`, o mudado por
    /// ultimo. O gasto da categoria filha soma na mae. Entra no gasto todo lancamento de despesa do mes, inclusive
    /// com data adiante, e as contas fixas de saida ainda por resolver (as atrasadas de meses anteriores tambem); na
    /// renda, os lancamentos de receita do mes e as contas fixas de entrada do mes que ainda nao atrasaram.
    /// Lancamento sem categoria: o positivo e' renda, o negativo e' gasto. Transferencia (e pagamento de fatura) nao
    /// entra: a compra no cartao ja' pesou no dia dela.
    ///
    /// # Errors
    /// [`Erro::Banco`] se a leitura falhar; [`Erro::Invalido`] se uma soma nao couber.
    pub fn plano(&self, espaco: Id, hoje: Data) -> Result<PlanoDoMes, Erro> {
        let mes = hoje.mes_inteiro();
        let (de, ate) = (mes.primeiro_dia(), mes.ultimo_dia());
        let categorias = self.categorias(espaco)?;
        let por_id: HashMap<Id, &Categoria> = categorias.iter().map(|c| (c.id, c)).collect();
        // a mae da categoria (ela mesma, se for mae) e se e' receita
        let mae = |categoria: Option<Id>| -> (Option<Id>, Option<Natureza>) {
            match categoria.and_then(|c| por_id.get(&c)) {
                Some(c) => {
                    let mae = c.pai.and_then(|p| por_id.get(&p)).unwrap_or(c); // CALADO-OK: mae excluida, a filha conta por si
                    (Some(mae.id), Some(mae.natureza))
                }
                None => (None, None),
            }
        };

        let tetos = self.tetos(espaco)?;
        let vigente = |categoria: Option<Id>| -> Option<Dinheiro> {
            tetos
                .iter()
                .filter(|t| t.categoria == categoria && t.desde <= mes)
                .max_by_key(|t| (t.desde, t.alterado_em, t.id))
                .and_then(|t| t.valor)
        };

        let mut entradas_lancadas: i64 = 0;
        let mut somas: HashMap<Option<Id>, Soma> = HashMap::new();
        for l in self.lancamentos(espaco, de, ate)? {
            let (categoria, natureza) = mae(l.categoria);
            let renda = match natureza {
                Some(n) => n == Natureza::Receita,
                // valor zero nao existe (`registros.rs` recusa): so' o sinal decide
                None => l.valor.centavos().is_positive(),
            };
            if renda {
                entradas_lancadas = soma(entradas_lancadas, l.valor.centavos())?;
            } else {
                let gasto = &mut somas.entry(categoria).or_default().lancado;
                *gasto = soma(*gasto, -l.valor.centavos())?;
            }
        }

        let mut entradas_previstas: i64 = 0;
        // desde sempre: a conta fixa de saida atrasada de meses atras ainda vai sair (regra do D2)
        let desde_sempre = Data::nova(1900, 1, 1)?;
        for p in self.previstas(espaco, desde_sempre, ate, hoje)? {
            let valor = p.recorrencia.valor.centavos();
            // o mesmo balde do lancamento que a confirmacao vai gravar: pela natureza da categoria, sem ela pelo
            // sinal; confirmar nao muda o plano
            let (categoria, natureza) = mae(p.recorrencia.categoria);
            let renda = match natureza {
                Some(n) => n == Natureza::Receita,
                None => valor.is_positive(),
            };
            if renda {
                if !p.atrasada {
                    entradas_previstas = soma(entradas_previstas, valor)?;
                }
            } else {
                let previsto = &mut somas.entry(categoria).or_default().previsto;
                *previsto = soma(*previsto, -valor)?;
            }
        }

        // as maes na ordem da lista, depois o sem categoria; so' as que tem gasto ou teto
        let mut gastos = Vec::new();
        let maes = categorias
            .iter()
            .filter(|c| c.pai.is_none())
            .map(|c| Some(c.id));
        for categoria in maes.chain(std::iter::once(None)) {
            let teto = categoria.and(vigente(categoria));
            let soma = somas.remove(&categoria).unwrap_or_default(); // CALADO-OK: categoria sem lancamento no mes tem gasto zero
            if teto.is_some() || soma.lancado != 0 || soma.previsto != 0 {
                gastos.push(GastoDaCategoria {
                    categoria,
                    teto,
                    lancado: Dinheiro::de_centavos(soma.lancado),
                    previsto: Dinheiro::de_centavos(soma.previsto),
                });
            }
        }

        let mut metas = Vec::new();
        let vespera = de.somar_dias(-1)?;
        for meta in self.metas(espaco)? {
            metas.push(MetaDoPlano {
                meta: meta.id,
                alvo: meta.alvo,
                inicio: meta.inicio,
                prazo: meta.prazo,
                saldo_anterior: self.saldo(meta.conta, Some(vespera))?,
                saldo_hoje: self.saldo(meta.conta, Some(hoje))?,
            });
        }

        let entrada = EntradaDoPlano {
            hoje,
            teto: vigente(None),
            entradas_lancadas: Dinheiro::de_centavos(entradas_lancadas),
            entradas_previstas: Dinheiro::de_centavos(entradas_previstas),
            categorias: gastos,
            metas,
        };
        Ok(PlanoDoMes::calcular(&entrada)?)
    }

    /// O teto que vale no mes para a categoria (`None` = o global); nada se nao houver. As telas leem todos de uma vez, com o
    /// plano; esta pergunta de um so' fica para quem usa o nucleo sem elas.
    ///
    /// # Errors
    /// [`Erro::Banco`] se a leitura falhar.
    pub fn teto_do_mes(
        &self,
        espaco: Id,
        categoria: Option<Id>,
        mes: Mes,
    ) -> Result<Option<Teto>, Erro> {
        Ok(self
            .tetos(espaco)?
            .into_iter()
            .filter(|t| t.categoria == categoria && t.desde <= mes)
            .max_by_key(|t| (t.desde, t.alterado_em, t.id)))
    }
}

fn soma(a: i64, b: i64) -> Result<i64, Erro> {
    a.checked_add(b)
        .ok_or(Erro::Invalido(fin_tipos::Invalido::Estouro))
}
