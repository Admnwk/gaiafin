// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A linha do tempo: os lancamentos e as transferencias de um espaco numa lista so', do mais recente para o mais
//! antigo, com filtro e busca por texto.
//!
//! A busca compara o texto dobrado (sem maiuscula nem acento) com a descricao, com o nome da categoria (e o da
//! categoria de que ela e' parte) e com o nome da conta; com varias palavras, todas tem de aparecer. A lista e' lida em paginas: cada pagina comeca depois do
//! ultimo movimento da anterior.

use crate::banco::Banco;
use crate::tabelas::listar;
use crate::Erro;
use fin_tipos::texto::{para_busca, DESCRICAO_MAXIMA, NOME_MAXIMO};
use fin_tipos::{Data, Id, Lancamento, Transferencia};
use rusqlite::types::Value;

/// Quantos movimentos, no maximo, uma pagina traz.
pub const PAGINA_MAXIMA: u32 = 500;

/// Quantas letras a busca olha num movimento, no maximo: a descricao e os nomes da conta, da categoria e da mae dela.
const LETRAS_DE_UM_MOVIMENTO: usize = DESCRICAO_MAXIMA + 3 * NOME_MAXIMO;

/// Para que lado o dinheiro foi.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Sentido {
    /// Lancamento de valor positivo.
    Entrada,
    /// Lancamento de valor negativo.
    Saida,
    /// Transferencia entre contas.
    Transferencia,
}

/// O que a linha do tempo mostra. Campo vazio nao filtra.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Filtro {
    /// O primeiro dia (ele entra).
    pub de: Option<Data>,
    /// O ultimo dia (ele entra).
    pub ate: Option<Data>,
    /// So' o que passou por esta conta (numa transferencia, como origem ou como destino).
    pub conta: Option<Id>,
    /// So' os lancamentos desta categoria ou das filhas dela. Transferencia nao tem categoria e fica de fora.
    pub categoria: Option<Id>,
    /// So' um sentido.
    pub sentido: Option<Sentido>,
    /// O texto procurado na descricao, no nome da categoria (e no da categoria de que ela e' parte) e no nome da
    /// conta.
    pub texto: Option<String>,
    /// So' o que vem depois deste movimento na lista (a data e o identificador do ultimo da pagina anterior).
    pub depois_de: Option<(Data, Id)>,
    /// Quantos movimentos trazer; zero ou mais que [`PAGINA_MAXIMA`] traz [`PAGINA_MAXIMA`].
    pub limite: u32,
}

/// Um movimento da linha do tempo.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Movimento {
    /// Dinheiro que entrou numa conta ou saiu dela.
    Lancamento(Lancamento),
    /// Dinheiro que passou de uma conta para outra.
    Transferencia(Transferencia),
}

impl Movimento {
    /// O dia em que aconteceu.
    #[must_use]
    pub const fn data(&self) -> Data {
        match self {
            Self::Lancamento(l) => l.data,
            Self::Transferencia(t) => t.data,
        }
    }

    /// O identificador do lancamento ou da transferencia.
    #[must_use]
    pub const fn id(&self) -> Id {
        match self {
            Self::Lancamento(l) => l.id,
            Self::Transferencia(t) => t.id,
        }
    }
}

/// O trecho do `WHERE` e os parametros dele, montados lado a lado.
struct Consulta {
    sql: String,
    parametros: Vec<Value>,
}

impl Consulta {
    fn nova(espaco: Id) -> Self {
        Self {
            sql: String::from("espaco_id = ?1"),
            parametros: vec![Value::Text(espaco.to_string())],
        }
    }

    /// Acrescenta uma condicao; cada `?` dela vira o proximo parametro, com o mesmo valor.
    fn e(&mut self, condicao: &str, valor: String) {
        self.parametros.push(Value::Text(valor));
        let numero = format!("?{}", self.parametros.len());
        self.sql.push_str(" AND (");
        self.sql.push_str(&condicao.replace('?', &numero));
        self.sql.push(')');
    }

    fn periodo_e_pagina(&mut self, filtro: &Filtro) {
        if let Some(de) = filtro.de {
            self.e("data >= ?", de.to_string());
        }
        if let Some(ate) = filtro.ate {
            self.e("data <= ?", ate.to_string());
        }
        if let Some((data, id)) = filtro.depois_de {
            self.e("data <= ?", data.to_string());
            // no mesmo dia, so' os criados antes dele; os outros dias inteiros
            self.parametros.push(Value::Text(id.to_string()));
            let dia = self.parametros.len() - 1;
            let ultimo = self.parametros.len();
            self.sql
                .push_str(&format!(" AND (data < ?{dia} OR id < ?{ultimo})"));
        }
    }

    fn fechar(mut self, limite: u32) -> Self {
        self.parametros.push(Value::Integer(i64::from(limite)));
        self.sql.push_str(&format!(
            " ORDER BY data DESC, id DESC LIMIT ?{}",
            self.parametros.len()
        ));
        self
    }
}

/// As palavras que a busca tem de achar, dobradas, sem a repetida nem a que e' pedaco de outra (quem acha `mercado` acha
/// `mer`). Nada, se forem mais do que cabe num movimento: cada uma comeca numa letra diferente dele, e o texto colado
/// por engano nao acha nada.
fn palavras(texto: Option<&str>) -> Option<Vec<String>> {
    let dobrado = texto.map(para_busca).unwrap_or_default(); // CALADO-OK: busca sem texto nao filtra
    let mut todas: Vec<&str> = dobrado.split_whitespace().collect();
    todas.sort_by_key(|palavra| std::cmp::Reverse(palavra.len()));
    let mut ficam: Vec<String> = Vec::new();
    for palavra in todas {
        if ficam.iter().any(|maior| maior.contains(palavra)) {
            continue;
        }
        if ficam.len() == LETRAS_DE_UM_MOVIMENTO {
            return None;
        }
        ficam.push(palavra.to_string());
    }
    Some(ficam)
}

impl Banco {
    /// Os movimentos do espaco que passam no filtro, do dia mais recente para o mais antigo; no mesmo dia, do
    /// ultimo criado para o primeiro.
    ///
    /// # Errors
    /// [`Erro::Banco`] se a leitura falhar.
    pub fn movimentos(&self, espaco: Id, filtro: &Filtro) -> Result<Vec<Movimento>, Erro> {
        let limite = match filtro.limite {
            0 => PAGINA_MAXIMA,
            pedido => pedido.min(PAGINA_MAXIMA),
        };
        let Some(palavras) = palavras(filtro.texto.as_deref()) else {
            return Ok(Vec::new());
        };
        let mut movimentos: Vec<Movimento> = Vec::new();
        if filtro.sentido != Some(Sentido::Transferencia) {
            movimentos.extend(
                self.lancamentos_do_filtro(espaco, filtro, &palavras, limite)?
                    .into_iter()
                    .map(Movimento::Lancamento),
            );
        }
        if filtro.categoria.is_none()
            && matches!(filtro.sentido, None | Some(Sentido::Transferencia))
        {
            movimentos.extend(
                self.transferencias_do_filtro(espaco, filtro, &palavras, limite)?
                    .into_iter()
                    .map(Movimento::Transferencia),
            );
        }
        movimentos.sort_by_key(|m| std::cmp::Reverse((m.data(), m.id())));
        movimentos.truncate(limite as usize);
        Ok(movimentos)
    }

    fn lancamentos_do_filtro(
        &self,
        espaco: Id,
        filtro: &Filtro,
        palavras: &[String],
        limite: u32,
    ) -> Result<Vec<Lancamento>, Erro> {
        let mut consulta = Consulta::nova(espaco);
        consulta.periodo_e_pagina(filtro);
        if let Some(conta) = filtro.conta {
            consulta.e("conta_id = ?", conta.to_string());
        }
        if let Some(categoria) = filtro.categoria {
            consulta.e(
                "categoria_id = ? OR categoria_id IN
                    (SELECT id FROM categoria WHERE pai_id = ? AND excluido = 0)",
                categoria.to_string(),
            );
        }
        match filtro.sentido {
            Some(Sentido::Entrada) => consulta.sql.push_str(" AND valor > 0"),
            Some(Sentido::Saida) => consulta.sql.push_str(" AND valor < 0"),
            Some(Sentido::Transferencia) | None => {}
        }
        for palavra in palavras {
            consulta.e(
                "instr(busca, ?) > 0
                 OR EXISTS (SELECT 1 FROM categoria c
                            LEFT JOIN categoria m ON m.id = c.pai_id
                            WHERE c.id = lancamento.categoria_id
                              AND (instr(dobra(c.nome), ?) > 0 OR instr(dobra(m.nome), ?) > 0))
                 OR EXISTS (SELECT 1 FROM conta a
                            WHERE a.id = lancamento.conta_id AND instr(dobra(a.nome), ?) > 0)",
                palavra.clone(),
            );
        }
        let consulta = consulta.fechar(limite);
        listar(
            &self.con,
            &consulta.sql,
            rusqlite::params_from_iter(consulta.parametros),
        )
    }

    fn transferencias_do_filtro(
        &self,
        espaco: Id,
        filtro: &Filtro,
        palavras: &[String],
        limite: u32,
    ) -> Result<Vec<Transferencia>, Erro> {
        let mut consulta = Consulta::nova(espaco);
        consulta.periodo_e_pagina(filtro);
        if let Some(conta) = filtro.conta {
            consulta.e("origem_id = ? OR destino_id = ?", conta.to_string());
        }
        for palavra in palavras {
            consulta.e(
                "instr(dobra(descricao), ?) > 0
                 OR EXISTS (SELECT 1 FROM conta a
                            WHERE a.id IN (transferencia.origem_id, transferencia.destino_id)
                              AND instr(dobra(a.nome), ?) > 0)",
                palavra.clone(),
            );
        }
        let consulta = consulta.fechar(limite);
        listar(
            &self.con,
            &consulta.sql,
            rusqlite::params_from_iter(consulta.parametros),
        )
    }
}
