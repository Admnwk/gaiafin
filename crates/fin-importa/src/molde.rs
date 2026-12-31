// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! O molde da planilha (onde esta' cada coisa) e o palpite do molde a partir do proprio arquivo.

use crate::csv::{registros, Registro};
use crate::leitura::ErroDeLeitura;
use crate::texto::decodificar;
use crate::valor::de_planilha;
use crate::ARQUIVO_MAXIMO;
use fin_tipos::texto::dobrar;
use fin_tipos::{Data, Dinheiro};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// O separador dos centavos.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Decimal {
    /// `1.234,56`.
    Virgula,
    /// `1,234.56`.
    Ponto,
}

/// A ordem da data. O separador (`/`, `-` ou `.`) e a hora depois da data nao importam.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FormatoDeData {
    /// `31/12/2026` ou `31/12/26` (ano de dois digitos = 2000 em diante).
    DiaMesAno,
    /// `2026-12-31`.
    AnoMesDia,
}

/// Onde esta' o valor.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ColunaDeValor {
    /// Uma coluna com o sinal (negativo = saida).
    Uma(u32),
    /// Uma coluna para saida e outra para entrada; so' uma das duas vem preenchida em cada linha.
    DebitoCredito {
        /// A coluna das saidas.
        debito: u32,
        /// A coluna das entradas.
        credito: u32,
    },
}

/// Onde esta' cada coisa na planilha. As colunas contam a partir de 0.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Molde {
    /// O separador dos campos.
    pub separador: char,
    /// O separador dos centavos.
    pub decimal: Decimal,
    /// A ordem da data.
    pub data: FormatoDeData,
    /// A linha do cabecalho (a partir de 0); as linhas ate' ela sao puladas. `None` = sem cabecalho.
    pub cabecalho: Option<u32>,
    /// A coluna da data.
    pub coluna_data: u32,
    /// As colunas que formam a descricao, juntas com ` - ` (as vazias ficam de fora).
    pub colunas_descricao: Vec<u32>,
    /// Onde esta' o valor.
    pub valor: ColunaDeValor,
    /// A coluna do numero do documento, se houver.
    pub coluna_numero: Option<u32>,
    /// A coluna que identifica a linha no banco, se houver. Nunca e' adivinhada: numero de documento se repete.
    pub coluna_fitid: Option<u32>,
    /// O arquivo escreve a saida como positiva (fatura de cartao): troca o sinal de todo valor.
    pub inverter: bool,
}

/// A coluna como indice (`u32` sempre cabe no `usize` das plataformas do aplicativo).
pub(crate) fn indice(coluna: u32) -> usize {
    usize::try_from(coluna).unwrap_or(usize::MAX)
}

impl Molde {
    /// Confere o molde e devolve a maior coluna que ele usa.
    pub(crate) fn conferir(&self) -> Result<usize, ErroDeLeitura> {
        if matches!(self.separador, '"' | '\r' | '\n') || self.colunas_descricao.is_empty() {
            return Err(ErroDeLeitura::MoldeInvalido);
        }
        let mut usadas = vec![self.coluna_data];
        usadas.extend(&self.colunas_descricao);
        match self.valor {
            ColunaDeValor::Uma(c) => usadas.push(c),
            ColunaDeValor::DebitoCredito { debito, credito } => usadas.extend([debito, credito]),
        }
        usadas.extend(self.coluna_numero);
        usadas.extend(self.coluna_fitid);
        let distintas: BTreeSet<u32> = usadas.iter().copied().collect();
        if distintas.len() != usadas.len() {
            return Err(ErroDeLeitura::MoldeInvalido);
        }
        Ok(distintas.last().map_or(0, |&c| indice(c)))
    }
}

/// A data da celula no formato do molde.
pub(crate) fn ler_data(celula: &str, formato: FormatoDeData) -> Option<Data> {
    let texto = celula
        .split(|c: char| c.is_whitespace() || c == 'T')
        .find(|t| !t.is_empty())?;
    let partes: Vec<&str> = texto.split(['/', '-', '.']).collect();
    let &[a, b, c] = partes.as_slice() else {
        return None;
    };
    let numero = |t: &str, tamanhos: &[usize]| -> Option<u16> {
        (tamanhos.contains(&t.len()) && t.bytes().all(|b| b.is_ascii_digit()))
            .then(|| t.parse().ok())
            .flatten()
    };
    let (ano, mes, dia) = match formato {
        FormatoDeData::DiaMesAno => {
            let ano = numero(c, &[2, 4])?;
            let ano = if c.len() == 2 { 2000 + ano } else { ano };
            (ano, numero(b, &[1, 2])?, numero(a, &[1, 2])?)
        }
        FormatoDeData::AnoMesDia => (numero(a, &[4])?, numero(b, &[1, 2])?, numero(c, &[1, 2])?),
    };
    Data::nova(ano, u8::try_from(mes).ok()?, u8::try_from(dia).ok()?).ok()
}

/// O palpite do molde, para quem usa conferir antes da primeira leitura.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Sugestao {
    /// O molde provavel.
    pub molde: Molde,
    /// Os nomes das colunas (o cabecalho; sem cabecalho, `Coluna 1`, `Coluna 2`...).
    pub campos: Vec<String>,
    /// As primeiras linhas de dados, campo a campo, para mostrar ao lado do mapeamento.
    pub amostra: Vec<Vec<String>>,
}

/// A assinatura do cabecalho: os nomes das colunas dobrados, separados por `|`. Duas planilhas com a mesma
/// assinatura usam o mesmo molde.
#[must_use]
pub fn assinatura(campos: &[String]) -> String {
    campos
        .iter()
        .map(|c| dobrar(c.trim()))
        .collect::<Vec<_>>()
        .join("|")
}

const SEPARADORES: [char; 4] = [';', ',', '\t', '|'];
const REGISTROS_OLHADOS: usize = 50;
const AMOSTRA: usize = 5;

/// O molde provavel da planilha: separador, cabecalho, coluna da data e o formato dela, separador decimal,
/// valor (uma coluna ou debito e credito), descricao e numero do documento. `None` quando o arquivo nao parece
/// uma planilha de extrato (menos de duas colunas, nenhuma data ou nenhum valor).
#[must_use]
pub fn adivinhar_molde(bytes: &[u8]) -> Option<Sugestao> {
    if bytes.len() > ARQUIVO_MAXIMO {
        return None;
    }
    let texto = decodificar(bytes);
    let (separador, colunas) = separador(&texto)?;
    let cheios: Vec<Registro> = registros(&texto, separador)
        .into_iter()
        .filter(|r| !r.vazio())
        .take(REGISTROS_OLHADOS)
        .filter(|r| r.campos.len() == colunas)
        .collect();
    let primeiro = cheios.first()?;
    let tem_cabecalho = !primeiro.campos.iter().any(|c| alguma_data(c));
    let (cabecalho, dados) = if tem_cabecalho {
        (Some(primeiro), &cheios[1..])
    } else {
        (None, &cheios[..])
    };
    let nomes: Vec<String> = match cabecalho {
        Some(r) => r.campos.iter().map(|c| dobrar(c.trim())).collect(),
        None => vec![String::new(); colunas],
    };
    let (coluna_data, data) = coluna_de_data(dados, colunas)?;
    let livres: Vec<usize> = (0..colunas)
        .filter(|&c| c != coluna_data && !nomes[c].contains("saldo"))
        .collect();
    let decimal = decimal(dados, &livres);
    // a planilha de cartao traz o valor em dolar ao lado do em real: o dolar so' serve se nao houver outro (e ai' a
    // leitura diz a moeda). O nome vem antes do conteudo: ao lado do `Valor (US$)`, o IOF nao e' o valor
    let em_real: Vec<usize> = livres
        .iter()
        .copied()
        .filter(|&c| !e_de_cambio(&nomes[c]) && !e_encargo(&nomes[c]))
        .collect();
    let compras: Vec<usize> = livres
        .iter()
        .copied()
        .filter(|&c| !e_taxa(&nomes[c]) && !e_encargo(&nomes[c]))
        .collect();
    let valor = valor_pelo_nome(&nomes, &em_real)
        .or_else(|| {
            // o valor so' tem nome em outra moeda: o total em real ao lado ganha dele, e o IOF nao
            let em_outra = valor_pelo_nome(&nomes, &compras)?;
            let total: Vec<usize> = em_real
                .iter()
                .copied()
                .filter(|&c| diz_o_total_em_real(&nomes[c]))
                .collect();
            Some(valor_pelo_conteudo(dados, &total, decimal).unwrap_or(em_outra))
        })
        .or_else(|| valor_pelo_conteudo(dados, &em_real, decimal))
        .or_else(|| valor_pelo_conteudo(dados, &compras, decimal))
        .or_else(|| valor_pelo_conteudo(dados, &livres, decimal))?;
    let mut usadas: Vec<usize> = match valor {
        ColunaDeValor::Uma(c) => vec![indice(c)],
        ColunaDeValor::DebitoCredito { debito, credito } => vec![indice(debito), indice(credito)],
    };
    let coluna_numero = livres
        .iter()
        .copied()
        .find(|&c| !usadas.contains(&c) && e_numero(&nomes[c]));
    usadas.extend(coluna_numero);
    let descricao = coluna_de_descricao(dados, &nomes, &livres, &usadas, decimal)?;
    // CALADO-OK: coluna alem de u32 (impossivel em 20 MiB) = sem palpite; quem usa mapeia as colunas a mao
    let numero = |c: usize| u32::try_from(c).ok();
    let molde = Molde {
        separador,
        decimal,
        data,
        cabecalho: cabecalho.and_then(|r| r.linha.checked_sub(1)),
        coluna_data: numero(coluna_data)?,
        colunas_descricao: vec![numero(descricao)?],
        valor,
        coluna_numero: coluna_numero.and_then(numero),
        coluna_fitid: None,
        inverter: false,
    };
    let campos = match cabecalho {
        Some(r) => r.campos.iter().map(|c| c.trim().to_string()).collect(),
        None => (1..=colunas).map(|i| format!("Coluna {i}")).collect(),
    };
    let amostra = dados
        .iter()
        .take(AMOSTRA)
        .map(|r| r.campos.clone())
        .collect();
    Some(Sugestao {
        molde,
        campos,
        amostra,
    })
}

/// O separador cujo numero de campos (2 ou mais) mais se repete nos primeiros registros, e esse numero.
fn separador(texto: &str) -> Option<(char, usize)> {
    let mut melhor: Option<(usize, char, usize)> = None;
    for sep in SEPARADORES {
        let mut contagem: Vec<(usize, usize)> = Vec::new();
        for registro in registros(texto, sep)
            .iter()
            .filter(|r| !r.vazio())
            .take(REGISTROS_OLHADOS)
        {
            let n = registro.campos.len();
            if n < 2 {
                continue;
            }
            match contagem.iter_mut().find(|(campos, _)| *campos == n) {
                Some((_, vezes)) => *vezes += 1,
                None => contagem.push((n, 1)),
            }
        }
        let Some(&(campos, vezes)) = contagem
            .iter()
            .max_by_key(|&&(campos, vezes)| (vezes, campos))
        else {
            continue;
        };
        // empate na repeticao: o que separa mais campos (`|` antes da `,` decimal que ele contem)
        if melhor.is_none_or(|(v, _, c)| (vezes, campos) > (v, c)) {
            melhor = Some((vezes, sep, campos));
        }
    }
    melhor.map(|(_, sep, campos)| (sep, campos))
}

pub(crate) fn alguma_data(celula: &str) -> bool {
    [FormatoDeData::DiaMesAno, FormatoDeData::AnoMesDia]
        .into_iter()
        .any(|f| ler_data(celula, f).is_some())
}

/// A coluna e o formato com mais datas lidas (empate: a coluna da esquerda, dia/mes/ano antes).
fn coluna_de_data(dados: &[Registro], colunas: usize) -> Option<(usize, FormatoDeData)> {
    let mut melhor: Option<(usize, usize, FormatoDeData)> = None;
    for coluna in 0..colunas {
        for formato in [FormatoDeData::DiaMesAno, FormatoDeData::AnoMesDia] {
            let lidas = dados
                .iter()
                .filter(|r| ler_data(&r.campos[coluna], formato).is_some())
                .count();
            if lidas > 0 && melhor.is_none_or(|(l, _, _)| lidas > l) {
                melhor = Some((lidas, coluna, formato));
            }
        }
    }
    melhor.map(|(_, coluna, formato)| (coluna, formato))
}

/// O valor sem o que vem DEPOIS do ultimo digito (`D`/`C`, parenteses, espacos). O comeco fica: `,50` tem de
/// continuar com a virgula.
fn so_o_numero(celula: &str) -> &str {
    celula.trim_end_matches(|c: char| !c.is_ascii_digit())
}

/// Virgula ou ponto: o que mais aparece separando 1 ou 2 digitos no fim do numero (empate: virgula).
fn decimal(dados: &[Registro], livres: &[usize]) -> Decimal {
    let (mut virgula, mut ponto) = (0usize, 0usize);
    for registro in dados {
        for &c in livres {
            // so' vota a celula que inteira e' um valor: numero no meio de texto (`juros 1.5`) nao conta
            let celula = registro.campos[c].trim();
            if de_planilha(celula, Decimal::Virgula).is_none()
                && de_planilha(celula, Decimal::Ponto).is_none()
            {
                continue;
            }
            let numero = so_o_numero(celula);
            let Some(pos) = numero.rfind([',', '.']) else {
                continue;
            };
            let depois = &numero[pos + 1..];
            if !(1..=2).contains(&depois.len()) || !depois.bytes().all(|b| b.is_ascii_digit()) {
                continue;
            }
            if numero[pos..].starts_with(',') {
                virgula += 1;
            } else {
                ponto += 1;
            }
        }
    }
    if ponto > virgula {
        Decimal::Ponto
    } else {
        Decimal::Virgula
    }
}

fn contem(nome: &str, palavras: &[&str]) -> bool {
    palavras.iter().any(|p| nome.contains(p))
}

/// Os codigos, os nomes e os simbolos das moedas que aparecem em extrato, ja' dobrados.
const MOEDAS: [(&str, &[&str], &[&str]); 12] = [
    (
        "USD",
        &["usd", "dolar", "dolares", "dollar", "dollars"],
        &["us$", "u$"],
    ),
    ("EUR", &["eur", "euro", "euros"], &["€"]),
    ("GBP", &["gbp", "libra", "libras"], &["£"]),
    ("CHF", &["chf"], &[]),
    ("JPY", &["jpy", "iene", "ienes"], &["¥"]),
    ("CAD", &["cad"], &[]),
    ("AUD", &["aud"], &[]),
    ("CNY", &["cny"], &[]),
    ("ARS", &["ars"], &[]),
    ("CLP", &["clp"], &[]),
    ("UYU", &["uyu"], &[]),
    ("MXN", &["mxn"], &[]),
];

fn tem_a_palavra(nome: &str, palavras: &[&str]) -> bool {
    nome.split(|c: char| !c.is_alphanumeric())
        .any(|parte| palavras.contains(&parte))
}

/// O texto (dobrado) fala em real: `valor (r$)`, `valor em reais`, `brl`.
pub(crate) fn fala_em_real(nome: &str) -> bool {
    nome.replace("us$", "").contains("r$")
        || tem_a_palavra(nome, &["brl", "real", "reais"])
        || nome.contains("moeda nacional")
}

/// A moeda que o nome da coluna (dobrado) diz, se nao for o real: `valor (em us$)` e' `USD`; `valor na moeda` nao diz
/// qual. O nome que tambem fala em real (`valor em r$ (us$ 10)`) nao conta.
pub(crate) fn moeda_da_coluna(nome: &str) -> Option<&'static str> {
    if fala_em_real(nome) {
        return None;
    }
    MOEDAS
        .iter()
        .find(|(_, palavras, simbolos)| tem_a_palavra(nome, palavras) || contem(nome, simbolos))
        .map(|(codigo, _, _)| *codigo)
        .or_else(|| nome.contains("moeda").then_some("outra moeda"))
}

/// A coluna fala de cambio: a taxa ou o valor em outra moeda. Nunca e' o palpite do valor enquanto houver outra.
fn e_de_cambio(nome: &str) -> bool {
    moeda_da_coluna(nome).is_some() || e_taxa(nome)
}

fn e_taxa(nome: &str) -> bool {
    contem(nome, &["cotacao", "cambio"])
}

/// `total`, `total (r$)`, `reais`: o valor inteiro em real. Outra coluna que so' fala em real pode ser uma parte dele (o
/// spread, o seguro), e entao fica o valor em outra moeda, que a leitura avisa.
fn diz_o_total_em_real(nome: &str) -> bool {
    tem_a_palavra(nome, &["total", "convertido", "convertida"])
        || ["real", "reais", "em real", "em reais"].contains(&nome)
}

/// Uma parte cobrada junto da compra: nunca e' o valor dela.
fn e_encargo(nome: &str) -> bool {
    tem_a_palavra(
        nome,
        &[
            "iof", "imposto", "impostos", "taxa", "taxas", "tarifa", "tarifas", "juros", "multa",
            "encargo", "encargos", "spread",
        ],
    )
}

fn e_numero(nome: &str) -> bool {
    contem(nome, &["document", "numero"])
        || nome
            .split(|c: char| !c.is_alphanumeric())
            .any(|p| p == "doc")
}

/// A coluna do valor pelo nome: debito e credito, ou valor, ou a que so' diz `R$`.
fn valor_pelo_nome(nomes: &[String], livres: &[usize]) -> Option<ColunaDeValor> {
    // CALADO-OK: coluna alem de u32 (impossivel em 20 MiB) = sem palpite; quem usa mapeia as colunas a mao
    let numero = |c: usize| u32::try_from(c).ok();
    let achar = |palavras: &[&str]| {
        livres
            .iter()
            .copied()
            .find(|&c| contem(&nomes[c], palavras))
    };
    if let (Some(debito), Some(credito)) =
        (achar(&["debito", "saida"]), achar(&["credito", "entrada"]))
    {
        return Some(ColunaDeValor::DebitoCredito {
            debito: numero(debito)?,
            credito: numero(credito)?,
        });
    }
    achar(&["valor", "quantia", "montante", "importancia"])
        .or_else(|| {
            livres.iter().copied().find(|&c| {
                ["r$", "brl"].contains(&nomes[c].trim_matches(|l: char| "() ".contains(l)))
            })
        })
        .and_then(numero)
        .map(ColunaDeValor::Uma)
}

/// A coluna do valor pelo que ha' nela: a primeira coluna livre em que a maioria das celulas preenchidas e' valor e
/// alguma tem centavos; sem nenhuma assim, alguma com separador (numero de documento nao tem nenhum).
fn valor_pelo_conteudo(
    dados: &[Registro],
    livres: &[usize],
    decimal: Decimal,
) -> Option<ColunaDeValor> {
    // CALADO-OK: coluna alem de u32 (impossivel em 20 MiB) = sem palpite; quem usa mapeia as colunas a mao
    let numero = |c: usize| u32::try_from(c).ok();
    let separador = match decimal {
        Decimal::Virgula => ',',
        Decimal::Ponto => '.',
    };
    // 1o a coluna com centavos no separador do molde (`10,00`); so' sem ela, qualquer separador (`1.500`, milhar).
    // A coluna que acumula outra linha a linha e' o saldo dela: nunca e' o valor.
    let saldos = colunas_de_saldo(dados, livres, decimal);
    let livres: Vec<usize> = livres
        .iter()
        .copied()
        .filter(|c| !saldos.contains(c))
        .collect();
    let livres = livres.as_slice();
    // a coluna em que a maioria das celulas cheias e' valor e o `filtro` vale para alguma
    let achar_por = |filtro: &dyn Fn(&str) -> bool| {
        livres.iter().copied().find(|&c| {
            let cheias: Vec<&str> = dados
                .iter()
                .map(|r| r.campos[c].trim())
                .filter(|t| !t.is_empty())
                .collect();
            let valores = cheias
                .iter()
                .filter(|t| de_planilha(t, decimal).is_some())
                .count();
            valores * 2 > cheias.len() && cheias.iter().any(|t| filtro(t))
        })
    };
    achar_por(&|t| tem_centavos(t, separador))
        .or_else(|| achar_por(&|t| t.contains([',', '.'])))
        .and_then(numero)
        .map(ColunaDeValor::Uma)
}

/// As colunas que sao o saldo de outra: linha a linha, `saldo = saldo anterior + valor` (extrato do mais antigo
/// para o mais novo) ou `saldo anterior = saldo + valor anterior` (do mais novo para o mais antigo), sem nenhuma
/// linha contra e com pelo menos uma a favor.
fn colunas_de_saldo(dados: &[Registro], livres: &[usize], decimal: Decimal) -> Vec<usize> {
    let ler = |c: usize| -> Vec<Option<Dinheiro>> {
        dados
            .iter()
            .map(|r| de_planilha(r.campos[c].trim(), decimal))
            .collect()
    };
    let mut saldos = Vec::new();
    for &s in livres {
        let saldo = ler(s);
        let e_saldo = livres.iter().any(|&v| {
            if v == s {
                return false;
            }
            let valor = ler(v);
            // (a favor, contra) de um sentido: `depois` = `antes` + `mov`
            let conferir =
                |par: &dyn Fn(usize) -> (Option<Dinheiro>, Option<Dinheiro>, Option<Dinheiro>)| {
                    let (mut favor, mut contra) = (0usize, 0usize);
                    for i in 1..dados.len() {
                        if let (Some(antes), Some(mov), Some(depois)) = par(i) {
                            if antes.somar(mov).ok() == Some(depois) {
                                favor += 1;
                            } else {
                                contra += 1;
                            }
                        }
                    }
                    favor > 0 && contra == 0
                };
            conferir(&|i| (saldo[i - 1], valor[i], saldo[i]))
                || conferir(&|i| (saldo[i], valor[i - 1], saldo[i - 1]))
        });
        if e_saldo {
            saldos.push(s);
        }
    }
    saldos
}

/// O numero termina com o separador decimal seguido de 1 ou 2 digitos.
fn tem_centavos(celula: &str, separador: char) -> bool {
    let numero = so_o_numero(celula);
    numero.rfind(separador).is_some_and(|pos| {
        let depois = &numero[pos + 1..];
        (1..=2).contains(&depois.len()) && depois.bytes().all(|b| b.is_ascii_digit())
    })
}

/// A coluna da descricao: pelo nome; sem nome que diga, a coluna livre com mais texto; sem texto, nenhuma.
fn coluna_de_descricao(
    dados: &[Registro],
    nomes: &[String],
    livres: &[usize],
    usadas: &[usize],
    decimal: Decimal,
) -> Option<usize> {
    let candidatas: Vec<usize> = livres
        .iter()
        .copied()
        .filter(|c| !usadas.contains(c))
        .collect();
    const NOMES: [&str; 6] = [
        "descri",
        "historico",
        "lancamento",
        "estabelecimento",
        "memo",
        "detalhe",
    ];
    if let Some(c) = candidatas
        .iter()
        .copied()
        .find(|&c| contem(&nomes[c], &NOMES))
    {
        return Some(c);
    }
    let texto = |t: &str| !t.is_empty() && de_planilha(t, decimal).is_none() && !alguma_data(t);
    candidatas
        .into_iter()
        .map(|c| {
            let total: usize = dados
                .iter()
                .map(|r| r.campos[c].trim())
                .filter(|t| texto(t))
                .map(|t| t.chars().count())
                .sum();
            (total, c)
        })
        // nenhuma coluna com texto: sem palpite (extrato sempre tem o historico); empate: a da esquerda
        .filter(|&(total, _)| total > 0)
        .max_by_key(|&(total, c)| (total, std::cmp::Reverse(c)))
        .map(|(_, c)| c)
}

#[cfg(test)]
mod testes {
    use super::*;

    fn d(a: u16, m: u8, dia: u8) -> Option<Data> {
        Data::nova(a, m, dia).ok()
    }

    #[test]
    fn datas() {
        let dma = FormatoDeData::DiaMesAno;
        let amd = FormatoDeData::AnoMesDia;
        assert_eq!(ler_data("01/12/2026", dma), d(2026, 12, 1));
        assert_eq!(ler_data(" 1-2-26 10:31", dma), d(2026, 2, 1));
        assert_eq!(ler_data("31.12.2026", dma), d(2026, 12, 31));
        assert_eq!(ler_data("2026-12-31", amd), d(2026, 12, 31));
        assert_eq!(ler_data("2026-12-31T10:00:00", amd), d(2026, 12, 31));
        for ruim in [
            "2026-12-31",
            "31/12/226",
            "31/12",
            "31/12/2026/1",
            "001/12/2026",
            "30/02/2026",
            "",
            "a/b/c",
        ] {
            assert_eq!(ler_data(ruim, dma), None, "{ruim}");
        }
        for ruim in ["31/12/2026", "26-12-31", "2026-123-1", "2026-1-001"] {
            assert_eq!(ler_data(ruim, amd), None, "{ruim}");
        }
    }

    #[test]
    fn assinatura_dobra() {
        let campos = vec![" Data ".to_string(), "Descrição".to_string()];
        assert_eq!(assinatura(&campos), "data|descricao");
    }

    #[test]
    fn sem_cabecalho_e_sem_nome() {
        let texto = "01/12/2026|PADARIA|12,50\n02/12/2026|MERCADO DO BAIRRO|-1.200,00\n";
        let s = adivinhar_molde(texto.as_bytes()).expect("molde");
        assert_eq!(s.molde.separador, '|');
        assert_eq!(s.molde.cabecalho, None);
        assert_eq!(s.molde.valor, ColunaDeValor::Uma(2));
        assert_eq!(s.molde.colunas_descricao, vec![1]);
        assert_eq!(s.campos, vec!["Coluna 1", "Coluna 2", "Coluna 3"]);
        assert_eq!(s.amostra.len(), 2);
    }

    #[test]
    fn tabulacao_e_ponto() {
        let texto = "Quando\tO que\tQuanto\n2026-12-01\tCafe\t-4.50\n2026-12-02\tPao\t-1.25\n";
        let s = adivinhar_molde(texto.as_bytes()).expect("molde");
        assert_eq!(s.molde.separador, '\t');
        assert_eq!(s.molde.decimal, Decimal::Ponto);
        assert_eq!(s.molde.data, FormatoDeData::AnoMesDia);
        assert_eq!(s.molde.cabecalho, Some(0));
        assert_eq!(s.molde.valor, ColunaDeValor::Uma(2));
        assert_eq!(s.molde.colunas_descricao, vec![1]);
    }

    #[test]
    fn numero_na_descricao_nao_vota_no_decimal() {
        // achado da revisao: `juros 1.5` na descricao votava ponto e `1.500` virava R$ 1,50
        let texto = "01/12/2026;juros 1.5;1.500\n02/12/2026;loja;2.000\n";
        let s = adivinhar_molde(texto.as_bytes()).expect("molde");
        assert_eq!(s.molde.decimal, Decimal::Virgula);
        let leitura = crate::ler_csv(texto.as_bytes(), &s.molde).expect("le");
        let valores: Vec<i64> = leitura.contas[0]
            .linhas
            .iter()
            .map(|l| l.valor.centavos())
            .collect();
        assert_eq!(valores, vec![150_000, 200_000]);
    }

    #[test]
    fn centavos_ganham_do_milhar_sem_nome() {
        // achado da revisao: `1.500` (milhar) a esquerda tomava o lugar da coluna de centavos
        for meio in [["1.500", "2.000"], ["1001", "v2.1"]] {
            let texto = format!(
                "01/12/2026;LOJA;{};10,00\n02/12/2026;BAR;{};20,50\n",
                meio[0], meio[1]
            );
            let s = adivinhar_molde(texto.as_bytes()).expect("molde");
            assert_eq!(s.molde.valor, ColunaDeValor::Uma(3), "{meio:?}");
            let leitura = crate::ler_csv(texto.as_bytes(), &s.molde).expect("le");
            let valores: Vec<i64> = leitura.contas[0]
                .linhas
                .iter()
                .map(|l| l.valor.centavos())
                .collect();
            assert_eq!(valores, vec![1000, 2050], "{meio:?}");
        }
        assert!(tem_centavos("-1.234,5 D", ','));
        assert!(!tem_centavos("1.500", ','));
        assert!(!tem_centavos("1,234", ','));
        assert!(!tem_centavos("10,00", '.'));
    }

    fn regs(texto: &str) -> Vec<Registro> {
        registros(texto, ';')
    }

    #[test]
    fn separador_pela_moda_empate_e_dois_campos() {
        assert_eq!(separador("a,b\nc,d\n"), Some((',', 2)));
        assert_eq!(separador("a;b;c\nd;e\nf;g\n"), Some((';', 2)));
        assert_eq!(separador("a;b,c\nd;e,f\n"), Some((';', 2)));
        assert_eq!(separador("sem separador\n"), None);
    }

    #[test]
    fn coluna_de_data_mais_lidas_e_empate() {
        let mais = regs("01/12/2026;x;y;z\nx;y;z;02/12/2026\nx;y;z;03/12/2026\n");
        assert_eq!(
            coluna_de_data(&mais, 4),
            Some((3, FormatoDeData::DiaMesAno))
        );
        let empate = regs("01/12/2026;x;y;z\nx;y;z;02/12/2026\n");
        assert_eq!(
            coluna_de_data(&empate, 4),
            Some((0, FormatoDeData::DiaMesAno))
        );
        let iso = regs("x;2026-12-01\n");
        assert_eq!(coluna_de_data(&iso, 2), Some((1, FormatoDeData::AnoMesDia)));
        assert_eq!(coluna_de_data(&regs("a;b\nc;d\n"), 2), None);
    }

    #[test]
    fn voto_do_decimal_pela_maioria() {
        let dados = regs("1,50;2,50;3.50\n");
        assert_eq!(decimal(&dados, &[0, 1, 2]), Decimal::Virgula);
        let dados = regs("1,50;2.50;3.50\n");
        assert_eq!(decimal(&dados, &[0, 1, 2]), Decimal::Ponto);
        assert_eq!(decimal(&dados, &[0]), Decimal::Virgula);
    }

    #[test]
    fn valor_sem_nome_pede_maioria_e_saldo_fica_de_fora() {
        // metade das celulas da coluna 1 e' valor: nao basta (mais da metade)
        let texto = "01/12/2026;1,00;LOJA;5,00\n02/12/2026;abc;LOJA;6,00\n";
        let s = adivinhar_molde(texto.as_bytes()).expect("molde");
        assert_eq!(s.molde.valor, ColunaDeValor::Uma(3));
        let texto = "Data;Historico;Saldo;Movimento\n01/12/2026;LOJA;1.000,00;-10,00\n";
        let s = adivinhar_molde(texto.as_bytes()).expect("molde");
        assert_eq!(s.molde.valor, ColunaDeValor::Uma(3));
        assert_eq!(s.molde.coluna_data, 0);
    }

    #[test]
    fn descricao_e_a_coluna_de_texto() {
        let texto = "1,00;01/12/2026;PADARIA\n2,00;02/12/2026;MERCADO\n";
        let s = adivinhar_molde(texto.as_bytes()).expect("molde");
        assert_eq!(s.molde.valor, ColunaDeValor::Uma(0));
        assert_eq!(s.molde.colunas_descricao, vec![2]);
        // numero comprido nao e' texto: a descricao e' a coluna curta de letras
        let texto = "01/12/2026;12345678;PAO;1,00\n02/12/2026;12345679;LEITE;2,00\n";
        let s = adivinhar_molde(texto.as_bytes()).expect("molde");
        assert_eq!(s.molde.valor, ColunaDeValor::Uma(3));
        assert_eq!(s.molde.colunas_descricao, vec![2]);
    }

    #[test]
    fn tamanho_no_limite_ainda_e_lido() {
        let mut texto = b"01/12/2026;LOJA;1,00\n".to_vec();
        texto.resize(ARQUIVO_MAXIMO, b' ');
        assert!(adivinhar_molde(&texto).is_some());
        texto.push(b' ');
        assert_eq!(adivinhar_molde(&texto), None);
    }

    fn valores(texto: &str) -> (ColunaDeValor, Vec<i64>) {
        let s = adivinhar_molde(texto.as_bytes()).expect("molde");
        let leitura = crate::ler_csv(texto.as_bytes(), &s.molde).expect("le");
        let centavos = leitura.contas[0]
            .linhas
            .iter()
            .map(|l| l.valor.centavos())
            .collect();
        (s.molde.valor, centavos)
    }

    #[test]
    fn saldo_que_acumula_o_movimento_nao_e_o_valor() {
        // achado da revisao: o saldo `8.500,00` (com centavos) tomava o lugar do movimento `-1.500`
        let crescente = "01/12/2026;PIX;-1.500;8.500,00\n02/12/2026;TED;-2.000;6.500,00\n";
        assert_eq!(
            valores(crescente),
            (ColunaDeValor::Uma(2), vec![-150_000, -200_000])
        );
        let decrescente = "02/12/2026;TED;-2.000;6.500,00\n01/12/2026;PIX;-1.500;8.500,00\n";
        assert_eq!(
            valores(decrescente),
            (ColunaDeValor::Uma(2), vec![-200_000, -150_000])
        );
        // uma linha contra desfaz o saldo
        let quebra = "01/12/2026;A;-1.500;8.500,00\n02/12/2026;B;-2.000;6.500,00\n03/12/2026;C;-1.000;1.000,00\n";
        assert_eq!(valores(quebra).0, ColunaDeValor::Uma(3));
        let dados = regs("1,00;10,00\n2,00;12,00\n");
        assert_eq!(colunas_de_saldo(&dados, &[0, 1], Decimal::Virgula), vec![1]);
        assert_eq!(
            colunas_de_saldo(&dados[..1], &[0, 1], Decimal::Virgula),
            Vec::<usize>::new()
        );
    }

    #[test]
    fn centavos_sem_o_zero_da_frente() {
        // achado da revisao: `,50` perdia a virgula no recorte e o milhar `1.500` virava o valor
        assert!(tem_centavos(",50", ','));
        assert!(tem_centavos("R$,50", ','));
        assert!(tem_centavos("-,50", ','));
        let texto = "01/12/2026;LOJA;1.500;,50\n02/12/2026;BAR;2.000;,75\n";
        assert_eq!(valores(texto), (ColunaDeValor::Uma(3), vec![50, 75]));
    }

    #[test]
    fn sem_coluna_de_texto_nao_ha_palpite() {
        // achado da revisao: a descricao virava o numero do documento
        let texto = "01/12/2026;12345678;10,00\n02/12/2026;12345679;20,00\n";
        assert_eq!(adivinhar_molde(texto.as_bytes()), None);
    }

    #[test]
    fn nao_e_planilha_de_extrato() {
        assert_eq!(adivinhar_molde(b"uma coluna so\noutra linha\n"), None);
        assert_eq!(adivinhar_molde(b"a;b\nc;d\n"), None);
        assert_eq!(adivinhar_molde(b"Data;Nome\n01/12/2026;Ana\n"), None);
        assert_eq!(adivinhar_molde(b""), None);
        let grande = vec![b';'; ARQUIVO_MAXIMO + 1];
        assert_eq!(adivinhar_molde(&grande), None);
    }

    #[test]
    fn numero_do_documento() {
        assert!(e_numero("documento"));
        assert!(e_numero("n doc"));
        assert!(e_numero("numero"));
        assert!(!e_numero("docx"));
        assert!(!e_numero("data"));
    }

    #[test]
    fn a_coluna_em_dolar_nao_e_o_valor_se_houver_a_em_real() {
        let texto = "Data de Compra;Descrição;Valor (em US$);Cotação (em R$);Valor (em R$)\n\
01/12/2026;PADARIA;0,00;0,00;12,50\n02/12/2026;LOJA FORA;10,00;5,50;55,00\n";
        assert_eq!(valores(texto), (ColunaDeValor::Uma(4), vec![1250, 5500]));
        // sem nome que diga "valor": a de dolar tambem nao entra pelo conteudo
        let texto = "Data;Loja;US$;Total\n01/12/2026;A;1,00;5,50\n02/12/2026;B;2,00;11,00\n";
        assert_eq!(valores(texto), (ColunaDeValor::Uma(3), vec![550, 1100]));
        // debito e credito em dolar ao lado do valor em real
        let texto = "Data;Loja;Debito US$;Credito US$;Valor\n01/12/2026;A;1,00;;5,50\n";
        assert_eq!(valores(texto), (ColunaDeValor::Uma(4), vec![550]));
        // so' ha' o valor em outra moeda: o IOF ao lado nao toma o lugar dele
        for nome in ["Valor (US$)", "Valor na moeda"] {
            let texto = format!("Data;Loja;{nome};IOF\n01/12/2026;A;10,00;0,38\n");
            assert_eq!(
                valores(&texto),
                (ColunaDeValor::Uma(2), vec![1000]),
                "{nome}"
            );
        }
        let texto = "Data;Loja;Valor na moeda;R$\n01/12/2026;A;10,00;55,00\n";
        assert_eq!(valores(texto), (ColunaDeValor::Uma(3), vec![5500]));
        // o total em real ao lado do valor em dolar ganha, com qualquer destes nomes; o IOF em real, nao
        for nome in ["Total (R$)", "Total", "Reais", "BRL convertido"] {
            let texto =
                format!("Data;Loja;Valor (US$);IOF (R$);{nome}\n01/12/2026;A;10,00;0,38;55,00\n");
            assert_eq!(
                valores(&texto),
                (ColunaDeValor::Uma(4), vec![5500]),
                "{nome}"
            );
        }
        for parte in [
            "IOF (R$)",
            "Valor IOF (R$)",
            "Spread (R$)",
            "Seguro (R$)",
            "Anuidade (R$)",
        ] {
            let texto = format!("Data;Loja;Valor (US$);{parte}\n01/12/2026;A;10,00;0,38\n");
            assert_eq!(
                valores(&texto),
                (ColunaDeValor::Uma(2), vec![1000]),
                "{parte}"
            );
        }
        // sem a palavra "valor" em coluna nenhuma, o encargo tambem nao entra pelo conteudo
        let texto = "Data;Loja;US$;IOF (R$)\n01/12/2026;A;10,00;0,38\n";
        assert_eq!(valores(texto), (ColunaDeValor::Uma(2), vec![1000]));
        let texto = "Data;Loja;IOF;Total\n01/12/2026;A;0,38;55,00\n";
        assert_eq!(valores(texto), (ColunaDeValor::Uma(3), vec![5500]));
        // a cotacao fala em real e nao e' valor nenhum
        let texto = "Data;Loja;US$;Cotação (R$);Total\n01/12/2026;A;10,00;5,50;55,00\n";
        assert_eq!(valores(texto), (ColunaDeValor::Uma(4), vec![5500]));
    }

    #[test]
    fn planilha_so_em_outra_moeda_diz_qual() {
        let le = |texto: &str| {
            let s = adivinhar_molde(texto.as_bytes()).expect("molde");
            crate::ler_csv(texto.as_bytes(), &s.molde)
                .expect("le")
                .contas[0]
                .moeda
                .clone()
        };
        assert_eq!(
            le("Data;Loja;Valor em US$\n01/12/2026;A;1,00\n").as_deref(),
            Some("USD")
        );
        assert_eq!(
            le("banco\nData;Loja;Debito (EUR);Credito (EUR)\n01/12/2026;A;1,00;\n").as_deref(),
            Some("EUR")
        );
        assert_eq!(le("Data;Loja;Valor\n01/12/2026;A US$ 3;1,00\n"), None);
        for (texto, moeda) in [
            ("Data;Loja;Valor (GBP)\n01/12/2026;A;1,00\n", Some("GBP")),
            ("Data;Loja;Valor na moeda\n01/12/2026;A;1,00\n", Some("outra moeda")),
            // a moeda de cada linha: basta uma que nao seja o real
            ("Data;Loja;Moeda;Valor\n01/12/2026;A;BRL;1,00\n02/12/2026;B;usd;1,00\n", Some("USD")),
            ("Data;Loja;Moeda;Valor\n01/12/2026;A;COP;1,00\n", Some("COP")),
            ("Data;Loja;Moeda da compra;Valor\n01/12/2026;A;USD;1,00\n", Some("USD")),
            ("Data;Loja;Moeda estrangeira;Valor\n01/12/2026;A;10,00;55,00\n", None),
            ("Data;Loja;Moeda;Valor\n01/12/2026;A;R$;1,00\n02/12/2026;B;;1,00\n03/12/2026;C;986;1,00\n", None),
            ("Data;Loja;Moeda;Valor (R$)\n01/12/2026;A;USD;5,50\n", None),
            ("Moeda: USD\nData;Loja;Valor\n01/12/2026;A;1,00\n", Some("USD")),
            ("Moeda: COP\nData;Loja;Valor\n01/12/2026;A;1,00\n", Some("COP")),
            ("Currency: US Dollar\nData;Loja;Valor\n01/12/2026;A;1,00\n", Some("USD")),
            ("Moeda;EUR\nData;Loja;Valor\n01/12/2026;A;1,00\n", Some("EUR")),
            ("Moeda estrangeira em outro arquivo\nData;Loja;Valor\n01/12/2026;A;1,00\n", None),
            ("Moeda: Real\nData;Loja;Valor\n01/12/2026;A;1,00\n", None),
        ] {
            assert_eq!(le(texto).as_deref(), moeda, "{texto}");
        }
        assert_eq!(le("01/12/2026;A;1,00\n02/12/2026;US$;2,00\n"), None);
    }

    #[test]
    fn a_moeda_pelo_nome_da_coluna() {
        for (nome, moeda) in [
            ("valor (em us$)", Some("USD")),
            ("usd", Some("USD")),
            ("valor em dolares", Some("USD")),
            ("total u$", Some("USD")),
            ("valor eur", Some("EUR")),
            ("valor €", Some("EUR")),
            ("valor (em r$)", None),
            ("valor em r$ (us$)", None),
            ("us$ em reais", None),
            ("valor", None),
            ("neuro", None),
            ("usdt", None),
        ] {
            assert_eq!(moeda_da_coluna(nome), moeda, "{nome}");
        }
        assert!(e_de_cambio("cotacao (em r$)"));
        assert!(!e_de_cambio("valor (em r$)"));
    }

    #[test]
    fn conferir_devolve_a_maior_coluna() {
        let molde = Molde {
            separador: ';',
            decimal: Decimal::Virgula,
            data: FormatoDeData::DiaMesAno,
            cabecalho: None,
            coluna_data: 0,
            colunas_descricao: vec![1],
            valor: ColunaDeValor::DebitoCredito {
                debito: 2,
                credito: 7,
            },
            coluna_numero: Some(3),
            coluna_fitid: None,
            inverter: false,
        };
        assert_eq!(molde.conferir(), Ok(7));
        let repetida = Molde {
            valor: ColunaDeValor::DebitoCredito {
                debito: 2,
                credito: 2,
            },
            ..molde
        };
        assert_eq!(repetida.conferir(), Err(ErroDeLeitura::MoldeInvalido));
    }
}
