// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! O que o aplicativo chama.
//!
//! O banco aberto fica guardado aqui, numa sessao so': o aplicativo abre (com o PIN ou a senha, com a frase, com a
//! chave que o aparelho guardou ou em modo de demonstracao), usa e fecha. Identificador vai e volta como texto,
//! dinheiro como centavos inteiros e data como `AAAA-MM-DD`. Erro volta so' como codigo.

use fin_core::banco::{agora_ms, Banco, Chave};
#[cfg(debug_assertions)]
use fin_core::guarda::Custo;
use fin_core::guarda::{self, Guarda};
use fin_core::tipos::{self, Data, Dinheiro, Id};
use fin_core::Erro;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};
use zeroize::Zeroize;

pub mod captura;
pub mod copia;
pub mod importacao;
pub mod qr;

/// O arquivo do banco de quem usa, dentro da pasta do aplicativo.
const BANCO: &str = "gaiafin.db";
/// A marca da primeira abertura: existe da criacao da guarda ate' o banco nascer. Com ela, o banco que falta nunca
/// existiu; sem ela, sumiu.
const BANCO_POR_NASCER: &str = "gaiafin.db.nova";
/// O arquivo do banco do modo de demonstracao; nasce vazio a cada entrada e e' apagado na saida.
const DEMONSTRACAO: &str = "demonstracao.db";

/// O erro que chega ao aplicativo: so' o codigo. O texto de tela e' escolhido la'.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Falha {
    /// O codigo estavel do erro (por exemplo `banco.chave_errada`).
    pub codigo: String,
    /// Quantos segundos falta esperar, quando o codigo e' `guarda.aguarde`; zero nos outros.
    pub espera_s: u32,
}

impl Falha {
    fn da_ponte(codigo: &str) -> Self {
        Self {
            codigo: codigo.to_string(),
            espera_s: 0,
        }
    }
}

impl From<Erro> for Falha {
    fn from(e: Erro) -> Self {
        Self {
            codigo: e.codigo().to_string(),
            espera_s: match e {
                Erro::Aguarde(segundos) => segundos,
                _ => 0,
            },
        }
    }
}

// ---------------------------------------------------------------- a sessao

struct Sessao {
    banco: Banco,
    /// A chave do banco aberto; `None` no modo de demonstracao.
    chave: Option<Chave>,
    /// Os arquivos a apagar quando a sessao fecha (os do banco de demonstracao).
    descartar: Vec<PathBuf>,
}

impl Sessao {
    /// A sessao do banco de quem usa, aberto com a chave.
    fn do_banco(banco: Banco, chave: Chave) -> Self {
        Self {
            banco,
            chave: Some(chave),
            descartar: Vec::new(),
        }
    }
}

static SESSAO: Mutex<Option<Sessao>> = Mutex::new(None);

/// A sessao, mesmo que uma chamada anterior tenha parado no meio: o que ela guarda continua valendo.
fn sessao() -> MutexGuard<'static, Option<Sessao>> {
    SESSAO.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Fecha o banco da sessao que saiu e apaga o que ela pediu para apagar.
fn encerrar(antiga: Option<Sessao>) {
    if let Some(Sessao {
        banco, descartar, ..
    }) = antiga
    {
        drop(banco);
        for arquivo in descartar {
            // o arquivo que nao sair agora sai na proxima entrada no modo de demonstracao
            let _ = std::fs::remove_file(arquivo);
        }
    }
}

fn fechar_sessao() {
    let antiga = sessao().take();
    encerrar(antiga);
}

/// Fecha a sessao que houver e abre a nova com a trava presa do comeco ao fim: duas aberturas ao mesmo tempo (a
/// biometria junto com o PIN, o toque duplo) passam uma de cada vez, nunca ha' duas conexoes ao mesmo arquivo e
/// nenhuma chamada usa o banco no meio da troca. Se a nova nao abre, fica a sessao fechada.
fn trocar_sessao(abrir: impl FnOnce() -> Result<Sessao, Falha>) -> Result<(), Falha> {
    let mut atual = sessao();
    // fecha antes: dois acessos ao mesmo arquivo nao convivem
    encerrar(atual.take());
    *atual = Some(abrir()?);
    Ok(())
}

fn com_banco<T>(usar: impl FnOnce(&mut Banco) -> Result<T, Erro>) -> Result<T, Falha> {
    com_a_sessao(|banco| Ok(usar(banco)?))
}

/// Como [`com_banco`], para quem tambem devolve codigo da propria ponte.
fn com_a_sessao<T>(usar: impl FnOnce(&mut Banco) -> Result<T, Falha>) -> Result<T, Falha> {
    let mut sessao = sessao();
    let sessao = sessao
        .as_mut()
        .ok_or_else(|| Falha::da_ponte("sessao.fechada"))?;
    usar(&mut sessao.banco)
}

fn guarda_da(pasta: &str) -> Guarda {
    let guarda = Guarda::do_banco(&Path::new(pasta).join(BANCO));
    #[cfg(debug_assertions)]
    let guarda = no_piso_do_teste(guarda);
    guarda
}

/// So' na compilacao de teste, e so' com a variavel que o `.cargo/config.toml` poe: a guarda no piso do Argon2id.
#[cfg(debug_assertions)]
fn no_piso_do_teste(guarda: Guarda) -> Guarda {
    let piso = Custo::novo(Custo::MEMORIA_MINIMA_KIB, Custo::VOLTAS_MINIMAS);
    match piso {
        Ok(piso) if std::env::var_os("GAIAFIN_TESTE_NO_PISO").is_some() => guarda.com_custo(piso),
        _ => guarda,
    }
}

/// A guarda da pasta para abrir o banco, com a restauracao que ficou no meio ja' terminada (ou desfeita): antes disso
/// o banco pode estar sem o registro auxiliar dele, e abrir assim perderia as ultimas gravacoes.
fn guarda_para_abrir(pasta: &str) -> Result<Guarda, Erro> {
    let guarda = guarda_da(pasta);
    fin_core::copia::terminar_restauracao(&guarda)?;
    Ok(guarda)
}

/// Marca que a guarda vai nascer antes do banco. Com guarda ou banco no lugar nada muda: a criacao sera' recusada.
fn marcar_o_banco_por_nascer(pasta: &str, guarda: &Guarda) -> Result<(), Erro> {
    if guarda.existe() || Path::new(pasta).join(BANCO).exists() {
        return Ok(());
    }
    std::fs::File::create(Path::new(pasta).join(BANCO_POR_NASCER))?.sync_all()?;
    Ok(())
}

/// Abre a sessao no banco que ja' existe; o que sumiu do lugar e' recusado (`banco.sumiu`). O que ainda nao tinha
/// nascido (a primeira abertura caiu no meio) nasce agora.
fn abrir_sessao(pasta: &str, chave: Chave) -> Result<(), Falha> {
    if Path::new(pasta).join(BANCO_POR_NASCER).exists() {
        return criar_sessao(pasta, chave);
    }
    trocar_sessao(|| {
        let banco = Banco::abrir_existente(&Path::new(pasta).join(BANCO), &chave)?;
        Ok(Sessao::do_banco(banco, chave))
    })
}

/// Abre a sessao e cria o banco se ele nao existir: so' na primeira abertura e quando quem usa escolhe comecar vazio.
fn criar_sessao(pasta: &str, chave: Chave) -> Result<(), Falha> {
    trocar_sessao(|| {
        let banco = Banco::abrir(&Path::new(pasta).join(BANCO), &chave)?;
        // CALADO-OK: o banco nasceu e esta' aberto; a marca que nao saiu agora sai na proxima abertura
        let _ = std::fs::remove_file(Path::new(pasta).join(BANCO_POR_NASCER));
        Ok(Sessao::do_banco(banco, chave))
    })
}

/// Prepara a ponte quando o aplicativo abre.
#[flutter_rust_bridge::frb(init)]
pub fn iniciar() {
    flutter_rust_bridge::setup_default_user_utils();
}

// ---------------------------------------------------------------- a guarda da chave

/// O que quem usa digita para abrir.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TipoDeSegredo {
    /// So' digitos.
    Pin,
    /// Qualquer texto.
    Senha,
}

impl From<TipoDeSegredo> for guarda::Tipo {
    fn from(tipo: TipoDeSegredo) -> Self {
        match tipo {
            TipoDeSegredo::Pin => Self::Pin,
            TipoDeSegredo::Senha => Self::Senha,
        }
    }
}

impl From<guarda::Tipo> for TipoDeSegredo {
    fn from(tipo: guarda::Tipo) -> Self {
        match tipo {
            guarda::Tipo::Pin => Self::Pin,
            guarda::Tipo::Senha => Self::Senha,
        }
    }
}

/// Como a guarda esta': o que pedir a quem usa e quanto falta para a proxima tentativa.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SituacaoDaGuarda {
    /// O que quem usa digita para abrir.
    pub tipo: TipoDeSegredo,
    /// Quantos erros seguidos ja' aconteceram.
    pub erros: u32,
    /// Quantos segundos faltam para a proxima tentativa ser aceita; zero se ja' pode.
    pub espera_s: u32,
    /// Quantos digitos tem o PIN (a guarda antiga, de antes do minimo de 8, tem 6); zero se for senha.
    pub digitos: u32,
}

/// Como a guarda da pasta esta'; nada se ela ainda nao foi criada (primeira abertura).
///
/// # Errors
/// A [`Falha`] com o codigo do erro do nucleo.
pub fn situacao_da_guarda(pasta: String) -> Result<Option<SituacaoDaGuarda>, Falha> {
    let guarda = guarda_da(&pasta);
    // a restauracao de um backup que ficou no meio termina (ou se desfaz) antes de qualquer abertura
    fin_core::copia::terminar_restauracao(&guarda)?;
    let situacao = guarda.situacao(agora_ms())?;
    Ok(situacao.map(|s| SituacaoDaGuarda {
        tipo: s.tipo.into(),
        erros: s.erros,
        espera_s: s.espera_s,
        digitos: s.digitos,
    }))
}

/// O segredo pode ser usado (tamanho, e PIN que nao seja repetido nem escada).
#[flutter_rust_bridge::frb(sync)]
#[must_use]
pub fn segredo_aceito(segredo: String, tipo: TipoDeSegredo) -> bool {
    let mut segredo = segredo;
    let aceito = guarda::conferir_segredo(&segredo, tipo.into()).is_ok();
    segredo.zeroize();
    aceito
}

/// Primeira abertura: cria a guarda e o banco, deixa a sessao aberta e devolve a frase de recuperacao (as 24
/// palavras separadas por um espaco). A frase so' existe nesta resposta: se o banco nao nasce, a guarda e' desfeita e a
/// tentativa seguinte comeca do zero, com outra frase.
///
/// # Errors
/// A [`Falha`] com o codigo do erro do nucleo.
pub fn criar_guarda(pasta: String, segredo: String, tipo: TipoDeSegredo) -> Result<String, Falha> {
    let mut segredo = segredo;
    let guarda = guarda_da(&pasta);
    let criada = marcar_o_banco_por_nascer(&pasta, &guarda)
        .and_then(|()| guarda.criar(&segredo, tipo.into()));
    segredo.zeroize();
    let (chave, frase) = criada?;
    if let Err(falha) = criar_sessao(&pasta, chave) {
        // a guarda que nao saiu abre pelo segredo, e o aplicativo pede uma frase nova enquanto nenhuma foi conferida
        // CALADO-OK: a falha do banco, logo abaixo, e' a que aparece
        let _ = guarda.desfazer_criacao();
        return Err(falha);
    }
    Ok(frase.texto().to_string())
}

/// Abre a sessao com o PIN ou a senha.
///
/// # Errors
/// A [`Falha`] com o codigo do erro do nucleo; em `guarda.aguarde`, com os segundos que faltam. `banco.sumiu` se o
/// segredo abriu a guarda e o arquivo dos dados nao esta' no lugar (ver [`comecar_vazio`]).
pub fn abrir_com_segredo(pasta: String, segredo: String) -> Result<(), Falha> {
    let mut segredo = segredo;
    let aberta = guarda_para_abrir(&pasta).and_then(|g| g.abrir(&segredo, agora_ms()));
    segredo.zeroize();
    abrir_sessao(&pasta, aberta?)
}

/// Depois de `banco.sumiu`, a escolha de quem usa: comecar com o banco vazio, com a mesma guarda (o PIN, a senha e a
/// frase continuam). O banco que existe abre como esta', nunca e' trocado por um vazio.
///
/// # Errors
/// Os de [`abrir_com_segredo`], fora `banco.sumiu`.
pub fn comecar_vazio(pasta: String, segredo: String) -> Result<(), Falha> {
    let mut segredo = segredo;
    let aberta = guarda_para_abrir(&pasta).and_then(|g| g.abrir(&segredo, agora_ms()));
    segredo.zeroize();
    criar_sessao(&pasta, aberta?)
}

/// Abre a sessao pela frase de recuperacao e grava o segredo novo no lugar do esquecido.
///
/// # Errors
/// A [`Falha`] com o codigo do erro do nucleo. Em `banco.sumiu` o segredo novo ja' vale (ver [`comecar_vazio`]).
pub fn recuperar_com_frase(
    pasta: String,
    frase: String,
    segredo: String,
    tipo: TipoDeSegredo,
) -> Result<(), Falha> {
    let (mut frase, mut segredo) = (frase, segredo);
    let aberta = guarda_para_abrir(&pasta).and_then(|g| g.recuperar(&frase, &segredo, tipo.into()));
    frase.zeroize();
    segredo.zeroize();
    abrir_sessao(&pasta, aberta?)
}

/// Troca o PIN ou a senha. Pede o atual.
///
/// # Errors
/// A [`Falha`] com o codigo do erro do nucleo.
pub fn trocar_segredo(
    pasta: String,
    atual: String,
    novo: String,
    tipo: TipoDeSegredo,
) -> Result<(), Falha> {
    let (mut atual, mut novo) = (atual, novo);
    let trocado = guarda_da(&pasta).trocar_segredo(&atual, &novo, tipo.into(), agora_ms());
    atual.zeroize();
    novo.zeroize();
    Ok(trocado?)
}

/// Sorteia uma frase de recuperacao para quem usa anotar. Pede o PIN ou a senha. A frase de antes continua abrindo ate'
/// [`trocar_frase`].
///
/// # Errors
/// A [`Falha`] com o codigo do erro do nucleo.
pub fn sortear_frase(pasta: String, segredo: String) -> Result<String, Falha> {
    let mut segredo = segredo;
    let frase = guarda_da(&pasta).sortear_frase(&segredo, agora_ms());
    segredo.zeroize();
    Ok(frase?.texto().to_string())
}

/// Passa a valer a frase anotada e conferida; a anterior deixa de abrir. Pede o PIN ou a senha.
///
/// # Errors
/// A [`Falha`] com o codigo do erro do nucleo.
pub fn trocar_frase(pasta: String, segredo: String, frase: String) -> Result<(), Falha> {
    let (mut segredo, mut frase) = (segredo, frase);
    let trocada = guarda_da(&pasta).trocar_frase(&segredo, &frase, agora_ms());
    segredo.zeroize();
    frase.zeroize();
    Ok(trocada?)
}

/// As palavras da lista da frase que comecam pelo trecho digitado.
#[flutter_rust_bridge::frb(sync)]
#[must_use]
pub fn completar_palavra(inicio: String, limite: u32) -> Vec<String> {
    guarda::completar(&inicio, limite as usize)
        .into_iter()
        .map(str::to_string)
        .collect()
}

/// A chave do banco aberto, para o aplicativo entregar ao cofre do aparelho (o que a biometria destranca).
///
/// # Errors
/// `sessao.fechada` sem sessao aberta; `sessao.demonstracao` no modo de demonstracao.
pub fn chave_para_o_aparelho() -> Result<Vec<u8>, Falha> {
    let sessao = sessao();
    let sessao = sessao
        .as_ref()
        .ok_or_else(|| Falha::da_ponte("sessao.fechada"))?;
    let chave = sessao
        .chave
        .as_ref()
        .ok_or_else(|| Falha::da_ponte("sessao.demonstracao"))?;
    Ok(chave.expor().to_vec())
}

/// Abre a sessao com a chave que o cofre do aparelho devolveu.
///
/// # Errors
/// `banco.chave_errada` se a chave nao for a do banco (ou nao tiver 32 bytes); `guarda.ausente` se ainda nao
/// houver banco para abrir.
pub fn abrir_com_chave(pasta: String, chave: Vec<u8>) -> Result<(), Falha> {
    let mut chave = chave;
    let bytes: Result<[u8; 32], _> = chave.as_slice().try_into();
    chave.zeroize();
    let Ok(mut bytes) = bytes else {
        return Err(Erro::ChaveErrada.into());
    };
    let chave = Chave::de_bytes(bytes);
    bytes.zeroize();
    // sem a guarda nao ha' banco de quem usa: uma chave solta nao cria um
    if !guarda_para_abrir(&pasta)?.existe() {
        return Err(Erro::SemGuarda.into());
    }
    abrir_sessao(&pasta, chave)
}

/// Abre a sessao no modo de demonstracao: um banco vazio, a parte, com uma chave sorteada que ninguem guarda. O
/// banco de quem usa nao e' tocado.
///
/// # Errors
/// A [`Falha`] com o codigo do erro do nucleo.
pub fn abrir_demonstracao(pasta: String) -> Result<(), Falha> {
    trocar_sessao(|| {
        let caminho = Path::new(&pasta).join(DEMONSTRACAO);
        let arquivos: Vec<PathBuf> = ["", "-wal", "-shm"]
            .iter()
            .map(|sufixo| {
                let mut nome = caminho.as_os_str().to_owned();
                nome.push(sufixo);
                PathBuf::from(nome)
            })
            .collect();
        for arquivo in &arquivos {
            match std::fs::remove_file(arquivo) {
                Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
                    return Err(Erro::from(e).into())
                }
                _ => {}
            }
        }
        Ok(Sessao {
            banco: Banco::abrir(&caminho, &Chave::sortear()?)?,
            chave: None,
            descartar: arquivos,
        })
    })
}

/// Como a sessao esta'.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EstadoDaSessao {
    /// Nenhum banco aberto.
    Fechada,
    /// O banco de quem usa esta' aberto.
    Aberta,
    /// O banco do modo de demonstracao esta' aberto.
    Demonstracao,
}

/// Como a sessao esta'. As telas guardam a propria fase; os testes da ponte perguntam aqui o que o nucleo acha.
#[flutter_rust_bridge::frb(sync)]
#[must_use]
pub fn estado_da_sessao() -> EstadoDaSessao {
    match sessao().as_ref() {
        None => EstadoDaSessao::Fechada,
        Some(Sessao { chave: Some(_), .. }) => EstadoDaSessao::Aberta,
        Some(Sessao { chave: None, .. }) => EstadoDaSessao::Demonstracao,
    }
}

/// Fecha a sessao: o banco e' fechado e a chave sai da memoria. Fechar sem sessao aberta nao faz nada.
pub fn fechar() {
    fechar_sessao();
}

// ---------------------------------------------------------------- as opcoes

/// De quem e' o espaco.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TipoDeEspaco {
    /// De uma pessoa so'.
    Pessoal,
    /// Da casa.
    Casa,
    /// De um negocio proprio.
    Negocio,
}

/// Onde o dinheiro da conta esta'.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TipoDeConta {
    /// Conta corrente.
    Corrente,
    /// Poupanca.
    Poupanca,
    /// Dinheiro em especie.
    Dinheiro,
    /// Cartao de credito.
    Cartao,
    /// Dinheiro aplicado.
    Investimento,
}

/// De que lado do orcamento a categoria fica.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NaturezaDaCategoria {
    /// O que se gasta.
    Despesa,
    /// O que se recebe.
    Receita,
}

/// O sentido de um movimento, para filtrar a lista.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SentidoDoMovimento {
    /// Dinheiro que entrou.
    Entrada,
    /// Dinheiro que saiu.
    Saida,
    /// Dinheiro que mudou de conta.
    Transferencia,
}

/// O registro que uma exclusao ou uma restauracao alcanca.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TipoDeRegistro {
    /// Uma conta.
    Conta,
    /// Uma categoria.
    Categoria,
    /// Um lancamento.
    Lancamento,
    /// Uma transferencia.
    Transferencia,
    /// Uma conta fixa.
    ContaFixa,
    /// Um pulo de conta fixa.
    Pulo,
    /// Um teto do plano do mes.
    Teto,
    /// Uma meta.
    Meta,
    /// Uma regra de categoria da importacao.
    Regra,
}

/// Liga cada opcao da ponte a opcao do nucleo com o mesmo nome, nos dois sentidos.
macro_rules! mesma_opcao {
    ($da_ponte:ident, $do_nucleo:ty, [$($opcao:ident),+]) => {
        impl From<$da_ponte> for $do_nucleo {
            fn from(opcao: $da_ponte) -> Self {
                match opcao {
                    $($da_ponte::$opcao => Self::$opcao),+
                }
            }
        }

        impl From<$do_nucleo> for $da_ponte {
            fn from(opcao: $do_nucleo) -> Self {
                match opcao {
                    $(<$do_nucleo>::$opcao => Self::$opcao),+
                }
            }
        }
    };
}

mesma_opcao!(TipoDeEspaco, tipos::TipoEspaco, [Pessoal, Casa, Negocio]);
mesma_opcao!(
    TipoDeConta,
    tipos::TipoConta,
    [Corrente, Poupanca, Dinheiro, Cartao, Investimento]
);
mesma_opcao!(NaturezaDaCategoria, tipos::Natureza, [Despesa, Receita]);
mesma_opcao!(
    SentidoDoMovimento,
    fin_core::Sentido,
    [Entrada, Saida, Transferencia]
);

// ---------------------------------------------------------------- os registros

/// Um espaco: de quem sao as contas e os lancamentos.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Espaco {
    /// O identificador.
    pub id: String,
    /// O nome.
    pub nome: String,
    /// De quem e'.
    pub tipo: TipoDeEspaco,
}

impl From<tipos::Espaco> for Espaco {
    fn from(e: tipos::Espaco) -> Self {
        Self {
            id: e.id.to_string(),
            nome: e.nome,
            tipo: e.tipo.into(),
        }
    }
}

/// Uma conta.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Conta {
    /// O identificador.
    pub id: String,
    /// O espaco dela.
    pub espaco: String,
    /// O que quem usa preencheu.
    pub dados: DadosDaConta,
}

/// O que quem usa preenche numa conta.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DadosDaConta {
    /// O nome.
    pub nome: String,
    /// Onde o dinheiro esta'.
    pub tipo: TipoDeConta,
    /// O saldo antes do primeiro lancamento, em centavos.
    pub saldo_inicial: i64,
    /// Fora de uso: nao aparece para escolher, mas continua nas somas.
    pub arquivada: bool,
    /// O simbolo da cor escolhida.
    pub cor: Option<String>,
    /// O simbolo do icone escolhido.
    pub icone: Option<String>,
    /// Cartao: o dia do fechamento da fatura.
    pub dia_fechamento: Option<u8>,
    /// Cartao: o dia do vencimento da fatura.
    pub dia_vencimento: Option<u8>,
    /// Cartao: o limite, em centavos.
    pub limite: Option<i64>,
    /// Cartao: a conta que costuma pagar a fatura.
    pub conta_pagamento: Option<String>,
}

impl From<tipos::Conta> for Conta {
    fn from(c: tipos::Conta) -> Self {
        Self {
            id: c.id.to_string(),
            espaco: c.espaco.to_string(),
            dados: DadosDaConta {
                nome: c.nome,
                tipo: c.tipo.into(),
                saldo_inicial: c.saldo_inicial.centavos(),
                arquivada: c.arquivada,
                cor: c.cor,
                icone: c.icone,
                dia_fechamento: c.dia_fechamento,
                dia_vencimento: c.dia_vencimento,
                limite: c.limite.map(Dinheiro::centavos),
                conta_pagamento: c.conta_pagamento.map(|id| id.to_string()),
            },
        }
    }
}

/// Uma categoria.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Categoria {
    /// O identificador.
    pub id: String,
    /// O espaco dela.
    pub espaco: String,
    /// O que quem usa preencheu.
    pub dados: DadosDaCategoria,
}

/// O que quem usa preenche numa categoria.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DadosDaCategoria {
    /// O nome.
    pub nome: String,
    /// De que lado do orcamento fica.
    pub natureza: NaturezaDaCategoria,
    /// A categoria de que esta e' parte.
    pub pai: Option<String>,
    /// Fora de uso: nao aparece para escolher.
    pub arquivada: bool,
    /// O simbolo da cor escolhida.
    pub cor: Option<String>,
    /// O simbolo do icone escolhido.
    pub icone: Option<String>,
}

impl From<tipos::Categoria> for Categoria {
    fn from(c: tipos::Categoria) -> Self {
        Self {
            id: c.id.to_string(),
            espaco: c.espaco.to_string(),
            dados: DadosDaCategoria {
                nome: c.nome,
                natureza: c.natureza.into(),
                pai: c.pai.map(|id| id.to_string()),
                arquivada: c.arquivada,
                cor: c.cor,
                icone: c.icone,
            },
        }
    }
}

/// O que quem usa preenche num lancamento.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DadosDoLancamento {
    /// A conta.
    pub conta: String,
    /// A categoria.
    pub categoria: Option<String>,
    /// O valor em centavos: negativo e' saida, positivo e' entrada.
    pub valor: i64,
    /// O dia, `AAAA-MM-DD`.
    pub data: String,
    /// A descricao.
    pub descricao: String,
}

/// O que quem usa preenche numa transferencia.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DadosDaTransferencia {
    /// A conta de onde o dinheiro sai.
    pub origem: String,
    /// A conta em que o dinheiro entra.
    pub destino: String,
    /// O valor em centavos, sempre positivo.
    pub valor: i64,
    /// O dia, `AAAA-MM-DD`.
    pub data: String,
    /// A descricao.
    pub descricao: String,
}

/// Uma linha da lista de movimentos: um lancamento ou uma transferencia.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Movimento {
    /// O identificador do lancamento ou da transferencia.
    pub id: String,
    /// E' transferencia: `conta` e' a origem e `destino` vem preenchido.
    pub transferencia: bool,
    /// O dia, `AAAA-MM-DD`.
    pub data: String,
    /// O valor em centavos. No lancamento, negativo e' saida; na transferencia e' sempre positivo.
    pub valor: i64,
    /// A descricao.
    pub descricao: String,
    /// A conta do lancamento, ou a origem da transferencia.
    pub conta: String,
    /// A categoria do lancamento.
    pub categoria: Option<String>,
    /// A conta de destino da transferencia.
    pub destino: Option<String>,
    /// No cartao: a fatura (`AAAA-MM`, o mes do vencimento) em que o lancamento entra.
    pub fatura: Option<String>,
    /// Na compra parcelada: o grupo que as parcelas dividem.
    pub grupo: Option<String>,
    /// Na compra parcelada: qual parcela e'.
    pub parcela: Option<u16>,
    /// Na compra parcelada: quantas parcelas a compra tem.
    pub parcelas: Option<u16>,
    /// A conta fixa que o lancamento confirma.
    pub recorrencia: Option<String>,
}

impl From<tipos::Lancamento> for Movimento {
    fn from(l: tipos::Lancamento) -> Self {
        Self {
            id: l.id.to_string(),
            transferencia: false,
            data: l.data.to_string(),
            valor: l.valor.centavos(),
            descricao: l.descricao,
            conta: l.conta.to_string(),
            categoria: l.categoria.map(|id| id.to_string()),
            destino: None,
            fatura: l.fatura.map(|f| f.to_string()),
            grupo: l.grupo.map(|g| g.to_string()),
            parcela: l.parcela,
            parcelas: l.parcelas,
            recorrencia: l.recorrencia.map(|r| r.to_string()),
        }
    }
}

impl From<tipos::Transferencia> for Movimento {
    fn from(t: tipos::Transferencia) -> Self {
        Self {
            id: t.id.to_string(),
            transferencia: true,
            data: t.data.to_string(),
            valor: t.valor.centavos(),
            descricao: t.descricao,
            conta: t.origem.to_string(),
            categoria: None,
            destino: Some(t.destino.to_string()),
            fatura: None,
            grupo: None,
            parcela: None,
            parcelas: None,
            recorrencia: None,
        }
    }
}

impl From<fin_core::Movimento> for Movimento {
    fn from(m: fin_core::Movimento) -> Self {
        match m {
            fin_core::Movimento::Lancamento(l) => l.into(),
            fin_core::Movimento::Transferencia(t) => t.into(),
        }
    }
}

fn id_de(texto: &str) -> Result<Id, Erro> {
    Ok(Id::de_texto(texto)?)
}

fn id_opcional(texto: Option<&String>) -> Result<Option<Id>, Erro> {
    texto.map(|t| id_de(t)).transpose()
}

fn data_de(texto: &str) -> Result<Data, Erro> {
    Ok(Data::de_iso(texto)?)
}

fn data_opcional(texto: Option<&String>) -> Result<Option<Data>, Erro> {
    texto.map(|t| data_de(t)).transpose()
}

/// O campo so' entra na mudanca se quem usa mexeu nele: `antes` e' o que a tela mostrava ao abrir. O que outra janela
/// gravou no meio tempo fica; o mesmo campo mudado nos dois lugares e' recusado, em vez de um desfazer o outro calado.
fn mudou<T: PartialEq>(novo: T, antes: &T, gravado: &T) -> Result<Option<T>, Erro> {
    if novo == *antes || novo == *gravado {
        Ok(None)
    } else if antes == gravado {
        Ok(Some(novo))
    } else {
        Err(Erro::MudouDepoisDeLido)
    }
}

/// A mudanca, se algum campo entrou nela.
fn se_mudou<C: Default + PartialEq>(campos: C) -> Option<C> {
    (campos != C::default()).then_some(campos)
}

fn ids(texto: Option<String>) -> Result<Option<Id>, Erro> {
    id_opcional(texto.as_ref())
}

/// O campo mudado, lido como o nucleo guarda.
fn lido<T, U>(campo: Option<T>, ler: impl FnOnce(T) -> Result<U, Erro>) -> Result<Option<U>, Erro> {
    campo.map(ler).transpose()
}

/// Os espacos, do mais antigo para o mais novo.
///
/// # Errors
/// `sessao.fechada` sem sessao aberta; ou a [`Falha`] com o codigo do erro do nucleo.
pub fn espacos() -> Result<Vec<Espaco>, Falha> {
    com_banco(|banco| Ok(banco.espacos()?.into_iter().map(Espaco::from).collect()))
}

/// Cria um espaco.
///
/// # Errors
/// `sessao.fechada` sem sessao aberta; ou a [`Falha`] com o codigo do erro do nucleo.
pub fn criar_espaco(nome: String, tipo: TipoDeEspaco) -> Result<Espaco, Falha> {
    com_banco(|banco| {
        let campos = tipos::CamposEspaco {
            nome: Some(nome),
            tipo: Some(tipo.into()),
            excluido: None,
        };
        Ok(banco.criar_espaco(campos)?.into())
    })
}

/// Uma categoria do comeco do banco, com o nome das partes dela.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CategoriaDeComeco {
    /// A categoria.
    pub dados: DadosDaCategoria,
    /// O nome de cada parte.
    pub partes: Vec<String>,
}

/// Os espacos, do mais antigo para o mais novo. O banco sem nenhum ganha o primeiro, pessoal, com a conta e as
/// categorias dadas, numa gravacao so'; o que ficou sem conta ou sem categoria nenhuma numa abertura cortada, tambem.
///
/// # Errors
/// `sessao.fechada` sem sessao aberta; ou a [`Falha`] com o codigo do erro do nucleo.
pub fn garantir_comeco(
    nome: String,
    conta: DadosDaConta,
    categorias: Vec<CategoriaDeComeco>,
) -> Result<Vec<Espaco>, Falha> {
    com_banco(|banco| {
        let espaco = tipos::CamposEspaco {
            nome: Some(nome),
            tipo: Some(TipoDeEspaco::Pessoal.into()),
            excluido: None,
        };
        let conta = campos_da_conta(conta)?;
        let categorias = categorias
            .into_iter()
            .map(|c| {
                Ok(fin_core::CategoriaDeComeco {
                    campos: campos_da_categoria(c.dados)?,
                    partes: c.partes,
                })
            })
            .collect::<Result<Vec<_>, Erro>>()?;
        let espacos = banco.garantir_comeco(espaco, conta, &categorias)?;
        Ok(espacos.into_iter().map(Espaco::from).collect())
    })
}

/// Os campos de uma conta que nasce com o que quem usa preencheu.
fn campos_da_conta(dados: DadosDaConta) -> Result<tipos::CamposConta, Erro> {
    Ok(tipos::CamposConta {
        nome: Some(dados.nome),
        tipo: Some(dados.tipo.into()),
        saldo_inicial: Some(Dinheiro::de_centavos(dados.saldo_inicial)),
        arquivada: Some(dados.arquivada),
        cor: Some(dados.cor),
        icone: Some(dados.icone),
        dia_fechamento: Some(dados.dia_fechamento),
        dia_vencimento: Some(dados.dia_vencimento),
        limite: Some(dados.limite.map(Dinheiro::de_centavos)),
        conta_pagamento: Some(id_opcional(dados.conta_pagamento.as_ref())?),
        ref_banco: None,
        excluido: None,
    })
}

/// Os campos de uma categoria que nasce com o que quem usa preencheu.
fn campos_da_categoria(dados: DadosDaCategoria) -> Result<tipos::CamposCategoria, Erro> {
    Ok(tipos::CamposCategoria {
        nome: Some(dados.nome),
        natureza: Some(dados.natureza.into()),
        pai: Some(id_opcional(dados.pai.as_ref())?),
        arquivada: Some(dados.arquivada),
        cor: Some(dados.cor),
        icone: Some(dados.icone),
        excluido: None,
    })
}

/// As contas do espaco (as arquivadas tambem), da mais antiga para a mais nova.
///
/// # Errors
/// `sessao.fechada` sem sessao aberta; ou a [`Falha`] com o codigo do erro do nucleo.
pub fn contas(espaco: String) -> Result<Vec<Conta>, Falha> {
    com_banco(|banco| {
        let contas = banco.contas(id_de(&espaco)?)?;
        Ok(contas.into_iter().map(Conta::from).collect())
    })
}

/// Grava a conta: sem `antes` cria uma no espaco; com `antes` (a conta como a tela a leu) altera so' o que mudou.
///
/// # Errors
/// `registro.mudou` se o mesmo campo mudou em outro lugar depois de lido; `sessao.fechada` sem sessao aberta; ou a
/// [`Falha`] com o codigo do erro do nucleo.
pub fn salvar_conta(
    espaco: String,
    antes: Option<Conta>,
    dados: DadosDaConta,
) -> Result<Conta, Falha> {
    com_banco(|banco| {
        let Some(lida) = antes else {
            let criada: tipos::Conta = banco.criar(id_de(&espaco)?, campos_da_conta(dados)?)?;
            return Ok(criada.into());
        };
        let antes = lida.dados;
        let gravada = banco.alterar_com(id_de(&lida.id)?, |atual: &tipos::Conta| {
            let atual = Conta::from(atual.clone()).dados;
            Ok(se_mudou(tipos::CamposConta {
                nome: mudou(dados.nome, &antes.nome, &atual.nome)?,
                tipo: mudou(dados.tipo, &antes.tipo, &atual.tipo)?.map(Into::into),
                saldo_inicial: mudou(
                    dados.saldo_inicial,
                    &antes.saldo_inicial,
                    &atual.saldo_inicial,
                )?
                .map(Dinheiro::de_centavos),
                arquivada: mudou(dados.arquivada, &antes.arquivada, &atual.arquivada)?,
                cor: mudou(dados.cor, &antes.cor, &atual.cor)?,
                icone: mudou(dados.icone, &antes.icone, &atual.icone)?,
                dia_fechamento: mudou(
                    dados.dia_fechamento,
                    &antes.dia_fechamento,
                    &atual.dia_fechamento,
                )?,
                dia_vencimento: mudou(
                    dados.dia_vencimento,
                    &antes.dia_vencimento,
                    &atual.dia_vencimento,
                )?,
                limite: mudou(dados.limite, &antes.limite, &atual.limite)?
                    .map(|limite| limite.map(Dinheiro::de_centavos)),
                conta_pagamento: lido(
                    mudou(
                        dados.conta_pagamento,
                        &antes.conta_pagamento,
                        &atual.conta_pagamento,
                    )?,
                    ids,
                )?,
                // o numero no banco e' lembrado pela importacao, nao pela tela da conta
                ref_banco: None,
                excluido: None,
            }))
        })?;
        Ok(gravada.into())
    })
}

/// As categorias do espaco (as arquivadas tambem), da mais antiga para a mais nova.
///
/// # Errors
/// `sessao.fechada` sem sessao aberta; ou a [`Falha`] com o codigo do erro do nucleo.
pub fn categorias(espaco: String) -> Result<Vec<Categoria>, Falha> {
    com_banco(|banco| {
        let categorias = banco.categorias(id_de(&espaco)?)?;
        Ok(categorias.into_iter().map(Categoria::from).collect())
    })
}

/// Grava a categoria: sem `antes` cria uma no espaco; com `antes` (a categoria como a tela a leu) altera so' o que
/// mudou.
///
/// # Errors
/// `registro.mudou` se o mesmo campo mudou em outro lugar depois de lido; `sessao.fechada` sem sessao aberta; ou a
/// [`Falha`] com o codigo do erro do nucleo.
pub fn salvar_categoria(
    espaco: String,
    antes: Option<Categoria>,
    dados: DadosDaCategoria,
) -> Result<Categoria, Falha> {
    com_banco(|banco| {
        let Some(lida) = antes else {
            let criada: tipos::Categoria =
                banco.criar(id_de(&espaco)?, campos_da_categoria(dados)?)?;
            return Ok(criada.into());
        };
        let antes = lida.dados;
        let gravada = banco.alterar_com(id_de(&lida.id)?, |atual: &tipos::Categoria| {
            let atual = Categoria::from(atual.clone()).dados;
            Ok(se_mudou(tipos::CamposCategoria {
                nome: mudou(dados.nome, &antes.nome, &atual.nome)?,
                natureza: mudou(dados.natureza, &antes.natureza, &atual.natureza)?.map(Into::into),
                pai: lido(mudou(dados.pai, &antes.pai, &atual.pai)?, ids)?,
                arquivada: mudou(dados.arquivada, &antes.arquivada, &atual.arquivada)?,
                cor: mudou(dados.cor, &antes.cor, &atual.cor)?,
                icone: mudou(dados.icone, &antes.icone, &atual.icone)?,
                excluido: None,
            }))
        })?;
        Ok(gravada.into())
    })
}

/// Grava o lancamento: sem `antes` cria um no espaco; com `antes` (o movimento como a tela o leu) altera so' o que
/// mudou.
///
/// # Errors
/// `registro.mudou` se o mesmo campo mudou em outro lugar depois de lido; `sessao.fechada` sem sessao aberta; ou a
/// [`Falha`] com o codigo do erro do nucleo.
pub fn salvar_lancamento(
    espaco: String,
    antes: Option<Movimento>,
    dados: DadosDoLancamento,
) -> Result<Movimento, Falha> {
    com_banco(|banco| {
        let Some(antes) = antes else {
            let campos = tipos::CamposLancamento {
                conta: Some(id_de(&dados.conta)?),
                categoria: Some(ids(dados.categoria)?),
                valor: Some(Dinheiro::de_centavos(dados.valor)),
                data: Some(data_de(&dados.data)?),
                descricao: Some(dados.descricao),
                ..Default::default()
            };
            return Ok(banco.criar(id_de(&espaco)?, campos)?.into());
        };
        let gravado = banco.alterar_com(id_de(&antes.id)?, |atual: &tipos::Lancamento| {
            let atual = Movimento::from(atual.clone());
            Ok(se_mudou(tipos::CamposLancamento {
                conta: lido(mudou(dados.conta, &antes.conta, &atual.conta)?, |c| {
                    id_de(&c)
                })?,
                categoria: lido(
                    mudou(dados.categoria, &antes.categoria, &atual.categoria)?,
                    ids,
                )?,
                valor: mudou(dados.valor, &antes.valor, &atual.valor)?.map(Dinheiro::de_centavos),
                data: lido(mudou(dados.data, &antes.data, &atual.data)?, |d| {
                    data_de(&d)
                })?,
                descricao: mudou(dados.descricao, &antes.descricao, &atual.descricao)?,
                ..Default::default()
            }))
        })?;
        Ok(gravado.into())
    })
}

/// Grava a transferencia: sem `antes` cria uma no espaco; com `antes` (o movimento como a tela o leu) altera so' o que
/// mudou.
///
/// # Errors
/// `registro.mudou` se o mesmo campo mudou em outro lugar depois de lido; `sessao.fechada` sem sessao aberta; ou a
/// [`Falha`] com o codigo do erro do nucleo.
pub fn salvar_transferencia(
    espaco: String,
    antes: Option<Movimento>,
    dados: DadosDaTransferencia,
) -> Result<Movimento, Falha> {
    com_banco(|banco| {
        let Some(antes) = antes else {
            let campos = tipos::CamposTransferencia {
                origem: Some(id_de(&dados.origem)?),
                destino: Some(id_de(&dados.destino)?),
                valor: Some(Dinheiro::de_centavos(dados.valor)),
                data: Some(data_de(&dados.data)?),
                descricao: Some(dados.descricao),
                ..Default::default()
            };
            return Ok(banco.criar(id_de(&espaco)?, campos)?.into());
        };
        let gravada = banco.alterar_com(id_de(&antes.id)?, |atual: &tipos::Transferencia| {
            let atual = Movimento::from(atual.clone());
            let destino = mudou(Some(dados.destino), &antes.destino, &atual.destino)?;
            Ok(se_mudou(tipos::CamposTransferencia {
                origem: lido(mudou(dados.origem, &antes.conta, &atual.conta)?, |c| {
                    id_de(&c)
                })?,
                destino: ids(destino.flatten())?,
                valor: mudou(dados.valor, &antes.valor, &atual.valor)?.map(Dinheiro::de_centavos),
                data: lido(mudou(dados.data, &antes.data, &atual.data)?, |d| {
                    data_de(&d)
                })?,
                descricao: mudou(dados.descricao, &antes.descricao, &atual.descricao)?,
                ..Default::default()
            }))
        })?;
        Ok(gravada.into())
    })
}

/// Exclui o registro: ele some das listas e das somas, e pode ser restaurado.
///
/// # Errors
/// `sessao.fechada` sem sessao aberta; ou a [`Falha`] com o codigo do erro do nucleo (`registro.em_uso` se outro
/// registro depender dele).
pub fn excluir(tipo: TipoDeRegistro, id: String) -> Result<(), Falha> {
    com_banco(|banco| {
        let id = id_de(&id)?;
        match tipo {
            TipoDeRegistro::Conta => drop(banco.excluir::<tipos::Conta>(id)?),
            TipoDeRegistro::Categoria => drop(banco.excluir::<tipos::Categoria>(id)?),
            TipoDeRegistro::Lancamento => drop(banco.excluir::<tipos::Lancamento>(id)?),
            TipoDeRegistro::Transferencia => drop(banco.excluir::<tipos::Transferencia>(id)?),
            TipoDeRegistro::ContaFixa => drop(banco.excluir::<tipos::Recorrencia>(id)?),
            TipoDeRegistro::Pulo => {
                banco.excluir::<tipos::Pulo>(id)?;
            }
            TipoDeRegistro::Teto => {
                banco.excluir::<tipos::Teto>(id)?;
            }
            TipoDeRegistro::Meta => drop(banco.excluir::<tipos::Objetivo>(id)?),
            TipoDeRegistro::Regra => drop(banco.excluir::<tipos::RegraDeCategoria>(id)?),
        }
        Ok(())
    })
}

/// Desfaz a exclusao do registro.
///
/// # Errors
/// `sessao.fechada` sem sessao aberta; ou a [`Falha`] com o codigo do erro do nucleo.
pub fn restaurar(tipo: TipoDeRegistro, id: String) -> Result<(), Falha> {
    com_banco(|banco| {
        let id = id_de(&id)?;
        match tipo {
            TipoDeRegistro::Conta => drop(banco.restaurar::<tipos::Conta>(id)?),
            TipoDeRegistro::Categoria => drop(banco.restaurar::<tipos::Categoria>(id)?),
            TipoDeRegistro::Lancamento => drop(banco.restaurar::<tipos::Lancamento>(id)?),
            TipoDeRegistro::Transferencia => drop(banco.restaurar::<tipos::Transferencia>(id)?),
            TipoDeRegistro::ContaFixa => drop(banco.restaurar::<tipos::Recorrencia>(id)?),
            TipoDeRegistro::Pulo => {
                banco.restaurar::<tipos::Pulo>(id)?;
            }
            TipoDeRegistro::Teto => {
                banco.restaurar::<tipos::Teto>(id)?;
            }
            TipoDeRegistro::Meta => drop(banco.restaurar::<tipos::Objetivo>(id)?),
            TipoDeRegistro::Regra => drop(banco.restaurar::<tipos::RegraDeCategoria>(id)?),
        }
        Ok(())
    })
}

// ---------------------------------------------------------------- cartao e compra parcelada

/// Em que pe' esta' a fatura.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SituacaoDaFatura {
    /// Ainda recebe compras.
    Aberta,
    /// Fechou e ainda nao venceu, com valor a pagar.
    Fechada,
    /// Nada a pagar.
    Paga,
    /// Venceu com valor a pagar.
    Vencida,
}

mesma_opcao!(
    SituacaoDaFatura,
    fin_core::SituacaoDaFatura,
    [Aberta, Fechada, Paga, Vencida]
);

/// Uma fatura do cartao, em centavos.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fatura {
    /// O mes do vencimento, `AAAA-MM`: o nome da fatura.
    pub mes: String,
    /// O dia do fechamento, `AAAA-MM-DD`.
    pub fechamento: String,
    /// O dia do vencimento, `AAAA-MM-DD`.
    pub vencimento: String,
    /// O total: compras menos estornos.
    pub valor: i64,
    /// Quanto do total saiu do cartao por transferencia: nao esta' em [`lancamentos_da_fatura`].
    pub transferido: i64,
    /// Quanto dos pagamentos feitos ate' o dia consultado ficou com ela.
    pub pago: i64,
    /// Quanto dos pagamentos marcados para depois vai ficar com ela.
    pub agendado: i64,
    /// Quanto falta pagar ou agendar.
    pub restante: i64,
    /// Em que pe' esta'.
    pub situacao: SituacaoDaFatura,
}

/// O cartao no dia consultado.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cartao {
    /// A conta do cartao.
    pub conta: Conta,
    /// O dia do fechamento (tambem o melhor dia de compra).
    pub dia_fechamento: u8,
    /// O dia do vencimento.
    pub dia_vencimento: u8,
    /// O limite menos o devido, parcelas futuras incluidas; vazio sem limite.
    pub disponivel: Option<i64>,
    /// As faturas, da mais velha para a mais nova.
    pub faturas: Vec<Fatura>,
}

/// O cartao com as faturas e o limite disponivel no dia `hoje`.
///
/// # Errors
/// `cartao.fatura` se a conta nao for cartao com os dias; ou a [`Falha`] com o codigo do erro do nucleo.
pub fn cartao(conta: String, hoje: String) -> Result<Cartao, Falha> {
    com_banco(|banco| {
        let c = banco.cartao(id_de(&conta)?, data_de(&hoje)?)?;
        Ok(Cartao {
            dia_fechamento: c.ciclo.dia_do_fechamento(),
            dia_vencimento: c.ciclo.dia_do_vencimento(),
            disponivel: c.disponivel.map(Dinheiro::centavos),
            faturas: c
                .faturas
                .into_iter()
                .map(|f| Fatura {
                    mes: f.mes.to_string(),
                    fechamento: f.fechamento.to_string(),
                    vencimento: f.vencimento.to_string(),
                    valor: f.valor.centavos(),
                    transferido: f.transferido.centavos(),
                    pago: f.pago.centavos(),
                    agendado: f.agendado.centavos(),
                    restante: f.restante.centavos(),
                    situacao: f.situacao.into(),
                })
                .collect(),
            conta: c.conta.into(),
        })
    })
}

/// Os lancamentos vivos de uma fatura do cartao (`mes` = `AAAA-MM`), do dia mais recente para o mais antigo.
///
/// # Errors
/// `cartao.fatura` se a conta nao for cartao com os dias; ou a [`Falha`] com o codigo do erro do nucleo.
pub fn lancamentos_da_fatura(conta: String, mes: String) -> Result<Vec<Movimento>, Falha> {
    com_banco(|banco| {
        let da_fatura = banco.lancamentos_da_fatura(id_de(&conta)?, tipos::Mes::de_iso(&mes)?)?;
        Ok(da_fatura.into_iter().map(Movimento::from).collect())
    })
}

/// Lanca uma compra em `parcelas` parcelas (de 2 a 120); devolve as parcelas, da primeira para a ultima.
///
/// # Errors
/// `lancamento.parcela` com parcelas fora do aceito; ou a [`Falha`] com o codigo do erro do nucleo.
pub fn parcelar(
    espaco: String,
    dados: DadosDoLancamento,
    parcelas: u16,
) -> Result<Vec<Movimento>, Falha> {
    com_banco(|banco| {
        let campos = tipos::CamposLancamento {
            conta: Some(id_de(&dados.conta)?),
            categoria: Some(id_opcional(dados.categoria.as_ref())?),
            valor: Some(Dinheiro::de_centavos(dados.valor)),
            data: Some(data_de(&dados.data)?),
            descricao: Some(dados.descricao),
            ..Default::default()
        };
        let criadas = banco.parcelar(id_de(&espaco)?, campos, parcelas)?;
        Ok(criadas.into_iter().map(Movimento::from).collect())
    })
}

/// Exclui as parcelas vivas da compra e devolve os identificadores delas (para desfazer com [`restaurar`]).
///
/// # Errors
/// `registro.nao_encontrado` se nao houver parcela viva; ou a [`Falha`] com o codigo do erro do nucleo.
pub fn excluir_compra(grupo: String) -> Result<Vec<String>, Falha> {
    com_banco(|banco| {
        let excluidas = banco.excluir_compra(id_de(&grupo)?)?;
        Ok(excluidas.into_iter().map(|l| l.id.to_string()).collect())
    })
}

/// Desfaz [`excluir_compra`]: as parcelas informadas voltam todas, numa transacao, ou nenhuma volta.
///
/// # Errors
/// `registro.nao_encontrado` ou `registro.referencia` (a conta saiu); ou a [`Falha`] com o codigo do erro do nucleo.
pub fn restaurar_compra(parcelas: Vec<String>) -> Result<(), Falha> {
    com_banco(|banco| {
        let ids = parcelas
            .iter()
            .map(|id| id_de(id))
            .collect::<Result<Vec<_>, _>>()?;
        banco.restaurar_compra(&ids)?;
        Ok(())
    })
}

// ---------------------------------------------------------------- contas fixas e o futuro

/// De quanto em quanto tempo a conta fixa volta.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Frequencia {
    /// Toda semana.
    Semanal,
    /// Todo mes.
    Mensal,
    /// Todo ano.
    Anual,
}

mesma_opcao!(Frequencia, tipos::Frequencia, [Semanal, Mensal, Anual]);

/// O que quem usa preenche numa conta fixa.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DadosDaContaFixa {
    /// A conta.
    pub conta: String,
    /// A categoria.
    pub categoria: Option<String>,
    /// O valor de cada vez, em centavos: negativo e' saida, positivo e' entrada.
    pub valor: i64,
    /// A descricao.
    pub descricao: String,
    /// De quanto em quanto tempo.
    pub frequencia: Frequencia,
    /// A cada quantos periodos (1 a 12).
    pub intervalo: u8,
    /// O dia do mes (mensal e anual); vazio usa o dia do inicio.
    pub dia: Option<u8>,
    /// A partir de quando, `AAAA-MM-DD`.
    pub inicio: String,
    /// Ate' quando, `AAAA-MM-DD`; vazio e' sem fim.
    pub fim: Option<String>,
}

/// Uma conta fixa.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ContaFixa {
    /// O identificador.
    pub id: String,
    /// O que quem usa preencheu.
    pub dados: DadosDaContaFixa,
}

impl From<tipos::Recorrencia> for ContaFixa {
    fn from(r: tipos::Recorrencia) -> Self {
        Self {
            id: r.id.to_string(),
            dados: DadosDaContaFixa {
                conta: r.conta.to_string(),
                categoria: r.categoria.map(|id| id.to_string()),
                valor: r.valor.centavos(),
                descricao: r.descricao,
                frequencia: r.frequencia.into(),
                intervalo: r.intervalo,
                dia: r.dia,
                inicio: r.inicio.to_string(),
                fim: r.fim.map(|d| d.to_string()),
            },
        }
    }
}

/// As contas fixas vivas do espaco, da mais antiga para a mais nova.
///
/// # Errors
/// `sessao.fechada` sem sessao aberta; ou a [`Falha`] com o codigo do erro do nucleo.
pub fn contas_fixas(espaco: String) -> Result<Vec<ContaFixa>, Falha> {
    com_banco(|banco| {
        let fixas = banco.recorrencias(id_de(&espaco)?)?;
        Ok(fixas.into_iter().map(ContaFixa::from).collect())
    })
}

/// Grava a conta fixa: sem `antes` cria uma no espaco; com `antes` (a conta fixa como a tela a leu) altera so' o que
/// mudou.
///
/// # Errors
/// `recorrencia.regra` com regra fora do aceito; `registro.mudou` se o mesmo campo mudou em outro lugar depois de lido;
/// ou a [`Falha`] com o codigo do erro do nucleo.
pub fn salvar_conta_fixa(
    espaco: String,
    antes: Option<ContaFixa>,
    dados: DadosDaContaFixa,
) -> Result<ContaFixa, Falha> {
    com_banco(|banco| {
        let Some(lida) = antes else {
            let campos = tipos::CamposRecorrencia {
                conta: Some(id_de(&dados.conta)?),
                categoria: Some(ids(dados.categoria)?),
                valor: Some(Dinheiro::de_centavos(dados.valor)),
                descricao: Some(dados.descricao),
                frequencia: Some(dados.frequencia.into()),
                intervalo: Some(dados.intervalo),
                dia: Some(dados.dia),
                inicio: Some(data_de(&dados.inicio)?),
                fim: Some(data_opcional(dados.fim.as_ref())?),
                excluido: None,
                // quem diz quando ela nasceu e' o nucleo
                cadastro: None,
            };
            return Ok(banco.criar(id_de(&espaco)?, campos)?.into());
        };
        let antes = lida.dados;
        let gravada = banco.alterar_com(id_de(&lida.id)?, |atual: &tipos::Recorrencia| {
            let atual = ContaFixa::from(atual.clone()).dados;
            Ok(se_mudou(tipos::CamposRecorrencia {
                conta: lido(mudou(dados.conta, &antes.conta, &atual.conta)?, |c| {
                    id_de(&c)
                })?,
                categoria: lido(
                    mudou(dados.categoria, &antes.categoria, &atual.categoria)?,
                    ids,
                )?,
                valor: mudou(dados.valor, &antes.valor, &atual.valor)?.map(Dinheiro::de_centavos),
                descricao: mudou(dados.descricao, &antes.descricao, &atual.descricao)?,
                frequencia: mudou(dados.frequencia, &antes.frequencia, &atual.frequencia)?
                    .map(Into::into),
                intervalo: mudou(dados.intervalo, &antes.intervalo, &atual.intervalo)?,
                dia: mudou(dados.dia, &antes.dia, &atual.dia)?,
                inicio: lido(mudou(dados.inicio, &antes.inicio, &atual.inicio)?, |d| {
                    data_de(&d)
                })?,
                fim: lido(mudou(dados.fim, &antes.fim, &atual.fim)?, |d| {
                    data_opcional(d.as_ref())
                })?,
                excluido: None,
                cadastro: None,
            }))
        })?;
        Ok(gravada.into())
    })
}

/// Uma ocorrencia de conta fixa ainda nao confirmada nem pulada.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Prevista {
    /// A conta fixa.
    pub fixa: ContaFixa,
    /// A competencia: `AAAA`, `AAAA-MM` ou `AAAA-MM-DD`.
    pub competencia: String,
    /// O dia em que cai, `AAAA-MM-DD`.
    pub data: String,
    /// Caiu antes de hoje.
    pub atrasada: bool,
}

/// As previstas do espaco entre as duas datas (as duas entram), por data.
///
/// # Errors
/// `sessao.fechada` sem sessao aberta; ou a [`Falha`] com o codigo do erro do nucleo.
pub fn previstas(
    espaco: String,
    de: String,
    ate: String,
    hoje: String,
) -> Result<Vec<Prevista>, Falha> {
    com_banco(|banco| {
        let previstas = banco.previstas(
            id_de(&espaco)?,
            data_de(&de)?,
            data_de(&ate)?,
            data_de(&hoje)?,
        )?;
        Ok(previstas
            .into_iter()
            .map(|p| Prevista {
                fixa: p.recorrencia.into(),
                competencia: p.competencia.to_string(),
                data: p.data.to_string(),
                atrasada: p.atrasada,
            })
            .collect())
    })
}

/// O que muda ao confirmar uma prevista; o que vier vazio fica como na conta fixa.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AjusteDaPrevista {
    /// O valor de verdade, em centavos.
    pub valor: Option<i64>,
    /// O dia de verdade, `AAAA-MM-DD`.
    pub data: Option<String>,
    /// A conta de verdade.
    pub conta: Option<String>,
}

/// Confirma a prevista: vira lancamento.
///
/// # Errors
/// `recorrencia.ja_resolvida` se a competencia ja' foi confirmada ou pulada; `recorrencia.competencia` se a conta
/// fixa nao tem a competencia; ou a [`Falha`] com o codigo do erro do nucleo.
pub fn confirmar(
    fixa: String,
    competencia: String,
    ajuste: AjusteDaPrevista,
) -> Result<Movimento, Falha> {
    com_banco(|banco| {
        let ajuste = tipos::CamposLancamento {
            valor: ajuste.valor.map(Dinheiro::de_centavos),
            data: data_opcional(ajuste.data.as_ref())?,
            conta: id_opcional(ajuste.conta.as_ref())?,
            ..Default::default()
        };
        let lancamento = banco.confirmar(
            id_de(&fixa)?,
            tipos::Competencia::de_texto(&competencia)?,
            ajuste,
        )?;
        Ok(lancamento.into())
    })
}

/// Pula a prevista e devolve o identificador do pulo (para desfazer com [`excluir`]).
///
/// # Errors
/// `recorrencia.ja_resolvida` se a competencia ja' foi confirmada ou pulada; ou a [`Falha`] com o codigo do erro.
pub fn pular(fixa: String, competencia: String) -> Result<String, Falha> {
    com_banco(|banco| {
        let pulo = banco.pular(id_de(&fixa)?, tipos::Competencia::de_texto(&competencia)?)?;
        Ok(pulo.id.to_string())
    })
}

/// Uma conta fixa que o historico sugere.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SugestaoDeFixa {
    /// A conta.
    pub conta: String,
    /// A categoria do lancamento mais recente.
    pub categoria: Option<String>,
    /// A descricao do lancamento mais recente.
    pub descricao: String,
    /// O valor do lancamento mais recente, em centavos.
    pub valor: i64,
    /// O dia do mes do lancamento mais recente.
    pub dia: u8,
    /// O dia do lancamento mais recente, `AAAA-MM-DD`: a conta fixa comeca no mes seguinte.
    pub ultima: String,
    /// Em quantos dos ultimos meses apareceu.
    pub meses: u8,
}

/// As contas fixas que o historico do espaco sugere no dia `hoje`, da maior para a menor.
///
/// # Errors
/// `sessao.fechada` sem sessao aberta; ou a [`Falha`] com o codigo do erro do nucleo.
pub fn sugestoes_de_fixas(espaco: String, hoje: String) -> Result<Vec<SugestaoDeFixa>, Falha> {
    com_banco(|banco| {
        let sugestoes = banco.sugestoes(id_de(&espaco)?, data_de(&hoje)?)?;
        Ok(sugestoes
            .into_iter()
            .map(|s| SugestaoDeFixa {
                conta: s.conta.to_string(),
                categoria: s.categoria.map(|id| id.to_string()),
                descricao: s.descricao,
                valor: s.valor.centavos(),
                dia: s.dia,
                ultima: s.ultima.to_string(),
                meses: s.meses,
            })
            .collect())
    })
}

/// Um dia do futuro, em centavos.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiaProjetado {
    /// O dia, `AAAA-MM-DD`.
    pub data: String,
    /// O que entra no dia.
    pub entradas: i64,
    /// O que sai no dia (zero ou negativo).
    pub saidas: i64,
    /// O saldo das contas que nao sao cartao no fim do dia.
    pub saldo: i64,
}

/// O saldo projetado do espaco, dia a dia, de `hoje` ate' `ate` (no maximo 400 dias).
///
/// # Errors
/// `sessao.fechada` sem sessao aberta; ou a [`Falha`] com o codigo do erro do nucleo.
pub fn projecao(espaco: String, hoje: String, ate: String) -> Result<Vec<DiaProjetado>, Falha> {
    com_banco(|banco| {
        let dias = banco.projecao(id_de(&espaco)?, data_de(&hoje)?, data_de(&ate)?)?;
        Ok(dias
            .into_iter()
            .map(|d| DiaProjetado {
                data: d.data.to_string(),
                entradas: d.entradas.centavos(),
                saidas: d.saidas.centavos(),
                saldo: d.saldo.centavos(),
            })
            .collect())
    })
}

// ---------------------------------------------------------------- as leituras

/// O que a lista de movimentos deve trazer. O que fica vazio nao filtra.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct FiltroDeMovimentos {
    /// A partir deste dia (ele entra), `AAAA-MM-DD`.
    pub de: Option<String>,
    /// Ate' este dia (ele entra), `AAAA-MM-DD`.
    pub ate: Option<String>,
    /// So' o que passou por esta conta.
    pub conta: Option<String>,
    /// So' os lancamentos desta categoria e das que sao parte dela.
    pub categoria: Option<String>,
    /// So' entradas, so' saidas ou so' transferencias.
    pub sentido: Option<SentidoDoMovimento>,
    /// O que quem usa digitou na busca.
    pub texto: Option<String>,
    /// Continua depois do ultimo movimento da pagina anterior: o dia dele...
    pub depois_da_data: Option<String>,
    /// ...e o identificador dele. Os dois vem juntos.
    pub depois_do_id: Option<String>,
    /// Quantos movimentos trazer; zero pede o maximo.
    pub limite: u32,
}

/// Os movimentos do espaco que passam no filtro, do dia mais recente para o mais antigo.
///
/// # Errors
/// `sessao.fechada` sem sessao aberta; ou a [`Falha`] com o codigo do erro do nucleo.
pub fn movimentos(espaco: String, filtro: FiltroDeMovimentos) -> Result<Vec<Movimento>, Falha> {
    com_banco(|banco| {
        let depois_de = match (&filtro.depois_da_data, &filtro.depois_do_id) {
            (Some(data), Some(id)) => Some((data_de(data)?, id_de(id)?)),
            _ => None,
        };
        let do_nucleo = fin_core::Filtro {
            de: data_opcional(filtro.de.as_ref())?,
            ate: data_opcional(filtro.ate.as_ref())?,
            conta: id_opcional(filtro.conta.as_ref())?,
            categoria: id_opcional(filtro.categoria.as_ref())?,
            sentido: filtro.sentido.map(Into::into),
            texto: filtro.texto,
            depois_de,
            limite: filtro.limite,
        };
        let lista = banco.movimentos(id_de(&espaco)?, &do_nucleo)?;
        Ok(lista.into_iter().map(Movimento::from).collect())
    })
}

/// Uma conta com o saldo dela.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SaldoDaConta {
    /// A conta.
    pub conta: Conta,
    /// O saldo, em centavos.
    pub saldo: i64,
}

/// Onde o dinheiro do espaco esta'.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Posicao {
    /// Cada conta com o saldo dela, da mais antiga para a mais nova.
    pub contas: Vec<SaldoDaConta>,
    /// A soma dos saldos, em centavos.
    pub total: i64,
}

/// A posicao do espaco: o saldo de cada conta e a soma. Com `ate`, so' conta o que aconteceu ate' aquele dia.
///
/// # Errors
/// `sessao.fechada` sem sessao aberta; ou a [`Falha`] com o codigo do erro do nucleo.
pub fn posicao(espaco: String, ate: Option<String>) -> Result<Posicao, Falha> {
    com_banco(|banco| {
        let p = banco.posicao(id_de(&espaco)?, data_opcional(ate.as_ref())?)?;
        Ok(Posicao {
            total: p.total.centavos(),
            contas: p
                .contas
                .into_iter()
                .map(|(conta, saldo)| SaldoDaConta {
                    conta: conta.into(),
                    saldo: saldo.centavos(),
                })
                .collect(),
        })
    })
}

/// O que entrou e o que saiu num periodo, em centavos.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Totais {
    /// A soma das entradas (positiva).
    pub entradas: i64,
    /// A soma das saidas (negativa).
    pub saidas: i64,
}

/// O que entrou e o que saiu do espaco entre os dois dias (os dois entram).
///
/// # Errors
/// `sessao.fechada` sem sessao aberta; ou a [`Falha`] com o codigo do erro do nucleo.
pub fn totais(espaco: String, de: String, ate: String) -> Result<Totais, Falha> {
    com_banco(|banco| {
        let t = banco.totais(id_de(&espaco)?, data_de(&de)?, data_de(&ate)?)?;
        Ok(Totais {
            entradas: t.entradas.centavos(),
            saidas: t.saidas.centavos(),
        })
    })
}

/// O que quem usa o espaco costuma escolher.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Habitos {
    /// A conta do ultimo lancamento.
    pub conta: Option<String>,
    /// As categorias de despesa mais usadas, da mais frequente para a menos.
    pub despesas: Vec<String>,
    /// As categorias de receita mais usadas, da mais frequente para a menos.
    pub receitas: Vec<String>,
}

/// Os habitos do espaco, para o aplicativo sugerir a conta e as categorias.
///
/// # Errors
/// `sessao.fechada` sem sessao aberta; ou a [`Falha`] com o codigo do erro do nucleo.
pub fn habitos(espaco: String) -> Result<Habitos, Falha> {
    com_banco(|banco| {
        let h = banco.habitos(id_de(&espaco)?)?;
        let textos = |ids: Vec<Id>| ids.iter().map(Id::to_string).collect();
        Ok(Habitos {
            conta: h.conta.map(|id| id.to_string()),
            despesas: textos(h.despesas),
            receitas: textos(h.receitas),
        })
    })
}

/// Um numero da linha que pode ser o valor ou parte do nome (`loja 24 horas`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValorEmDuvida {
    /// O valor que ele seria, em centavos, ja' com o sinal.
    pub valor: i64,
    /// A linha com o numero escrito como dinheiro (`loja 24,00 horas`): o que fica escrito se ele for o valor.
    pub linha: String,
}

/// O que foi entendido de uma linha digitada.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rascunho {
    /// O valor em centavos, ja' com o sinal; vazio se a linha nao traz valor.
    pub valor: Option<i64>,
    /// O numero que pode ser o valor, quando nao da' para ter certeza (e ai' `valor` vem vazio).
    pub duvida: Option<ValorEmDuvida>,
    /// A conta sugerida.
    pub conta: Option<String>,
    /// A categoria sugerida.
    pub categoria: Option<String>,
    /// A descricao.
    pub descricao: String,
}

/// Le uma linha digitada (`mercado 84,90 carteira`) e devolve o rascunho do lancamento. Nada e' gravado. O valor e a
/// conta que quem usa ja' escolheu fora da linha (`com_valor`, `com_conta`) nao sao procurados nela.
///
/// # Errors
/// `sessao.fechada` sem sessao aberta; ou a [`Falha`] com o codigo do erro do nucleo.
pub fn interpretar(
    espaco: String,
    linha: String,
    com_valor: bool,
    com_conta: bool,
) -> Result<Rascunho, Falha> {
    com_banco(|banco| {
        let escolhido = fin_core::Escolhido {
            valor: com_valor,
            conta: com_conta,
        };
        let r = banco.interpretar_com(id_de(&espaco)?, &linha, escolhido)?;
        Ok(Rascunho {
            valor: r.valor.map(Dinheiro::centavos),
            duvida: r.duvida.map(|d| ValorEmDuvida {
                valor: d.valor.centavos(),
                linha: d.linha,
            }),
            conta: r.conta.map(|id| id.to_string()),
            categoria: r.categoria.map(|id| id.to_string()),
            descricao: r.descricao,
        })
    })
}

// ---------------------------------------------------------------- o diagnostico

/// O resultado do autoteste do nucleo.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Autoteste {
    /// A versao do nucleo.
    pub versao: String,
    /// A versao da cifra compilada no programa.
    pub cifra: String,
    /// A versao do desenho das tabelas.
    pub esquema: u32,
    /// A linha lida de volta do banco cifrado.
    pub linha: String,
    /// O arquivo gravado nao e' legivel sem a chave.
    pub arquivo_ilegivel: bool,
    /// Outra chave nao abriu o arquivo.
    pub outra_chave_recusada: bool,
    /// Todas as provas passaram.
    pub passou: bool,
}

/// Roda o autoteste do nucleo numa pasta em que o aplicativo pode gravar (a pasta temporaria dele).
///
/// # Errors
/// A [`Falha`] com o codigo do erro do nucleo.
pub fn autoteste(pasta: String) -> Result<Autoteste, Falha> {
    let r = fin_core::diagnostico::autoteste(Path::new(&pasta))?;
    Ok(Autoteste {
        passou: r.passou(),
        versao: r.versao,
        cifra: r.cifra,
        esquema: r.esquema,
        linha: r.linha,
        arquivo_ilegivel: r.arquivo_ilegivel,
        outra_chave_recusada: r.outra_chave_recusada,
    })
}

// ---------------------------------------------------------------- plano do mes e metas

fn mes_de(texto: &str) -> Result<tipos::Mes, Erro> {
    Ok(tipos::Mes::de_iso(texto)?)
}

/// Um teto do plano do mes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Teto {
    /// O identificador.
    pub id: String,
    /// A categoria (mae); vazio e' o teto do mes inteiro.
    pub categoria: Option<String>,
    /// O valor em centavos; vazio tira o teto a partir de `desde`.
    pub valor: Option<i64>,
    /// O primeiro mes em que vale, `AAAA-MM`.
    pub desde: String,
}

impl From<tipos::Teto> for Teto {
    fn from(t: tipos::Teto) -> Self {
        Self {
            id: t.id.to_string(),
            categoria: t.categoria.map(|c| c.to_string()),
            valor: t.valor.map(Dinheiro::centavos),
            desde: t.desde.to_string(),
        }
    }
}

/// Os tetos vivos do espaco, do mais antigo para o mais novo.
///
/// # Errors
/// `sessao.fechada` sem sessao aberta; ou a [`Falha`] com o codigo do erro do nucleo.
pub fn tetos(espaco: String) -> Result<Vec<Teto>, Falha> {
    com_banco(|banco| {
        Ok(banco
            .tetos(id_de(&espaco)?)?
            .into_iter()
            .map(Teto::from)
            .collect())
    })
}

/// Poe o teto da categoria (vazia = do mes inteiro) a partir do mes `desde`; valor vazio tira. Os meses de antes
/// continuam com o teto que tinham. No mesmo mes, troca o valor do teto que ja' havia.
///
/// # Errors
/// `teto.valor` com valor que nao e' positivo; `categoria.nivel` em categoria filha; `categoria.natureza` em
/// categoria de receita; ou a [`Falha`] com o codigo do erro do nucleo.
pub fn definir_teto(
    espaco: String,
    categoria: Option<String>,
    valor: Option<i64>,
    desde: String,
) -> Result<Teto, Falha> {
    com_banco(|banco| {
        let espaco = id_de(&espaco)?;
        let categoria = id_opcional(categoria.as_ref())?;
        let valor = valor.map(Dinheiro::de_centavos);
        let desde = mes_de(&desde)?;
        let no_mesmo_mes = banco
            .tetos(espaco)?
            .into_iter()
            .filter(|t| t.categoria == categoria && t.desde == desde)
            .max_by_key(|t| (t.alterado_em, t.id));
        let gravado: tipos::Teto = match no_mesmo_mes {
            Some(atual) if atual.valor == valor => atual,
            Some(atual) => banco.alterar(
                atual.id,
                tipos::CamposTeto {
                    valor: Some(valor),
                    ..Default::default()
                },
            )?,
            None => banco.criar(
                espaco,
                tipos::CamposTeto {
                    categoria: Some(categoria),
                    valor: Some(valor),
                    desde: Some(desde),
                    excluido: None,
                },
            )?,
        };
        Ok(gravado.into())
    })
}

/// O que quem usa preenche numa meta.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DadosDaMeta {
    /// O nome.
    pub nome: String,
    /// Quanto se quer juntar, em centavos.
    pub alvo: i64,
    /// O mes em que comeca, `AAAA-MM`.
    pub inicio: String,
    /// O ultimo mes, `AAAA-MM`.
    pub prazo: String,
    /// A conta em que o dinheiro da meta fica.
    pub conta: String,
    /// O simbolo da cor.
    pub cor: Option<String>,
    /// O simbolo do icone.
    pub icone: Option<String>,
}

/// Uma meta.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Meta {
    /// O identificador.
    pub id: String,
    /// O que quem usa preencheu.
    pub dados: DadosDaMeta,
}

impl From<tipos::Objetivo> for Meta {
    fn from(o: tipos::Objetivo) -> Self {
        Self {
            id: o.id.to_string(),
            dados: DadosDaMeta {
                nome: o.nome,
                alvo: o.alvo.centavos(),
                inicio: o.inicio.to_string(),
                prazo: o.prazo.to_string(),
                conta: o.conta.to_string(),
                cor: o.cor,
                icone: o.icone,
            },
        }
    }
}

/// As metas vivas do espaco, pelo prazo.
///
/// # Errors
/// `sessao.fechada` sem sessao aberta; ou a [`Falha`] com o codigo do erro do nucleo.
pub fn metas(espaco: String) -> Result<Vec<Meta>, Falha> {
    com_banco(|banco| {
        Ok(banco
            .metas(id_de(&espaco)?)?
            .into_iter()
            .map(Meta::from)
            .collect())
    })
}

/// Grava a meta: sem `antes` cria uma no espaco; com `antes` (a meta como a tela a leu) altera so' o que mudou.
///
/// # Errors
/// `meta.campos` com alvo que nao e' positivo ou prazo antes do inicio; `registro.em_uso` se a conta ja' for de
/// outra meta; `registro.referencia` se a conta for cartao; `registro.mudou` se o mesmo campo mudou em outro lugar
/// depois de lido; ou a [`Falha`] com o codigo do erro do nucleo.
pub fn salvar_meta(espaco: String, antes: Option<Meta>, dados: DadosDaMeta) -> Result<Meta, Falha> {
    com_banco(|banco| {
        let Some(lida) = antes else {
            let campos = tipos::CamposObjetivo {
                nome: Some(dados.nome),
                alvo: Some(Dinheiro::de_centavos(dados.alvo)),
                inicio: Some(mes_de(&dados.inicio)?),
                prazo: Some(mes_de(&dados.prazo)?),
                conta: Some(id_de(&dados.conta)?),
                cor: Some(dados.cor),
                icone: Some(dados.icone),
                excluido: None,
            };
            return Ok(banco.criar(id_de(&espaco)?, campos)?.into());
        };
        let antes = lida.dados;
        let gravada = banco.alterar_com(id_de(&lida.id)?, |atual: &tipos::Objetivo| {
            let atual = Meta::from(atual.clone()).dados;
            Ok(se_mudou(tipos::CamposObjetivo {
                nome: mudou(dados.nome, &antes.nome, &atual.nome)?,
                alvo: mudou(dados.alvo, &antes.alvo, &atual.alvo)?.map(Dinheiro::de_centavos),
                inicio: lido(mudou(dados.inicio, &antes.inicio, &atual.inicio)?, |m| {
                    mes_de(&m)
                })?,
                prazo: lido(mudou(dados.prazo, &antes.prazo, &atual.prazo)?, |m| {
                    mes_de(&m)
                })?,
                conta: lido(mudou(dados.conta, &antes.conta, &atual.conta)?, |c| {
                    id_de(&c)
                })?,
                cor: mudou(dados.cor, &antes.cor, &atual.cor)?,
                icone: mudou(dados.icone, &antes.icone, &atual.icone)?,
                excluido: None,
            }))
        })?;
        Ok(gravada.into())
    })
}

/// De onde vem a base do mes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Origem {
    /// O teto do mes.
    Teto,
    /// Sem teto: a renda prevista.
    Renda,
}

mesma_opcao!(Origem, tipos::Origem, [Teto, Renda]);

/// Uma categoria contra o teto dela.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SituacaoDaCategoria {
    /// Sem teto.
    SemTeto,
    /// Abaixo de 80%.
    Folga,
    /// De 80% ate' abaixo do teto.
    Perto,
    /// No teto ou acima.
    Estourou,
}

mesma_opcao!(
    SituacaoDaCategoria,
    tipos::SituacaoDaCategoria,
    [SemTeto, Folga, Perto, Estourou]
);

/// Uma meta contra o prazo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SituacaoDaMeta {
    /// Chegou ao alvo.
    Concluida,
    /// Alem do esperado.
    Adiantada,
    /// No esperado.
    EmDia,
    /// Abaixo do esperado ou com o prazo vencido.
    Atrasada,
}

mesma_opcao!(
    SituacaoDaMeta,
    tipos::SituacaoDaMeta,
    [Concluida, Adiantada, EmDia, Atrasada]
);

/// Uma categoria no plano, em centavos.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CategoriaNoPlano {
    /// A categoria; vazio e' o que nao tem categoria.
    pub categoria: Option<String>,
    /// O teto, se houver.
    pub teto: Option<i64>,
    /// O lancado mais o previsto no mes.
    pub gasto: i64,
    /// Contra o teto.
    pub situacao: SituacaoDaCategoria,
}

/// Uma meta no plano, em centavos.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MetaNoPlano {
    /// A meta.
    pub meta: String,
    /// O saldo da conta dela hoje.
    pub guardado: i64,
    /// O aporte do mes para chegar no prazo.
    pub sugerido: i64,
    /// O que entrou na conta dela neste mes.
    pub feito: i64,
    /// O que ainda falta aportar neste mes.
    pub falta: i64,
    /// Contra o prazo.
    pub situacao: SituacaoDaMeta,
}

/// O plano do mes, em centavos.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlanoDoMes {
    /// A base do mes; vazio sem teto e sem renda.
    pub base: Option<i64>,
    /// De onde veio a base.
    pub origem: Option<Origem>,
    /// O que entrou e o que vai entrar no mes.
    pub renda_prevista: i64,
    /// A base menos o gasto, o previsto e o que falta aportar; negativo e' "acima do plano".
    pub sobra: Option<i64>,
    /// Os dias que faltam no mes, contando hoje.
    pub dias: u8,
    /// Quanto da' para gastar por dia; vazio se nao sobra.
    pub por_dia: Option<i64>,
    /// O teto passa da renda prevista.
    pub teto_acima_da_renda: bool,
    /// As categorias com gasto ou teto no mes.
    pub categorias: Vec<CategoriaNoPlano>,
    /// As metas vivas.
    pub metas: Vec<MetaNoPlano>,
}

impl From<tipos::PlanoDoMes> for PlanoDoMes {
    fn from(p: tipos::PlanoDoMes) -> Self {
        Self {
            base: p.base.map(Dinheiro::centavos),
            origem: p.origem.map(Origem::from),
            renda_prevista: p.renda_prevista.centavos(),
            sobra: p.sobra.map(Dinheiro::centavos),
            dias: p.dias,
            por_dia: p.por_dia.map(Dinheiro::centavos),
            teto_acima_da_renda: p.teto_acima_da_renda,
            categorias: p
                .categorias
                .into_iter()
                .map(|c| CategoriaNoPlano {
                    categoria: c.categoria.map(|id| id.to_string()),
                    teto: c.teto.map(Dinheiro::centavos),
                    gasto: c.gasto.centavos(),
                    situacao: c.situacao.into(),
                })
                .collect(),
            metas: p
                .metas
                .into_iter()
                .map(|m| MetaNoPlano {
                    meta: m.meta.to_string(),
                    guardado: m.guardado.centavos(),
                    sugerido: m.sugerido.centavos(),
                    feito: m.feito.centavos(),
                    falta: m.falta.centavos(),
                    situacao: m.situacao.into(),
                })
                .collect(),
        }
    }
}

/// O plano do mes de `hoje` (`AAAA-MM-DD`): quanto ainda da' para gastar, as categorias e as metas.
///
/// # Errors
/// `sessao.fechada` sem sessao aberta; ou a [`Falha`] com o codigo do erro do nucleo.
pub fn plano(espaco: String, hoje: String) -> Result<PlanoDoMes, Falha> {
    com_banco(|banco| Ok(banco.plano(id_de(&espaco)?, data_de(&hoje)?)?.into()))
}
