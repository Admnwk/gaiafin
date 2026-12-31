// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Importar arquivo do banco: ler o arquivo, levar as linhas para a caixa "A confirmar" e resolver a caixa.
//!
//! O aplicativo guarda os bytes do arquivo entre a leitura e a importacao; a ponte nao guarda nada: le de novo ao
//! importar (a leitura e' a mesma para os mesmos bytes e o mesmo molde).

use super::{
    com_a_sessao, com_banco, data_de, id_de, id_opcional, lido, mes_de, mudou, se_mudou, Falha,
    Movimento,
};
use fin_core::tipos::{self, Dinheiro};
use fin_core::{Erro, Formato};
use fin_importa as leitor;

// ---------------------------------------------------------------- o arquivo lido

/// De que tipo e' o arquivo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FormatoDoArquivo {
    /// Extrato OFX.
    Ofx,
    /// Planilha (CSV).
    Planilha,
}

impl From<FormatoDoArquivo> for Formato {
    fn from(f: FormatoDoArquivo) -> Self {
        match f {
            FormatoDoArquivo::Ofx => Self::Ofx,
            FormatoDoArquivo::Planilha => Self::Planilha,
        }
    }
}

impl From<Formato> for FormatoDoArquivo {
    fn from(f: Formato) -> Self {
        match f {
            Formato::Ofx => Self::Ofx,
            Formato::Planilha => Self::Planilha,
        }
    }
}

/// O tipo da conta segundo o arquivo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TipoNoArquivo {
    /// Conta corrente.
    Corrente,
    /// Poupanca.
    Poupanca,
    /// Cartao de credito.
    Cartao,
    /// Outro tipo que o arquivo nomeia.
    Outra,
    /// O arquivo nao diz (toda planilha).
    Desconhecida,
}

impl From<leitor::TipoNoArquivo> for TipoNoArquivo {
    fn from(t: leitor::TipoNoArquivo) -> Self {
        match t {
            leitor::TipoNoArquivo::Corrente => Self::Corrente,
            leitor::TipoNoArquivo::Poupanca => Self::Poupanca,
            leitor::TipoNoArquivo::Cartao => Self::Cartao,
            leitor::TipoNoArquivo::Outra => Self::Outra,
            leitor::TipoNoArquivo::Desconhecida => Self::Desconhecida,
        }
    }
}

/// Por que uma linha nao foi lida.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MotivoDaNaoLida {
    /// A data falta ou nao existe.
    Data,
    /// O valor falta ou esta' ilegivel.
    Valor,
    /// O valor e' zero.
    ValorZero,
    /// E' uma linha de saldo, nao um lancamento.
    Saldo,
    /// A linha nao tem as colunas que o molde pede.
    Colunas,
    /// O valor da linha esta' em outra moeda.
    Moeda,
}

impl From<leitor::Motivo> for MotivoDaNaoLida {
    fn from(m: leitor::Motivo) -> Self {
        match m {
            leitor::Motivo::Data => Self::Data,
            leitor::Motivo::Valor => Self::Valor,
            leitor::Motivo::ValorZero => Self::ValorZero,
            leitor::Motivo::Saldo => Self::Saldo,
            leitor::Motivo::Colunas => Self::Colunas,
            leitor::Motivo::Moeda => Self::Moeda,
        }
    }
}

/// Uma linha que ficou de fora, com o texto como veio no arquivo.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NaoLida {
    /// No OFX, a ordem da transacao; na planilha, a linha do arquivo.
    pub onde: u32,
    /// Por que ficou de fora.
    pub motivo: MotivoDaNaoLida,
    /// O trecho do arquivo, cru.
    pub texto: String,
}

impl From<leitor::NaoLida> for NaoLida {
    fn from(n: leitor::NaoLida) -> Self {
        Self {
            onde: n.onde,
            motivo: n.motivo.into(),
            texto: n.texto,
        }
    }
}

/// O que o arquivo avisa sem impedir a leitura.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TipoDeAviso {
    /// Transacoes do OFX sem fechamento, lidas ate' a seguinte.
    SemFechamento,
    /// Descricoes cortadas no tamanho maximo.
    DescricaoCortada,
    /// Contas com o saldo ilegivel (o saldo fica de fora).
    SaldoIlegivel,
}

/// Um aviso da leitura e quantas vezes ele aconteceu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AvisoDaLeitura {
    /// O que aconteceu.
    pub tipo: TipoDeAviso,
    /// Quantas vezes.
    pub quantas: u32,
}

impl From<leitor::Aviso> for AvisoDaLeitura {
    fn from(a: leitor::Aviso) -> Self {
        let (tipo, quantas) = match a {
            leitor::Aviso::SemFechamento(n) => (TipoDeAviso::SemFechamento, n),
            leitor::Aviso::DescricaoCortada(n) => (TipoDeAviso::DescricaoCortada, n),
            leitor::Aviso::SaldoIlegivel(n) => (TipoDeAviso::SaldoIlegivel, n),
        };
        Self { tipo, quantas }
    }
}

/// Uma conta do arquivo.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ContaNoArquivo {
    /// O codigo do banco, quando o arquivo traz.
    pub banco: Option<String>,
    /// O numero da conta no banco, quando o arquivo traz.
    pub numero: Option<String>,
    /// O tipo segundo o arquivo.
    pub tipo: TipoNoArquivo,
    /// A moeda dos valores, quando o arquivo diz que nao e' o real: importar pede [`DestinoDaConta::como_reais`].
    pub moeda: Option<String>,
    /// O saldo informado, em centavos.
    pub saldo: Option<i64>,
    /// O dia do saldo, `AAAA-MM-DD`.
    pub saldo_em: Option<String>,
    /// Quantas linhas foram lidas.
    pub linhas: u32,
    /// O dia da primeira linha (a mais antiga), `AAAA-MM-DD`.
    pub de: Option<String>,
    /// O dia da ultima linha (a mais nova), `AAAA-MM-DD`.
    pub ate: Option<String>,
    /// A conta do app que lembra este numero do banco.
    pub conta_lembrada: Option<String>,
}

/// Onde esta' cada coisa na planilha (colunas a partir de 0). O valor vem numa coluna (`coluna_valor`) ou em
/// duas (`coluna_debito` e `coluna_credito`), nunca nos dois jeitos.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MoldeDaPlanilha {
    /// O separador dos campos (um caractere).
    pub separador: String,
    /// Os centavos vem depois da virgula (`1.234,56`); senao, do ponto.
    pub decimal_virgula: bool,
    /// A data e' `AAAA-MM-DD`; senao, `DD/MM/AAAA`.
    pub data_ano_primeiro: bool,
    /// A linha do cabecalho; vazio = sem cabecalho.
    pub cabecalho: Option<u32>,
    /// A coluna da data.
    pub coluna_data: u32,
    /// As colunas que formam a descricao.
    pub colunas_descricao: Vec<u32>,
    /// A coluna do valor com o sinal.
    pub coluna_valor: Option<u32>,
    /// A coluna das saidas.
    pub coluna_debito: Option<u32>,
    /// A coluna das entradas.
    pub coluna_credito: Option<u32>,
    /// A coluna do numero do documento.
    pub coluna_numero: Option<u32>,
    /// A coluna que identifica a linha no banco.
    pub coluna_fitid: Option<u32>,
    /// A saida vem positiva (fatura de cartao): troca o sinal.
    pub inverter: bool,
}

impl From<leitor::Molde> for MoldeDaPlanilha {
    fn from(m: leitor::Molde) -> Self {
        let (coluna_valor, coluna_debito, coluna_credito) = match m.valor {
            leitor::ColunaDeValor::Uma(c) => (Some(c), None, None),
            leitor::ColunaDeValor::DebitoCredito { debito, credito } => {
                (None, Some(debito), Some(credito))
            }
        };
        Self {
            separador: m.separador.to_string(),
            decimal_virgula: m.decimal == leitor::Decimal::Virgula,
            data_ano_primeiro: m.data == leitor::FormatoDeData::AnoMesDia,
            cabecalho: m.cabecalho,
            coluna_data: m.coluna_data,
            colunas_descricao: m.colunas_descricao,
            coluna_valor,
            coluna_debito,
            coluna_credito,
            coluna_numero: m.coluna_numero,
            coluna_fitid: m.coluna_fitid,
            inverter: m.inverter,
        }
    }
}

impl TryFrom<MoldeDaPlanilha> for leitor::Molde {
    type Error = Erro;

    fn try_from(m: MoldeDaPlanilha) -> Result<Self, Erro> {
        let mut letras = m.separador.chars();
        let (Some(separador), None) = (letras.next(), letras.next()) else {
            return Err(Erro::MoldeInvalido);
        };
        let valor = match (m.coluna_valor, m.coluna_debito, m.coluna_credito) {
            (Some(c), None, None) => leitor::ColunaDeValor::Uma(c),
            (None, Some(debito), Some(credito)) => {
                leitor::ColunaDeValor::DebitoCredito { debito, credito }
            }
            _ => return Err(Erro::MoldeInvalido),
        };
        Ok(Self {
            separador,
            decimal: if m.decimal_virgula {
                leitor::Decimal::Virgula
            } else {
                leitor::Decimal::Ponto
            },
            data: if m.data_ano_primeiro {
                leitor::FormatoDeData::AnoMesDia
            } else {
                leitor::FormatoDeData::DiaMesAno
            },
            cabecalho: m.cabecalho,
            coluna_data: m.coluna_data,
            colunas_descricao: m.colunas_descricao,
            valor,
            coluna_numero: m.coluna_numero,
            coluna_fitid: m.coluna_fitid,
            inverter: m.inverter,
        })
    }
}

/// A planilha: o cabecalho, as primeiras linhas e o molde em uso.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlanilhaLida {
    /// A assinatura do cabecalho (o molde fica lembrado por ela).
    pub assinatura: String,
    /// Os nomes das colunas.
    pub campos: Vec<String>,
    /// As primeiras linhas de dados, campo a campo.
    pub amostra: Vec<Vec<String>>,
    /// O molde com que as linhas foram lidas.
    pub molde: MoldeDaPlanilha,
    /// De onde veio o molde.
    pub origem: OrigemDoMolde,
}

/// De onde veio o molde da leitura.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OrigemDoMolde {
    /// O aplicativo mandou (quem usa mapeou as colunas).
    Escolhido,
    /// Guardado da ultima planilha com o mesmo cabecalho.
    Lembrado,
    /// O palpite do leitor: quem usa confere antes de importar.
    Palpite,
}

/// Um arquivo ja' importado.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResumoDaImportacao {
    /// O identificador da importacao.
    pub id: String,
    /// A conta em que as linhas entraram.
    pub conta: String,
    /// De que tipo era o arquivo.
    pub formato: FormatoDoArquivo,
    /// Quando, em milissegundos desde 1970 (UTC).
    pub quando_ms: i64,
    /// Linhas lidas para esta conta.
    pub lidas: u32,
    /// As que foram para a caixa.
    pub novas: u32,
    /// As que ja' estavam la'.
    pub repetidas: u32,
    /// As que o banco mandou com outra identidade (contadas como ja' vistas).
    pub instaveis: u32,
    /// Os avisos do banco ainda pendentes que as linhas novas substituiram (o mesmo gasto, agora pelo extrato).
    pub substituidas: u32,
    /// O que o leitor nao leu.
    pub nao_lidas: Vec<NaoLida>,
}

impl From<fin_core::Importacao> for ResumoDaImportacao {
    fn from(i: fin_core::Importacao) -> Self {
        Self {
            id: i.id.to_string(),
            conta: i.conta.to_string(),
            formato: i.formato.into(),
            quando_ms: i.quando.ms(),
            lidas: i.lidas,
            novas: i.novas,
            repetidas: i.repetidas,
            instaveis: i.instaveis,
            substituidas: i.substituidas,
            nao_lidas: i.nao_lidas.into_iter().map(NaoLida::from).collect(),
        }
    }
}

/// O arquivo lido, antes de importar.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArquivoLido {
    /// De que tipo e' o arquivo.
    pub formato: FormatoDoArquivo,
    /// As contas do arquivo (a planilha tem uma).
    pub contas: Vec<ContaNoArquivo>,
    /// O que o leitor nao leu.
    pub nao_lidas: Vec<NaoLida>,
    /// Os avisos.
    pub avisos: Vec<AvisoDaLeitura>,
    /// So' na planilha: o cabecalho, a amostra e o molde.
    pub planilha: Option<PlanilhaLida>,
    /// As vezes em que este mesmo arquivo ja' foi importado no espaco, da mais nova para a mais antiga.
    pub ja_importado: Vec<ResumoDaImportacao>,
}

/// A leitura do arquivo, com o molde em uso quando e' planilha.
struct Lido {
    formato: FormatoDoArquivo,
    leitura: leitor::Leitura,
    planilha: Option<PlanilhaLida>,
}

fn erro_de_leitura(e: leitor::ErroDeLeitura) -> Falha {
    // o tamanho ja' foi conferido em `ler`, antes do palpite (que so' diz "nao e' planilha" para o grande)
    match e {
        leitor::ErroDeLeitura::MoldeInvalido => Erro::MoldeInvalido.into(),
        _ => Falha::da_ponte("importar.nao_e_extrato"),
    }
}

/// Le os bytes: OFX pelo conteudo; senao planilha, com o molde mandado, o lembrado pelo cabecalho ou o palpite.
fn ler(
    banco: &fin_core::banco::Banco,
    espaco: tipos::Id,
    bytes: &[u8],
    molde: Option<MoldeDaPlanilha>,
) -> Result<Lido, Falha> {
    if bytes.len() > leitor::ARQUIVO_MAXIMO {
        return Err(Falha::da_ponte("importar.grande"));
    }
    if leitor::e_ofx(bytes) {
        return Ok(Lido {
            formato: FormatoDoArquivo::Ofx,
            leitura: leitor::ler_ofx(bytes).map_err(erro_de_leitura)?,
            planilha: None,
        });
    }
    let sugestao =
        leitor::adivinhar_molde(bytes).ok_or_else(|| Falha::da_ponte("importar.nao_e_extrato"))?;
    let assinatura = leitor::assinatura(&sugestao.campos);
    let (usado, origem) = match molde {
        Some(m) => (leitor::Molde::try_from(m)?, OrigemDoMolde::Escolhido),
        None => match banco.molde_da_planilha(espaco, &assinatura)? {
            Some(m) => (m, OrigemDoMolde::Lembrado),
            None => (sugestao.molde, OrigemDoMolde::Palpite),
        },
    };
    let leitura = leitor::ler_csv(bytes, &usado).map_err(erro_de_leitura)?;
    Ok(Lido {
        formato: FormatoDoArquivo::Planilha,
        leitura,
        planilha: Some(PlanilhaLida {
            assinatura,
            campos: sugestao.campos,
            amostra: sugestao.amostra,
            molde: usado.into(),
            origem,
        }),
    })
}

/// Le o arquivo sem gravar nada: as contas dele (com a conta do app que lembra cada numero), o que ficou de fora,
/// os avisos, o molde da planilha e se o mesmo arquivo ja' entrou. `molde` vazio usa o lembrado pelo cabecalho ou
/// o palpite.
///
/// # Errors
/// `importar.nao_e_extrato` se nao for OFX nem planilha de extrato; `importar.grande` se passar do tamanho
/// aceito; `importar.molde` se o molde nao servir; ou a [`Falha`] com o codigo do erro do nucleo.
pub fn ler_arquivo(
    espaco: String,
    bytes: Vec<u8>,
    molde: Option<MoldeDaPlanilha>,
) -> Result<ArquivoLido, Falha> {
    com_a_sessao(|banco| {
        let espaco = id_de(&espaco)?;
        let lido = ler(banco, espaco, &bytes, molde)?;
        let mut contas = Vec::with_capacity(lido.leitura.contas.len());
        for c in lido.leitura.contas {
            let conta_lembrada = match c.conta.as_deref() {
                Some(numero) => banco
                    .conta_do_banco(espaco, numero)?
                    .map(|c| c.id.to_string()),
                None => None,
            };
            contas.push(ContaNoArquivo {
                banco: c.banco,
                numero: c.conta,
                tipo: c.tipo.into(),
                moeda: c.moeda,
                saldo: c.saldo.map(|s| s.valor.centavos()),
                saldo_em: c.saldo.map(|s| s.data.to_string()),
                linhas: contagem(c.linhas.len()),
                de: c.linhas.iter().map(|l| l.data).min().map(|d| d.to_string()),
                ate: c.linhas.iter().map(|l| l.data).max().map(|d| d.to_string()),
                conta_lembrada,
            });
        }
        Ok(ArquivoLido {
            formato: lido.formato,
            contas,
            nao_lidas: lido
                .leitura
                .nao_lidas
                .into_iter()
                .map(NaoLida::from)
                .collect(),
            avisos: lido
                .leitura
                .avisos
                .into_iter()
                .map(AvisoDaLeitura::from)
                .collect(),
            planilha: lido.planilha,
            ja_importado: banco
                .importacoes_do_arquivo(espaco, &bytes)?
                .into_iter()
                .map(ResumoDaImportacao::from)
                .collect(),
        })
    })
}

/// O tamanho como `u32` (uma lista do aplicativo nunca chega perto do limite).
fn contagem(n: usize) -> u32 {
    u32::try_from(n).unwrap_or(u32::MAX)
}

// ---------------------------------------------------------------- importar

/// Em que conta do app entram as linhas de uma conta do arquivo.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DestinoDaConta {
    /// A posicao da conta em [`ArquivoLido::contas`].
    pub indice: u32,
    /// A conta do app.
    pub conta: String,
    /// Quem usa sabe que o arquivo diz outra moeda e quer os numeros como reais, sem conversao.
    pub como_reais: bool,
}

/// Importa as contas escolhidas do arquivo: le os bytes de novo com o mesmo molde, leva as linhas novas de cada
/// conta para a caixa e devolve um resumo por conta, na ordem de `destinos`. A conta do app passa a lembrar o
/// numero da conta do banco e a planilha passa a lembrar o molde. O que o leitor nao leu fica no resumo da
/// primeira conta. Cada conta entra numa transacao: se a segunda falha, a primeira ja' entrou (importar de novo
/// so' a conta como repetida).
///
/// # Errors
/// `importar.destino` sem destino, com conta do arquivo que nao existe ou repetida; `importar.moeda` se a conta do
/// arquivo e' de outra moeda e o destino nao diz [`DestinoDaConta::como_reais`]; os de [`ler_arquivo`]; ou a
/// [`Falha`] com o codigo do erro do nucleo.
pub fn importar_arquivo(
    espaco: String,
    bytes: Vec<u8>,
    molde: Option<MoldeDaPlanilha>,
    destinos: Vec<DestinoDaConta>,
) -> Result<Vec<ResumoDaImportacao>, Falha> {
    com_a_sessao(|banco| {
        let espaco = id_de(&espaco)?;
        let lido = ler(banco, espaco, &bytes, molde)?;
        let mut escolhidas = Vec::with_capacity(destinos.len());
        for d in &destinos {
            let indice = usize::try_from(d.indice).unwrap_or(usize::MAX);
            let ja = escolhidas.iter().any(|(i, _)| *i == indice);
            if ja || indice >= lido.leitura.contas.len() {
                return Err(Falha::da_ponte("importar.destino"));
            }
            if lido.leitura.contas[indice].moeda.is_some() && !d.como_reais {
                return Err(Falha::da_ponte("importar.moeda"));
            }
            escolhidas.push((indice, id_de(&d.conta)?));
        }
        if escolhidas.is_empty() {
            return Err(Falha::da_ponte("importar.destino"));
        }
        let nao_lidas = lido.leitura.nao_lidas;
        let mut resumos = Vec::with_capacity(escolhidas.len());
        for (vez, (indice, conta)) in escolhidas.into_iter().enumerate() {
            let do_arquivo = &lido.leitura.contas[indice];
            let feita = banco.importar(
                espaco,
                conta,
                lido.formato.into(),
                &bytes,
                &do_arquivo.linhas,
                if vez == 0 { &nao_lidas } else { &[] },
            )?;
            if let Some(numero) = do_arquivo.conta.as_deref().filter(|n| !n.trim().is_empty()) {
                let lembrada = banco.conta_do_banco(espaco, numero)?;
                if lembrada.map(|c| c.id) != Some(conta) {
                    banco.lembrar_conta(conta, numero)?;
                }
            }
            resumos.push(feita.into());
        }
        if let Some(planilha) = lido.planilha {
            let molde = leitor::Molde::try_from(planilha.molde)?;
            if banco
                .molde_da_planilha(espaco, &planilha.assinatura)?
                .as_ref()
                != Some(&molde)
            {
                banco.guardar_molde(espaco, &planilha.assinatura, &molde)?;
            }
        }
        Ok(resumos)
    })
}

// ---------------------------------------------------------------- a caixa "A confirmar"

/// De onde veio o item da caixa.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OrigemDoItem {
    /// Uma linha do extrato importado.
    Extrato,
    /// Um aviso do aplicativo do banco no celular.
    Aviso,
}

/// Uma linha importada (ou um aviso do banco) esperando quem usa confirmar, casar ou descartar.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ItemDaCaixa {
    /// O identificador do item.
    pub id: String,
    /// A conta em que a linha entrou.
    pub conta: String,
    /// De onde veio.
    pub origem: OrigemDoItem,
    /// A importacao que trouxe a linha, se veio do extrato.
    pub importacao: Option<String>,
    /// O dia, `AAAA-MM-DD`.
    pub data: String,
    /// O valor em centavos: negativo e' saida.
    pub valor: i64,
    /// O texto do banco.
    pub descricao: String,
    /// A categoria que as regras sugerem agora.
    pub categoria: Option<String>,
    /// "Ja' lancado?": os lancamentos que podem ser esta linha, o mais provavel primeiro.
    pub candidatos: Vec<Movimento>,
    /// So' no aviso: as linhas pendentes do extrato da mesma conta que podem ser o mesmo gasto, a mais provavel
    /// primeiro (ver [`juntar_ao_extrato`]).
    pub no_extrato: Vec<ParNaCaixa>,
    /// O banco ja' mandou, com o mesmo numero, o que pode ser esta linha em outro dia ou com outro valor.
    pub outro_valor: Option<ValorDeAntes>,
    /// As transferencias ja' feitas que podem ser esta linha (esta conta do lado da linha, esse lado sem extrato,
    /// o valor da linha sem sinal, ate' 3 dias), a mais perto primeiro.
    pub transferencias: Vec<Movimento>,
    /// Os itens pendentes de outra conta que podem ser o outro lado desta linha (valor oposto, ate' 3 dias), o
    /// mais perto primeiro.
    pub pares: Vec<ParNaCaixa>,
}

/// O dia e o valor com que o banco ja' tinha mandado uma linha.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValorDeAntes {
    /// O dia, `AAAA-MM-DD`.
    pub data: String,
    /// O valor em centavos.
    pub valor: i64,
}

/// Outro item pendente que tem a ver com a linha: o outro lado dela em outra conta (os dois extratos importados) ou a
/// linha do extrato que e' o gasto do aviso.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParNaCaixa {
    /// O identificador do item.
    pub id: String,
    /// A conta dele.
    pub conta: String,
    /// O dia, `AAAA-MM-DD`.
    pub data: String,
    /// O valor em centavos (o do outro lado e' o oposto do da linha).
    pub valor: i64,
    /// O texto do banco.
    pub descricao: String,
}

/// Os itens pendentes da caixa do espaco, do dia mais novo para o mais antigo.
///
/// # Errors
/// `sessao.fechada` sem sessao aberta; ou a [`Falha`] com o codigo do erro do nucleo.
pub fn caixa(espaco: String) -> Result<Vec<ItemDaCaixa>, Falha> {
    com_banco(|banco| {
        let itens = banco.caixa(id_de(&espaco)?)?;
        let por_id: std::collections::HashMap<_, _> = itens
            .iter()
            .map(|i| {
                (
                    i.id,
                    ParNaCaixa {
                        id: i.id.to_string(),
                        conta: i.conta.to_string(),
                        data: i.data.to_string(),
                        valor: i.valor.centavos(),
                        descricao: i.descricao.clone(),
                    },
                )
            })
            .collect();
        let mut saida = Vec::with_capacity(itens.len());
        for item in itens {
            let mut candidatos = Vec::with_capacity(item.candidatos.len());
            for id in item.candidatos {
                let digitado: tipos::Lancamento = banco.obter(id)?;
                candidatos.push(digitado.into());
            }
            let mut transferencias = Vec::with_capacity(item.transferencias.len());
            for id in item.transferencias {
                let feita: tipos::Transferencia = banco.obter(id)?;
                transferencias.push(feita.into());
            }
            // sao itens pendentes da mesma leitura: sempre estao no mapa
            let da_caixa = |ids: &[tipos::Id]| -> Vec<ParNaCaixa> {
                ids.iter()
                    .filter_map(|id| por_id.get(id).cloned())
                    .collect()
            };
            let pares = da_caixa(&item.pares);
            let no_extrato = da_caixa(&item.no_extrato);
            saida.push(ItemDaCaixa {
                id: item.id.to_string(),
                conta: item.conta.to_string(),
                origem: if item.captura.is_some() {
                    OrigemDoItem::Aviso
                } else {
                    OrigemDoItem::Extrato
                },
                importacao: item.importacao.map(|i| i.to_string()),
                data: item.data.to_string(),
                valor: item.valor.centavos(),
                descricao: item.descricao,
                categoria: item.categoria.map(|c| c.to_string()),
                candidatos,
                no_extrato,
                outro_valor: item.outro_valor.map(|(data, valor)| ValorDeAntes {
                    data: data.to_string(),
                    valor: valor.centavos(),
                }),
                transferencias,
                pares,
            });
        }
        Ok(saida)
    })
}

/// Quantos itens pendentes a caixa do espaco tem (o contador do Inicio).
///
/// # Errors
/// `sessao.fechada` sem sessao aberta; ou a [`Falha`] com o codigo do erro do nucleo.
pub fn itens_na_caixa(espaco: String) -> Result<u32, Falha> {
    com_banco(|banco| banco.itens_na_caixa(id_de(&espaco)?))
}

/// O que a tela mostra ao confirmar um item: a categoria escolhida (vazia = sem categoria) e o valor, o dia e a
/// descricao, que trocam os da linha quando vierem.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AjusteDoItem {
    /// A categoria escolhida; vazia = sem categoria.
    pub categoria: Option<String>,
    /// O valor em centavos, se mudou.
    pub valor: Option<i64>,
    /// O dia, `AAAA-MM-DD`, se mudou.
    pub data: Option<String>,
    /// A descricao, se mudou.
    pub descricao: Option<String>,
    /// No cartao: a fatura (`AAAA-MM`) escolhida; vazia = a da data da compra.
    pub fatura: Option<String>,
}

/// Confirma o item: vira lancamento na conta dele, com a identidade da linha.
///
/// # Errors
/// `registro.nao_encontrado` se o item ja' foi resolvido; `importar.ja_importada` se outro lancamento vivo da
/// conta ja' tiver a identidade; ou a [`Falha`] com o codigo do erro do nucleo.
pub fn confirmar_item(item: String, ajuste: AjusteDoItem) -> Result<Movimento, Falha> {
    com_banco(|banco| {
        let campos = tipos::CamposLancamento {
            categoria: Some(id_opcional(ajuste.categoria.as_ref())?),
            valor: ajuste.valor.map(Dinheiro::de_centavos),
            data: ajuste.data.as_deref().map(data_de).transpose()?,
            descricao: ajuste.descricao,
            fatura: ajuste.fatura.as_deref().map(mes_de).transpose()?.map(Some),
            ..Default::default()
        };
        Ok(banco.confirmar_item(id_de(&item)?, campos)?.into())
    })
}

/// Confirma os itens de uma vez, cada um com a categoria sugerida: todos entram, ou nenhum.
///
/// # Errors
/// `importar.tem_duvida` se algum pedir decisao agora (a lista lida antes pode estar velha); os de [`confirmar_item`], do primeiro item que falhar.
pub fn confirmar_itens(itens: Vec<String>) -> Result<Vec<Movimento>, Falha> {
    com_banco(|banco| {
        let ids = itens
            .iter()
            .map(|i| id_de(i))
            .collect::<Result<Vec<_>, _>>()?;
        Ok(banco
            .confirmar_itens(&ids)?
            .into_iter()
            .map(Movimento::from)
            .collect())
    })
}

/// Descarta o item: sai da caixa e a mesma linha nao volta no proximo arquivo.
///
/// # Errors
/// `registro.nao_encontrado` se o item ja' foi resolvido; ou a [`Falha`] com o codigo do erro do nucleo.
pub fn descartar_item(item: String) -> Result<(), Falha> {
    com_banco(|banco| banco.descartar_item(id_de(&item)?))
}

/// Desfaz [`descartar_item`]: o item volta para a caixa como estava.
///
/// # Errors
/// `registro.nao_encontrado` se o item nao estiver descartado; ou a [`Falha`] com o codigo do erro do nucleo.
pub fn desfazer_descarte(item: String) -> Result<(), Falha> {
    com_banco(|banco| banco.desfazer_descarte(id_de(&item)?))
}

/// O aviso e a linha do extrato, os dois pendentes, sao o mesmo gasto: o aviso sai da caixa e a linha fica.
///
/// # Errors
/// `registro.nao_encontrado` se um dos itens ja' foi resolvido; `importar.nao_casa` se nao forem um aviso e uma linha
/// do extrato da mesma conta e do mesmo valor.
pub fn juntar_ao_extrato(aviso: String, do_extrato: String) -> Result<(), Falha> {
    com_banco(|banco| banco.juntar_ao_extrato(id_de(&aviso)?, id_de(&do_extrato)?))
}

/// Casa o item com um lancamento ja' feito: o lancamento fica como esta' e ganha a identidade da linha.
///
/// # Errors
/// `registro.nao_encontrado` se o item ja' foi resolvido ou o lancamento nao existe; `importar.nao_casa` se o
/// lancamento nao serve (outra conta, outro valor, excluido, ja' veio de extrato ou ja' tem aviso deste aplicativo).
pub fn casar_item(item: String, lancamento: String) -> Result<Movimento, Falha> {
    com_banco(|banco| Ok(banco.casar_item(id_de(&item)?, id_de(&lancamento)?)?.into()))
}

/// Transforma o item em transferencia com `outra` conta (a linha de saida tem a conta do item na origem; a de
/// entrada, no destino), com o valor da linha sem sinal e o dia e a descricao da linha, trocados pelos que vierem.
///
/// # Errors
/// `registro.nao_encontrado` se o item ja' foi resolvido; `transferencia.mesma_conta` se `outra` for a conta do
/// item; `registro.referencia` se `outra` nao estiver viva no espaco; `importar.ja_importada` se outro registro
/// vivo da conta ja' tiver a identidade; ou a [`Falha`] com o codigo do erro do nucleo.
pub fn transferir_item(
    item: String,
    outra: String,
    data: Option<String>,
    descricao: Option<String>,
) -> Result<Movimento, Falha> {
    com_banco(|banco| {
        let data = data.as_deref().map(data_de).transpose()?;
        Ok(banco
            .transferir_item(id_de(&item)?, id_de(&outra)?, data, descricao)?
            .into())
    })
}

/// Casa o item com uma transferencia ja' feita: o lado da conta do item ganha a identidade da linha.
///
/// # Errors
/// `registro.nao_encontrado` se o item ja' foi resolvido ou a transferencia nao existe; `importar.nao_casa` se ela
/// nao serve (excluida, sem esta conta do lado da linha, lado ja' vindo de extrato, outro valor).
pub fn casar_transferencia(item: String, transferencia: String) -> Result<Movimento, Falha> {
    com_banco(|banco| {
        Ok(banco
            .casar_transferencia(id_de(&item)?, id_de(&transferencia)?)?
            .into())
    })
}

/// Junta o item e o de outra conta (valores opostos) numa transferencia so', cada lado com a identidade da sua
/// linha; os dois saem da caixa.
///
/// # Errors
/// `registro.nao_encontrado` se um dos itens ja' foi resolvido; `importar.nao_casa` se nao formam par (mesmo item,
/// mesma conta, valores que nao sao opostos).
pub fn parear_itens(item: String, outro: String) -> Result<Movimento, Falha> {
    com_banco(|banco| Ok(banco.parear_itens(id_de(&item)?, id_de(&outro)?)?.into()))
}

// ---------------------------------------------------------------- regras de categoria

/// "Sempre que a descricao tiver X, a categoria e' Y".
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Regra {
    /// O identificador.
    pub id: String,
    /// O texto procurado (gravado sem acento e em minusculas).
    pub contem: String,
    /// A categoria sugerida.
    pub categoria: String,
}

impl From<tipos::RegraDeCategoria> for Regra {
    fn from(r: tipos::RegraDeCategoria) -> Self {
        Self {
            id: r.id.to_string(),
            contem: r.contem,
            categoria: r.categoria.to_string(),
        }
    }
}

/// As regras vivas do espaco, pelo texto.
///
/// # Errors
/// `sessao.fechada` sem sessao aberta; ou a [`Falha`] com o codigo do erro do nucleo.
pub fn regras(espaco: String) -> Result<Vec<Regra>, Falha> {
    com_banco(|banco| {
        Ok(banco
            .regras(id_de(&espaco)?)?
            .into_iter()
            .map(Regra::from)
            .collect())
    })
}

/// Grava a regra: sem `antes` cria uma no espaco; com `antes` (a regra como a tela a leu) altera so' o que mudou.
/// Excluir e restaurar sao os de sempre, com [`super::TipoDeRegistro::Regra`].
///
/// # Errors
/// `texto.invalido` com texto vazio; `registro.referencia` com categoria que nao esta' viva; `registro.mudou` se o
/// mesmo campo mudou em outro lugar depois de lido; ou a [`Falha`] com o codigo do erro do nucleo.
pub fn salvar_regra(
    espaco: String,
    antes: Option<Regra>,
    contem: String,
    categoria: String,
) -> Result<Regra, Falha> {
    com_banco(|banco| {
        let Some(antes) = antes else {
            let campos = tipos::CamposRegraDeCategoria {
                contem: Some(contem),
                categoria: Some(id_de(&categoria)?),
                excluido: None,
            };
            return Ok(banco.criar(id_de(&espaco)?, campos)?.into());
        };
        // comparado como fica gravado; o que nao passa vai como veio e volta com o erro do nucleo
        let contem = match tipos::texto::nome(&contem) {
            Ok(nome) => tipos::texto::dobrar(&nome),
            Err(_) => contem,
        };
        let gravada = banco.alterar_com(id_de(&antes.id)?, |atual: &tipos::RegraDeCategoria| {
            let atual = Regra::from(atual.clone());
            Ok(se_mudou(tipos::CamposRegraDeCategoria {
                contem: mudou(contem, &antes.contem, &atual.contem)?,
                categoria: lido(mudou(categoria, &antes.categoria, &atual.categoria)?, |c| {
                    id_de(&c)
                })?,
                excluido: None,
            }))
        })?;
        Ok(gravada.into())
    })
}
