// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! O registro de operacoes: toda escrita do nucleo passa por aqui.
//!
//! Uma escrita vira uma [`Operacao`] (o aparelho, a ordem dentro dele, o relogio e os campos que mudaram). A
//! operacao e' aplicada nas tabelas e anotada no registro na mesma transacao: ou as duas coisas acontecem, ou
//! nenhuma. Quem muda as tabelas e' so' [`aplicar`], e por isso as operacoes, aplicadas em ordem num banco vazio,
//! refazem o mesmo estado.

use crate::banco::Banco;
use crate::tabelas::{existe, ler, Tabela};
use crate::Erro;
use fin_tipos::{
    Campos, Categoria, Conta, Espaco, Id, Lancamento, MoldePlanilha, Mudanca, Objetivo, Operacao,
    Pulo, Recorrencia, RegraDeCategoria, Relogio, Teto, Transferencia,
};
use rusqlite::{Connection, TransactionBehavior};

/// O identificador deste aparelho, sorteado quando o banco foi criado.
pub(crate) fn aparelho(con: &Connection) -> Result<Id, Erro> {
    let texto: String = con.query_row("SELECT id FROM aparelho", [], |l| l.get(0))?;
    Id::de_texto(&texto).map_err(|_| Erro::OperacaoIlegivel)
}

/// Quanto o relogio de uma operacao recebida pode estar adiante do relogio deste aparelho: um dia, folga para
/// fuso e relogio desacertado, sem deixar o relogio daqui ir parar no futuro.
pub const TOLERANCIA_DO_RELOGIO_MS: i64 = 24 * 60 * 60 * 1000;

/// O relogio da proxima operacao deste aparelho. Parte da ultima operacao conhecida, daqui ou de outro aparelho:
/// a nova fica depois de todas, com o relogio do aparelho certo ou nao.
pub(crate) fn proximo_relogio(con: &Connection, agora_ms: i64) -> Result<Relogio, Erro> {
    let ultimo: i64 = con.query_row("SELECT coalesce(max(relogio), 0) FROM operacao", [], |l| {
        l.get(0)
    })?;
    Ok(Relogio::de_inteiro(ultimo).proximo(agora_ms))
}

/// Faz a escrita: monta a operacao deste aparelho, aplica nas tabelas e anota no registro.
pub(crate) fn registrar(
    con: &Connection,
    relogio: Relogio,
    espaco: Id,
    alvo: Id,
    mudanca: Mudanca,
) -> Result<Operacao, Erro> {
    let aparelho = aparelho(con)?;
    let seq: i64 = con.query_row(
        "SELECT coalesce(max(seq), 0) + 1 FROM operacao WHERE aparelho = ?1",
        [aparelho.to_string()],
        |l| l.get(0),
    )?;
    let operacao = Operacao {
        aparelho,
        seq,
        relogio,
        espaco,
        alvo,
        mudanca,
    };
    aplicar(con, &operacao)?;
    anotar(con, &operacao)?;
    Ok(operacao)
}

/// Aplica a operacao nas tabelas: o registro alvo passa a ter os campos que ela traz.
fn aplicar(con: &Connection, operacao: &Operacao) -> Result<(), Erro> {
    match &operacao.mudanca {
        Mudanca::Espaco(campos) => aplicar_em::<Espaco>(con, operacao, campos),
        Mudanca::Conta(campos) => aplicar_em::<Conta>(con, operacao, campos),
        Mudanca::Categoria(campos) => aplicar_em::<Categoria>(con, operacao, campos),
        Mudanca::Lancamento(campos) => aplicar_em::<Lancamento>(con, operacao, campos),
        Mudanca::Transferencia(campos) => aplicar_em::<Transferencia>(con, operacao, campos),
        Mudanca::Recorrencia(campos) => aplicar_em::<Recorrencia>(con, operacao, campos),
        Mudanca::Pulo(campos) => aplicar_em::<Pulo>(con, operacao, campos),
        Mudanca::Teto(campos) => aplicar_em::<Teto>(con, operacao, campos),
        Mudanca::Objetivo(campos) => aplicar_em::<Objetivo>(con, operacao, campos),
        Mudanca::RegraDeCategoria(campos) => aplicar_em::<RegraDeCategoria>(con, operacao, campos),
        Mudanca::MoldePlanilha(campos) => aplicar_em::<MoldePlanilha>(con, operacao, campos),
    }
}

fn aplicar_em<T: Tabela>(
    con: &Connection,
    operacao: &Operacao,
    campos: &T::Campos,
) -> Result<(), Erro> {
    let atual = ler::<T>(con, operacao.alvo)?;
    let depois = campos.sobre(
        atual.as_ref(),
        operacao.alvo,
        operacao.espaco,
        operacao.relogio.instante(),
    )?;
    depois.gravar(con)?;
    Ok(())
}

/// Anota a operacao no registro.
fn anotar(con: &Connection, operacao: &Operacao) -> Result<(), Erro> {
    let mudanca = serde_json::to_string(&operacao.mudanca).map_err(|_| Erro::OperacaoIlegivel)?;
    con.execute(
        "INSERT INTO operacao (aparelho, seq, relogio, espaco_id, alvo, mudanca)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        (
            operacao.aparelho.to_string(),
            operacao.seq,
            operacao.relogio.inteiro(),
            operacao.espaco.to_string(),
            operacao.alvo.to_string(),
            mudanca,
        ),
    )?;
    Ok(())
}

/// A operacao a partir da linha do registro; `None` se algum campo nao puder ser lido.
fn da_linha(
    aparelho: &str,
    seq: i64,
    relogio: i64,
    espaco: &str,
    alvo: &str,
    mudanca: &str,
) -> Option<Operacao> {
    Some(Operacao {
        aparelho: Id::de_texto(aparelho).ok()?,
        seq,
        relogio: Relogio::de_inteiro(relogio),
        espaco: Id::de_texto(espaco).ok()?,
        alvo: Id::de_texto(alvo).ok()?,
        mudanca: serde_json::from_str(mudanca).ok()?,
    })
}

impl Banco {
    /// O identificador deste aparelho: sorteado quando o banco foi criado, marca as operacoes feitas nele.
    ///
    /// # Errors
    /// [`Erro::Banco`] se a leitura falhar; [`Erro::OperacaoIlegivel`] se o identificador gravado estiver estragado.
    pub fn aparelho(&self) -> Result<Id, Erro> {
        aparelho(&self.con)
    }

    /// O relogio da ultima operacao do registro (daqui ou recebida), como e' guardado; 0 sem operacao. Muda a cada
    /// escrita aceita e so' nela: o backup automatico so' grava se ela mudou desde o ultimo.
    ///
    /// # Errors
    /// [`Erro::Banco`] se a leitura falhar.
    pub fn marca(&self) -> Result<i64, Erro> {
        Ok(self
            .con
            .query_row("SELECT coalesce(max(relogio), 0) FROM operacao", [], |l| {
                l.get(0)
            })?)
    }

    /// Todas as operacoes do registro, na ordem do relogio (e, no empate, do aparelho).
    ///
    /// # Errors
    /// [`Erro::Banco`] se a leitura falhar; [`Erro::OperacaoIlegivel`] se uma operacao gravada nao puder ser lida.
    pub fn operacoes(&self) -> Result<Vec<Operacao>, Erro> {
        let mut consulta = self.con.prepare(
            "SELECT aparelho, seq, relogio, espaco_id, alvo, mudanca FROM operacao
             ORDER BY relogio, aparelho",
        )?;
        let mut linhas = consulta.query([])?;
        let mut operacoes = Vec::new();
        while let Some(l) = linhas.next()? {
            let aparelho: String = l.get(0)?;
            let espaco: String = l.get(3)?;
            let alvo: String = l.get(4)?;
            let mudanca: String = l.get(5)?;
            operacoes.push(
                da_linha(&aparelho, l.get(1)?, l.get(2)?, &espaco, &alvo, &mudanca)
                    .ok_or(Erro::OperacaoIlegivel)?,
            );
        }
        Ok(operacoes)
    }

    /// Recebe operacoes feitas em outro aparelho, na ordem em que vieram, e devolve quantas eram novas. Operacao
    /// que este banco ja' tem e' pulada: receber duas vezes da' no mesmo.
    ///
    /// So' aceita o que chega em ordem: a operacao seguinte do aparelho de origem, e mais nova que tudo que este
    /// banco ja' sabe do mesmo registro. Juntar mudancas feitas ao mesmo tempo em aparelhos diferentes nao e'
    /// feito aqui; nesse caso nada e' recebido.
    ///
    /// Tambem recusa a operacao com o relogio mais de [`TOLERANCIA_DO_RELOGIO_MS`] adiante deste aparelho: o
    /// relogio das proximas operacoes parte do maior conhecido, e uma operacao do "ano
    /// 6000" prenderia ali os identificadores e as datas de criacao daqui.
    ///
    /// # Errors
    /// [`Erro::ForaDeOrdem`] se alguma operacao nao vier em ordem e [`Erro::RelogioAdiante`] se alguma vier do
    /// futuro (nos dois casos nenhuma e' recebida); [`Erro::Banco`] se as tabelas recusarem uma operacao.
    pub fn receber(&mut self, operacoes: &[Operacao]) -> Result<usize, Erro> {
        let teto = (self.relogio)().saturating_add(TOLERANCIA_DO_RELOGIO_MS);
        let tx = self
            .con
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let mut novas = 0;
        for operacao in operacoes {
            let ultima: i64 = tx.query_row(
                "SELECT coalesce(max(seq), 0) FROM operacao WHERE aparelho = ?1",
                [operacao.aparelho.to_string()],
                |l| l.get(0),
            )?;
            // a ja' recebida passa antes do teto: reentregar o mesmo lote depois de o relogio daqui recuar nao falha
            if operacao.seq <= ultima {
                continue;
            }
            if operacao.relogio.milissegundos() > teto {
                return Err(Erro::RelogioAdiante);
            }
            let ha_mais_nova = existe(
                &tx,
                "SELECT 1 FROM operacao WHERE alvo = ?1 AND relogio >= ?2",
                (operacao.alvo.to_string(), operacao.relogio.inteiro()),
            )?;
            if operacao.seq != ultima + 1 || ha_mais_nova {
                return Err(Erro::ForaDeOrdem);
            }
            aplicar(&tx, operacao)?;
            anotar(&tx, operacao)?;
            novas += 1;
        }
        tx.commit()?;
        Ok(novas)
    }
}
