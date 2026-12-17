// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! O plano do mes: quanto ainda da' para gastar, cada categoria contra o teto dela e cada meta contra o prazo.
//!
//! So' a conta, sem banco: quem chama soma o mes e entrega aqui. Assim a mesma conta e' conferida pelos mesmos
//! vetores no nucleo e no aplicativo.

use crate::{Data, Dinheiro, Id, Invalido, Mes};

/// O que entra na conta do plano: o dia de hoje e as somas do mes dele.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EntradaDoPlano {
    /// O dia de hoje; o mes do plano e' o dele.
    pub hoje: Data,
    /// O teto do mes inteiro, se houver.
    pub teto: Option<Dinheiro>,
    /// O que ja' entrou no mes (lancamentos de entrada).
    pub entradas_lancadas: Dinheiro,
    /// As contas fixas de entrada do mes ainda nao confirmadas (a atrasada de mes anterior nao entra).
    pub entradas_previstas: Dinheiro,
    /// O gasto do mes por categoria (a filha soma na mae; sem categoria e' `None`).
    pub categorias: Vec<GastoDaCategoria>,
    /// As metas vivas do espaco.
    pub metas: Vec<MetaDoPlano>,
}

/// O gasto do mes de uma categoria, em valor positivo.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GastoDaCategoria {
    /// A categoria; `None` para o que nao tem categoria.
    pub categoria: Option<Id>,
    /// O teto da categoria no mes, se houver.
    pub teto: Option<Dinheiro>,
    /// O que ja' foi lancado no mes, inclusive com data adiante (parcela, conta marcada).
    pub lancado: Dinheiro,
    /// As contas fixas de saida do mes ainda nao resolvidas, inclusive as atrasadas.
    pub previsto: Dinheiro,
}

/// Uma meta com prazo, guardada numa conta.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MetaDoPlano {
    /// A meta.
    pub meta: Id,
    /// Quanto se quer juntar.
    pub alvo: Dinheiro,
    /// O mes em que a meta comecou.
    pub inicio: Mes,
    /// O ultimo mes para chegar ao alvo.
    pub prazo: Mes,
    /// O saldo da conta da meta no fim do mes anterior.
    pub saldo_anterior: Dinheiro,
    /// O saldo da conta da meta hoje.
    pub saldo_hoje: Dinheiro,
}

/// De onde vem a base do mes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Origem {
    /// O teto do mes que quem usa escolheu.
    Teto,
    /// Sem teto: o que entrou e o que vai entrar no mes.
    Renda,
}

/// Uma categoria contra o teto dela.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SituacaoDaCategoria {
    /// A categoria nao tem teto.
    SemTeto,
    /// Abaixo de 80% do teto.
    Folga,
    /// De 80% ate' abaixo do teto.
    Perto,
    /// No teto ou acima dele.
    Estourou,
}

/// Uma meta contra o prazo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SituacaoDaMeta {
    /// O saldo chegou ao alvo.
    Concluida,
    /// Alem do esperado para o fim deste mes.
    Adiantada,
    /// Pelo menos o esperado para o fim do mes anterior.
    EmDia,
    /// Abaixo do esperado, ou o prazo passou sem chegar ao alvo.
    Atrasada,
}

/// Uma categoria no plano.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CategoriaNoPlano {
    /// A categoria.
    pub categoria: Option<Id>,
    /// O teto, se houver.
    pub teto: Option<Dinheiro>,
    /// O lancado mais o previsto.
    pub gasto: Dinheiro,
    /// Contra o teto.
    pub situacao: SituacaoDaCategoria,
}

/// Uma meta no plano.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MetaNoPlano {
    /// A meta.
    pub meta: Id,
    /// O saldo da conta dela hoje.
    pub guardado: Dinheiro,
    /// O aporte do mes para chegar no prazo: o que falta no comeco do mes dividido pelos meses que faltam
    /// (contando este), arredondado para cima; com o prazo vencido, tudo o que falta.
    pub sugerido: Dinheiro,
    /// O que entrou na conta da meta neste mes (retirada nao conta).
    pub feito: Dinheiro,
    /// O que ainda falta aportar neste mes.
    pub falta: Dinheiro,
    /// Contra o prazo.
    pub situacao: SituacaoDaMeta,
}

/// O plano do mes de hoje.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlanoDoMes {
    /// A base do mes; nada se nao houver teto nem renda (o numero nao aparece).
    pub base: Option<Dinheiro>,
    /// De onde veio a base.
    pub origem: Option<Origem>,
    /// O que entrou e o que vai entrar no mes.
    pub renda_prevista: Dinheiro,
    /// A base menos o gasto, o previsto e o que falta aportar nas metas; negativo e' "acima do plano".
    pub sobra: Option<Dinheiro>,
    /// Os dias que faltam no mes, contando hoje.
    pub dias: u8,
    /// A sobra dividida pelos dias, para baixo; nada se nao sobra.
    pub por_dia: Option<Dinheiro>,
    /// O teto passa da renda prevista (que nao e' zero): aviso, a base continua o teto.
    pub teto_acima_da_renda: bool,
    /// As categorias, na ordem em que vieram.
    pub categorias: Vec<CategoriaNoPlano>,
    /// As metas, na ordem em que vieram.
    pub metas: Vec<MetaNoPlano>,
}

impl PlanoDoMes {
    /// Faz a conta do plano.
    ///
    /// # Errors
    /// [`Invalido::Estouro`] se alguma soma nao couber.
    pub fn calcular(entrada: &EntradaDoPlano) -> Result<Self, Invalido> {
        let mes = entrada.hoje.mes_inteiro();
        let dias =
            Data::dias_do_mes(entrada.hoje.ano(), entrada.hoje.mes()) - entrada.hoje.dia() + 1;

        let categorias = entrada
            .categorias
            .iter()
            .map(|c| {
                let gasto = c.lancado.somar(c.previsto)?;
                Ok(CategoriaNoPlano {
                    categoria: c.categoria,
                    teto: c.teto,
                    gasto,
                    situacao: situacao_da_categoria(gasto, c.teto),
                })
            })
            .collect::<Result<Vec<_>, Invalido>>()?;
        let metas = entrada
            .metas
            .iter()
            .map(|m| meta_no_mes(m, mes))
            .collect::<Result<Vec<_>, Invalido>>()?;

        let renda_prevista = entrada
            .entradas_lancadas
            .somar(entrada.entradas_previstas)?;
        let (base, origem) = match entrada.teto {
            Some(teto) => (Some(teto), Some(Origem::Teto)),
            None if renda_prevista.centavos() > 0 => (Some(renda_prevista), Some(Origem::Renda)),
            None => (None, None),
        };
        let gasto = Dinheiro::soma(categorias.iter().map(|c| c.gasto))?;
        let falta_nas_metas = Dinheiro::soma(metas.iter().map(|m| m.falta))?;
        let sobra = match base {
            Some(base) => Some(base.subtrair(gasto)?.subtrair(falta_nas_metas)?),
            None => None,
        };
        let por_dia = sobra
            .filter(|s| s.centavos() > 0)
            .map(|s| Dinheiro::de_centavos(s.centavos().div_euclid(i64::from(dias))));
        let teto_acima_da_renda = entrada
            .teto
            .is_some_and(|teto| renda_prevista.centavos() > 0 && teto > renda_prevista);

        Ok(Self {
            base,
            origem,
            renda_prevista,
            sobra,
            dias,
            por_dia,
            teto_acima_da_renda,
            categorias,
            metas,
        })
    }
}

/// O gasto contra o teto: 80% e' perto, 100% estourou.
fn situacao_da_categoria(gasto: Dinheiro, teto: Option<Dinheiro>) -> SituacaoDaCategoria {
    let Some(teto) = teto else {
        return SituacaoDaCategoria::SemTeto;
    };
    // em i128 as multiplicacoes nao estouram
    let gasto = i128::from(gasto.centavos()) * 100;
    let teto = i128::from(teto.centavos());
    if gasto >= teto * 100 {
        SituacaoDaCategoria::Estourou
    } else if gasto >= teto * 80 {
        SituacaoDaCategoria::Perto
    } else {
        SituacaoDaCategoria::Folga
    }
}

/// A meta neste mes: o aporte sugerido, o feito, o que falta e a situacao.
fn meta_no_mes(m: &MetaDoPlano, mes: Mes) -> Result<MetaNoPlano, Invalido> {
    let zero = Dinheiro::de_centavos(0);
    let feito = m.saldo_hoje.subtrair(m.saldo_anterior)?.max(zero);
    if m.saldo_hoje >= m.alvo {
        return Ok(MetaNoPlano {
            meta: m.meta,
            guardado: m.saldo_hoje,
            sugerido: zero,
            feito,
            falta: zero,
            situacao: SituacaoDaMeta::Concluida,
        });
    }
    let faltava = m.alvo.subtrair(m.saldo_anterior)?.max(zero);
    let meses_que_faltam = mes.meses_ate(m.prazo) + 1;
    let sugerido = if meses_que_faltam <= 0 {
        faltava
    } else {
        // para cima: o ultimo mes nao fica com o resto
        Dinheiro::de_centavos(
            (faltava.centavos() + meses_que_faltam - 1).div_euclid(meses_que_faltam),
        )
    };
    let falta = sugerido.subtrair(feito)?.max(zero);

    let situacao = if meses_que_faltam <= 0 {
        SituacaoDaMeta::Atrasada
    } else {
        let total = m.inicio.meses_ate(m.prazo) + 1;
        let decorridos = (m.inicio.meses_ate(mes) + 1).clamp(0, total);
        let esperado_neste = m.alvo.fracao(decorridos, total)?;
        let esperado_no_anterior = m.alvo.fracao((decorridos - 1).max(0), total)?;
        if m.saldo_hoje > esperado_neste {
            SituacaoDaMeta::Adiantada
        } else if m.saldo_hoje >= esperado_no_anterior {
            SituacaoDaMeta::EmDia
        } else {
            SituacaoDaMeta::Atrasada
        }
    };
    Ok(MetaNoPlano {
        meta: m.meta,
        guardado: m.saldo_hoje,
        sugerido,
        feito,
        falta,
        situacao,
    })
}
