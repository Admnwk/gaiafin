// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Os avisos do aplicativo do banco no celular viram itens da caixa "A confirmar".
//!
//! So' os aplicativos que quem usa ligou ([`FonteDeCaptura`]) sao lidos, cada um na conta que ele escolheu. O aviso
//! que o leitor entende vira um item pendente, nunca um lancamento: quem usa confirma, casa ou descarta. O mesmo
//! aviso de novo (a fila reenviada, ou o aviso atualizado com o mesmo texto em ate' [`MESMO_AVISO_MS`]) e'
//! reconhecido e nao entra duas vezes; o mesmo texto mais tarde e' outra compra. O item do aviso nao da' identidade de extrato ao que vira: o extrato que chegar depois casa com o
//! lancamento confirmado, ou toma o lugar do aviso ainda pendente (ver [`Banco::importar`]).

use crate::banco::{novo_id, Banco};
use crate::tabelas::{ler, listar};
use crate::Erro;
use blake2::{Blake2b256, Digest};
use fin_importa::ler_notificacao;
use fin_tipos::importar::{planejar, LinhaDoExtrato, Manual, JANELA_DO_JA_LANCADO};
use fin_tipos::{Conta, Data, Id, Instante, Invalido, Lancamento, Relogio};
use rusqlite::{Connection, OptionalExtension, Row, TransactionBehavior};
use std::fmt;

/// O maior identificador de aplicativo aceito (o do Android tem bem menos).
pub const PACOTE_MAXIMO: usize = 255;

/// O maior texto de um aviso (titulo e texto, cada um) aceito; acima disso o aviso nao e' lido.
pub const TEXTO_DO_AVISO_MAXIMO: usize = 4096;

/// O mesmo conteudo (pacote, chave, titulo e texto) reposto ate' este tanto depois e' o mesmo aviso (o aparelho
/// atualiza o aviso); depois disso e' outra compra (muito aplicativo usa a mesma chave para todo aviso).
pub const MESMO_AVISO_MS: i64 = 60_000;

/// A descricao do item quando a do aviso nao serve.
const DESCRICAO_PADRAO: &str = "Aviso do banco";

/// Um aplicativo cujos avisos sao lidos.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FonteDeCaptura {
    /// O identificador do aplicativo no aparelho.
    pub pacote: String,
    /// O espaco da conta.
    pub espaco: Id,
    /// A conta em que os avisos caem.
    pub conta: Id,
    /// O nome do aplicativo, como o aparelho mostra.
    pub rotulo: String,
    /// Desligada, os avisos dele sao ignorados (a escolha da conta fica guardada).
    pub ligada: bool,
    /// Quando mudou.
    pub alterado_em: Instante,
}

/// Um aviso recebido pelo aparelho, como o aplicativo entrega.
#[derive(Clone, PartialEq, Eq)]
pub struct Aviso {
    /// O identificador do aplicativo que avisou.
    pub pacote: String,
    /// A chave que o aparelho deu ao aviso.
    pub chave: String,
    /// Quando o aparelho mostrou o aviso.
    pub quando: Instante,
    /// O dia LOCAL de `quando` (o fuso e' do aparelho; o nucleo nao sabe dele).
    pub data: Data,
    /// O titulo.
    pub titulo: String,
    /// O texto (o maior que o aviso tiver).
    pub texto: String,
}

/// O texto do aviso pode ter nome de pessoa e valores: o `Debug` mostra so' o pacote e o dia.
impl fmt::Debug for Aviso {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Aviso")
            .field("pacote", &self.pacote)
            .field("data", &self.data)
            .finish_non_exhaustive()
    }
}

/// O que aconteceu com um lote de avisos.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ResumoDosAvisos {
    /// Viraram itens da caixa.
    pub novos: u32,
    /// Ja' tinham entrado antes.
    pub repetidos: u32,
    /// De aplicativo desligado, sem fonte, ou com a conta excluida.
    pub sem_fonte: u32,
    /// O leitor nao achou dinheiro entrando ou saindo (propaganda, compra recusada, aviso grande demais).
    pub nao_lidos: u32,
}

/// O conteudo de um aviso sem o momento: BLAKE2b-256 de pacote, chave, titulo e texto, em hexadecimal minusculo.
#[must_use]
pub fn conteudo_do_aviso(aviso: &Aviso) -> String {
    let mut h = Blake2b256::new();
    for parte in [&aviso.pacote, &aviso.chave, &aviso.titulo, &aviso.texto] {
        h.update((parte.len() as u64).to_le_bytes());
        h.update(parte.as_bytes());
    }
    h.finalize().iter().map(|b| format!("{b:02x}")).collect()
}

/// A identidade de um aviso: o conteudo e o momento. A mesma entrega de novo (a fila do aparelho reenviada) da' a
/// mesma identidade.
#[must_use]
pub fn identidade_do_aviso(aviso: &Aviso) -> String {
    format!("{}@{}", conteudo_do_aviso(aviso), aviso.quando.ms())
}

fn pacote_valido(pacote: &str) -> bool {
    !pacote.is_empty()
        && pacote.len() <= PACOTE_MAXIMO
        && pacote
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'_')
}

const SELECAO_DA_FONTE: &str =
    "SELECT pacote, espaco_id, conta_id, rotulo, ligada, alterado_em FROM fonte_de_captura";

fn fonte_da_linha(l: &Row<'_>) -> rusqlite::Result<FonteDeCaptura> {
    let id = |coluna: usize| -> rusqlite::Result<Id> {
        let texto: String = l.get(coluna)?;
        Id::de_texto(&texto).map_err(|e| {
            rusqlite::Error::FromSqlConversionFailure(
                coluna,
                rusqlite::types::Type::Text,
                Box::new(e),
            )
        })
    };
    Ok(FonteDeCaptura {
        pacote: l.get(0)?,
        espaco: id(1)?,
        conta: id(2)?,
        rotulo: l.get(3)?,
        ligada: l.get::<_, i64>(4)? == 1,
        alterado_em: Instante::de_ms(l.get(5)?),
    })
}

fn fonte(con: &Connection, pacote: &str) -> Result<Option<FonteDeCaptura>, Erro> {
    Ok(con
        .query_row(
            &format!("{SELECAO_DA_FONTE} WHERE pacote = ?1"),
            [pacote],
            fonte_da_linha,
        )
        .optional()?)
}

/// Os lancamentos vivos da conta digitados (sem identidade de extrato) a ate' a janela do dia.
fn digitados_perto(con: &Connection, conta: Id, data: Data) -> Result<Vec<Manual>, Erro> {
    let lancamentos: Vec<Lancamento> = listar(
        con,
        "conta_id = ?1 AND fitid IS NULL AND chave IS NULL AND data BETWEEN ?2 AND ?3
         ORDER BY data, id",
        (
            conta.to_string(),
            data.somar_dias(-JANELA_DO_JA_LANCADO)?.to_string(),
            data.somar_dias(JANELA_DO_JA_LANCADO)?.to_string(),
        ),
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

impl Banco {
    /// Os aplicativos que ja' tiveram a conta escolhida, ligados ou nao, pelo rotulo.
    ///
    /// # Errors
    /// [`Erro::Banco`] se a leitura falhar.
    pub fn fontes_de_captura(&self) -> Result<Vec<FonteDeCaptura>, Erro> {
        let mut consulta = self
            .con
            .prepare(&format!("{SELECAO_DA_FONTE} ORDER BY rotulo, pacote"))?;
        let fontes = consulta
            .query_map([], fonte_da_linha)?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(fontes)
    }

    /// Liga (ou desliga) um aplicativo, na conta escolhida. Guardar de novo troca a conta, o rotulo e o estado.
    ///
    /// # Errors
    /// [`Erro::Invalido`] se o pacote nao tiver a forma de um identificador de aplicativo ou o rotulo for vazio
    /// ou grande demais; [`Erro::Referencia`] se a conta nao existir ou estiver excluida.
    pub fn guardar_fonte(
        &mut self,
        pacote: &str,
        conta: Id,
        rotulo: &str,
        ligada: bool,
    ) -> Result<FonteDeCaptura, Erro> {
        if !pacote_valido(pacote) {
            return Err(Invalido::Texto.into());
        }
        let rotulo = fin_tipos::texto::nome(rotulo)?;
        let agora = (self.relogio)();
        let tx = self
            .con
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let conta: Conta = match ler::<Conta>(&tx, conta)? {
            Some(c) if !c.excluido => c,
            _ => return Err(Erro::Referencia),
        };
        tx.execute(
            "INSERT INTO fonte_de_captura (pacote, espaco_id, conta_id, rotulo, ligada, alterado_em)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)
             ON CONFLICT (pacote) DO UPDATE SET espaco_id = ?2, conta_id = ?3, rotulo = ?4, ligada = ?5,
                                                alterado_em = ?6",
            (
                pacote,
                conta.espaco.to_string(),
                conta.id.to_string(),
                &rotulo,
                i64::from(ligada),
                agora,
            ),
        )?;
        let guardada = fonte(&tx, pacote)?.ok_or(Erro::NaoEncontrado)?;
        tx.commit()?;
        Ok(guardada)
    }

    /// Recebe um lote de avisos do aparelho: cada um que o leitor entende, de aplicativo ligado, vira item pendente
    /// da caixa, na conta do aplicativo. Tudo numa transacao: o lote entra inteiro ou nada entra (quem chama so'
    /// apaga a fila do aparelho depois do `Ok`).
    ///
    /// # Errors
    /// [`Erro::Banco`] se a gravacao falhar; [`Erro::Invalido`] se o dia de um aviso nao tiver a janela de dias
    /// (data no limite do calendario).
    pub fn receber_avisos(&mut self, avisos: &[Aviso]) -> Result<ResumoDosAvisos, Erro> {
        let agora = (self.relogio)();
        let tx = self
            .con
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let mut resumo = ResumoDosAvisos::default();
        for aviso in avisos {
            let Some(fonte) = fonte(&tx, &aviso.pacote)?.filter(|f| f.ligada) else {
                resumo.sem_fonte = resumo.sem_fonte.saturating_add(1);
                continue;
            };
            if !ler::<Conta>(&tx, fonte.conta)?.is_some_and(|c| !c.excluido) {
                resumo.sem_fonte = resumo.sem_fonte.saturating_add(1);
                continue;
            }
            let identidade = identidade_do_aviso(aviso);
            let conteudo = conteudo_do_aviso(aviso);
            let quando = aviso.quando.ms();
            let ja_entrou: bool = tx.query_row(
                "SELECT EXISTS (SELECT 1 FROM captura WHERE identidade = ?1)
                     OR EXISTS (SELECT 1 FROM captura WHERE conteudo = ?2 AND quando BETWEEN ?3 AND ?4)",
                (
                    &identidade,
                    &conteudo,
                    quando.saturating_sub(MESMO_AVISO_MS),
                    quando.saturating_add(MESMO_AVISO_MS),
                ),
                |l| l.get(0),
            )?;
            if ja_entrou {
                resumo.repetidos = resumo.repetidos.saturating_add(1);
                continue;
            }
            let grande = aviso.titulo.len() > TEXTO_DO_AVISO_MAXIMO
                || aviso.texto.len() > TEXTO_DO_AVISO_MAXIMO;
            let lida = if grande {
                None
            } else {
                ler_notificacao(&aviso.titulo, &aviso.texto)
            };
            let Some(lida) = lida else {
                resumo.nao_lidos = resumo.nao_lidos.saturating_add(1);
                continue;
            };
            // A descricao que o leitor achou nao serve (vazia, grande): o dinheiro fica, com a descricao padrao.
            let descricao = match fin_tipos::texto::descricao(&lida.descricao) {
                Ok(d) if !d.is_empty() => d,
                _ => DESCRICAO_PADRAO.to_string(),
            };
            let linha = LinhaDoExtrato {
                data: aviso.data,
                valor: lida.valor,
                descricao: descricao.clone(),
                fitid: None,
            };
            // Uma linha, nenhuma vista: so' os digitados de mesmo valor perto do dia.
            let candidatos: Vec<String> = planejar(
                &[linha],
                &[],
                &digitados_perto(&tx, fonte.conta, aviso.data)?,
            )
            .into_iter()
            .flat_map(|p| p.candidatos)
            .map(|id| id.to_string())
            .collect();
            let captura = novo_id(Relogio::novo(agora, 0))?;
            tx.execute(
                "INSERT INTO captura (id, espaco_id, conta_id, pacote, identidade, conteudo, quando,
                                      recebida_em)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                (
                    captura.to_string(),
                    fonte.espaco.to_string(),
                    fonte.conta.to_string(),
                    &aviso.pacote,
                    &identidade,
                    &conteudo,
                    quando,
                    agora,
                ),
            )?;
            tx.execute(
                "INSERT INTO caixa (id, espaco_id, conta_id, captura_id, valor, data, descricao, chave,
                                    candidatos, situacao, criado_em)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, 'pendente', ?10)",
                (
                    novo_id(Relogio::novo(agora, 0))?.to_string(),
                    fonte.espaco.to_string(),
                    fonte.conta.to_string(),
                    captura.to_string(),
                    lida.valor.centavos(),
                    aviso.data.to_string(),
                    descricao,
                    format!("aviso|{identidade}"),
                    serde_json::to_string(&candidatos).map_err(|_| Erro::OperacaoIlegivel)?,
                    agora,
                ),
            )?;
            resumo.novos = resumo.novos.saturating_add(1);
        }
        tx.commit()?;
        Ok(resumo)
    }
}
