// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! As contas fixas: as ocorrencias previstas, confirmar e pular uma ocorrencia, e as fixas que o historico sugere.
//!
//! Nada e' lancado sozinho. A ocorrencia de uma conta fixa e' prevista ate' quem usa confirmar (vira lancamento)
//! ou pular; cada competencia e' resolvida uma vez so'.

use crate::banco::Banco;
use crate::tabelas::{competencia_da_regra, listar};
use crate::Erro;
use fin_tipos::texto::para_busca;
use fin_tipos::{
    CamposLancamento, CamposPulo, Competencia, Data, Dinheiro, Id, Instante, Lancamento,
    Ocorrencia, Pulo, Recorrencia, Regra,
};
use std::collections::{BTreeMap, HashSet};

/// Uma ocorrencia de conta fixa que ainda nao foi confirmada nem pulada.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Prevista {
    /// A conta fixa.
    pub recorrencia: Recorrencia,
    /// A que periodo ela se refere.
    pub competencia: Competencia,
    /// O dia em que cai.
    pub data: Data,
    /// Caiu antes do dia consultado e ainda nao foi resolvida.
    pub atrasada: bool,
}

/// Uma conta fixa que o historico sugere: o mesmo lancamento, na mesma conta, quase no mesmo dia e com quase o
/// mesmo valor, em varios meses seguidos.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sugestao {
    /// A conta.
    pub conta: Id,
    /// A categoria do lancamento mais recente.
    pub categoria: Option<Id>,
    /// A descricao do lancamento mais recente.
    pub descricao: String,
    /// O valor do lancamento mais recente.
    pub valor: Dinheiro,
    /// O dia do mes do lancamento mais recente.
    pub dia: u8,
    /// A data do lancamento mais recente: a conta fixa que nascer da sugestao comeca no mes seguinte a ele.
    pub ultima: Data,
    /// Em quantos dos ultimos meses ela apareceu.
    pub meses: u8,
}

impl Sugestao {
    /// Quantos meses sao olhados, contando o do dia consultado.
    pub const JANELA_MESES: i32 = 4;
    /// Em quantos desses meses o lancamento tem de aparecer.
    pub const MESES_MINIMOS: usize = 3;
    /// A maior distancia, em dias do mes, entre as ocorrencias.
    pub const FOLGA_DIAS: u8 = 5;
    /// A maior diferenca de valor para a mediana, em por cento.
    pub const FOLGA_VALOR_PCT: i64 = 15;
}

impl Banco {
    /// As contas fixas vivas do espaco, da mais antiga para a mais nova.
    ///
    /// # Errors
    /// [`Erro::Banco`] se a leitura falhar.
    pub fn recorrencias(&self, espaco: Id) -> Result<Vec<Recorrencia>, Erro> {
        listar(
            &self.con,
            "espaco_id = ?1 ORDER BY id",
            [espaco.to_string()],
        )
    }

    /// As ocorrencias das contas fixas do espaco entre as duas datas (as duas entram) que ainda nao foram
    /// confirmadas nem puladas, por data; `hoje` marca as atrasadas. O que caiu antes de a conta fixa ser
    /// cadastrada nao entra: quem cadastra o aluguel com inicio em 2020 nao passa a dever os anos que ja' pagou.
    /// Fora isso cada atrasada fica ate' ser confirmada ou pulada, sem prazo: resolver a de novembro nao diz nada sobre
    /// a de outubro.
    ///
    /// # Errors
    /// [`Erro::Banco`] se a leitura falhar.
    pub fn previstas(
        &self,
        espaco: Id,
        de: Data,
        ate: Data,
        hoje: Data,
    ) -> Result<Vec<Prevista>, Erro> {
        let mut previstas = Vec::new();
        for recorrencia in self.recorrencias(espaco)? {
            let resolvidas = self.competencias_resolvidas(recorrencia.id)?;
            let de = de.max(dia_em_que_nasceu(&recorrencia, hoje));
            let regra = recorrencia.regra();
            // `ocorrencias` para em `Regra::OCORRENCIAS_MAXIMAS`, da mais antiga para a frente: lote cheio, o proximo
            // comeca no dia seguinte ao ultimo, ate' `ate` (a semanal de 20 anos sem resposta nao esconde o presente)
            let mut desde = de;
            loop {
                let lote = regra.ocorrencias(desde, ate)?;
                let seguinte = match lote.last() {
                    Some(ultima)
                        if lote.len() >= Regra::OCORRENCIAS_MAXIMAS && ultima.data < ate =>
                    {
                        Some(ultima.data.somar_dias(1)?)
                    }
                    _ => None,
                };
                for ocorrencia in lote {
                    if resolvidas.contains(&ocorrencia.competencia.to_string()) {
                        continue;
                    }
                    previstas.push(Prevista {
                        recorrencia: recorrencia.clone(),
                        competencia: ocorrencia.competencia,
                        data: ocorrencia.data,
                        atrasada: ocorrencia.data < hoje,
                    });
                }
                match seguinte {
                    Some(dia) => desde = dia,
                    None => break,
                }
            }
        }
        previstas.sort_by_key(|p| (p.data, p.recorrencia.id));
        Ok(previstas)
    }

    /// As competencias da conta fixa ja' confirmadas por lancamento vivo ou puladas.
    fn competencias_resolvidas(&self, recorrencia: Id) -> Result<HashSet<String>, Erro> {
        let mut consulta = self.con.prepare(
            "SELECT competencia FROM lancamento
             WHERE recorrencia_id = ?1 AND excluido = 0 AND competencia IS NOT NULL
             UNION
             SELECT competencia FROM pulo WHERE recorrencia_id = ?1 AND excluido = 0",
        )?;
        let linhas = consulta.query_map([recorrencia.to_string()], |l| l.get::<_, String>(0))?;
        Ok(linhas.collect::<rusqlite::Result<HashSet<String>>>()?)
    }

    /// Confirma a ocorrencia da competencia: cria o lancamento com a conta, a categoria, o valor, a descricao e a
    /// data da conta fixa, trocados pelo que vier em `ajuste` (o valor da conta de luz muda todo mes).
    ///
    /// # Errors
    /// [`Erro::NaoEncontrado`] se a conta fixa nao existir ou estiver excluida; [`Erro::Competencia`] se ela nao
    /// tiver a competencia; [`Erro::JaResolvida`] se a competencia ja' foi confirmada ou pulada; os mesmos erros
    /// de [`Banco::criar`].
    pub fn confirmar(
        &mut self,
        recorrencia: Id,
        competencia: Competencia,
        ajuste: CamposLancamento,
    ) -> Result<Lancamento, Erro> {
        let fixa: Recorrencia = self.obter(recorrencia)?;
        let ocorrencia = fixa
            .regra()
            .ocorrencia(competencia)
            .ok_or(Erro::Competencia)?;
        let campos = CamposLancamento {
            conta: Some(ajuste.conta.unwrap_or(fixa.conta)),
            categoria: Some(ajuste.categoria.unwrap_or(fixa.categoria)),
            valor: Some(ajuste.valor.unwrap_or(fixa.valor)),
            data: Some(ajuste.data.unwrap_or(ocorrencia.data)),
            descricao: Some(ajuste.descricao.unwrap_or_else(|| fixa.descricao.clone())),
            fatura: ajuste.fatura,
            recorrencia: Some(fixa.id),
            competencia: Some(competencia),
            ..CamposLancamento::default()
        };
        self.criar(fixa.espaco, campos)
    }

    /// Pula a ocorrencia da competencia: ela sai das previstas. Excluir o pulo a traz de volta.
    ///
    /// # Errors
    /// [`Erro::Referencia`] se a conta fixa nao existir viva; [`Erro::Competencia`] se ela nao tiver a
    /// competencia; [`Erro::JaResolvida`] se a competencia ja' foi confirmada ou pulada.
    pub fn pular(&mut self, recorrencia: Id, competencia: Competencia) -> Result<Pulo, Erro> {
        let fixa: Recorrencia = self.obter(recorrencia)?;
        competencia_da_regra(&fixa, competencia)?;
        self.criar(
            fixa.espaco,
            CamposPulo {
                recorrencia: Some(fixa.id),
                competencia: Some(competencia),
                ..CamposPulo::default()
            },
        )
    }

    /// As contas fixas que o historico do espaco sugere no dia `hoje`: o mesmo lancamento (mesma conta e mesma
    /// descricao, sem ligar para acento e maiuscula) em pelo menos [`Sugestao::MESES_MINIMOS`] dos ultimos
    /// [`Sugestao::JANELA_MESES`] meses, com os dias a no maximo [`Sugestao::FOLGA_DIAS`] um do outro e cada valor
    /// a no maximo [`Sugestao::FOLGA_VALOR_PCT`] por cento da mediana. Fica de fora o que ja' tem conta fixa viva
    /// com a mesma conta e a mesma descricao, o que confirma conta fixa e o que e' parcela. Do maior valor para o
    /// menor.
    ///
    /// # Errors
    /// [`Erro::Banco`] se a leitura falhar.
    pub fn sugestoes(&self, espaco: Id, hoje: Data) -> Result<Vec<Sugestao>, Erro> {
        let desde = hoje
            .mes_inteiro()
            .somar(1 - Sugestao::JANELA_MESES)?
            .primeiro_dia();
        let lancamentos: Vec<Lancamento> = listar(
            &self.con,
            "espaco_id = ?1 AND data BETWEEN ?2 AND ?3 AND descricao <> ''
             AND recorrencia_id IS NULL AND grupo_id IS NULL ORDER BY data, id",
            (espaco.to_string(), desde.to_string(), hoje.to_string()),
        )?;
        let ja_fixas: HashSet<(Id, String)> = self
            .recorrencias(espaco)?
            .into_iter()
            .map(|r| (r.conta, para_busca(&r.descricao)))
            .collect();
        // por conta e descricao, o ultimo lancamento de cada mes
        let mut grupos: BTreeMap<(Id, String), BTreeMap<fin_tipos::Mes, Lancamento>> =
            BTreeMap::new();
        for l in lancamentos {
            let chave = (l.conta, para_busca(&l.descricao));
            if ja_fixas.contains(&chave) {
                continue;
            }
            grupos
                .entry(chave)
                .or_default()
                .insert(l.data.mes_inteiro(), l);
        }
        let mut sugestoes: Vec<Sugestao> = grupos
            .into_values()
            .filter_map(|por_mes| sugerir(por_mes.into_values().collect()))
            .collect();
        sugestoes.sort_by(|a, b| {
            b.valor
                .centavos()
                .abs()
                .cmp(&a.valor.centavos().abs())
                .then_with(|| a.descricao.cmp(&b.descricao))
        });
        Ok(sugestoes)
    }
}

/// A sugestao tirada de um lancamento por mes (do mais antigo para o mais novo), se eles parecerem uma conta fixa.
fn sugerir(mensais: Vec<Lancamento>) -> Option<Sugestao> {
    let ultimo = mensais.last()?;
    if mensais.len() < Sugestao::MESES_MINIMOS {
        return None;
    }
    // o sinal pelo centavo: valor zero nao existe (`Invalido::ValorZero`), e `>`/`>=` contra zero dariam mutante
    // equivalente
    let entrada = ultimo.valor.centavos().is_positive();
    if mensais
        .iter()
        .any(|l| l.valor.centavos().is_positive() != entrada)
    {
        return None;
    }
    // o dia conta em volta do mes: 28, 30 e 2 estao a 5 dias (a conta que vence no fim do mes e' paga no comeco
    // do seguinte). O menor arco que cobre os dias e' a volta inteira menos o maior vao entre dois vizinhos.
    const VOLTA: u8 = 31;
    let mut dias: Vec<u8> = mensais.iter().map(|l| l.data.dia()).collect();
    dias.sort_unstable();
    let virada = dias.first()? + VOLTA - dias.last()?;
    let maior_vao = dias
        .windows(2)
        .map(|par| par[1] - par[0])
        .chain([virada])
        .max()?;
    if VOLTA - maior_vao > Sugestao::FOLGA_DIAS {
        return None;
    }
    let mut valores: Vec<i64> = mensais.iter().map(|l| l.valor.centavos().abs()).collect();
    valores.sort_unstable();
    let mediana = valores[(valores.len() - 1) / 2];
    if valores
        .iter()
        .any(|v| (v - mediana).abs() * 100 > Sugestao::FOLGA_VALOR_PCT * mediana)
    {
        return None;
    }
    Some(Sugestao {
        conta: ultimo.conta,
        categoria: ultimo.categoria,
        descricao: ultimo.descricao.clone(),
        valor: ultimo.valor,
        dia: ultimo.data.dia(),
        ultima: ultimo.data,
        meses: u8::try_from(mensais.len()).ok()?,
    })
}

const MS_POR_DIA: i64 = 86_400_000;

/// O dia em que a conta fixa foi cadastrada, menos um: o instante nao tem fuso, e um dia de folga cobre qualquer fuso
/// (na duvida, uma ocorrencia a mais aparece para confirmar ou pular, nunca uma a menos). Cadastro depois de `hoje` e'
/// de um relogio que estava adiantado: nao diz quando foi.
fn vespera_do_cadastro(recorrencia: &Recorrencia, hoje: Data) -> Option<Data> {
    let quando = recorrencia.cadastro.unwrap_or(recorrencia.criado_em);
    Data::de_dias_corridos(quando.ms().div_euclid(MS_POR_DIA) - 1)
        .ok()
        .filter(|vespera| *vespera <= hoje)
}

/// Desde que dia a conta fixa conta; sem um cadastro que sirva, desde o inicio dela.
fn dia_em_que_nasceu(recorrencia: &Recorrencia, hoje: Data) -> Data {
    vespera_do_cadastro(recorrencia, hoje).unwrap_or(recorrencia.inicio) // CALADO-OK: sem um dia que sirva a fixa vale desde o inicio, e as previstas a mais aparecem na agenda
}

/// O cadastro que a conta fixa passa a ter quando a mesma repeticao troca de dia (ou de mes, na anual), se o de agora
/// nao servir mais. O corte do cadastro e' por dia, e o que e' devido e' por competencia: adiantado o vencimento, a
/// primeira devida cairia antes do corte e sumiria; atrasado, a que ja' estava paga antes do cadastro viraria atrasada.
/// A paga que com o dia novo vence de ontem em diante aparece, como na conta fixa cadastrada agora: o nucleo nao sabe o
/// fuso de quem usa, e na duvida uma a mais, que se pula, nunca uma a menos.
pub(crate) fn cadastro_com_o_dia_novo(
    antes: &Recorrencia,
    nova: &Regra,
    agora: Instante,
) -> Result<Option<Instante>, Erro> {
    let hoje = Data::de_dias_corridos(agora.ms().div_euclid(MS_POR_DIA))?;
    let Some(corte) = vespera_do_cadastro(antes, hoje) else {
        return Ok(None);
    };
    let regra = antes.regra();
    let dia_novo = |o: &Ocorrencia| nova.ocorrencia(o.competencia).map(|nova| nova.data);
    // a primeira devida pode ainda nao ter vencido; o maior passo e' de 12 anos
    let devida = regra
        .ocorrencias(corte, corte.somar_meses(13 * 12)?)?
        .first()
        .and_then(dia_novo)
        .filter(|dia| *dia < corte);
    // `hoje` e' em UTC, e o de quem usa pode ser a vespera: o corte que passasse dele seria o de um relogio adiantado, e a
    // conta fixa voltaria a valer desde o inicio
    let ontem = hoje.somar_dias(-1)?;
    let paga = regra
        .ocorrencias(regra.inicio, corte.somar_dias(-1)?)?
        .last()
        .and_then(dia_novo)
        .filter(|dia| *dia >= corte && *dia < ontem);
    let corte_novo = match (devida, paga) {
        (Some(dia), _) => dia,
        (None, Some(dia)) => dia.somar_dias(1)?,
        (None, None) => return Ok(None),
    };
    Ok(Some(Instante::de_ms(
        (corte_novo.dias_corridos() + 1) * MS_POR_DIA,
    )))
}
