// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Lancar numa linha: `mercado 84,90 carteira` vira o rascunho de um lancamento.
//!
//! A leitura e' feita por regra fixa, sempre a mesma para o mesmo texto e o mesmo banco:
//!
//! 1. o valor e' a ultima palavra que e' um valor em dinheiro, com preferencia para a que traz centavos. O numero sem
//!    centavos, sinal nem `R$` so' vale sozinho, no fim da linha (`cinema 30`) ou antes de nomes de conta e de
//!    categoria (`mercado 50 carteira`). Em outro lugar (`loja 24 horas`, `99 taxi`, `posto km 32`) ele pode ser parte do
//!    nome: fica na descricao e volta como duvida, para quem usa dizer se e' o valor;
//! 2. cada outra palavra e' comparada com os nomes das contas e das categorias em uso no espaco; a mais parecida
//!    com uma conta escolhe a conta e sai da descricao, a mais parecida com uma categoria escolhe a categoria e
//!    fica na descricao. Antes do valor, a palavra so' escolhe a conta se for o nome inteiro dela (`conta de luz
//!    120` nao escolhe a `Conta azul`); depois do valor basta uma palavra do nome ou o comeco dela. O nome de varias
//!    palavras escrito inteiro (`conta azul`) ganha de todas. Palavra de ligacao (`de`, `com`, `para`) nao escolhe nada,
//!    e a que esta' antes da conta sai com ela (`cinema 30 com carteira`);
//! 3. o que sobra e' a descricao;
//! 4. sem categoria, vale a do ultimo lancamento com a mesma descricao (e a conta dele, se faltar conta);
//! 5. sem conta, vale a do ultimo lancamento criado.
//!
//! O valor sai negativo (despesa), a nao ser que venha com `+` ou que a categoria seja de receita. Nada e' gravado:
//! o rascunho e' uma sugestao que quem usa confere antes de salvar.

use crate::banco::Banco;
use crate::Erro;
use fin_tipos::texto::{para_busca, DESCRICAO_MAXIMA};
use fin_tipos::{Categoria, Conta, Dinheiro, Id, Natureza};
use rusqlite::OptionalExtension;
use std::ops::Range;

/// O menor trecho que vale como comeco do nome de uma conta ou de uma categoria.
const COMECO_MINIMO: usize = 4;

/// As palavras que pedem um numero que nao e' dinheiro (`km 32`, `dia 15`, `loja 24`).
const ROTULOS: [&str; 24] = [
    "andar", "ap", "apto", "bloco", "box", "dia", "km", "linha", "loja", "lote", "mesa", "n", "n.",
    "num", "numero", "nº", "n°", "parcela", "quadra", "sala", "senha", "tam", "tamanho", "vaga",
];

/// O numero sozinho que parece ano (`ipva 2026`), em reais.
const ANOS: std::ops::RangeInclusive<i64> = 2020..=2039;

/// O que quem usa ja' escolheu fora da linha: a leitura nao procura de novo, e a palavra fica na descricao.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Escolhido {
    /// O valor foi digitado no teclado (ou veio do QR Code).
    pub valor: bool,
    /// A conta foi escolhida.
    pub conta: bool,
}

/// Um numero da linha que pode ser o valor ou parte do nome.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValorEmDuvida {
    /// O valor que ele seria, ja' com o sinal.
    pub valor: Dinheiro,
    /// A linha com o numero escrito como dinheiro (`loja 24,00 horas`): lida de novo, ele e' o valor com certeza, e o que
    /// vem depois dele segue valendo como nome de conta.
    pub linha: String,
}

/// O que foi entendido de uma linha digitada. O que nao foi entendido fica vazio.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rascunho {
    /// O valor, ja' com o sinal: negativo e' despesa. `None` se a linha nao traz valor (ou traz zero).
    pub valor: Option<Dinheiro>,
    /// O numero que pode ser o valor, quando nao da' para ter certeza (e ai' `valor` vem vazio).
    pub duvida: Option<ValorEmDuvida>,
    /// A conta sugerida.
    pub conta: Option<Id>,
    /// A categoria sugerida.
    pub categoria: Option<Id>,
    /// A descricao: a linha sem o valor e sem a palavra que escolheu a conta.
    pub descricao: String,
}

/// A conta e a categoria do ultimo lancamento criado no espaco com a descricao (ja' dobrada). Roda enquanto quem usa
/// digita: sai do indice da `busca`.
pub(crate) const ULTIMO_COM_A_DESCRICAO: &str = "SELECT conta_id, categoria_id FROM lancamento
     WHERE espaco_id = ?1 AND busca = ?2 AND excluido = 0
     ORDER BY id DESC LIMIT 1";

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
    // o nome digitado com dois espacos e' o mesmo: a linha chega aqui com um so'
    let nome = para_busca(nome)
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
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
    let texto = palavra.replace('r', "R");
    let valor = Dinheiro::de_texto(&texto)
        .ok()
        .filter(|v| v.dentro_do_limite())?;
    Some((valor, palavra.starts_with('+')))
}

/// Onde esta' o valor na linha: a ultima palavra de valor com centavos; se nenhuma tiver, a ultima escrita como dinheiro
/// (`R$ 50`, `+30`); se nenhuma, a ultima de valor.
fn posicao_do_valor(palavras: &[&str]) -> Option<usize> {
    let de_valor = |i: &usize| valor_da(palavras[*i]).is_some();
    let com_centavos = |i: &usize| palavras[*i].contains([',', '.']);
    let indices = || (0..palavras.len()).rev().filter(de_valor);
    indices()
        .find(com_centavos)
        .or_else(|| indices().find(|&i| escrito_como_dinheiro(palavras, i)))
        .or_else(|| indices().next())
}

/// A palavra traz centavos, sinal ou o simbolo da moeda (que tambem pode vir solto antes dela).
fn escrito_como_dinheiro(palavras: &[&str], i: usize) -> bool {
    palavras[i].contains([',', '.', '+', '-', '$'])
        || i.checked_sub(1).is_some_and(|a| e_cifrao(palavras[a]))
}

/// O simbolo da moeda escrito solto.
fn e_cifrao(palavra: &str) -> bool {
    palavra.eq_ignore_ascii_case("r$")
}

/// O numero na posicao `i` e' dinheiro com certeza (ver o comeco do arquivo). `e_nome` diz se a palavra, ja' dobrada, e'
/// de uma conta ou de uma categoria.
fn e_dinheiro(palavras: &[&str], i: usize, e_nome: impl Fn(&str) -> bool) -> bool {
    let palavra = palavras[i];
    if escrito_como_dinheiro(palavras, i) {
        return true;
    }
    let antes = i.checked_sub(1).map(|a| para_busca(palavras[a]));
    if antes.is_some_and(|a| ROTULOS.contains(&a.as_str())) {
        return false;
    }
    let outro_numero = palavras
        .iter()
        .enumerate()
        .any(|(j, p)| j != i && valor_da(p).is_some());
    if outro_numero || valor_da(palavra).is_some_and(|(v, _)| ANOS.contains(&(v.centavos() / 100)))
    {
        return false;
    }
    palavras[i + 1..].iter().all(|p| {
        let p = para_busca(p);
        LIGACOES.contains(&p.as_str()) || e_nome(&p)
    })
}

/// As palavras que sobram, sem as das posicoes tiradas, no tamanho de uma descricao.
fn juntar(palavras: &[&str], tiradas: &Range<usize>) -> String {
    let ficam: Vec<&str> = palavras
        .iter()
        .enumerate()
        .filter(|(i, _)| !tiradas.contains(i))
        .map(|(_, p)| *p)
        .collect();
    ficam.join(" ").chars().take(DESCRICAO_MAXIMA).collect()
}

/// Onde esta' escrito inteiro, palavra por palavra, o nome de mais de uma palavra de uma conta: o mais longo; de dois do
/// mesmo tamanho, o primeiro da linha. `dobradas` sao as palavras da linha, ja' dobradas.
fn nome_de_varias_palavras(dobradas: &[String], contas: &[Conta]) -> Option<Range<usize>> {
    let mut achado: Option<Range<usize>> = None;
    for conta in contas {
        let nome = para_busca(&conta.nome);
        let partes: Vec<&str> = nome.split_whitespace().collect();
        if partes.len() < 2 {
            continue;
        }
        let Some(i) = dobradas.windows(partes.len()).position(|w| w == partes) else {
            continue;
        };
        if achado
            .as_ref()
            .is_none_or(|a| partes.len() > a.len() || (partes.len() == a.len() && i < a.start))
        {
            achado = Some(i..i + partes.len());
        }
    }
    achado
}

/// As palavras da conta com as de ligacao coladas antes dela.
fn com_a_ligacao(dobradas: &[String], conta: Range<usize>) -> Range<usize> {
    let soltas = dobradas[..conta.start]
        .iter()
        .rev()
        .take_while(|p| LIGACOES.contains(&p.as_str()))
        .count();
    conta.start - soltas..conta.end
}

/// A linha com `,00` no numero da posicao `i` (que so' tem digitos: o resto ja' e' dinheiro com certeza).
fn com_centavos(palavras: &[&str], i: usize) -> String {
    let numero = format!("{},00", palavras[i]);
    let mut escritas = palavras.to_vec();
    escritas[i] = &numero;
    escritas.join(" ")
}

/// O ultimo lancamento vivo da conta ou da categoria.
pub(crate) fn ultimo_uso(coluna: &str) -> String {
    format!(
        "SELECT id FROM lancamento WHERE {coluna} = ?1 AND excluido = 0 ORDER BY id DESC LIMIT 1"
    )
}

impl Banco {
    /// Le uma linha digitada e devolve o rascunho do lancamento. Nada e' gravado.
    ///
    /// # Errors
    /// [`Erro::Banco`] se a leitura das contas, das categorias ou dos lancamentos falhar.
    pub fn interpretar(&self, espaco: Id, linha: &str) -> Result<Rascunho, Erro> {
        self.interpretar_com(espaco, linha, Escolhido::default())
    }

    /// O mesmo que [`Banco::interpretar`], sem procurar na linha o que quem usa ja' escolheu fora dela.
    ///
    /// # Errors
    /// Os de [`Banco::interpretar`].
    pub fn interpretar_com(
        &self,
        espaco: Id,
        linha: &str,
        escolhido: Escolhido,
    ) -> Result<Rascunho, Erro> {
        let mut palavras: Vec<&str> = linha.split_whitespace().collect();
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

        let mut valor = None;
        let mut em_duvida = None;
        let mut com_mais = false;
        // a partir de onde as palavras vem depois do valor; sem valor, nenhuma vem
        let mut depois_do_valor = palavras.len();
        let achado = posicao_do_valor(&palavras);
        if let Some((i, (lido, mais))) =
            achado.and_then(|i| valor_da(palavras[i]).map(|lido| (i, lido)))
        {
            let e_nome = |p: &str| {
                contas.iter().any(|c| parecido(p, &c.nome).is_some())
                    || categorias.iter().any(|c| parecido(p, &c.nome).is_some())
            };
            let certo = e_dinheiro(&palavras, i, e_nome);
            if escolhido.valor {
                // o numero fica na descricao, e a conta escrita depois dele continua valendo
                if certo {
                    depois_do_valor = i;
                }
            } else if certo {
                valor = Some(lido);
                com_mais = mais;
                palavras.remove(i);
                depois_do_valor = i;
                // o simbolo da moeda escrito solto antes do valor
                if i > 0 && e_cifrao(palavras[i - 1]) {
                    palavras.remove(i - 1);
                    depois_do_valor = i - 1;
                }
            } else {
                em_duvida = Some((i, lido));
            }
        }
        let dobradas: Vec<String> = palavras.iter().map(|p| para_busca(p)).collect();

        let mut da_conta: Option<(Parecido, Range<usize>, Id)> = None;
        let mut da_categoria: Option<(Parecido, Id)> = None;
        if let Some(onde) = nome_de_varias_palavras(&dobradas, &contas).filter(|_| !escolhido.conta)
        {
            // mais de uma conta com o mesmo nome: a usada por ultimo, como nas outras
            let nome = dobradas[onde.clone()].join(" ");
            da_conta = self
                .mais_parecida(&nome, &contas, |c| (c.id, c.nome.as_str()), "conta_id")?
                .map(|(quanto, id)| (quanto, onde, id));
        }
        for (i, palavra) in dobradas.iter().enumerate() {
            // as palavras do nome da conta falam dela, e nao do que foi comprado
            if da_conta
                .as_ref()
                .is_some_and(|(_, onde, _)| onde.len() > 1 && onde.contains(&i))
            {
                continue;
            }
            // antes do valor a palavra fala do que foi comprado: so' escolhe a conta se for o nome inteiro dela
            let conta = self
                .mais_parecida(palavra, &contas, |c| (c.id, c.nome.as_str()), "conta_id")?
                .filter(|_| !escolhido.conta)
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
                    if da_conta
                        .as_ref()
                        .is_none_or(|(melhor, _, _)| quanto > *melhor)
                    {
                        da_conta = Some((quanto, i..i + 1, id));
                    }
                }
            } else if let Some((quanto, id)) = categoria {
                if da_categoria.is_none_or(|(melhor, _)| quanto > melhor) {
                    da_categoria = Some((quanto, id));
                }
            }
        }

        let mut conta = da_conta.as_ref().map(|(_, _, id)| *id);
        let mut categoria = da_categoria.map(|(_, id)| id);
        // CALADO-OK: sem conta na linha nada sai da descricao
        let da_linha = da_conta.map_or(0..0, |(_, onde, _)| com_a_ligacao(&dobradas, onde));
        let descricao = juntar(&palavras, &da_linha);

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
        let com_sinal = |v: Dinheiro| {
            let positivo = Dinheiro::de_centavos(v.centavos().saturating_abs());
            if com_mais || (de_receita && v.centavos().is_positive()) {
                Ok(positivo)
            } else {
                positivo.oposto()
            }
        };
        let duvida = em_duvida
            .filter(|(_, v)| *v != Dinheiro::ZERO)
            .map(|(i, v)| {
                Ok::<_, Erro>(ValorEmDuvida {
                    valor: com_sinal(v)?,
                    linha: com_centavos(&palavras, i),
                })
            })
            .transpose()?;
        let valor = valor
            .filter(|v| *v != Dinheiro::ZERO)
            .map(com_sinal)
            .transpose()?;

        Ok(Rascunho {
            valor,
            duvida,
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
        let parecidos: Vec<(Parecido, Id)> = registros
            .iter()
            .filter_map(|registro| {
                let (id, nome) = id_e_nome(registro);
                parecido(palavra, nome).map(|quanto| (quanto, id))
            })
            .collect();
        let Some(melhor) = parecidos.iter().map(|(quanto, _)| *quanto).max() else {
            return Ok(None);
        };
        let empatados: Vec<Id> = parecidos
            .into_iter()
            .filter(|(quanto, _)| *quanto == melhor)
            .map(|(_, id)| id)
            .collect();
        // o uso so' se le para desempatar: quase sempre um nome so' serve
        let mut ganhou: Option<(Option<String>, Id)> = None;
        for id in &empatados {
            let ultimo_uso = if empatados.len() > 1 {
                self.ultimo_uso(coluna, *id)?
            } else {
                None
            };
            if ganhou.as_ref().is_none_or(|(uso, _)| ultimo_uso > *uso) {
                ganhou = Some((ultimo_uso, *id));
            }
        }
        Ok(ganhou.map(|(_, id)| (melhor, id)))
    }

    /// O ultimo lancamento vivo com este valor na coluna.
    fn ultimo_uso(&self, coluna: &str, id: Id) -> Result<Option<String>, Erro> {
        Ok(self
            .con
            .query_row(&ultimo_uso(coluna), [id.to_string()], |l| l.get(0))
            .optional()?)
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
                ULTIMO_COM_A_DESCRICAO,
                (espaco.to_string(), para_busca(descricao)),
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
