// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A importacao de extrato: as linhas lidas pelo leitor viram itens da caixa "A confirmar", e cada item vira
//! lancamento (confirmar), passa a ser um lancamento ja' digitado (casar) ou sai (descartar). A linha que e'
//! dinheiro indo de uma conta do espaco para outra (o pagamento da fatura) vira transferencia (transferir), passa
//! a ser o lado de uma transferencia ja' feita (casar com transferencia) ou se junta ao item do extrato da outra
//! conta numa transferencia so' (parear).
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
    categoria_sugerida, ja_lancados, mais_perto, mesma_base, planejar, Destino, JaVista,
    LinhaDoExtrato, Opcao, JANELA_DO_JA_LANCADO,
};
use fin_tipos::texto::dobrar;
use fin_tipos::{
    Campos, CamposConta, CamposLancamento, CamposMoldePlanilha, CamposTransferencia, Conta, Data,
    Dinheiro, Id, Instante, Lancamento, MoldePlanilha, RegraDeCategoria, Relogio, Transferencia,
};
use rusqlite::{Connection, OptionalExtension, Row, TransactionBehavior};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet};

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
    /// Quantos avisos do banco ainda pendentes as linhas novas substituiram (o mesmo gasto, agora pelo extrato).
    pub substituidas: u32,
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
    /// A importacao de onde veio, se veio do extrato.
    pub importacao: Option<Id>,
    /// O aviso do banco de onde veio, se veio de um (exatamente um dos dois existe).
    pub captura: Option<Id>,
    /// O dia da linha.
    pub data: Data,
    /// O valor: negativo e' saida.
    pub valor: Dinheiro,
    /// O texto do banco.
    pub descricao: String,
    /// A categoria que as regras sugerem agora (a regra aprendida depois da importacao ja' vale).
    pub categoria: Option<Id>,
    /// Os lancamentos que podem ser esta linha ("ja' lancado?"), o oferecido primeiro, conferidos agora (o que foi
    /// digitado depois de o extrato chegar tambem aparece). Para a linha do extrato, os vivos da conta sem identidade
    /// de extrato; para o aviso do banco, os vivos da conta que nenhum aviso do mesmo aplicativo ja' trouxe. Mesmo
    /// valor, a ate' [`JANELA_DO_JA_LANCADO`] dias; cada um e' oferecido a uma linha so'.
    pub candidatos: Vec<Id>,
    /// So' no aviso do banco: os itens pendentes do extrato da mesma conta que podem ser o mesmo gasto (o extrato
    /// chegou antes do aviso), o oferecido primeiro.
    pub no_extrato: Vec<Id>,
    /// O banco ja' mandou, com o mesmo numero, o que pode ser esta linha em outro dia ou com outro valor: o dia e o valor
    /// de antes.
    pub outro_valor: Option<(Data, Dinheiro)>,
    /// As transferencias que podem ser esta linha: vivas, com esta conta do lado certo (a origem numa saida, o
    /// destino numa entrada) e esse lado sem identidade de extrato, com o valor da linha (sem sinal) a ate'
    /// [`JANELA_DO_JA_LANCADO`] dias; da mais perto para a mais longe.
    pub transferencias: Vec<Id>,
    /// Os itens pendentes de OUTRA conta do espaco que podem ser o outro lado desta linha: valor oposto exato, a
    /// ate' [`JANELA_DO_JA_LANCADO`] dias; do mais perto para o mais longe.
    pub pares: Vec<Id>,
    /// Quando entrou na caixa.
    pub criado_em: Instante,
}

impl ItemDaCaixa {
    /// A linha pede decisao de quem usa: parece ja' lancada, parece transferencia ou o banco mudou o valor dela. Ela
    /// nao entra na confirmacao em lote.
    #[must_use]
    pub fn tem_duvida(&self) -> bool {
        !(self.candidatos.is_empty()
            && self.no_extrato.is_empty()
            && self.transferencias.is_empty()
            && self.pares.is_empty())
            || self.outro_valor.is_some()
    }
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

/// As identidades que a conta ja' viu: de lancamento e de lado de transferencia (vivos ou excluidos) e de item da
/// caixa (de qualquer situacao).
fn vistas(con: &Connection, conta: Id) -> Result<Vec<JaVista>, Erro> {
    let mut consulta = con.prepare(
        "SELECT fitid, chave FROM lancamento WHERE conta_id = ?1 AND chave IS NOT NULL
         UNION ALL
         SELECT fitid_origem, chave_origem FROM transferencia
         WHERE origem_id = ?1 AND chave_origem IS NOT NULL
         UNION ALL
         SELECT fitid_destino, chave_destino FROM transferencia
         WHERE destino_id = ?1 AND chave_destino IS NOT NULL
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
     lidas, novas, repetidas, instaveis, nao_lidas, substituidas FROM importacao";

fn ler_id(l: &Row<'_>, coluna: usize) -> rusqlite::Result<Id> {
    let texto: String = l.get(coluna)?;
    Id::de_texto(&texto).map_err(|e| {
        rusqlite::Error::FromSqlConversionFailure(coluna, rusqlite::types::Type::Text, Box::new(e))
    })
}

fn ler_id_opcional(l: &Row<'_>, coluna: usize) -> rusqlite::Result<Option<Id>> {
    let texto: Option<String> = l.get(coluna)?;
    texto
        .map(|t| {
            Id::de_texto(&t).map_err(|e| {
                rusqlite::Error::FromSqlConversionFailure(
                    coluna,
                    rusqlite::types::Type::Text,
                    Box::new(e),
                )
            })
        })
        .transpose()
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
        substituidas: l.get(11)?,
    })
}

/// Um item pendente da caixa, cru (sem a categoria nem as sugestoes).
struct Pendente {
    id: Id,
    espaco: Id,
    conta: Id,
    importacao: Option<Id>,
    captura: Option<Id>,
    data: Data,
    valor: Dinheiro,
    descricao: String,
    fitid: Option<String>,
    chave: String,
    /// O aplicativo do aviso de onde veio, se veio de um.
    pacote: Option<String>,
    criado_em: Instante,
}

// a coluna `candidatos` (a sugestao guardada na chegada) nao e' mais lida: a conta e' feita a cada leitura
const SELECAO_DA_CAIXA: &str = "SELECT id, espaco_id, conta_id, importacao_id, data, valor, \
     descricao, fitid, chave, (SELECT pacote FROM captura WHERE captura.id = caixa.captura_id), \
     criado_em, captura_id FROM caixa";

fn pendente_da_linha(l: &Row<'_>) -> rusqlite::Result<Pendente> {
    let data: String = l.get(4)?;
    Ok(Pendente {
        id: ler_id(l, 0)?,
        espaco: ler_id(l, 1)?,
        conta: ler_id(l, 2)?,
        importacao: ler_id_opcional(l, 3)?,
        captura: ler_id_opcional(l, 11)?,
        data: Data::de_iso(&data).map_err(|_| ilegivel(4))?,
        valor: Dinheiro::de_centavos(l.get(5)?),
        descricao: l.get(6)?,
        fitid: l.get(7)?,
        chave: l.get(8)?,
        pacote: l.get(9)?,
        criado_em: Instante::de_ms(l.get(10)?),
    })
}

impl Pendente {
    /// O item veio do extrato: so' ele da' a identidade da linha ao que vira. O do aviso nao: o lancamento (ou o
    /// lado da transferencia) fica como digitado, para o extrato que chegar depois casar com ele.
    const fn do_extrato(&self) -> bool {
        self.importacao.is_some()
    }

    /// (identidade do banco, chave) que o item da' ao que vira.
    fn identidade(&self) -> (Option<String>, Option<String>) {
        if self.do_extrato() {
            (self.fitid.clone(), Some(self.chave.clone()))
        } else {
            (None, None)
        }
    }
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

/// O que os avisos do banco ja' resolvidos viraram (ou com que casaram): cada compra avisa uma vez por aplicativo, e o
/// segundo aviso do mesmo valor e' outra compra. Dois aplicativos podem avisar a mesma compra.
#[derive(Default)]
struct Avisados {
    /// (aplicativo, lancamento)
    lancamentos: HashSet<(String, Id)>,
    /// (aplicativo, transferencia, conta do lado avisado)
    transferencias: HashSet<(String, Id, Id)>,
}

fn avisados(con: &Connection, espaco: Id) -> Result<Avisados, Erro> {
    let mut consulta = con.prepare(
        "SELECT captura.pacote, caixa.lancamento_id, caixa.transferencia_id, caixa.conta_id
         FROM caixa JOIN captura ON captura.id = caixa.captura_id
         WHERE caixa.espaco_id = ?1 AND caixa.situacao IN ('confirmada', 'casada')",
    )?;
    let mut linhas = consulta.query([espaco.to_string()])?;
    let mut avisados = Avisados::default();
    while let Some(l) = linhas.next()? {
        let pacote: String = l.get(0)?;
        if let Some(lancamento) = ler_id_opcional(l, 1)? {
            avisados.lancamentos.insert((pacote.clone(), lancamento));
        }
        if let Some(transferencia) = ler_id_opcional(l, 2)? {
            avisados
                .transferencias
                .insert((pacote, transferencia, ler_id(l, 3)?));
        }
    }
    Ok(avisados)
}

/// O lancamento pode ser a linha: vivo, na mesma conta e com o mesmo valor. Para a linha do extrato, sem identidade de
/// extrato; para o aviso, sem outro aviso do mesmo aplicativo.
fn serve(lancamento: &Lancamento, item: &Pendente, avisados: &Avisados) -> bool {
    !lancamento.excluido
        && lancamento.conta == item.conta
        && lancamento.valor == item.valor
        && livre_para(lancamento, item.pacote.as_deref(), avisados)
}

fn livre_para(lancamento: &Lancamento, pacote: Option<&str>, avisados: &Avisados) -> bool {
    match pacote {
        Some(pacote) => !avisados
            .lancamentos
            .contains(&(pacote.to_string(), lancamento.id)),
        None => lancamento.fitid.is_none() && lancamento.chave.is_none(),
    }
}

/// O lado da transferencia que esta linha seria: a origem numa saida, o destino numa entrada.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Lado {
    Origem,
    Destino,
}

impl Lado {
    fn da_linha(valor: Dinheiro) -> Self {
        if valor < Dinheiro::ZERO {
            Self::Origem
        } else {
            Self::Destino
        }
    }
}

/// O valor sem o sinal: o da transferencia que a linha seria.
fn sem_sinal(valor: Dinheiro) -> Result<Dinheiro, fin_tipos::Invalido> {
    Ok(valor.oposto()?.max(valor))
}

/// A transferencia ainda serve para a linha: viva, com a conta do item no lado da linha e o valor da linha sem o
/// sinal. Para a linha do extrato, esse lado sem identidade de extrato; para o aviso, sem outro aviso do mesmo
/// aplicativo.
fn serve_a_transferencia(t: &Transferencia, item: &Pendente, avisados: &Avisados) -> bool {
    let (conta, sem_extrato) = match Lado::da_linha(item.valor) {
        Lado::Origem => (
            t.origem,
            t.chave_origem.is_none() && t.fitid_origem.is_none(),
        ),
        Lado::Destino => (
            t.destino,
            t.chave_destino.is_none() && t.fitid_destino.is_none(),
        ),
    };
    let livre = match &item.pacote {
        Some(pacote) => !avisados
            .transferencias
            .contains(&(pacote.clone(), t.id, item.conta)),
        None => sem_extrato,
    };
    !t.excluido && conta == item.conta && livre && sem_sinal(item.valor).is_ok_and(|v| t.valor == v)
}

/// Os campos que dao a identidade da linha ao lado dela na transferencia.
fn identidade_no_lado(item: &Pendente) -> CamposTransferencia {
    let (fitid, chave) = item.identidade();
    match Lado::da_linha(item.valor) {
        Lado::Origem => CamposTransferencia {
            fitid_origem: fitid,
            chave_origem: chave,
            ..CamposTransferencia::default()
        },
        Lado::Destino => CamposTransferencia {
            fitid_destino: fitid,
            chave_destino: chave,
            ..CamposTransferencia::default()
        },
    }
}

/// O que o item resolvido virou (ou com que casou).
#[derive(Debug, Clone, Copy)]
enum Virou {
    Nada,
    Lancamento(Id),
    Transferencia(Id),
}

/// Marca o item como resolvido.
fn resolver(
    con: &Connection,
    item: Id,
    situacao: &str,
    virou: Virou,
    agora: i64,
) -> Result<(), Erro> {
    let (lancamento, transferencia) = match virou {
        Virou::Nada => (None, None),
        Virou::Lancamento(id) => (Some(id.to_string()), None),
        Virou::Transferencia(id) => (None, Some(id.to_string())),
    };
    let mudou = con.execute(
        "UPDATE caixa SET situacao = ?2, lancamento_id = ?3, transferencia_id = ?4, resolvido_em = ?5
         WHERE id = ?1 AND situacao = 'pendente'",
        (item.to_string(), situacao, lancamento, transferencia, agora),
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
        fitid: item.identidade().0,
        chave: item.identidade().1,
        ..CamposLancamento::default()
    };
    let lancamento: Lancamento = mudar_na(con, agora, None, Some(item.espaco), campos)?;
    resolver(
        con,
        item.id,
        "confirmada",
        Virou::Lancamento(lancamento.id),
        agora,
    )?;
    Ok(lancamento)
}

/// As linhas novas do extrato tomam o lugar dos avisos do banco ainda pendentes do mesmo gasto: mesma conta, mesmo
/// valor, a ate' [`JANELA_DO_JA_LANCADO`] dias. Cada linha leva no maximo um aviso, o mais perto dela (empate: o
/// que entrou primeiro na caixa); cada aviso sai uma vez. Devolve quantos avisos sairam.
fn substituir_avisos(
    con: &Connection,
    conta: Id,
    novas: &[(Data, Dinheiro)],
    agora: i64,
) -> Result<u32, Erro> {
    let mut consulta = con.prepare(&format!(
        "{SELECAO_DA_CAIXA} WHERE conta_id = ?1 AND situacao = 'pendente' AND captura_id IS NOT NULL
         ORDER BY criado_em, id"
    ))?;
    let mut avisos = consulta
        .query_map([conta.to_string()], pendente_da_linha)?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    let mut saiu = 0u32;
    for (data, valor) in novas {
        let mais_perto = avisos
            .iter()
            .enumerate()
            .filter(|(_, a)| {
                a.valor == *valor && a.data.dias_ate(*data).abs() <= JANELA_DO_JA_LANCADO
            })
            .min_by_key(|(i, a)| (a.data.dias_ate(*data).abs(), *i))
            .map(|(i, _)| i);
        if let Some(i) = mais_perto {
            let aviso = avisos.remove(i);
            resolver(con, aviso.id, "substituida", Virou::Nada, agora)?;
            saiu = saiu.saturating_add(1);
        }
    }
    Ok(saiu)
}

/// Os lancamentos e os itens do extrato oferecidos a um item, cada lista com o mais provavel primeiro.
type Oferta = (Vec<Id>, Vec<Id>);

/// Os lancamentos (e, no aviso, os itens do extrato) que podem ser cada item pendente, por item: a lista de
/// lancamentos e a de itens, cada uma com o oferecido primeiro. A oferta e' por grupo, a conta e a origem: a mesma
/// compra pode vir no extrato e no aviso, e os dois perguntam.
fn ofertas(
    con: &Connection,
    pendentes: &[Pendente],
    avisados: &Avisados,
) -> Result<HashMap<Id, Oferta>, Erro> {
    let mut grupos: BTreeMap<(Id, Option<&str>), Vec<&Pendente>> = BTreeMap::new();
    for p in pendentes {
        grupos
            .entry((p.conta, p.pacote.as_deref()))
            .or_default()
            .push(p);
    }
    let mut por_item = HashMap::new();
    for ((conta, pacote), itens) in grupos {
        let (Some(primeira), Some(ultima)) = (
            itens.iter().map(|p| p.data).min(),
            itens.iter().map(|p| p.data).max(),
        ) else {
            continue;
        };
        let de = primeira.somar_dias(-JANELA_DO_JA_LANCADO)?;
        let ate = ultima.somar_dias(JANELA_DO_JA_LANCADO)?;
        let da_conta: Vec<Lancamento> = listar(
            con,
            "conta_id = ?1 AND data BETWEEN ?2 AND ?3 ORDER BY data, id",
            (conta.to_string(), de.to_string(), ate.to_string()),
        )?;
        let mut registros: Vec<Opcao> = da_conta
            .iter()
            .filter(|l| livre_para(l, pacote, avisados))
            .map(|l| Opcao {
                id: l.id,
                data: l.data,
                valor: l.valor,
            })
            .collect();
        let mut linhas: Vec<(Data, Dinheiro)> = Vec::new();
        let mut do_extrato: HashSet<Id> = HashSet::new();
        if let Some(pacote) = pacote {
            for p in pendentes {
                if p.conta == conta && p.do_extrato() {
                    do_extrato.insert(p.id);
                    registros.push(Opcao {
                        id: p.id,
                        data: p.data,
                        valor: p.valor,
                    });
                }
            }
            // o aviso que o extrato ja' substituiu ocupa a linha dele: ela nao e' oferecida ao aviso da compra seguinte
            linhas = substituidos(con, conta, pacote, de, ate)?;
        }
        let ja_resolvidos = linhas.len();
        linhas.extend(itens.iter().map(|p| (p.data, p.valor)));
        let listas = ja_lancados(&linhas, &registros);
        for (item, lista) in itens.iter().zip(listas.into_iter().skip(ja_resolvidos)) {
            let (no_extrato, lancados) = lista.into_iter().partition(|id| do_extrato.contains(id));
            por_item.insert(item.id, (lancados, no_extrato));
        }
    }
    Ok(por_item)
}

/// O dia e o valor das linhas que acabaram de entrar na caixa, na ordem do arquivo, menos as que podem ser a que o banco ja'
/// tinha mandado: essas perguntam, e o aviso pendente do mesmo valor pode ser de outra compra.
fn novas_de_verdade(con: &Connection, itens: &[Id]) -> Result<Vec<(Data, Dinheiro)>, Erro> {
    let mut consulta = con.prepare(&format!("{SELECAO_DA_CAIXA} WHERE id = ?1"))?;
    let mut novas = Vec::with_capacity(itens.len());
    for id in itens {
        let item = consulta.query_row([id.to_string()], pendente_da_linha)?;
        if outro_valor(con, &item)?.is_none() {
            novas.push((item.data, item.valor));
        }
    }
    Ok(novas)
}

/// O dia e o valor dos avisos do aplicativo na conta que uma linha do extrato substituiu, entre os dois dias.
fn substituidos(
    con: &Connection,
    conta: Id,
    pacote: &str,
    de: Data,
    ate: Data,
) -> Result<Vec<(Data, Dinheiro)>, Erro> {
    let mut consulta = con.prepare(&format!(
        "{SELECAO_DA_CAIXA} WHERE conta_id = ?1 AND situacao = 'substituida' AND data BETWEEN ?2 AND ?3
         ORDER BY data, id"
    ))?;
    let avisos = consulta
        .query_map(
            (conta.to_string(), de.to_string(), ate.to_string()),
            pendente_da_linha,
        )?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(avisos
        .into_iter()
        .filter(|a| a.pacote.as_deref() == Some(pacote))
        .map(|a| (a.data, a.valor))
        .collect())
}

/// O que a conta ja' viu com o numero do banco (`?2`), do mais novo para o mais antigo. `$` e' o caractere seguinte ao `#`:
/// a faixa do indice pega o numero e os `#N` dele. O lancamento e a transferencia sem item do extrato na caixa sao os
/// que vieram prontos, com o numero do banco.
pub(crate) const OUTRO_VALOR: &str =
    "SELECT fitid, data, valor, descricao, criado_em AS quando, id FROM caixa
     WHERE conta_id = ?1 AND fitid >= ?2 AND fitid < ?2 || '$' AND importacao_id <> ?3
       AND (situacao IN ('confirmada', 'casada')
            OR (situacao = 'pendente'
                AND (criado_em, id) < (SELECT criado_em, id FROM caixa WHERE id = ?4)))
     UNION ALL
     SELECT fitid, data, valor, descricao, 0, id FROM lancamento
     WHERE conta_id = ?1 AND fitid >= ?2 AND fitid < ?2 || '$' AND excluido = 0
       AND NOT EXISTS (SELECT 1 FROM caixa
                       WHERE lancamento_id = lancamento.id AND importacao_id IS NOT NULL)
     UNION ALL
     SELECT fitid_origem, data, -valor, descricao, 0, id FROM transferencia
     WHERE origem_id = ?1 AND fitid_origem >= ?2 AND fitid_origem < ?2 || '$' AND excluido = 0
       AND NOT EXISTS (SELECT 1 FROM caixa
                       WHERE transferencia_id = transferencia.id AND importacao_id IS NOT NULL
                         AND conta_id = ?1)
     UNION ALL
     SELECT fitid_destino, data, valor, descricao, 0, id FROM transferencia
     WHERE destino_id = ?1 AND fitid_destino >= ?2 AND fitid_destino < ?2 || '$' AND excluido = 0
       AND NOT EXISTS (SELECT 1 FROM caixa
                       WHERE transferencia_id = transferencia.id AND importacao_id IS NOT NULL
                         AND conta_id = ?1)
     ORDER BY quando DESC, id DESC";

/// O dia e o valor com que o banco ja' tinha mandado, em outro arquivo, o que pode ser a linha do item: o mesmo numero a
/// ate' [`JANELA_DO_JA_LANCADO`] dias, com o mesmo texto ou com o mesmo valor. O numero que o banco ja'
/// tinha usado ganha `#N` na chegada (ver [`planejar`]): sem ele nao ha' o que procurar.
///
/// A pergunta manda descartar esta: a descartada nao conta, e de duas pendentes so' uma pergunta. Nas duas ao mesmo tempo,
/// a compra sumiria.
fn outro_valor(con: &Connection, item: &Pendente) -> Result<Option<(Data, Dinheiro)>, Erro> {
    let Some((numero, _)) = item.fitid.as_deref().and_then(|f| f.rsplit_once('#')) else {
        return Ok(None);
    };
    let mut consulta = con.prepare(OUTRO_VALOR)?;
    let outras = consulta
        .query_map(
            (
                item.conta.to_string(),
                numero,
                item.importacao.map(|i| i.to_string()),
                item.id.to_string(),
            ),
            |l| {
                let data: String = l.get(1)?;
                Ok((
                    l.get::<_, String>(0)?,
                    Data::de_iso(&data).map_err(|_| ilegivel(1))?,
                    Dinheiro::de_centavos(l.get(2)?),
                    l.get::<_, String>(3)?,
                ))
            },
        )?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    let texto = dobrar(&item.descricao);
    Ok(outras
        .into_iter()
        .find(|(fitid, data, valor, descricao)| {
            mesma_base(fitid, numero)
                && data.dias_ate(item.data).abs() <= JANELA_DO_JA_LANCADO
                && (*valor == item.valor || dobrar(descricao) == texto)
        })
        .map(|(_, data, valor, _)| (data, valor)))
}

/// Os itens pendentes da caixa do espaco com as sugestoes de agora, do dia mais novo para o mais antigo.
fn itens_pendentes(con: &Connection, espaco: Id) -> Result<Vec<ItemDaCaixa>, Erro> {
    let mut consulta = con.prepare(&format!(
        "{SELECAO_DA_CAIXA} WHERE espaco_id = ?1 AND situacao = 'pendente'
         ORDER BY data DESC, criado_em, id"
    ))?;
    let pendentes = consulta
        .query_map([espaco.to_string()], pendente_da_linha)?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    let (Some(primeira), Some(ultima)) = (
        pendentes.iter().map(|p| p.data).min(),
        pendentes.iter().map(|p| p.data).max(),
    ) else {
        return Ok(Vec::new());
    };
    let regras = regras_vivas(con, espaco)?;
    let avisados = avisados(con, espaco)?;
    let feitas: Vec<Transferencia> = listar(
        con,
        "espaco_id = ?1 AND data BETWEEN ?2 AND ?3",
        (
            espaco.to_string(),
            primeira.somar_dias(-JANELA_DO_JA_LANCADO)?.to_string(),
            ultima.somar_dias(JANELA_DO_JA_LANCADO)?.to_string(),
        ),
    )?;
    let mut ofertas = ofertas(con, &pendentes, &avisados)?;
    // pelo valor: cada linha olha so' as que podem ser ela, e nao a caixa inteira
    let mut feitas_por_valor: HashMap<Dinheiro, Vec<&Transferencia>> = HashMap::new();
    for t in &feitas {
        feitas_por_valor.entry(t.valor).or_default().push(t);
    }
    // a linha cuja conta saiu (noutro aparelho) nao vira transferencia: oferece-la prenderia a outra na duvida
    let vivas: HashSet<Id> = con
        .prepare("SELECT id FROM conta WHERE espaco_id = ?1 AND excluido = 0")?
        .query_map([espaco.to_string()], |l| ler_id(l, 0))?
        .collect::<rusqlite::Result<_>>()?;
    let mut pendentes_por_valor: HashMap<Dinheiro, Vec<&Pendente>> = HashMap::new();
    for p in &pendentes {
        pendentes_por_valor.entry(p.valor).or_default().push(p);
    }
    pendentes
        .iter()
        .map(|p| {
            let transferencias: Vec<Opcao> = feitas_por_valor
                .get(&sem_sinal(p.valor)?)
                .into_iter()
                .flatten()
                .filter(|t| serve_a_transferencia(t, p, &avisados))
                .map(|t| Opcao {
                    id: t.id,
                    data: t.data,
                    valor: t.valor,
                })
                .collect();
            let pares: Vec<Opcao> = pendentes_por_valor
                .get(&p.valor.oposto()?)
                .into_iter()
                .flatten()
                .filter(|o| {
                    o.conta != p.conta && vivas.contains(&o.conta) && vivas.contains(&p.conta)
                })
                .map(|o| Opcao {
                    id: o.id,
                    data: o.data,
                    valor: o.valor,
                })
                .collect();
            let (candidatos, no_extrato) = ofertas.remove(&p.id).unwrap_or_default(); // CALADO-OK: todo pendente esta' num grupo; sem oferta a linha so' nao pergunta
            Ok(ItemDaCaixa {
                id: p.id,
                espaco: p.espaco,
                conta: p.conta,
                importacao: p.importacao,
                captura: p.captura,
                data: p.data,
                valor: p.valor,
                descricao: p.descricao.clone(),
                categoria: categoria_sugerida(&p.descricao, &regras),
                candidatos,
                no_extrato,
                outro_valor: outro_valor(con, p)?,
                transferencias: mais_perto(p.data, sem_sinal(p.valor)?, &transferencias),
                pares: mais_perto(p.data, p.valor.oposto()?, &pares),
                criado_em: p.criado_em,
            })
        })
        .collect()
}

/// Uma conta do arquivo importado e a conta do aplicativo em que as linhas dela entram.
#[derive(Debug, Clone, Copy)]
pub struct ContaDoArquivo<'a> {
    /// A conta do aplicativo.
    pub conta: Id,
    /// O numero da conta no banco, se o arquivo traz.
    pub numero: Option<&'a str>,
    /// As linhas dela.
    pub linhas: &'a [Linha],
}

/// Grava as linhas novas de uma conta na caixa, dentro da transacao aberta ([`Banco::importar`]).
#[allow(clippy::too_many_arguments)]
fn importar_na(
    con: &Connection,
    agora: i64,
    espaco: Id,
    conta: Id,
    formato: Formato,
    arquivo: &[u8],
    linhas: &[Linha],
    nao_lidas: &[NaoLida],
) -> Result<Importacao, Erro> {
    let conta: Conta = vivo_no_espaco(con, conta, espaco)?;
    let do_extrato: Vec<LinhaDoExtrato> = linhas
        .iter()
        .map(|l| LinhaDoExtrato {
            data: l.data,
            valor: l.valor,
            descricao: l.descricao.clone(),
            fitid: l.fitid.clone(),
        })
        .collect();
    let plano = planejar(&do_extrato, &vistas(con, conta.id)?);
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
        substituidas: 0,
    };
    con.execute(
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
    let mut na_caixa: Vec<Id> = Vec::new();
    for (linha, planejada) in do_extrato.iter().zip(&plano) {
        if planejada.destino != Destino::Nova {
            continue;
        }
        let descricao = fin_tipos::texto::descricao(&linha.descricao)?;
        if linha.valor == Dinheiro::ZERO {
            return Err(fin_tipos::Invalido::ValorZero.into());
        }
        let id = novo_id(Relogio::novo(agora, 0))?;
        con.execute(
            "INSERT INTO caixa (id, espaco_id, conta_id, importacao_id, valor, data, descricao, fitid,
                                chave, candidatos, situacao, criado_em)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, '[]', 'pendente', ?10)",
            (
                id.to_string(),
                espaco.to_string(),
                conta.id.to_string(),
                importacao.id.to_string(),
                linha.valor.centavos(),
                linha.data.to_string(),
                descricao,
                &planejada.fitid,
                &planejada.chave,
                agora,
            ),
        )?;
        na_caixa.push(id);
    }
    let novas = novas_de_verdade(con, &na_caixa)?;
    let substituidas = substituir_avisos(con, conta.id, &novas, agora)?;
    con.execute(
        "UPDATE importacao SET substituidas = ?2 WHERE id = ?1",
        (importacao.id.to_string(), substituidas),
    )?;
    Ok(Importacao {
        substituidas,
        ..importacao
    })
}

/// Ver [`Banco::molde_da_planilha`].
fn molde_da_planilha(
    con: &Connection,
    espaco: Id,
    assinatura: &str,
) -> Result<Option<Molde>, Erro> {
    let guardado: Option<MoldePlanilha> = listar(
        con,
        "espaco_id = ?1 AND assinatura = ?2 ORDER BY alterado_em DESC, id DESC",
        (espaco.to_string(), assinatura),
    )?
    .into_iter()
    .next();
    guardado
        .map(|g| serde_json::from_str(&g.molde).map_err(|_| Erro::MoldeInvalido))
        .transpose()
}

/// Ver [`Banco::guardar_molde`].
fn guardar_molde_na(
    con: &Connection,
    agora: i64,
    espaco: Id,
    assinatura: &str,
    molde: &Molde,
) -> Result<MoldePlanilha, Erro> {
    let mut vivos: Vec<MoldePlanilha> = listar(
        con,
        "espaco_id = ?1 AND assinatura = ?2 ORDER BY alterado_em DESC, id DESC",
        (espaco.to_string(), assinatura),
    )?;
    // dois aparelhos que guardaram o mesmo cabecalho antes de sincronizar: fica o mais novo, os outros saem
    let ja = (!vivos.is_empty()).then(|| vivos.remove(0));
    for velho in vivos {
        mudar_na::<MoldePlanilha>(
            con,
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
        Some(ja) => mudar_na(con, agora, Some(ja.id), None, campos)?,
        None => mudar_na(con, agora, None, Some(espaco), campos)?,
    };
    Ok(guardado)
}

/// Ver [`Banco::conta_do_banco`].
fn conta_do_banco(con: &Connection, espaco: Id, ref_banco: &str) -> Result<Option<Conta>, Erro> {
    Ok(listar(
        con,
        "espaco_id = ?1 AND ref_banco = ?2 ORDER BY alterado_em DESC, id",
        (espaco.to_string(), ref_banco.trim()),
    )?
    .into_iter()
    .next())
}

/// Ver [`Banco::lembrar_conta`].
fn lembrar_conta_na(
    con: &Connection,
    agora: i64,
    conta: Id,
    ref_banco: &str,
) -> Result<Conta, Erro> {
    let ref_banco = fin_tipos::texto::nome(ref_banco)?;
    let alvo: Conta = ler(con, conta)?
        .filter(|c: &Conta| !c.excluido)
        .ok_or(Erro::NaoEncontrado)?;
    let outras: Vec<Conta> = listar(
        con,
        "espaco_id = ?1 AND ref_banco = ?2 AND id <> ?3",
        (alvo.espaco.to_string(), &ref_banco, alvo.id.to_string()),
    )?;
    for outra in outras {
        mudar_na::<Conta>(
            con,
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
        con,
        agora,
        Some(alvo.id),
        None,
        CamposConta {
            ref_banco: Some(Some(ref_banco)),
            ..CamposConta::default()
        },
    )?;
    Ok(lembrada)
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
        let importacao = importar_na(
            &tx, agora, espaco, conta, formato, arquivo, linhas, nao_lidas,
        )?;
        tx.commit()?;
        Ok(importacao)
    }

    /// Importa um arquivo com uma conta ou mais, numa transacao so': entra inteiro ou nao entra. Cada conta com numero no
    /// banco passa a lembrar dele, e o `molde` da planilha (com a assinatura dela) fica guardado. As linhas nao lidas
    /// sao do arquivo, e ficam com a primeira importacao.
    ///
    /// # Errors
    /// Os de [`Banco::importar`], [`Banco::lembrar_conta`] e [`Banco::guardar_molde`].
    pub fn importar_arquivo(
        &mut self,
        espaco: Id,
        formato: Formato,
        arquivo: &[u8],
        contas: &[ContaDoArquivo<'_>],
        nao_lidas: &[NaoLida],
        molde: Option<(&str, &Molde)>,
    ) -> Result<Vec<Importacao>, Erro> {
        let agora = (self.relogio)();
        let tx = self
            .con
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let mut feitas = Vec::with_capacity(contas.len());
        for (vez, da_vez) in contas.iter().enumerate() {
            let nao_lidas = if vez == 0 { nao_lidas } else { &[] };
            feitas.push(importar_na(
                &tx,
                agora,
                espaco,
                da_vez.conta,
                formato,
                arquivo,
                da_vez.linhas,
                nao_lidas,
            )?);
            // o numero que nao serve de nome (vazio, comprido demais) nao se lembra: a tela pergunta a conta na proxima
            let numero = da_vez.numero.filter(|n| fin_tipos::texto::nome(n).is_ok());
            if let Some(numero) = numero {
                if conta_do_banco(&tx, espaco, numero)?.map(|c| c.id) != Some(da_vez.conta) {
                    lembrar_conta_na(&tx, agora, da_vez.conta, numero)?;
                }
            }
        }
        if let Some((assinatura, molde)) = molde {
            if molde_da_planilha(&tx, espaco, assinatura)?.as_ref() != Some(molde) {
                guardar_molde_na(&tx, agora, espaco, assinatura, molde)?;
            }
        }
        tx.commit()?;
        Ok(feitas)
    }

    /// Os itens pendentes da caixa do espaco, do dia mais novo para o mais antigo.
    ///
    /// # Errors
    /// [`Erro::Banco`] se a leitura falhar.
    pub fn caixa(&self, espaco: Id) -> Result<Vec<ItemDaCaixa>, Erro> {
        itens_pendentes(&self.con, espaco)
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

    /// Confirma os itens de uma vez, cada um com a categoria sugerida: todos entram, ou nenhum. O item que pede decisao
    /// ([`ItemDaCaixa::tem_duvida`]) so' se confirma sozinho: a duvida e' conferida de novo aqui, porque pode ter
    /// aparecido depois de a lista ser lida.
    ///
    /// # Errors
    /// [`Erro::TemDuvida`] se algum pedir decisao; os de [`Banco::confirmar_item`], do primeiro item que falhar.
    pub fn confirmar_itens(&mut self, itens: &[Id]) -> Result<Vec<Lancamento>, Erro> {
        let agora = (self.relogio)();
        let tx = self
            .con
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let pedidos = itens
            .iter()
            .map(|item| pendente(&tx, *item))
            .collect::<Result<Vec<_>, _>>()?;
        let espacos: HashSet<Id> = pedidos.iter().map(|p| p.espaco).collect();
        let no_lote: HashSet<Id> = itens.iter().copied().collect();
        // a categoria sugerida ja' vem da caixa: as regras se leem uma vez, e nao a cada linha
        let mut sugeridas: HashMap<Id, Option<Id>> = HashMap::with_capacity(itens.len());
        for espaco in espacos {
            for item in itens_pendentes(&tx, espaco)? {
                if !no_lote.contains(&item.id) {
                    continue;
                }
                if item.tem_duvida() {
                    return Err(Erro::TemDuvida);
                }
                sugeridas.insert(item.id, item.categoria);
            }
        }
        let mut lancamentos = Vec::with_capacity(itens.len());
        for item in itens {
            // lido de novo: o mesmo item duas vezes no pedido ja' estaria resolvido
            let item = pendente(&tx, *item)?;
            let ajuste = CamposLancamento {
                categoria: sugeridas.get(&item.id).copied(),
                ..CamposLancamento::default()
            };
            lancamentos.push(confirmar_na(&tx, agora, &item, ajuste)?);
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
        resolver(&self.con, item, "descartada", Virou::Nada, agora)
    }

    /// Desfaz [`Banco::descartar_item`]: o item volta para a caixa como estava.
    ///
    /// # Errors
    /// [`Erro::NaoEncontrado`] se o item nao existir ou nao estiver descartado; [`Erro::Referencia`] se a conta dele
    /// foi excluida depois do descarte.
    pub fn desfazer_descarte(&mut self, item: Id) -> Result<(), Erro> {
        let tx = self
            .con
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let mudou = tx.execute(
            "UPDATE caixa SET situacao = 'pendente', resolvido_em = NULL
             WHERE id = ?1 AND situacao = 'descartada'",
            [item.to_string()],
        )?;
        if mudou != 1 {
            return Err(Erro::NaoEncontrado);
        }
        let item = pendente(&tx, item)?;
        vivo_no_espaco::<Conta>(&tx, item.conta, item.espaco)?;
        tx.commit()?;
        Ok(())
    }

    /// O aviso do banco e a linha do extrato, os dois pendentes, sao o mesmo gasto: o aviso sai da caixa e a linha do
    /// extrato fica para confirmar (o mesmo que acontece quando o extrato chega depois do aviso).
    ///
    /// # Errors
    /// [`Erro::NaoEncontrado`] se um dos itens nao existir ou ja' tiver sido resolvido; [`Erro::NaoCasa`] se o
    /// primeiro nao for aviso, o segundo nao for do extrato, ou a conta ou o valor nao forem os mesmos.
    pub fn juntar_ao_extrato(&mut self, aviso: Id, do_extrato: Id) -> Result<(), Erro> {
        let agora = (self.relogio)();
        let tx = self
            .con
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let aviso = pendente(&tx, aviso)?;
        let linha = pendente(&tx, do_extrato)?;
        if aviso.do_extrato()
            || !linha.do_extrato()
            || aviso.conta != linha.conta
            || aviso.valor != linha.valor
        {
            return Err(Erro::NaoCasa);
        }
        resolver(&tx, aviso.id, "substituida", Virou::Nada, agora)?;
        tx.commit()?;
        Ok(())
    }

    /// Casa o item com um lancamento ja' feito: o lancamento fica como esta' e ganha a identidade da linha (o aviso do
    /// banco nao da' identidade, e por isso casa tambem com o que veio do extrato).
    ///
    /// # Errors
    /// [`Erro::NaoEncontrado`] se o item nao existir ou ja' tiver sido resolvido, ou se o lancamento nao existir;
    /// [`Erro::NaoCasa`] se o lancamento estiver excluido, for de outra conta, tiver outro valor, ja' tiver vindo
    /// de extrato (na linha do extrato) ou ja' tiver outro aviso do mesmo aplicativo (no aviso).
    pub fn casar_item(&mut self, item: Id, lancamento: Id) -> Result<Lancamento, Erro> {
        let agora = (self.relogio)();
        let tx = self
            .con
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let item = pendente(&tx, item)?;
        let digitado = ler::<Lancamento>(&tx, lancamento)?.ok_or(Erro::NaoEncontrado)?;
        if !serve(&digitado, &item, &avisados(&tx, item.espaco)?) {
            return Err(Erro::NaoCasa);
        }
        let casado: Lancamento = if item.do_extrato() {
            let (fitid, chave) = item.identidade();
            let campos = CamposLancamento {
                fitid,
                chave,
                ..CamposLancamento::default()
            };
            mudar_na(&tx, agora, Some(digitado.id), None, campos)?
        } else {
            // O aviso casado com o digitado: o digitado fica como esta'.
            digitado
        };
        resolver(&tx, item.id, "casada", Virou::Lancamento(casado.id), agora)?;
        tx.commit()?;
        Ok(casado)
    }

    /// Transforma o item em transferencia entre a conta dele e `outra`: numa saida a conta do item e' a origem,
    /// numa entrada e' o destino. O valor e' o da linha sem o sinal; o dia e a descricao sao os da linha, trocados
    /// pelos que vierem. A identidade da linha fica no lado da conta do item; o outro lado fica livre para casar
    /// com o extrato da outra conta.
    ///
    /// # Errors
    /// [`Erro::NaoEncontrado`] se o item nao existir ou ja' tiver sido resolvido; [`Erro::Invalido`] se `outra`
    /// for a conta do item; [`Erro::Referencia`] se `outra` nao estiver viva no espaco; [`Erro::JaImportada`] se
    /// outro registro vivo da conta ja' tiver a identidade da linha.
    pub fn transferir_item(
        &mut self,
        item: Id,
        outra: Id,
        data: Option<Data>,
        descricao: Option<String>,
    ) -> Result<Transferencia, Erro> {
        let agora = (self.relogio)();
        let tx = self
            .con
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let item = pendente(&tx, item)?;
        let (origem, destino) = match Lado::da_linha(item.valor) {
            Lado::Origem => (item.conta, outra),
            Lado::Destino => (outra, item.conta),
        };
        let campos = CamposTransferencia {
            origem: Some(origem),
            destino: Some(destino),
            valor: Some(sem_sinal(item.valor)?),
            data: Some(data.unwrap_or(item.data)),
            descricao: Some(descricao.unwrap_or_else(|| item.descricao.clone())),
            ..identidade_no_lado(&item)
        };
        let feita: Transferencia = mudar_na(&tx, agora, None, Some(item.espaco), campos)?;
        resolver(
            &tx,
            item.id,
            "confirmada",
            Virou::Transferencia(feita.id),
            agora,
        )?;
        tx.commit()?;
        Ok(feita)
    }

    /// Casa o item com uma transferencia ja' feita: o lado da conta do item ganha a identidade da linha, e o resto
    /// da transferencia fica como esta'.
    ///
    /// # Errors
    /// [`Erro::NaoEncontrado`] se o item nao existir ou ja' tiver sido resolvido, ou se a transferencia nao
    /// existir; [`Erro::NaoCasa`] se ela estiver excluida, nao tiver a conta do item no lado da linha, esse lado
    /// ja' tiver vindo de extrato (no aviso, ja' tiver outro aviso do mesmo aplicativo) ou o valor for outro; [`Erro::JaImportada`] se outro registro vivo da conta ja'
    /// tiver a identidade da linha.
    pub fn casar_transferencia(
        &mut self,
        item: Id,
        transferencia: Id,
    ) -> Result<Transferencia, Erro> {
        let agora = (self.relogio)();
        let tx = self
            .con
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let item = pendente(&tx, item)?;
        let feita = ler::<Transferencia>(&tx, transferencia)?.ok_or(Erro::NaoEncontrado)?;
        if !serve_a_transferencia(&feita, &item, &avisados(&tx, item.espaco)?) {
            return Err(Erro::NaoCasa);
        }
        let casada: Transferencia = if item.do_extrato() {
            mudar_na(&tx, agora, Some(feita.id), None, identidade_no_lado(&item))?
        } else {
            feita
        };
        resolver(
            &tx,
            item.id,
            "casada",
            Virou::Transferencia(casada.id),
            agora,
        )?;
        tx.commit()?;
        Ok(casada)
    }

    /// Junta dois itens pendentes de contas diferentes do espaco, de valores opostos, numa transferencia so': a
    /// saida e' a origem, a entrada o destino; o dia e a descricao sao os da saida; cada lado com a identidade da
    /// sua linha. Os dois itens saem da caixa juntos.
    ///
    /// # Errors
    /// [`Erro::NaoEncontrado`] se um dos itens nao existir ou ja' tiver sido resolvido; [`Erro::NaoCasa`] se os
    /// dois forem o mesmo item, da mesma conta, de outro espaco ou os valores nao forem opostos;
    /// [`Erro::JaImportada`] se outro registro vivo de uma das contas ja' tiver a identidade da linha dela.
    pub fn parear_itens(&mut self, item: Id, outro: Id) -> Result<Transferencia, Erro> {
        let agora = (self.relogio)();
        let tx = self
            .con
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let um = pendente(&tx, item)?;
        let dois = pendente(&tx, outro)?;
        if um.id == dois.id
            || um.conta == dois.conta
            || um.espaco != dois.espaco
            || um.valor.oposto().ok() != Some(dois.valor)
        {
            return Err(Erro::NaoCasa);
        }
        let (saida, entrada) = if um.valor < Dinheiro::ZERO {
            (&um, &dois)
        } else {
            (&dois, &um)
        };
        let campos = CamposTransferencia {
            origem: Some(saida.conta),
            destino: Some(entrada.conta),
            valor: Some(entrada.valor),
            data: Some(saida.data),
            descricao: Some(saida.descricao.clone()),
            fitid_origem: saida.identidade().0,
            chave_origem: saida.identidade().1,
            fitid_destino: entrada.identidade().0,
            chave_destino: entrada.identidade().1,
            ..CamposTransferencia::default()
        };
        let feita: Transferencia = mudar_na(&tx, agora, None, Some(um.espaco), campos)?;
        for lado in [saida, entrada] {
            resolver(
                &tx,
                lado.id,
                "confirmada",
                Virou::Transferencia(feita.id),
                agora,
            )?;
        }
        tx.commit()?;
        Ok(feita)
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

    /// A categoria que as regras do espaco sugerem para a descricao (so' regra e categoria vivas). A caixa ja' traz a de cada
    /// linha; esta pergunta de uma descricao so' fica para quem usa o nucleo sem as telas.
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
        molde_da_planilha(&self.con, espaco, assinatura)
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
        let feito = guardar_molde_na(&tx, agora, espaco, assinatura, molde)?;
        tx.commit()?;
        Ok(feito)
    }

    /// A conta viva do espaco que lembra este numero de conta do banco.
    ///
    /// # Errors
    /// [`Erro::Banco`] se a leitura falhar.
    pub fn conta_do_banco(&self, espaco: Id, ref_banco: &str) -> Result<Option<Conta>, Erro> {
        conta_do_banco(&self.con, espaco, ref_banco)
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
        let feito = lembrar_conta_na(&tx, agora, conta, ref_banco)?;
        tx.commit()?;
        Ok(feito)
    }
}
