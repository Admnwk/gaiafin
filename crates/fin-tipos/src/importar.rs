// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A conta da importacao de extrato: o que cada linha do arquivo vira, sem banco e sem arquivo.
//!
//! * [`planejar`]: a linha ja' vista pela conta e' repetida (ou instavel, quando o banco troca a identidade a cada
//!   arquivo); a nova pode ser um lancamento que quem usa ja' digitou ("ja' lancado?");
//! * [`categoria_sugerida`]: a categoria pela regra que a descricao contem;
//! * [`mais_perto`]: as transferencias e os pares de outra conta que podem ser a linha, do mais perto para o mais
//!   longe.
//!
//! Nada aqui some calado: toda linha volta com um destino, na ordem do arquivo. Conferido pelos vetores de
//! `tests/vetores/importar.json`, os mesmos que o aplicativo usa.

use crate::texto::{dobrar, para_busca};
use crate::{Data, Dinheiro, Id, RegraDeCategoria};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

/// Quantos dias, para tras e para frente, um lancamento digitado pode estar da linha do extrato para ser oferecido
/// como "ja' lancado?".
pub const JANELA_DO_JA_LANCADO: i64 = 3;

/// Uma linha do extrato, como o leitor entregou.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LinhaDoExtrato {
    /// O dia do lancamento.
    pub data: Data,
    /// O valor: negativo e' saida.
    pub valor: Dinheiro,
    /// O texto do banco.
    pub descricao: String,
    /// A identidade que o banco deu a linha, quando deu.
    pub fitid: Option<String>,
}

/// Uma identidade que a conta ja' viu: de um lancamento (vivo ou excluido) ou de um item da caixa (de qualquer
/// situacao, o descartado inclusive).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JaVista {
    /// A identidade do banco, se a linha tinha.
    pub fitid: Option<String>,
    /// A chave da linha.
    pub chave: String,
}

/// Um lancamento vivo da conta que quem usa digitou (sem identidade de banco).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Manual {
    /// O lancamento.
    pub id: Id,
    /// O dia dele.
    pub data: Data,
    /// O valor dele.
    pub valor: Dinheiro,
}

/// O que a linha vira.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Destino {
    /// Linha nova: vai para a caixa "A confirmar".
    Nova,
    /// A conta ja' viu esta linha: so' conta no resumo.
    Repetida,
    /// A conta ja' viu esta linha com outra identidade do banco (banco que troca a identidade a cada arquivo): so'
    /// conta no resumo, com aviso.
    Instavel,
}

/// A linha com a identidade final e o destino.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Planejada {
    /// A identidade do banco, com `#2`, `#3` quando repete no arquivo.
    pub fitid: Option<String>,
    /// A chave da linha, com `#2`, `#3` quando repete no arquivo.
    pub chave: String,
    /// O destino.
    pub destino: Destino,
    /// Os lancamentos digitados que podem ser esta linha, o oferecido primeiro. Vazio fora da [`Destino::Nova`].
    pub candidatos: Vec<Id>,
}

/// A chave de uma linha: `AAAA-MM-DD|centavos|descricao dobrada`. Duas linhas com a mesma chave sao a mesma para
/// quem le o extrato (o banco pode escrever a descricao com ou sem acento de um arquivo para outro).
#[must_use]
pub fn chave(data: Data, valor: Dinheiro, descricao: &str) -> String {
    format!("{data}|{}|{}", valor.centavos(), dobrar(descricao))
}

/// A identidade com a ordem dela no arquivo: a primeira fica como veio, as seguintes ganham `#2`, `#3`.
fn na_ordem(base: &str, vezes: &mut HashMap<String, u32>) -> String {
    let vez = vezes.entry(base.to_string()).or_insert(0);
    *vez += 1;
    if *vez == 1 {
        base.to_string()
    } else {
        format!("{base}#{vez}")
    }
}

/// O destino de cada linha do extrato, na ordem do arquivo.
///
/// * FITID repetido no arquivo vira `FITID#2` (e assim por diante); a chave igual, idem: dois cafes iguais no mesmo
///   dia sao duas linhas.
/// * Repetida: o FITID ja' foi visto; ou a chave ja' foi vista e a linha nao tem FITID, ou a vista nao tinha FITID
///   (veio de planilha). Instavel: a chave foi vista so' com FITIDs que nao estao no arquivo. Chave vista com um
///   FITID que esta' no arquivo e' de outra linha (o banco mudou a ordem): esta e' nova, e ganha o proximo `#N`
///   que nem a conta nem o arquivo usam (a chave de uma linha nova nunca repete uma ja' vista).
/// * Candidatos da linha nova: os digitados com o mesmo valor (e sinal) a ate' [`JANELA_DO_JA_LANCADO`] dias. Cada
///   digitado e' oferecido (primeiro da lista) a uma linha so', a mais perto dele (empate: a primeira do arquivo,
///   depois o digitado de data anterior, depois o de menor id); nas outras linhas ele nao aparece. O resto da lista
///   sao os digitados que nao foram oferecidos a outra linha, do mais perto para o mais longe (empate: data
///   anterior, depois menor id).
#[must_use]
pub fn planejar(
    linhas: &[LinhaDoExtrato],
    vistas: &[JaVista],
    manuais: &[Manual],
) -> Vec<Planejada> {
    let mut vezes_do_fitid = HashMap::new();
    let mut vezes_da_chave = HashMap::new();
    let bases: Vec<String> = linhas
        .iter()
        .map(|l| chave(l.data, l.valor, &l.descricao))
        .collect();
    let mut identidades: Vec<(Option<String>, String)> = linhas
        .iter()
        .zip(&bases)
        .map(|(l, base)| {
            let fitid = l.fitid.as_deref().map(|f| na_ordem(f, &mut vezes_do_fitid));
            (fitid, na_ordem(base, &mut vezes_da_chave))
        })
        .collect();
    let fitids_do_arquivo: HashSet<&str> = identidades
        .iter()
        .filter_map(|(f, _)| f.as_deref())
        .collect();
    let fitids_vistos: HashSet<&str> = vistas.iter().filter_map(|v| v.fitid.as_deref()).collect();
    let mut por_chave: HashMap<&str, Vec<Option<&str>>> = HashMap::new();
    for v in vistas {
        por_chave
            .entry(v.chave.as_str())
            .or_default()
            .push(v.fitid.as_deref());
    }

    let destinos: Vec<Destino> = identidades
        .iter()
        .map(|(fitid, chave)| {
            if fitid.as_deref().is_some_and(|f| fitids_vistos.contains(f)) {
                return Destino::Repetida;
            }
            let Some(da_chave) = por_chave.get(chave.as_str()) else {
                return Destino::Nova;
            };
            if fitid.is_none() || da_chave.iter().any(Option::is_none) {
                Destino::Repetida
            } else if da_chave
                .iter()
                .flatten()
                .any(|f| fitids_do_arquivo.contains(f))
            {
                Destino::Nova
            } else {
                Destino::Instavel
            }
        })
        .collect();

    // a nova nunca fica com uma chave que a conta ja' viu (a chave e' unica na caixa): o proximo `#N` livre
    let mut tomadas: HashSet<String> = vistas.iter().map(|v| v.chave.clone()).collect();
    tomadas.extend(identidades.iter().map(|(_, c)| c.clone()));
    for ((identidade, destino), base) in identidades.iter_mut().zip(&destinos).zip(&bases) {
        if *destino == Destino::Nova && por_chave.contains_key(identidade.1.as_str()) {
            let livre = (2u32..)
                .map(|n| format!("{base}#{n}"))
                .find(|c| !tomadas.contains(c))
                .unwrap_or_else(|| base.clone()); // CALADO-OK: a busca acima nunca termina sem achar
            tomadas.insert(livre.clone());
            identidade.1 = livre;
        }
    }

    let candidatos = candidatos(linhas, &destinos, manuais);
    identidades
        .into_iter()
        .zip(destinos)
        .zip(candidatos)
        .map(|(((fitid, chave), destino), candidatos)| Planejada {
            fitid,
            chave,
            destino,
            candidatos,
        })
        .collect()
}

/// A distancia em dias entre a linha e o digitado, se ele puder ser a linha.
fn distancia(linha: &LinhaDoExtrato, manual: &Manual) -> Option<i64> {
    let dias = linha.data.dias_ate(manual.data).abs();
    (manual.valor == linha.valor && dias <= JANELA_DO_JA_LANCADO).then_some(dias)
}

/// Os candidatos de cada linha (vazio na que nao e' nova).
fn candidatos(linhas: &[LinhaDoExtrato], destinos: &[Destino], manuais: &[Manual]) -> Vec<Vec<Id>> {
    // (distancia, linha, data do digitado, id do digitado, indice do digitado)
    let mut pares: Vec<(i64, usize, Data, Id, usize)> = Vec::new();
    for (i, (linha, destino)) in linhas.iter().zip(destinos).enumerate() {
        if *destino != Destino::Nova {
            continue;
        }
        for (j, manual) in manuais.iter().enumerate() {
            if let Some(dias) = distancia(linha, manual) {
                pares.push((dias, i, manual.data, manual.id, j));
            }
        }
    }
    pares.sort_unstable();

    let mut oferecido: Vec<Option<usize>> = vec![None; linhas.len()];
    let mut tomado_por: Vec<Option<usize>> = vec![None; manuais.len()];
    for &(_, i, _, _, j) in &pares {
        if oferecido[i].is_none() && tomado_por[j].is_none() {
            oferecido[i] = Some(j);
            tomado_por[j] = Some(i);
        }
    }

    let mut por_linha: Vec<Vec<Id>> = vec![Vec::new(); linhas.len()];
    for (i, lista) in por_linha.iter_mut().enumerate() {
        let Some(primeiro) = oferecido[i] else {
            continue;
        };
        lista.push(manuais[primeiro].id);
        lista.extend(
            pares
                .iter()
                .filter(|&&(_, linha, _, _, j)| linha == i && tomado_por[j].is_none())
                .map(|&(_, _, _, id, _)| id),
        );
    }
    por_linha
}

/// Um registro que pode ser a linha do extrato: uma transferencia (pelo lado desta conta) ou o item de outra conta
/// que e' o outro lado dela.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Opcao {
    /// O registro.
    pub id: Id,
    /// O dia dele.
    pub data: Data,
    /// O valor dele, ja' com o sinal que se compara.
    pub valor: Dinheiro,
}

/// As opcoes com exatamente `valor` a ate' [`JANELA_DO_JA_LANCADO`] dias de `data`, da mais perto para a mais longe;
/// empate, a de data anterior; empate, a de menor id. Quem chama da' o sinal: a transferencia compara o valor dela
/// com o da linha sem sinal, o par compara com o valor oposto ao da linha.
#[must_use]
pub fn mais_perto(data: Data, valor: Dinheiro, opcoes: &[Opcao]) -> Vec<Id> {
    let mut servem: Vec<(i64, Data, Id)> = opcoes
        .iter()
        .filter(|o| o.valor == valor)
        .map(|o| (data.dias_ate(o.data).abs(), o.data, o.id))
        .filter(|&(dias, _, _)| dias <= JANELA_DO_JA_LANCADO)
        .collect();
    servem.sort_unstable();
    servem.into_iter().map(|(_, _, id)| id).collect()
}

/// A categoria que a regra sugere para a descricao: a regra viva cujo texto (dobrado) esta' na descricao dobrada.
/// Mais de uma: a de texto mais longo (em letras); empate, a alterada por ultimo; empate, a de maior id. `None`
/// quando nenhuma serve.
#[must_use]
pub fn categoria_sugerida<'a, I>(descricao: &str, regras: I) -> Option<Id>
where
    I: IntoIterator<Item = &'a RegraDeCategoria>,
{
    let texto = para_busca(descricao);
    regras
        .into_iter()
        .filter(|r| !r.excluido)
        .filter_map(|r| {
            let contem = para_busca(&r.contem);
            (!contem.is_empty() && texto.contains(&contem)).then(|| {
                (
                    contem.chars().count(),
                    r.alterado_em.ms(),
                    r.id,
                    r.categoria,
                )
            })
        })
        .max_by_key(|&(letras, alterado, id, _)| (letras, alterado, id))
        .map(|(_, _, _, categoria)| categoria)
}
