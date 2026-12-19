// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A importacao de extrato: as linhas lidas pelo leitor viram itens da caixa "A confirmar", e cada item vira
//! lancamento (confirmar), passa a ser um lancamento ja' digitado (casar) ou sai (descartar).
//!
//! Nada e' lancado sozinho, e nada some calado: a linha que a conta ja' viu so' conta no resumo, e a que o leitor
//! nao leu fica no resumo com o texto cru. A conta de cada linha e' a de [`fin_tipos::importar::planejar`],
//! conferida pelos vetores.

use crate::banco::{novo_id, Banco};
use crate::registros::mudar_na;
use crate::tabelas::{ler, listar, vivo_no_espaco};
use crate::Erro;
use blake2::{Blake2b256, Digest};
use fin_importa::{Linha, Molde, NaoLida};
use fin_tipos::importar::{
    categoria_sugerida, planejar, Destino, JaVista, LinhaDoExtrato, Manual, JANELA_DO_JA_LANCADO,
};
use fin_tipos::{
    Campos, CamposConta, CamposLancamento, CamposMoldePlanilha, Conta, Data, Dinheiro, Id,
    Instante, Lancamento, MoldePlanilha, RegraDeCategoria, Relogio,
};
use rusqlite::{Connection, OptionalExtension, Row, TransactionBehavior};
use serde::{Deserialize, Serialize};

/// De que leitor vieram as linhas.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Formato {
    /// Extrato OFX.
    Ofx,
    /// Planilha (CSV), pelo molde.
    Planilha,
}

impl Formato {
    const fn texto(self) -> &'static str {
        match self {
            Self::Ofx => "ofx",
            Self::Planilha => "planilha",
        }
    }

    fn de_texto(texto: &str) -> Option<Self> {
        match texto {
            "ofx" => Some(Self::Ofx),
            "planilha" => Some(Self::Planilha),
            _ => None,
        }
    }
}

/// O resumo de um arquivo importado numa conta.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Importacao {
    /// O identificador.
    pub id: Id,
    /// O espaco.
    pub espaco: Id,
    /// A conta em que as linhas entraram.
    pub conta: Id,
    /// A identidade do arquivo (BLAKE2b-256 dos bytes, em hexadecimal): o mesmo arquivo de novo e' reconhecido.
    pub arquivo: String,
    /// O leitor.
    pub formato: Formato,
    /// Quando foi importado.
    pub quando: Instante,
    /// Quantas linhas o leitor entregou.
    pub lidas: u32,
    /// Quantas foram para a caixa.
    pub novas: u32,
    /// Quantas a conta ja' tinha visto.
    pub repetidas: u32,
    /// Quantas a conta ja' tinha visto com outra identidade do banco (o banco troca a identidade a cada arquivo).
    pub instaveis: u32,
    /// O que o leitor nao leu, com o texto cru.
    pub nao_lidas: Vec<NaoLida>,
}

/// Um item da caixa "A confirmar".
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ItemDaCaixa {
    /// O identificador.
    pub id: Id,
    /// O espaco.
    pub espaco: Id,
    /// A conta.
    pub conta: Id,
    /// A importacao de onde veio.
    pub importacao: Id,
    /// O dia da linha.
    pub data: Data,
    /// O valor: negativo e' saida.
    pub valor: Dinheiro,
    /// O texto do banco.
    pub descricao: String,
    /// A categoria que as regras sugerem agora (a regra aprendida depois da importacao ja' vale).
    pub categoria: Option<Id>,
    /// Os lancamentos digitados que podem ser esta linha ("ja' lancado?"), o oferecido primeiro. So' os que
    /// ainda servem: vivos, sem identidade de extrato, na mesma conta e com o mesmo valor.
    pub candidatos: Vec<Id>,
    /// Quando entrou na caixa.
    pub criado_em: Instante,
}

/// A identidade de um arquivo: BLAKE2b-256 dos bytes, em hexadecimal minusculo.
#[must_use]
pub fn identidade_do_arquivo(bytes: &[u8]) -> String {
    Blake2b256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

fn contagem(n: usize) -> u32 {
    u32::try_from(n).unwrap_or(u32::MAX)
}

/// As identidades que a conta ja' viu: de lancamento (vivo ou excluido) e de item da caixa (de qualquer situacao).
fn vistas(con: &Connection, conta: Id) -> Result<Vec<JaVista>, Erro> {
    let mut consulta = con.prepare(
        "SELECT fitid, chave FROM lancamento WHERE conta_id = ?1 AND chave IS NOT NULL
         UNION ALL
         SELECT fitid, chave FROM caixa WHERE conta_id = ?1",
    )?;
    let linhas = consulta.query_map([conta.to_string()], |l| {
        Ok(JaVista {
            fitid: l.get(0)?,
            chave: l.get(1)?,
        })
    })?;
    Ok(linhas.collect::<rusqlite::Result<Vec<_>>>()?)
}

/// Os lancamentos vivos da conta digitados (sem identidade de extrato) entre os dois dias.
fn manuais(con: &Connection, conta: Id, de: Data, ate: Data) -> Result<Vec<Manual>, Erro> {
    let lancamentos: Vec<Lancamento> = listar(
        con,
        "conta_id = ?1 AND fitid IS NULL AND chave IS NULL AND data BETWEEN ?2 AND ?3
         ORDER BY data, id",
        (conta.to_string(), de.to_string(), ate.to_string()),
    )?;
    Ok(lancamentos
        .into_iter()
        .map(|l| Manual {
            id: l.id,
            data: l.data,
            valor: l.valor,
        })
        .collect())
}

/// As regras vivas do espaco cuja categoria ainda esta' viva.
fn regras_vivas(con: &Connection, espaco: Id) -> Result<Vec<RegraDeCategoria>, Erro> {
    listar(
        con,
        "espaco_id = ?1
         AND categoria_id IN (SELECT id FROM categoria WHERE excluido = 0)
         ORDER BY contem, id",
        [espaco.to_string()],
    )
}

const SELECAO_DA_IMPORTACAO: &str = "SELECT id, espaco_id, conta_id, arquivo, formato, quando, \
     lidas, novas, repetidas, instaveis, nao_lidas FROM importacao";

fn ler_id(l: &Row<'_>, coluna: usize) -> rusqlite::Result<Id> {
    let texto: String = l.get(coluna)?;
    Id::de_texto(&texto).map_err(|e| {
        rusqlite::Error::FromSqlConversionFailure(coluna, rusqlite::types::Type::Text, Box::new(e))
    })
}

fn ilegivel(coluna: usize) -> rusqlite::Error {
    rusqlite::Error::FromSqlConversionFailure(
        coluna,
        rusqlite::types::Type::Text,
        Box::new(fin_tipos::Invalido::Texto),
    )
}

fn importacao_da_linha(l: &Row<'_>) -> rusqlite::Result<Importacao> {
    let formato: String = l.get(4)?;
    let nao_lidas: String = l.get(10)?;
    Ok(Importacao {
        id: ler_id(l, 0)?,
        espaco: ler_id(l, 1)?,
        conta: ler_id(l, 2)?,
        arquivo: l.get(3)?,
        formato: Formato::de_texto(&formato).ok_or_else(|| ilegivel(4))?,
        quando: Instante::de_ms(l.get(5)?),
        lidas: l.get(6)?,
        novas: l.get(7)?,
        repetidas: l.get(8)?,
        instaveis: l.get(9)?,
        nao_lidas: serde_json::from_str(&nao_lidas).map_err(|_| ilegivel(10))?,
    })
}

/// Um item pendente da caixa, cru (sem a categoria nem o filtro dos candidatos).
struct Pendente {
    id: Id,
    espaco: Id,
    conta: Id,
    importacao: Id,
    data: Data,
    valor: Dinheiro,
    descricao: String,
    fitid: Option<String>,
    chave: String,
    candidatos: Vec<Id>,
    criado_em: Instante,
}

const SELECAO_DA_CAIXA: &str = "SELECT id, espaco_id, conta_id, importacao_id, data, valor, \
     descricao, fitid, chave, candidatos, criado_em FROM caixa";

fn pendente_da_linha(l: &Row<'_>) -> rusqlite::Result<Pendente> {
    let data: String = l.get(4)?;
    let candidatos: String = l.get(9)?;
    let candidatos: Vec<String> = serde_json::from_str(&candidatos).map_err(|_| ilegivel(9))?;
    Ok(Pendente {
        id: ler_id(l, 0)?,
        espaco: ler_id(l, 1)?,
        conta: ler_id(l, 2)?,
        importacao: ler_id(l, 3)?,
        data: Data::de_iso(&data).map_err(|_| ilegivel(4))?,
        valor: Dinheiro::de_centavos(l.get(5)?),
        descricao: l.get(6)?,
        fitid: l.get(7)?,
        chave: l.get(8)?,
        candidatos: candidatos
            .iter()
            .map(|c| Id::de_texto(c))
            .collect::<Result<_, _>>()
            .map_err(|_| ilegivel(9))?,
        criado_em: Instante::de_ms(l.get(10)?),
    })
}

/// O item pendente; [`Erro::NaoEncontrado`] se nao existir ou ja' tiver sido resolvido.
fn pendente(con: &Connection, item: Id) -> Result<Pendente, Erro> {
    con.query_row(
        &format!("{SELECAO_DA_CAIXA} WHERE id = ?1 AND situacao = 'pendente'"),
        [item.to_string()],
        pendente_da_linha,
    )
    .optional()?
    .ok_or(Erro::NaoEncontrado)
}

/// O digitado ainda serve para a linha: vivo, na mesma conta, com o mesmo valor e sem identidade de extrato.
fn serve(lancamento: &Lancamento, conta: Id, valor: Dinheiro) -> bool {
    !lancamento.excluido
        && lancamento.conta == conta
        && lancamento.valor == valor
        && lancamento.fitid.is_none()
        && lancamento.chave.is_none()
}

/// Marca o item como resolvido.
fn resolver(
    con: &Connection,
    item: Id,
    situacao: &str,
    lancamento: Option<Id>,
    agora: i64,
) -> Result<(), Erro> {
    let mudou = con.execute(
        "UPDATE caixa SET situacao = ?2, lancamento_id = ?3, resolvido_em = ?4
         WHERE id = ?1 AND situacao = 'pendente'",
        (
            item.to_string(),
            situacao,
            lancamento.map(|l| l.to_string()),
            agora,
        ),
    )?;
    if mudou == 1 {
        Ok(())
    } else {
        Err(Erro::NaoEncontrado)
    }
}

/// Cria o lancamento do item, com a categoria pedida ou a sugerida, dentro da transacao aberta.
fn confirmar_na(
    con: &Connection,
    agora: i64,
    item: &Pendente,
    ajuste: CamposLancamento,
) -> Result<Lancamento, Erro> {
    let categoria = match ajuste.categoria {
        Some(escolhida) => escolhida,
        None => categoria_sugerida(&item.descricao, &regras_vivas(con, item.espaco)?),
    };
    let campos = CamposLancamento {
        conta: Some(item.conta),
        categoria: Some(categoria),
        valor: Some(ajuste.valor.unwrap_or(item.valor)),
        data: Some(ajuste.data.unwrap_or(item.data)),
        descricao: Some(ajuste.descricao.unwrap_or_else(|| item.descricao.clone())),
        fatura: ajuste.fatura,
        fitid: item.fitid.clone(),
        chave: Some(item.chave.clone()),
        ..CamposLancamento::default()
    };
    let lancamento: Lancamento = mudar_na(con, agora, None, Some(item.espaco), campos)?;
    resolver(con, item.id, "confirmada", Some(lancamento.id), agora)?;
    Ok(lancamento)
}

impl Banco {
    /// As importacoes deste arquivo no espaco, da mais nova para a mais antiga: o aplicativo avisa que o arquivo
    /// ja' entrou e mostra o resumo antigo (importar de novo pode: o que ja' entrou so' conta como repetido).
    ///
    /// # Errors
    /// [`Erro::Banco`] se a leitura falhar.
    pub fn importacoes_do_arquivo(
        &self,
        espaco: Id,
        arquivo: &[u8],
    ) -> Result<Vec<Importacao>, Erro> {
        let mut consulta = self.con.prepare(&format!(
            "{SELECAO_DA_IMPORTACAO} WHERE espaco_id = ?1 AND arquivo = ?2 ORDER BY quando DESC, id DESC"
        ))?;
        let linhas = consulta.query_map(
            (espaco.to_string(), identidade_do_arquivo(arquivo)),
            importacao_da_linha,
        )?;
        Ok(linhas.collect::<rusqlite::Result<Vec<_>>>()?)
    }

    /// Importa as linhas de uma conta do arquivo na conta escolhida: as novas vao para a caixa, as ja' vistas so'
    /// contam no resumo. `arquivo` sao os bytes do arquivo inteiro (so' para reconhece-lo depois); `nao_lidas` e'
    /// o que o leitor nao leu (num OFX com varias contas, passe-as na importacao de uma delas so').
    ///
    /// Tudo numa transacao: a conferencia do que a conta ja' viu e a gravacao dos itens nao se separam.
    ///
    /// # Errors
    /// [`Erro::Referencia`] se a conta nao estiver viva no espaco; [`Erro::Invalido`] se uma linha trouxer valor
    /// zero ou texto que nao pode ser gravado; [`Erro::Banco`] se a gravacao falhar.
    pub fn importar(
        &mut self,
        espaco: Id,
        conta: Id,
        formato: Formato,
        arquivo: &[u8],
        linhas: &[Linha],
        nao_lidas: &[NaoLida],
    ) -> Result<Importacao, Erro> {
        let agora = (self.relogio)();
        let tx = self
            .con
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let conta: Conta = vivo_no_espaco(&tx, conta, espaco)?;
        let do_extrato: Vec<LinhaDoExtrato> = linhas
            .iter()
            .map(|l| LinhaDoExtrato {
                data: l.data,
                valor: l.valor,
                descricao: l.descricao.clone(),
                fitid: l.fitid.clone(),
            })
            .collect();
        let manuais = match (
            linhas.iter().map(|l| l.data).min(),
            linhas.iter().map(|l| l.data).max(),
        ) {
            (Some(primeira), Some(ultima)) => manuais(
                &tx,
                conta.id,
                primeira.somar_dias(-JANELA_DO_JA_LANCADO)?,
                ultima.somar_dias(JANELA_DO_JA_LANCADO)?,
            )?,
            _ => Vec::new(),
        };
        let plano = planejar(&do_extrato, &vistas(&tx, conta.id)?, &manuais);
        let conte = |d: Destino| contagem(plano.iter().filter(|p| p.destino == d).count());
        let importacao = Importacao {
            id: novo_id(Relogio::novo(agora, 0))?,
            espaco,
            conta: conta.id,
            arquivo: identidade_do_arquivo(arquivo),
            formato,
            quando: Instante::de_ms(agora),
            lidas: contagem(linhas.len()),
            novas: conte(Destino::Nova),
            repetidas: conte(Destino::Repetida),
            instaveis: conte(Destino::Instavel),
            nao_lidas: nao_lidas.to_vec(),
        };
        tx.execute(
            "INSERT INTO importacao (id, espaco_id, conta_id, arquivo, formato, quando, lidas, novas,
                                     repetidas, instaveis, nao_lidas)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
            (
                importacao.id.to_string(),
                espaco.to_string(),
                conta.id.to_string(),
                &importacao.arquivo,
                formato.texto(),
                agora,
                importacao.lidas,
                importacao.novas,
                importacao.repetidas,
                importacao.instaveis,
                serde_json::to_string(&importacao.nao_lidas).map_err(|_| Erro::OperacaoIlegivel)?,
            ),
        )?;
        for (linha, planejada) in do_extrato.iter().zip(&plano) {
            if planejada.destino != Destino::Nova {
                continue;
            }
            let descricao = fin_tipos::texto::descricao(&linha.descricao)?;
            if linha.valor == Dinheiro::ZERO {
                return Err(fin_tipos::Invalido::ValorZero.into());
            }
            let candidatos: Vec<String> = planejada
                .candidatos
                .iter()
                .map(ToString::to_string)
                .collect();
            tx.execute(
                "INSERT INTO caixa (id, espaco_id, conta_id, importacao_id, valor, data, descricao, fitid,
                                    chave, candidatos, situacao, criado_em)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, 'pendente', ?11)",
                (
                    novo_id(Relogio::novo(agora, 0))?.to_string(),
                    espaco.to_string(),
                    conta.id.to_string(),
                    importacao.id.to_string(),
                    linha.valor.centavos(),
                    linha.data.to_string(),
                    descricao,
                    &planejada.fitid,
                    &planejada.chave,
                    serde_json::to_string(&candidatos).map_err(|_| Erro::OperacaoIlegivel)?,
                    agora,
                ),
            )?;
        }
        tx.commit()?;
        Ok(importacao)
    }

    /// Os itens pendentes da caixa do espaco, do dia mais novo para o mais antigo.
    ///
    /// # Errors
    /// [`Erro::Banco`] se a leitura falhar.
    pub fn caixa(&self, espaco: Id) -> Result<Vec<ItemDaCaixa>, Erro> {
        let mut consulta = self.con.prepare(&format!(
            "{SELECAO_DA_CAIXA} WHERE espaco_id = ?1 AND situacao = 'pendente'
             ORDER BY data DESC, criado_em, id"
        ))?;
        let pendentes = consulta
            .query_map([espaco.to_string()], pendente_da_linha)?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        let regras = regras_vivas(&self.con, espaco)?;
        pendentes
            .into_iter()
            .map(|p| {
                let mut candidatos = Vec::new();
                for id in &p.candidatos {
                    if ler::<Lancamento>(&self.con, *id)?
                        .is_some_and(|l| serve(&l, p.conta, p.valor))
                    {
                        candidatos.push(*id);
                    }
                }
                Ok(ItemDaCaixa {
                    categoria: categoria_sugerida(&p.descricao, &regras),
                    id: p.id,
                    espaco: p.espaco,
                    conta: p.conta,
                    importacao: p.importacao,
                    data: p.data,
                    valor: p.valor,
                    descricao: p.descricao,
                    candidatos,
                    criado_em: p.criado_em,
                })
            })
            .collect()
    }

    /// Quantos itens pendentes a caixa do espaco tem.
    ///
    /// # Errors
    /// [`Erro::Banco`] se a leitura falhar.
    pub fn itens_na_caixa(&self, espaco: Id) -> Result<u32, Erro> {
        Ok(self.con.query_row(
            "SELECT count(*) FROM caixa WHERE espaco_id = ?1 AND situacao = 'pendente'",
            [espaco.to_string()],
            |l| l.get(0),
        )?)
    }

    /// Confirma o item: vira lancamento na conta dele, com a identidade da linha, a categoria sugerida (ou a de
    /// `ajuste`) e o valor, o dia e a descricao da linha trocados pelo que vier em `ajuste`. A conta e' sempre a
    /// do item.
    ///
    /// # Errors
    /// [`Erro::NaoEncontrado`] se o item nao existir ou ja' tiver sido resolvido; [`Erro::JaImportada`] se outro
    /// lancamento vivo da conta ja' tiver a identidade da linha; os mesmos erros de [`Banco::criar`].
    pub fn confirmar_item(
        &mut self,
        item: Id,
        ajuste: CamposLancamento,
    ) -> Result<Lancamento, Erro> {
        let agora = (self.relogio)();
        let tx = self
            .con
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let item = pendente(&tx, item)?;
        let lancamento = confirmar_na(&tx, agora, &item, ajuste)?;
        tx.commit()?;
        Ok(lancamento)
    }

    /// Confirma os itens de uma vez, cada um com a categoria sugerida: todos entram, ou nenhum.
    ///
    /// # Errors
    /// Os de [`Banco::confirmar_item`], do primeiro item que falhar.
    pub fn confirmar_itens(&mut self, itens: &[Id]) -> Result<Vec<Lancamento>, Erro> {
        let agora = (self.relogio)();
        let tx = self
            .con
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let mut lancamentos = Vec::with_capacity(itens.len());
        for item in itens {
            let item = pendente(&tx, *item)?;
            lancamentos.push(confirmar_na(
                &tx,
                agora,
                &item,
                CamposLancamento::default(),
            )?);
        }
        tx.commit()?;
        Ok(lancamentos)
    }

    /// Descarta o item: ele sai da caixa e a mesma linha nao volta no proximo arquivo.
    ///
    /// # Errors
    /// [`Erro::NaoEncontrado`] se o item nao existir ou ja' tiver sido resolvido.
    pub fn descartar_item(&mut self, item: Id) -> Result<(), Erro> {
        let agora = (self.relogio)();
        resolver(&self.con, item, "descartada", None, agora)
    }

    /// Casa o item com um lancamento ja' digitado: o lancamento fica como esta' e ganha a identidade da linha.
    ///
    /// # Errors
    /// [`Erro::NaoEncontrado`] se o item nao existir ou ja' tiver sido resolvido, ou se o lancamento nao existir;
    /// [`Erro::NaoCasa`] se o lancamento estiver excluido, for de outra conta, tiver outro valor ou ja' tiver vindo
    /// de extrato.
    pub fn casar_item(&mut self, item: Id, lancamento: Id) -> Result<Lancamento, Erro> {
        let agora = (self.relogio)();
        let tx = self
            .con
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let item = pendente(&tx, item)?;
        let digitado = ler::<Lancamento>(&tx, lancamento)?.ok_or(Erro::NaoEncontrado)?;
        if !serve(&digitado, item.conta, item.valor) {
            return Err(Erro::NaoCasa);
        }
        let campos = CamposLancamento {
            fitid: item.fitid.clone(),
            chave: Some(item.chave.clone()),
            ..CamposLancamento::default()
        };
        let casado: Lancamento = mudar_na(&tx, agora, Some(digitado.id), None, campos)?;
        resolver(&tx, item.id, "casada", Some(casado.id), agora)?;
        tx.commit()?;
        Ok(casado)
    }

    /// As regras de categoria vivas do espaco, pelo texto.
    ///
    /// # Errors
    /// [`Erro::Banco`] se a leitura falhar.
    pub fn regras(&self, espaco: Id) -> Result<Vec<RegraDeCategoria>, Erro> {
        listar(
            &self.con,
            "espaco_id = ?1 ORDER BY contem, id",
            [espaco.to_string()],
        )
    }

    /// A categoria que as regras do espaco sugerem para a descricao (so' regra e categoria vivas).
    ///
    /// # Errors
    /// [`Erro::Banco`] se a leitura falhar.
    pub fn categoria_sugerida(&self, espaco: Id, descricao: &str) -> Result<Option<Id>, Erro> {
        Ok(categoria_sugerida(
            descricao,
            &regras_vivas(&self.con, espaco)?,
        ))
    }

    /// O molde guardado para a planilha com esta assinatura de cabecalho ([`fin_importa::assinatura`]). Se dois
    /// aparelhos guardaram moldes para o mesmo cabecalho antes de sincronizar, vale o alterado por ultimo.
    ///
    /// # Errors
    /// [`Erro::Banco`] se a leitura falhar; [`Erro::MoldeInvalido`] se o molde guardado nao puder ser lido.
    pub fn molde_da_planilha(&self, espaco: Id, assinatura: &str) -> Result<Option<Molde>, Erro> {
        let guardado: Option<MoldePlanilha> = listar(
            &self.con,
            "espaco_id = ?1 AND assinatura = ?2 ORDER BY alterado_em DESC, id DESC",
            (espaco.to_string(), assinatura),
        )?
        .into_iter()
        .next();
        guardado
            .map(|g| serde_json::from_str(&g.molde).map_err(|_| Erro::MoldeInvalido))
            .transpose()
    }

    /// Guarda o molde da planilha pela assinatura do cabecalho: cria, ou troca o que ja' havia para ela (o
    /// alterado por ultimo, se houver mais de um).
    ///
    /// # Errors
    /// [`Erro::Invalido`] se a assinatura estiver vazia ou o texto for longo demais; [`Erro::Referencia`] se o
    /// espaco nao estiver vivo; [`Erro::Banco`] se a gravacao falhar.
    pub fn guardar_molde(
        &mut self,
        espaco: Id,
        assinatura: &str,
        molde: &Molde,
    ) -> Result<MoldePlanilha, Erro> {
        let agora = (self.relogio)();
        let tx = self
            .con
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let mut vivos: Vec<MoldePlanilha> = listar(
            &tx,
            "espaco_id = ?1 AND assinatura = ?2 ORDER BY alterado_em DESC, id DESC",
            (espaco.to_string(), assinatura),
        )?;
        // dois aparelhos que guardaram o mesmo cabecalho antes de sincronizar: fica o mais novo, os outros saem
        let ja = (!vivos.is_empty()).then(|| vivos.remove(0));
        for velho in vivos {
            mudar_na::<MoldePlanilha>(
                &tx,
                agora,
                Some(velho.id),
                None,
                CamposMoldePlanilha::so_a_marca(true),
            )?;
        }
        let campos = CamposMoldePlanilha {
            assinatura: Some(assinatura.to_string()),
            molde: Some(serde_json::to_string(molde).map_err(|_| Erro::MoldeInvalido)?),
            excluido: None,
        };
        let guardado = match ja {
            Some(ja) => mudar_na(&tx, agora, Some(ja.id), None, campos)?,
            None => mudar_na(&tx, agora, None, Some(espaco), campos)?,
        };
        tx.commit()?;
        Ok(guardado)
    }

    /// A conta viva do espaco que lembra este numero de conta do banco.
    ///
    /// # Errors
    /// [`Erro::Banco`] se a leitura falhar.
    pub fn conta_do_banco(&self, espaco: Id, ref_banco: &str) -> Result<Option<Conta>, Erro> {
        Ok(listar(
            &self.con,
            "espaco_id = ?1 AND ref_banco = ?2 ORDER BY alterado_em DESC, id",
            (espaco.to_string(), ref_banco.trim()),
        )?
        .into_iter()
        .next())
    }

    /// A conta passa a lembrar o numero da conta no banco; outra conta do espaco que lembrava o mesmo numero o
    /// esquece (o proximo arquivo cai numa conta so').
    ///
    /// # Errors
    /// [`Erro::Invalido`] se o numero estiver vazio ou longo demais; os mesmos erros de [`Banco::alterar`].
    pub fn lembrar_conta(&mut self, conta: Id, ref_banco: &str) -> Result<Conta, Erro> {
        let agora = (self.relogio)();
        let tx = self
            .con
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let ref_banco = fin_tipos::texto::nome(ref_banco)?;
        let alvo: Conta = ler(&tx, conta)?
            .filter(|c: &Conta| !c.excluido)
            .ok_or(Erro::NaoEncontrado)?;
        let outras: Vec<Conta> = listar(
            &tx,
            "espaco_id = ?1 AND ref_banco = ?2 AND id <> ?3",
            (alvo.espaco.to_string(), &ref_banco, alvo.id.to_string()),
        )?;
        for outra in outras {
            mudar_na::<Conta>(
                &tx,
                agora,
                Some(outra.id),
                None,
                CamposConta {
                    ref_banco: Some(None),
                    ..CamposConta::default()
                },
            )?;
        }
        let lembrada = mudar_na(
            &tx,
            agora,
            Some(alvo.id),
            None,
            CamposConta {
                ref_banco: Some(Some(ref_banco)),
                ..CamposConta::default()
            },
        )?;
        tx.commit()?;
        Ok(lembrada)
    }
}
