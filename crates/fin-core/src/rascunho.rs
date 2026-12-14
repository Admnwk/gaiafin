// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Lancar numa linha: `mercado 84,90 carteira` vira o rascunho de um lancamento.
//!
//! A leitura e' feita por regra fixa, sempre a mesma para o mesmo texto e o mesmo banco:
//!
//! 1. o valor e' a ultima palavra que e' um valor em dinheiro, com preferencia para a que traz centavos;
//! 2. cada outra palavra e' comparada com os nomes das contas e das categorias em uso no espaco; a mais parecida
//!    com uma conta escolhe a conta e sai da descricao, a mais parecida com uma categoria escolhe a categoria e
//!    fica na descricao. Antes do valor, a palavra so' escolhe a conta se for o nome inteiro dela (`conta de luz
//!    120` nao escolhe a `Conta azul`); depois do valor basta uma palavra do nome ou o comeco dela. Palavra de
//!    ligacao (`de`, `com`, `para`) nao escolhe nada;
//! 3. o que sobra e' a descricao;
//! 4. sem categoria, vale a do ultimo lancamento com a mesma descricao (e a conta dele, se faltar conta);
//! 5. sem conta, vale a do ultimo lancamento criado.
//!
//! O valor sai negativo (despesa), a nao ser que venha com `+` ou que a categoria seja de receita. Nada e' gravado:
//! o rascunho e' uma sugestao que quem usa confere antes de salvar.

use crate::banco::Banco;
use crate::Erro;
use fin_tipos::texto::{dobrar, DESCRICAO_MAXIMA};
use fin_tipos::{Categoria, Conta, Dinheiro, Id, Natureza};
use rusqlite::OptionalExtension;

/// O menor trecho que vale como comeco do nome de uma conta ou de uma categoria.
const COMECO_MINIMO: usize = 4;

/// O que foi entendido de uma linha digitada. O que nao foi entendido fica vazio.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rascunho {
    /// O valor, ja' com o sinal: negativo e' despesa. `None` se a linha nao traz valor (ou traz zero).
    pub valor: Option<Dinheiro>,
    /// A conta sugerida.
    pub conta: Option<Id>,
    /// A categoria sugerida.
    pub categoria: Option<Id>,
    /// A descricao: a linha sem o valor e sem a palavra que escolheu a conta.
    pub descricao: String,
}

/// O quanto uma palavra se parece com um nome.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Parecido {
    /// A palavra e' o comeco de uma das palavras do nome.
    Comeco,
    /// A palavra e' uma das palavras do nome.
    Palavra,
    /// A palavra e' o nome inteiro.
    Nome,
}

/// As palavras que so' ligam outras: sozinhas nao escolhem nada (`presente de natal` nao escolhe a categoria
/// `Contas de casa`). Valem quando sao o nome inteiro.
const LIGACOES: [&str; 20] = [
    "a", "as", "com", "da", "das", "de", "do", "dos", "e", "em", "na", "nas", "no", "nos", "o",
    "os", "para", "por", "pra", "um",
];

/// O quanto a palavra (ja' dobrada) se parece com o nome; `None` se nao se parece.
fn parecido(palavra: &str, nome: &str) -> Option<Parecido> {
    let nome = dobrar(nome);
    if palavra == nome {
        return Some(Parecido::Nome);
    }
    if LIGACOES.contains(&palavra) {
        return None;
    }
    if nome.split_whitespace().any(|parte| parte == palavra) {
        return Some(Parecido::Palavra);
    }
    let comeco = palavra.chars().count() >= COMECO_MINIMO
        && nome
            .split_whitespace()
            .any(|parte| parte.starts_with(palavra));
    comeco.then_some(Parecido::Comeco)
}

/// O valor escrito na palavra e se ela trouxe o sinal de mais; `None` se a palavra nao for um valor.
fn valor_da(palavra: &str) -> Option<(Dinheiro, bool)> {
    let so_de_valor = palavra
        .chars()
        .all(|c| c.is_ascii_digit() || matches!(c, '+' | '-' | '.' | ',' | 'R' | 'r' | '$'));
    if !so_de_valor || !palavra.chars().any(|c| c.is_ascii_digit()) {
        return None;
    }
    let texto = palavra.replace('r', "R");
    let valor = Dinheiro::de_texto(&texto).ok()?;
    Some((valor, palavra.starts_with('+')))
}

/// Onde esta' o valor na linha: a ultima palavra de valor com centavos ou, se nenhuma tiver, a ultima de valor.
fn posicao_do_valor(palavras: &[&str]) -> Option<usize> {
    let de_valor = |i: &usize| valor_da(palavras[*i]).is_some();
    let com_centavos = |i: &usize| palavras[*i].contains([',', '.']);
    let indices = || (0..palavras.len()).rev().filter(de_valor);
    indices().find(com_centavos).or_else(|| indices().next())
}

impl Banco {
    /// Le uma linha digitada e devolve o rascunho do lancamento. Nada e' gravado.
    ///
    /// # Errors
    /// [`Erro::Banco`] se a leitura das contas, das categorias ou dos lancamentos falhar.
    pub fn interpretar(&self, espaco: Id, linha: &str) -> Result<Rascunho, Erro> {
        let mut palavras: Vec<&str> = linha.split_whitespace().collect();
        let mut valor = None;
        let mut com_mais = false;
        // a partir de onde as palavras vem depois do valor; sem valor, nenhuma vem
        let mut depois_do_valor = palavras.len();
        if let Some(i) = posicao_do_valor(&palavras) {
            if let Some((lido, mais)) = valor_da(palavras[i]) {
                valor = Some(lido);
                com_mais = mais;
            }
            palavras.remove(i);
            depois_do_valor = i;
            // o simbolo da moeda escrito solto antes do valor
            if i > 0 && palavras[i - 1].eq_ignore_ascii_case("r$") {
                palavras.remove(i - 1);
                depois_do_valor = i - 1;
            }
        }

        let contas: Vec<Conta> = self
            .contas(espaco)?
            .into_iter()
            .filter(|c| !c.arquivada)
            .collect();
        let categorias: Vec<Categoria> = self
            .categorias(espaco)?
            .into_iter()
            .filter(|c| !c.arquivada)
            .collect();
        let dobradas: Vec<String> = palavras.iter().map(|p| dobrar(p)).collect();

        let mut da_conta: Option<(Parecido, usize, Id)> = None;
        let mut da_categoria: Option<(Parecido, Id)> = None;
        for (i, palavra) in dobradas.iter().enumerate() {
            // antes do valor a palavra fala do que foi comprado: so' escolhe a conta se for o nome inteiro dela
            let conta = self
                .mais_parecida(palavra, &contas, |c| (c.id, c.nome.as_str()), "conta_id")?
                .filter(|(quanto, _)| i >= depois_do_valor || *quanto == Parecido::Nome);
            let categoria = self.mais_parecida(
                palavra,
                &categorias,
                |c| (c.id, c.nome.as_str()),
                "categoria_id",
            )?;
            // a palavra que parece as duas coisas fica com a mais parecida; no empate, e' categoria
            let e_conta = match (conta, categoria) {
                (Some((c, _)), Some((g, _))) => c > g,
                (Some(_), None) => true,
                _ => false,
            };
            if e_conta {
                if let Some((quanto, id)) = conta {
                    if da_conta.is_none_or(|(melhor, _, _)| quanto > melhor) {
                        da_conta = Some((quanto, i, id));
                    }
                }
            } else if let Some((quanto, id)) = categoria {
                if da_categoria.is_none_or(|(melhor, _)| quanto > melhor) {
                    da_categoria = Some((quanto, id));
                }
            }
        }

        let mut conta = da_conta.map(|(_, _, id)| id);
        let mut categoria = da_categoria.map(|(_, id)| id);
        if let Some((_, i, _)) = da_conta {
            palavras.remove(i);
        }
        let descricao: String = palavras.join(" ").chars().take(DESCRICAO_MAXIMA).collect();

        if categoria.is_none() && !descricao.is_empty() {
            if let Some((conta_antiga, categoria_antiga)) =
                self.ultimo_com_a_descricao(espaco, &descricao)?
            {
                categoria = categoria_antiga.filter(|id| categorias.iter().any(|c| c.id == *id));
                if conta.is_none() {
                    conta = Some(conta_antiga).filter(|id| contas.iter().any(|c| c.id == *id));
                }
            }
        }
        if conta.is_none() {
            conta = self.habitos(espaco)?.conta;
        }

        let de_receita = categoria.is_some_and(|id| {
            categorias
                .iter()
                .any(|c| c.id == id && c.natureza == Natureza::Receita)
        });
        let valor = valor
            .filter(|v| *v != Dinheiro::ZERO)
            .map(|v| {
                let positivo = Dinheiro::de_centavos(v.centavos().saturating_abs());
                if com_mais || (de_receita && v > Dinheiro::ZERO) {
                    Ok(positivo)
                } else {
                    positivo.oposto()
                }
            })
            .transpose()?;

        Ok(Rascunho {
            valor,
            conta,
            categoria,
            descricao,
        })
    }

    /// O registro cujo nome mais se parece com a palavra. Entre os igualmente parecidos, o usado por ultimo num
    /// lancamento; se nenhum foi usado, o mais antigo.
    fn mais_parecida<T>(
        &self,
        palavra: &str,
        registros: &[T],
        id_e_nome: fn(&T) -> (Id, &str),
        coluna: &str,
    ) -> Result<Option<(Parecido, Id)>, Erro> {
        let mut melhor: Option<(Parecido, Option<String>, Id)> = None;
        for registro in registros {
            let (id, nome) = id_e_nome(registro);
            let Some(quanto) = parecido(palavra, nome) else {
                continue;
            };
            if melhor.as_ref().is_some_and(|(q, _, _)| quanto < *q) {
                continue;
            }
            let ultimo_uso: Option<String> = self.con.query_row(
                &format!("SELECT max(id) FROM lancamento WHERE {coluna} = ?1 AND excluido = 0"),
                [id.to_string()],
                |l| l.get(0),
            )?;
            let ganha = match &melhor {
                None => true,
                Some((q, uso, _)) => quanto > *q || ultimo_uso > *uso,
            };
            if ganha {
                melhor = Some((quanto, ultimo_uso, id));
            }
        }
        Ok(melhor.map(|(quanto, _, id)| (quanto, id)))
    }

    /// A conta e a categoria do ultimo lancamento criado no espaco com esta descricao (comparada dobrada).
    fn ultimo_com_a_descricao(
        &self,
        espaco: Id,
        descricao: &str,
    ) -> Result<Option<(Id, Option<Id>)>, Erro> {
        let linha: Option<(String, Option<String>)> = self
            .con
            .query_row(
                "SELECT conta_id, categoria_id FROM lancamento
                 WHERE espaco_id = ?1 AND excluido = 0 AND dobra(descricao) = ?2
                 ORDER BY id DESC LIMIT 1",
                (espaco.to_string(), dobrar(descricao)),
                |l| Ok((l.get(0)?, l.get(1)?)),
            )
            .optional()?;
        let Some((conta, categoria)) = linha else {
            return Ok(None);
        };
        let categoria = match categoria {
            Some(texto) => Some(Id::de_texto(&texto)?),
            None => None,
        };
        Ok(Some((Id::de_texto(&conta)?, categoria)))
    }
}
