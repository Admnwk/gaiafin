// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A conta da importacao de extrato: o que cada linha do arquivo vira, sem banco e sem arquivo.
//!
//! * [`planejar`]: a linha ja' vista pela conta e' repetida (ou instavel, quando o banco troca a identidade a cada
//!   arquivo); as outras sao novas;
//! * [`ja_lancados`]: os registros que podem ser a linha ("ja' lancado?"), cada um oferecido a uma linha so';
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
    /// A identidade do banco, com `#2`, `#3` quando repete no arquivo ou quando o banco ja' usou o numero em outra
    /// linha da conta.
    pub fitid: Option<String>,
    /// A chave da linha, com `#2`, `#3` quando repete no arquivo.
    pub chave: String,
    /// O destino.
    pub destino: Destino,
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

/// A identidade sem o `#N` do fim; como veio, se nao tiver.
fn sem_a_ordem(identidade: &str) -> &str {
    match identidade.rsplit_once('#') {
        Some((base, n)) if !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()) => base,
        _ => identidade,
    }
}

/// `identidade` e' `base`, com ou sem o `#N` que a conta poe no fim (a base pode ela mesma terminar em `#N`).
#[must_use]
pub fn mesma_base(identidade: &str, base: &str) -> bool {
    identidade == base || sem_a_ordem(identidade) == base
}

/// O proximo `base#N` que ninguem usa; ele passa a estar em `tomadas`.
fn proxima_livre(base: &str, tomadas: &mut HashSet<String>) -> String {
    let mut n = 2u32;
    loop {
        let livre = format!("{base}#{n}");
        if tomadas.insert(livre.clone()) {
            return livre;
        }
        n += 1;
    }
}

/// O dia, os centavos e a descricao dobrada de uma chave gravada (a descricao pode ter `|` e o `#N` do fim).
#[must_use]
pub fn partes_da_chave(chave: &str) -> Option<(Data, i64, &str)> {
    let mut partes = chave.splitn(3, '|');
    let data = Data::de_iso(partes.next()?).ok()?;
    let centavos = partes.next()?.parse().ok()?;
    Some((data, centavos, partes.next()?))
}

/// A linha (pelo lugar no arquivo) e' a vista?
type Criterio<'a> = &'a dyn Fn(usize, &JaVista) -> bool;

/// As linhas que o banco ja' mandou com o mesmo numero (FITID) e que sao a mesma linha. O numero sozinho nao basta:
/// ha' banco que recomeca a contagem todo mes, e a compra nova sumia como repetida. Cada vista responde por uma linha
/// so'. Primeiro casa a linha igual (dia, valor e descricao); depois a que o banco reescreveu: o mesmo valor, no mesmo
/// dia com outro texto, ou com o mesmo texto a ate' [`JANELA_DO_JA_LANCADO`] dias.
fn ja_mandadas(linhas: &[LinhaDoExtrato], bases: &[String], vistas: &[JaVista]) -> Vec<bool> {
    // o lancamento e o item da caixa de que ele veio trazem a mesma identidade: e' uma linha so'
    let mut unicas: HashSet<(&str, &str)> = HashSet::new();
    let mut por_numero: HashMap<&str, Vec<usize>> = HashMap::new();
    for (i, vista) in vistas.iter().enumerate() {
        let Some(fitid) = vista.fitid.as_deref() else {
            continue;
        };
        if !unicas.insert((fitid, vista.chave.as_str())) {
            continue;
        }
        por_numero.entry(fitid).or_default().push(i);
        let base = sem_a_ordem(fitid);
        if base != fitid {
            por_numero.entry(base).or_default().push(i);
        }
    }
    let igual = |l: usize, vista: &JaVista| mesma_base(&vista.chave, &bases[l]);
    let reescrita = |l: usize, vista: &JaVista| {
        let linha = &linhas[l];
        partes_da_chave(&vista.chave).is_some_and(|(data, centavos, descricao)| {
            let dias = linha.data.dias_ate(data).abs();
            centavos == linha.valor.centavos()
                && (dias == 0
                    || (dias <= JANELA_DO_JA_LANCADO
                        && mesma_base(descricao, &dobrar(&linha.descricao))))
        })
    };
    let mut gasta = vec![false; vistas.len()];
    let mut achada = vec![false; linhas.len()];
    let criterios: [Criterio<'_>; 2] = [&igual, &reescrita];
    for serve in criterios {
        for (l, linha) in linhas.iter().enumerate() {
            let numero = linha.fitid.as_deref().filter(|_| !achada[l]);
            let Some(mesmas) = numero.and_then(|f| por_numero.get(f)) else {
                continue;
            };
            if let Some(&v) = mesmas.iter().find(|&&v| !gasta[v] && serve(l, &vistas[v])) {
                gasta[v] = true;
                achada[l] = true;
            }
        }
    }
    achada
}

/// O destino de cada linha do extrato, na ordem do arquivo.
///
/// * FITID repetido no arquivo vira `FITID#2` (e assim por diante); a chave igual, idem: dois cafes iguais no mesmo
///   dia sao duas linhas.
/// * Repetida: a conta ja' viu o FITID nesta mesma linha (ver [`ja_mandadas`]; o numero reaproveitado em outra compra
///   nao conta); ou a chave ja' foi vista e a linha nao tem FITID, ou a vista nao tinha FITID (veio de planilha).
///   Instavel: a chave foi vista so' com FITIDs que nao estao no arquivo. Chave vista com um FITID que esta' no arquivo
///   e' de outra linha (o banco mudou a ordem): esta e' nova.
/// * A linha nova nunca repete uma identidade que a conta ja' viu: a chave e o FITID ganham o proximo `#N` que nem a
///   conta nem o arquivo usam.
#[must_use]
pub fn planejar(linhas: &[LinhaDoExtrato], vistas: &[JaVista]) -> Vec<Planejada> {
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
    let mut por_chave: HashMap<&str, Vec<Option<&str>>> = HashMap::new();
    for v in vistas {
        por_chave
            .entry(v.chave.as_str())
            .or_default()
            .push(v.fitid.as_deref());
    }

    let destinos: Vec<Destino> = identidades
        .iter()
        .zip(ja_mandadas(linhas, &bases, vistas))
        .map(|((fitid, chave), ja_mandada)| {
            if ja_mandada {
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

    // a chave e o FITID sao unicos na caixa
    let fitids_vistos: HashSet<&str> = vistas.iter().filter_map(|v| v.fitid.as_deref()).collect();
    let mut chaves: HashSet<String> = vistas.iter().map(|v| v.chave.clone()).collect();
    chaves.extend(identidades.iter().map(|(_, c)| c.clone()));
    let mut fitids: HashSet<String> = fitids_vistos.iter().map(|f| (*f).to_string()).collect();
    fitids.extend(identidades.iter().filter_map(|(f, _)| f.clone()));
    for (i, (fitid, chave)) in identidades.iter_mut().enumerate() {
        if destinos[i] != Destino::Nova {
            continue;
        }
        if por_chave.contains_key(chave.as_str()) {
            *chave = proxima_livre(&bases[i], &mut chaves);
        }
        if let (Some(atual), Some(do_banco)) = (fitid.as_mut(), linhas[i].fitid.as_deref()) {
            if fitids_vistos.contains(atual.as_str()) {
                *atual = proxima_livre(do_banco, &mut fitids);
            }
        }
    }

    identidades
        .into_iter()
        .zip(destinos)
        .map(|((fitid, chave), destino)| Planejada {
            fitid,
            chave,
            destino,
        })
        .collect()
}

/// Os registros que podem ser cada linha ("ja' lancado?"), na ordem das linhas: os do mesmo valor (e sinal) a ate'
/// [`JANELA_DO_JA_LANCADO`] dias. Cada registro e' oferecido (primeiro da lista) a uma linha so', a mais perto dele
/// (empate: a primeira linha, depois o registro de data anterior, depois o de menor id); nas outras linhas ele nao
/// aparece. O resto da lista sao os que nao foram oferecidos a outra linha, do mais perto para o mais longe (empate:
/// data anterior, depois menor id).
#[must_use]
pub fn ja_lancados(linhas: &[(Data, Dinheiro)], registros: &[Opcao]) -> Vec<Vec<Id>> {
    let mut por_valor: HashMap<Dinheiro, Vec<usize>> = HashMap::new();
    for (j, registro) in registros.iter().enumerate() {
        por_valor.entry(registro.valor).or_default().push(j);
    }
    // (distancia, linha, data do registro, id do registro, indice do registro)
    let mut pares: Vec<(i64, usize, Data, Id, usize)> = Vec::new();
    for (i, (data, valor)) in linhas.iter().enumerate() {
        for &j in por_valor.get(valor).into_iter().flatten() {
            let registro = &registros[j];
            let dias = data.dias_ate(registro.data).abs();
            if dias <= JANELA_DO_JA_LANCADO {
                pares.push((dias, i, registro.data, registro.id, j));
            }
        }
    }
    pares.sort_unstable();

    let mut por_linha: Vec<Vec<Id>> = vec![Vec::new(); linhas.len()];
    let mut tomado = vec![false; registros.len()];
    for &(_, i, _, id, j) in &pares {
        if por_linha[i].is_empty() && !tomado[j] {
            por_linha[i].push(id);
            tomado[j] = true;
        }
    }
    for &(_, i, _, id, j) in &pares {
        if !por_linha[i].is_empty() && !tomado[j] {
            por_linha[i].push(id);
        }
    }
    por_linha
}

/// Um registro que pode ser a linha: um lancamento da conta, uma transferencia (pelo lado desta conta) ou o item de
/// outra conta que e' o outro lado dela.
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
