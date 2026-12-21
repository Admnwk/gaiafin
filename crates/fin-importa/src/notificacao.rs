// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! O aviso que o aplicativo do banco mostra no celular -> uma sugestao de lancamento (valor, sentido, descricao).
//!
//! O leitor e' GENERICO: nao conhece banco nenhum, le a frase. Acha o primeiro valor em reais (`R$ 1.234,56`), o
//! sentido pelas palavras (enviado, pagou -> saida; recebido, deposito, estorno -> entrada; sem verbo, compra,
//! pagamento e transferencia sao saida) e a
//! descricao depois de "em", "para" ou "de". O que nao e' dinheiro que entrou ou saiu (compra recusada, Pix
//! agendado, fatura fechada, lembrete de vencimento, oferta) volta `None`. Quem usa sempre
//! confirma: o leitor sugere, nunca lanca.

use crate::molde::Decimal;
use crate::texto::descricao;
use crate::valor::de_planilha;
use fin_tipos::Dinheiro;
use std::fmt;

/// O maior texto de aviso lido (titulo + texto); acima disso o resto e' ignorado.
pub const AVISO_MAXIMO: usize = 2000;

/// A descricao achada na frase passa disso? Entao nao e' o nome da loja: fica o titulo do aviso.
const DESCRICAO_DA_FRASE: usize = 60;

/// O que o aviso diz.
#[derive(Clone, PartialEq, Eq)]
pub struct Captura {
    /// O valor: negativo e' saida, positivo e' entrada; nunca zero.
    pub valor: Dinheiro,
    /// A loja ou a pessoa, como o aviso escreveu; sem ela, o titulo do aviso.
    pub descricao: String,
    /// Os 4 ultimos digitos do cartao, quando o aviso diz.
    pub cartao_final: Option<String>,
}

/// A descricao pode ser o nome de uma pessoa: o `Debug` nao mostra.
impl fmt::Debug for Captura {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Captura")
            .field("valor", &self.valor)
            .field("cartao_final", &self.cartao_final.is_some())
            .finish_non_exhaustive()
    }
}

/// A situacao diz que o dinheiro nao entrou nem saiu (ainda): o aviso nao vira sugestao. Fora do nome da loja.
const SITUACAO: &[&str] = &[
    "recusad",
    "negad",
    "nao aprovad",
    "nao autorizad",
    "nao realizad",
    "nao concluid",
    "nao foi",
    "bloquead",
    "agendad",
    "cancelad",
    "fatura fech",
    "fatura disponivel",
    "fatura atual",
    "vence ",
    "lembrete",
    "pendente",
    "aguardando",
];

/// Propaganda: so' tira o aviso quando nada nele diz que o dinheiro entrou ou saiu ("Veja as ofertas" no rodape de
/// uma compra nao apaga a compra).
const PROPAGANDA: &[&str] = &[
    "simul",
    "oferta",
    "promoc",
    "emprestimo",
    "limite aumentou",
    "novo limite",
];

/// O rotulo logo antes do `R$` diz que o valor nao e' o da operacao.
const ROTULO_DE_SALDO: &[&str] = &["saldo", "limite", "disponivel"];

/// Palavras que podem ficar entre o rotulo e o `R$` ("Limite disponivel: R$", "Seu saldo e' R$").
const LIGA_ROTULO: &[&str] = &[
    "disponivel",
    "atual",
    "total",
    "de",
    "e",
    "em",
    "conta",
    "-",
];

/// Entrada que vence qualquer palavra de saida quando vem ate' o valor ("Compra estornada: R$ 10"); depois do valor
/// so' conta se nada disser saida ("Ganhe cashback" no rodape de uma compra nao a vira em entrada).
const ENTRADA_FORTE: &[&str] = &["estorn", "reembols", "devolvid", "devolucao", "cashback"];

const ENTRADA: &[&str] = &[
    "recebeu",
    "recebid",
    "deposit",
    "creditad",
    "credito em conta",
    "caiu na",
    "rendimento",
];

/// Saida pelo verbo: contra um verbo de entrada, ganha o que aparece primeiro ("Pix enviado! Fulano recebeu").
const SAIDA_VERBO: &[&str] = &[
    "enviad",
    "enviou",
    "transferiu",
    "pagou",
    "sacou",
    "debitad",
];

/// Saida pelo nome da operacao: perde para qualquer palavra de entrada ("Pagamento recebido").
const SAIDA_NOME: &[&str] = &[
    "compra",
    "pagamento",
    "pago ",
    "paga ",
    "transferencia",
    "debito",
    "saque",
    "tarifa",
];

/// Onde a descricao comeca.
const ANTES_DA_DESCRICAO: &[&str] = &[
    " em ",
    " para ",
    " de ",
    " no estabelecimento ",
    " na loja ",
];

/// Onde a descricao acaba.
const DEPOIS_DA_DESCRICAO: &[&str] = &[
    " aprovad",
    " realizad",
    " efetuad",
    " concluid",
    " foi ",
    " no cartao",
    " com o cartao",
    " com cartao",
    " cartao",
    " final ",
    " as ",
    " hoje",
    " no dia",
    " via ",
    " pelo ",
    " pela ",
    " na sua conta",
    " para sua conta",
    " na conta",
    " para o ",
    " no valor",
    " valor",
    " r$",
    " de r$",
];

/// O texto dobrado (minusculo, sem acento, espaco no lugar de qualquer branco) com, para cada caractere dobrado,
/// onde ele comeca no texto original.
struct Dobrado {
    texto: String,
    origem: Vec<usize>,
}

impl Dobrado {
    fn novo(original: &str) -> Self {
        let mut texto = String::with_capacity(original.len());
        let mut origem = Vec::with_capacity(original.len());
        for (i, letra) in original.char_indices() {
            if matches!(letra, '\u{300}'..='\u{36F}') {
                continue;
            }
            for minuscula in letra.to_lowercase() {
                let d = if minuscula.is_whitespace() {
                    ' '
                } else {
                    fin_tipos::texto::dobrar(&minuscula.to_string())
                        .chars()
                        .next()
                        .unwrap_or(minuscula)
                };
                // `origem` e' por byte do texto dobrado: cada byte aponta o caractere original.
                for _ in 0..d.len_utf8() {
                    origem.push(i);
                }
                texto.push(d);
            }
        }
        origem.push(original.len());
        Self { texto, origem }
    }
}

/// Onde a palavra aparece primeiro comecando palavra (antes dela, nada ou algo que nao e' letra nem digito).
fn primeira(texto: &str, palavra: &str) -> Option<usize> {
    texto.match_indices(palavra).map(|(i, _)| i).find(|&i| {
        i == 0
            || palavra.starts_with(' ')
            || !texto[..i]
                .chars()
                .next_back()
                .is_some_and(char::is_alphanumeric)
    })
}

fn primeira_de(texto: &str, palavras: &[&str]) -> Option<usize> {
    palavras.iter().filter_map(|p| primeira(texto, p)).min()
}

/// Le um aviso do banco.
#[must_use]
pub fn ler_notificacao(titulo: &str, texto: &str) -> Option<Captura> {
    let mut junto = format!("{} {}", titulo.trim(), texto.trim());
    if junto.len() > AVISO_MAXIMO {
        let mut corte = AVISO_MAXIMO;
        while !junto.is_char_boundary(corte) {
            corte -= 1;
        }
        junto.truncate(corte);
    }
    let d = Dobrado::novo(&junto);
    let (absoluto, negativo, fim_do_valor) = primeiro_valor(&d.texto)?;
    let achada =
        descricao_da_frase(&d, &junto, fim_do_valor).or_else(|| descricao_da_frase(&d, &junto, 0));
    // A situacao e a propaganda se procuram fora do nome da loja ("OFERTAS LTDA", "PENDENTE BAR").
    let mut fora_da_loja = d.texto.clone();
    if let Some((_, a, b)) = &achada {
        fora_da_loja.replace_range(*a..*b, &" ".repeat(b - a));
    }
    if primeira_de(&fora_da_loja, SITUACAO).is_some() {
        return None;
    }
    let entrada = primeira_de(&d.texto, ENTRADA);
    let verbo = primeira_de(&d.texto, SAIDA_VERBO);
    let nome = primeira_de(&d.texto, SAIDA_NOME);
    let forte = primeira_de(&d.texto, ENTRADA_FORTE);
    if entrada.is_none()
        && verbo.is_none()
        && nome.is_none()
        && primeira_de(&fora_da_loja, PROPAGANDA).is_some()
    {
        return None;
    }
    let e_saida = if forte.is_some_and(|f| f < fim_do_valor) {
        false
    } else {
        match (verbo, entrada) {
            (Some(s), Some(e)) => s < e,
            (Some(_), None) => true,
            (None, Some(_)) => false,
            (None, None) if nome.is_some() || negativo => true,
            (None, None) if forte.is_some() => false,
            (None, None) => return None,
        }
    };
    let valor = if e_saida {
        Dinheiro::de_centavos(-absoluto.centavos())
    } else {
        absoluto
    };
    let descricao = achada.map_or_else(
        || {
            let (t, _) = descricao(titulo);
            if t.is_empty() {
                "Aviso do banco".to_string()
            } else {
                t
            }
        },
        |(texto, _, _)| texto,
    );
    Some(Captura {
        valor,
        descricao,
        cartao_final: cartao_final(&d.texto),
    })
}

/// O primeiro `R$` com numero: (valor sem sinal, tinha `-`, onde acaba no texto dobrado).
fn primeiro_valor(dobrado: &str) -> Option<(Dinheiro, bool, usize)> {
    for (i, _) in dobrado.match_indices("r$") {
        let antes = dobrado[..i].trim_end();
        if rotulo_de_saldo(antes) {
            continue;
        }
        let mut negativo = antes.ends_with('-');
        let mut resto = &dobrado[i + 2..];
        resto = resto.trim_start_matches([' ', '\u{a0}']);
        if let Some(r) = resto.strip_prefix('-') {
            negativo = true;
            resto = r;
        }
        let tamanho = resto
            .find(|c: char| !(c.is_ascii_digit() || c == '.' || c == ','))
            .unwrap_or(resto.len());
        let numero = resto[..tamanho].trim_end_matches(['.', ',']);
        if numero.is_empty() {
            continue;
        }
        let Some(valor) = de_planilha(numero, Decimal::Virgula)
            .or_else(|| de_planilha(numero, Decimal::Ponto))
            .filter(|v| v.centavos() > 0)
        else {
            continue;
        };
        let fim = dobrado.len() - resto.len() + numero.len();
        return Some((valor, negativo, fim));
    }
    None
}

/// O que vem logo antes do `R$` e' um rotulo de saldo ou limite: voltando palavra a palavra, pulando as de
/// ligacao, a primeira outra palavra e' o rotulo ("Limite disponivel R$" sim; "SALDO MODAS R$", "limite do
/// cartao R$" nao).
fn rotulo_de_saldo(antes: &str) -> bool {
    for palavra in antes.split_whitespace().rev() {
        let palavra = palavra.trim_matches(|c: char| matches!(c, ':' | ',' | '.'));
        if ROTULO_DE_SALDO.contains(&palavra) {
            return true;
        }
        if palavra.is_empty() || LIGA_ROTULO.contains(&palavra) {
            continue;
        }
        return false;
    }
    false
}

/// A descricao depois de "em", "para", "de" (a partir de `desde` no texto dobrado), cortada onde a frase segue,
/// com onde ela esta' no texto dobrado.
fn descricao_da_frase(d: &Dobrado, original: &str, desde: usize) -> Option<(String, usize, usize)> {
    let trecho = &d.texto[desde..];
    let (pos, marca) = ANTES_DA_DESCRICAO
        .iter()
        .filter_map(|m| trecho.find(m).map(|p| (p, *m)))
        .filter(|(p, m)| !trecho[p + m.len()..].trim_start().starts_with("r$"))
        .min_by_key(|(p, _)| *p)?;
    let inicio = desde + pos + marca.len() - 1;
    let depois = &d.texto[inicio..];
    let mut fim = depois.len();
    for parada in DEPOIS_DA_DESCRICAO {
        if let Some(p) = depois.find(parada).filter(|&p| p > 0) {
            fim = fim.min(p);
        }
    }
    // A situacao depois da loja ("em PADARIA recusada") nao e' parte do nome.
    for palavra in SITUACAO {
        if let Some(p) = depois.find(&format!(" {palavra}")).filter(|&p| p > 0) {
            fim = fim.min(p);
        }
    }
    for (p, c) in depois.char_indices() {
        let pontuacao = matches!(c, ';' | '!' | '?' | '(' | ',' | '\n' | ':')
            || (c == '.' && depois[p + 1..].starts_with([' ', '\n']))
            || (c == '.' && p + 1 == depois.len());
        if p > 0 && pontuacao {
            fim = fim.min(p);
            break;
        }
    }
    // " em 12/03": a data, nao a loja.
    if depois
        .trim_start()
        .starts_with(|c: char| c.is_ascii_digit())
    {
        return None;
    }
    let (a, b) = (d.origem[inicio], d.origem[inicio + fim]);
    let (limpa, _) = descricao(&original[a..b]);
    let limpa = limpa
        .trim_matches(|c: char| c == '.' || c == '-' || c.is_whitespace())
        .to_string();
    (!limpa.is_empty() && limpa.chars().count() <= DESCRICAO_DA_FRASE).then_some((
        limpa,
        inicio,
        inicio + fim,
    ))
}

/// "final 1234", "**** 1234", "*1234".
fn cartao_final(dobrado: &str) -> Option<String> {
    // Exatamente 4 digitos, e o numero acaba ali ("final 1500,00" e' valor, nao cartao).
    let quatro = |t: &str| {
        let t = t.trim_start_matches([' ', '*', '.', '-']);
        let n: String = t.chars().take_while(char::is_ascii_digit).collect();
        let depois = &t[n.len()..];
        let continua =
            depois.starts_with(['.', ',']) && depois[1..].starts_with(|c: char| c.is_ascii_digit());
        (n.len() == 4 && !continua).then_some(n)
    };
    if let Some(n) = dobrado
        .match_indices("final")
        .find_map(|(i, _)| quatro(&dobrado[i + 5..]))
    {
        return Some(n);
    }
    dobrado
        .match_indices('*')
        .find_map(|(i, _)| quatro(&dobrado[i..]))
}
