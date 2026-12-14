// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Os registros do gaiafin e os campos que uma mudanca traz.
//!
//! Cada registro tem um tipo de campos (`Campos...`) em que tudo e' opcional: o que vem preenchido e' o que a
//! mudanca grava, o resto fica como estava. Criar e' uma mudanca sobre nada, e por isso pede os campos
//! obrigatorios. Excluir e' marcar o registro como excluido; nada e' apagado, e desfazer e' tirar a marca.

use crate::{texto, Data, Dinheiro, Id, Instante, Invalido, Mudanca};
use serde::{Deserialize, Deserializer, Serialize};

/// Declara uma lista fechada de opcoes com o texto de cada uma (o mesmo no banco e na operacao gravada).
macro_rules! opcoes {
    ($(#[$doc:meta])* $nome:ident { $($(#[$doc_da_opcao:meta])* $opcao:ident => $texto:literal),+ $(,)? }) => {
        $(#[$doc])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
        pub enum $nome {
            $($(#[$doc_da_opcao])* #[serde(rename = $texto)] $opcao),+
        }

        impl $nome {
            /// Todas as opcoes.
            pub const TODAS: &'static [Self] = &[$(Self::$opcao),+];

            /// O texto que e' gravado.
            #[must_use]
            pub const fn texto(self) -> &'static str {
                match self {
                    $(Self::$opcao => $texto),+
                }
            }

            /// A opcao a partir do texto gravado; `None` se nao for nenhuma.
            #[must_use]
            pub fn de_texto(texto: &str) -> Option<Self> {
                Self::TODAS.iter().copied().find(|o| o.texto() == texto)
            }
        }
    };
}

opcoes! {
    /// De quem e' o espaco.
    TipoEspaco {
        /// De uma pessoa so'.
        Pessoal => "pessoal",
        /// Da casa: o que e' dividido entre quem mora junto.
        Casa => "casa",
        /// De um negocio proprio.
        Negocio => "negocio",
    }
}

opcoes! {
    /// Onde o dinheiro da conta esta'.
    TipoConta {
        /// Conta corrente.
        Corrente => "corrente",
        /// Poupanca.
        Poupanca => "poupanca",
        /// Dinheiro em especie.
        Dinheiro => "dinheiro",
        /// Cartao de credito.
        Cartao => "cartao",
        /// Dinheiro aplicado.
        Investimento => "investimento",
    }
}

opcoes! {
    /// De que lado do orcamento a categoria fica.
    Natureza {
        /// O que se gasta.
        Despesa => "despesa",
        /// O que se recebe.
        Receita => "receita",
    }
}

/// O que todo registro tem.
pub trait Registro: Sized + Clone {
    /// Os campos que uma mudanca deste registro traz.
    type Campos: Campos<Registro = Self>;

    /// O identificador.
    fn id(&self) -> Id;

    /// O espaco a que o registro pertence (o do espaco e' ele mesmo).
    fn espaco(&self) -> Id;

    /// O registro esta' marcado como excluido.
    fn excluido(&self) -> bool;

    /// Confere o que da' para conferir olhando so' para o registro.
    ///
    /// # Errors
    /// O [`Invalido`] da regra quebrada.
    fn conferir(&self) -> Result<(), Invalido>;
}

/// Os campos de uma mudanca: o que vem preenchido e' gravado, o resto fica como estava.
pub trait Campos: Sized + Clone + Default {
    /// O registro que estes campos mudam.
    type Registro: Registro<Campos = Self>;

    /// Os campos prontos para gravar: textos sem espacos nas pontas.
    ///
    /// # Errors
    /// [`Invalido::Texto`] se um texto nao puder ser gravado.
    fn normalizar(self) -> Result<Self, Invalido>;

    /// O registro depois da mudanca. Sem registro atual a mudanca e' a criacao, com o identificador, o espaco e o
    /// instante informados; com registro atual, o identificador, o espaco e a criacao dele sao mantidos.
    ///
    /// # Errors
    /// [`Invalido::Incompleto`] se for criacao e faltar campo obrigatorio.
    fn sobre(
        &self,
        atual: Option<&Self::Registro>,
        id: Id,
        espaco: Id,
        quando: Instante,
    ) -> Result<Self::Registro, Invalido>;

    /// A marca de exclusao que a mudanca traz, se trouxer.
    fn marca(&self) -> Option<bool>;

    /// Os campos de uma mudanca que so' poe ou tira a marca de exclusao.
    #[must_use]
    fn so_a_marca(excluido: bool) -> Self;

    /// Os campos embrulhados na mudanca do registro deles.
    #[must_use]
    fn mudanca(self) -> Mudanca;
}

/// O valor que a mudanca traz ou, se ela nao trouxer, o que o registro ja' tinha.
fn manter<T>(novo: Option<T>, atual: Option<T>) -> Result<T, Invalido> {
    novo.or(atual).ok_or(Invalido::Incompleto)
}

/// Le um campo que pode ser esvaziado: ausente fica `None` (nao mexe); presente fica `Some`, com `null` dentro
/// para esvaziar.
fn presente<'de, T, D>(d: D) -> Result<Option<Option<T>>, D::Error>
where
    T: Deserialize<'de>,
    D: Deserializer<'de>,
{
    Option::<T>::deserialize(d).map(Some)
}

fn nome_opcional(nome: Option<String>) -> Result<Option<String>, Invalido> {
    nome.as_deref().map(texto::nome).transpose()
}

fn simbolo_opcional(simbolo: Option<Option<String>>) -> Result<Option<Option<String>>, Invalido> {
    simbolo
        .map(|s| s.as_deref().map(texto::simbolo).transpose())
        .transpose()
}

/// O campo que pode ser esvaziado: o que a mudanca traz ou, se ela nao trouxer, o que o registro ja' tinha.
fn manter_opcional<T: Clone>(novo: &Option<Option<T>>, atual: Option<&Option<T>>) -> Option<T> {
    novo.clone().or_else(|| atual.cloned()).unwrap_or(None)
}

fn descricao_opcional(descricao: Option<String>) -> Result<Option<String>, Invalido> {
    descricao.as_deref().map(texto::descricao).transpose()
}

fn dentro_do_limite(valor: Dinheiro) -> Result<(), Invalido> {
    if valor.dentro_do_limite() {
        Ok(())
    } else {
        Err(Invalido::ForaDoLimite)
    }
}

// ---------------------------------------------------------------- espaco

/// Um espaco: a raiz de tudo. Contas, categorias, lancamentos e transferencias pertencem a um espaco.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Espaco {
    /// O identificador.
    pub id: Id,
    /// O nome que quem usa deu.
    pub nome: String,
    /// De quem e' o espaco.
    pub tipo: TipoEspaco,
    /// Quando foi criado.
    pub criado_em: Instante,
    /// Quando mudou pela ultima vez.
    pub alterado_em: Instante,
    /// Esta' marcado como excluido.
    pub excluido: bool,
}

/// Os campos de uma mudanca de [`Espaco`]. Para criar: `nome` e `tipo`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct CamposEspaco {
    /// O nome.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub nome: Option<String>,
    /// De quem e' o espaco.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tipo: Option<TipoEspaco>,
    /// A marca de exclusao.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub excluido: Option<bool>,
}

impl Registro for Espaco {
    type Campos = CamposEspaco;

    fn id(&self) -> Id {
        self.id
    }

    fn espaco(&self) -> Id {
        self.id
    }

    fn excluido(&self) -> bool {
        self.excluido
    }

    fn conferir(&self) -> Result<(), Invalido> {
        Ok(())
    }
}

impl Campos for CamposEspaco {
    type Registro = Espaco;

    fn normalizar(mut self) -> Result<Self, Invalido> {
        self.nome = nome_opcional(self.nome)?;
        Ok(self)
    }

    fn sobre(
        &self,
        atual: Option<&Espaco>,
        id: Id,
        _espaco: Id,
        quando: Instante,
    ) -> Result<Espaco, Invalido> {
        Ok(Espaco {
            id: atual.map_or(id, |a| a.id),
            nome: manter(self.nome.clone(), atual.map(|a| a.nome.clone()))?,
            tipo: manter(self.tipo, atual.map(|a| a.tipo))?,
            criado_em: atual.map_or(quando, |a| a.criado_em),
            alterado_em: quando,
            excluido: self.excluido.or(atual.map(|a| a.excluido)).unwrap_or(false),
        })
    }

    fn marca(&self) -> Option<bool> {
        self.excluido
    }

    fn so_a_marca(excluido: bool) -> Self {
        Self {
            excluido: Some(excluido),
            ..Self::default()
        }
    }

    fn mudanca(self) -> Mudanca {
        Mudanca::Espaco(self)
    }
}

// ---------------------------------------------------------------- conta

/// Uma conta: onde o dinheiro esta' (banco, carteira, cartao).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Conta {
    /// O identificador.
    pub id: Id,
    /// O espaco a que pertence.
    pub espaco: Id,
    /// O nome que quem usa deu.
    pub nome: String,
    /// Onde o dinheiro esta'.
    pub tipo: TipoConta,
    /// O saldo que a conta tinha antes do primeiro lancamento.
    pub saldo_inicial: Dinheiro,
    /// Fora de uso: segue nos lancamentos antigos e sai das listas de escolha.
    pub arquivada: bool,
    /// O simbolo da cor que o aplicativo mostra; `None` enquanto ninguem escolheu.
    pub cor: Option<String>,
    /// O simbolo do icone que o aplicativo mostra; `None` enquanto ninguem escolheu.
    pub icone: Option<String>,
    /// Quando foi criada.
    pub criado_em: Instante,
    /// Quando mudou pela ultima vez.
    pub alterado_em: Instante,
    /// Esta' marcada como excluida.
    pub excluido: bool,
}

/// Os campos de uma mudanca de [`Conta`]. Para criar: `nome` e `tipo`; o saldo inicial nasce em zero.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct CamposConta {
    /// O nome.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub nome: Option<String>,
    /// Onde o dinheiro esta'.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tipo: Option<TipoConta>,
    /// O saldo antes do primeiro lancamento.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub saldo_inicial: Option<Dinheiro>,
    /// Fora de uso.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub arquivada: Option<bool>,
    /// O simbolo da cor: `Some(None)` tira a cor escolhida.
    #[serde(skip_serializing_if = "Option::is_none", deserialize_with = "presente")]
    pub cor: Option<Option<String>>,
    /// O simbolo do icone: `Some(None)` tira o icone escolhido.
    #[serde(skip_serializing_if = "Option::is_none", deserialize_with = "presente")]
    pub icone: Option<Option<String>>,
    /// A marca de exclusao.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub excluido: Option<bool>,
}

impl Registro for Conta {
    type Campos = CamposConta;

    fn id(&self) -> Id {
        self.id
    }

    fn espaco(&self) -> Id {
        self.espaco
    }

    fn excluido(&self) -> bool {
        self.excluido
    }

    fn conferir(&self) -> Result<(), Invalido> {
        dentro_do_limite(self.saldo_inicial)
    }
}

impl Campos for CamposConta {
    type Registro = Conta;

    fn normalizar(mut self) -> Result<Self, Invalido> {
        self.nome = nome_opcional(self.nome)?;
        self.cor = simbolo_opcional(self.cor)?;
        self.icone = simbolo_opcional(self.icone)?;
        Ok(self)
    }

    fn sobre(
        &self,
        atual: Option<&Conta>,
        id: Id,
        espaco: Id,
        quando: Instante,
    ) -> Result<Conta, Invalido> {
        Ok(Conta {
            id: atual.map_or(id, |a| a.id),
            espaco: atual.map_or(espaco, |a| a.espaco),
            nome: manter(self.nome.clone(), atual.map(|a| a.nome.clone()))?,
            tipo: manter(self.tipo, atual.map(|a| a.tipo))?,
            saldo_inicial: self
                .saldo_inicial
                .or(atual.map(|a| a.saldo_inicial))
                .unwrap_or(Dinheiro::ZERO),
            arquivada: self
                .arquivada
                .or(atual.map(|a| a.arquivada))
                .unwrap_or(false),
            cor: manter_opcional(&self.cor, atual.map(|a| &a.cor)),
            icone: manter_opcional(&self.icone, atual.map(|a| &a.icone)),
            criado_em: atual.map_or(quando, |a| a.criado_em),
            alterado_em: quando,
            excluido: self.excluido.or(atual.map(|a| a.excluido)).unwrap_or(false),
        })
    }

    fn marca(&self) -> Option<bool> {
        self.excluido
    }

    fn so_a_marca(excluido: bool) -> Self {
        Self {
            excluido: Some(excluido),
            ..Self::default()
        }
    }

    fn mudanca(self) -> Mudanca {
        Mudanca::Conta(self)
    }
}

// ---------------------------------------------------------------- categoria

/// Uma categoria: para onde o dinheiro vai ou de onde vem. Tem no maximo dois niveis (a categoria e as filhas).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Categoria {
    /// O identificador.
    pub id: Id,
    /// O espaco a que pertence.
    pub espaco: Id,
    /// O nome que quem usa deu.
    pub nome: String,
    /// De que lado do orcamento fica.
    pub natureza: Natureza,
    /// A categoria de que esta e' filha; `None` no primeiro nivel.
    pub pai: Option<Id>,
    /// Fora de uso: segue nos lancamentos antigos e sai das listas de escolha.
    pub arquivada: bool,
    /// O simbolo da cor que o aplicativo mostra; `None` enquanto ninguem escolheu.
    pub cor: Option<String>,
    /// O simbolo do icone que o aplicativo mostra; `None` enquanto ninguem escolheu.
    pub icone: Option<String>,
    /// Quando foi criada.
    pub criado_em: Instante,
    /// Quando mudou pela ultima vez.
    pub alterado_em: Instante,
    /// Esta' marcada como excluida.
    pub excluido: bool,
}

/// Os campos de uma mudanca de [`Categoria`]. Para criar: `nome` e `natureza`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct CamposCategoria {
    /// O nome.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub nome: Option<String>,
    /// De que lado do orcamento fica.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub natureza: Option<Natureza>,
    /// A categoria de que esta e' filha: `Some(None)` leva para o primeiro nivel.
    #[serde(skip_serializing_if = "Option::is_none", deserialize_with = "presente")]
    pub pai: Option<Option<Id>>,
    /// Fora de uso.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub arquivada: Option<bool>,
    /// O simbolo da cor: `Some(None)` tira a cor escolhida.
    #[serde(skip_serializing_if = "Option::is_none", deserialize_with = "presente")]
    pub cor: Option<Option<String>>,
    /// O simbolo do icone: `Some(None)` tira o icone escolhido.
    #[serde(skip_serializing_if = "Option::is_none", deserialize_with = "presente")]
    pub icone: Option<Option<String>>,
    /// A marca de exclusao.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub excluido: Option<bool>,
}

impl Registro for Categoria {
    type Campos = CamposCategoria;

    fn id(&self) -> Id {
        self.id
    }

    fn espaco(&self) -> Id {
        self.espaco
    }

    fn excluido(&self) -> bool {
        self.excluido
    }

    fn conferir(&self) -> Result<(), Invalido> {
        Ok(())
    }
}

impl Campos for CamposCategoria {
    type Registro = Categoria;

    fn normalizar(mut self) -> Result<Self, Invalido> {
        self.nome = nome_opcional(self.nome)?;
        self.cor = simbolo_opcional(self.cor)?;
        self.icone = simbolo_opcional(self.icone)?;
        Ok(self)
    }

    fn sobre(
        &self,
        atual: Option<&Categoria>,
        id: Id,
        espaco: Id,
        quando: Instante,
    ) -> Result<Categoria, Invalido> {
        Ok(Categoria {
            id: atual.map_or(id, |a| a.id),
            espaco: atual.map_or(espaco, |a| a.espaco),
            nome: manter(self.nome.clone(), atual.map(|a| a.nome.clone()))?,
            natureza: manter(self.natureza, atual.map(|a| a.natureza))?,
            pai: self.pai.or(atual.map(|a| a.pai)).unwrap_or(None),
            arquivada: self
                .arquivada
                .or(atual.map(|a| a.arquivada))
                .unwrap_or(false),
            cor: manter_opcional(&self.cor, atual.map(|a| &a.cor)),
            icone: manter_opcional(&self.icone, atual.map(|a| &a.icone)),
            criado_em: atual.map_or(quando, |a| a.criado_em),
            alterado_em: quando,
            excluido: self.excluido.or(atual.map(|a| a.excluido)).unwrap_or(false),
        })
    }

    fn marca(&self) -> Option<bool> {
        self.excluido
    }

    fn so_a_marca(excluido: bool) -> Self {
        Self {
            excluido: Some(excluido),
            ..Self::default()
        }
    }

    fn mudanca(self) -> Mudanca {
        Mudanca::Categoria(self)
    }
}

// ---------------------------------------------------------------- lancamento

/// Um lancamento: dinheiro que entrou numa conta (valor positivo) ou saiu dela (valor negativo).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Lancamento {
    /// O identificador.
    pub id: Id,
    /// O espaco a que pertence.
    pub espaco: Id,
    /// A conta em que o dinheiro entrou ou de que saiu.
    pub conta: Id,
    /// A categoria; `None` enquanto ninguem escolheu.
    pub categoria: Option<Id>,
    /// O valor: negativo e' saida, positivo e' entrada, zero nao existe.
    pub valor: Dinheiro,
    /// O dia em que aconteceu.
    pub data: Data,
    /// O que quem usa escreveu sobre ele.
    pub descricao: String,
    /// Quando foi criado.
    pub criado_em: Instante,
    /// Quando mudou pela ultima vez.
    pub alterado_em: Instante,
    /// Esta' marcado como excluido.
    pub excluido: bool,
}

/// Os campos de uma mudanca de [`Lancamento`]. Para criar: `conta`, `valor` e `data`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct CamposLancamento {
    /// A conta.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub conta: Option<Id>,
    /// A categoria: `Some(None)` deixa o lancamento sem categoria.
    #[serde(skip_serializing_if = "Option::is_none", deserialize_with = "presente")]
    pub categoria: Option<Option<Id>>,
    /// O valor: negativo e' saida, positivo e' entrada.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub valor: Option<Dinheiro>,
    /// O dia em que aconteceu.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub data: Option<Data>,
    /// A descricao.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub descricao: Option<String>,
    /// A marca de exclusao.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub excluido: Option<bool>,
}

impl Registro for Lancamento {
    type Campos = CamposLancamento;

    fn id(&self) -> Id {
        self.id
    }

    fn espaco(&self) -> Id {
        self.espaco
    }

    fn excluido(&self) -> bool {
        self.excluido
    }

    fn conferir(&self) -> Result<(), Invalido> {
        if self.valor == Dinheiro::ZERO {
            return Err(Invalido::ValorZero);
        }
        dentro_do_limite(self.valor)
    }
}

impl Campos for CamposLancamento {
    type Registro = Lancamento;

    fn normalizar(mut self) -> Result<Self, Invalido> {
        self.descricao = descricao_opcional(self.descricao)?;
        Ok(self)
    }

    fn sobre(
        &self,
        atual: Option<&Lancamento>,
        id: Id,
        espaco: Id,
        quando: Instante,
    ) -> Result<Lancamento, Invalido> {
        Ok(Lancamento {
            id: atual.map_or(id, |a| a.id),
            espaco: atual.map_or(espaco, |a| a.espaco),
            conta: manter(self.conta, atual.map(|a| a.conta))?,
            categoria: self
                .categoria
                .or(atual.map(|a| a.categoria))
                .unwrap_or(None),
            valor: manter(self.valor, atual.map(|a| a.valor))?,
            data: manter(self.data, atual.map(|a| a.data))?,
            descricao: self
                .descricao
                .clone()
                .or_else(|| atual.map(|a| a.descricao.clone()))
                .unwrap_or_default(),
            criado_em: atual.map_or(quando, |a| a.criado_em),
            alterado_em: quando,
            excluido: self.excluido.or(atual.map(|a| a.excluido)).unwrap_or(false),
        })
    }

    fn marca(&self) -> Option<bool> {
        self.excluido
    }

    fn so_a_marca(excluido: bool) -> Self {
        Self {
            excluido: Some(excluido),
            ..Self::default()
        }
    }

    fn mudanca(self) -> Mudanca {
        Mudanca::Lancamento(self)
    }
}

// ---------------------------------------------------------------- transferencia

/// Uma transferencia: dinheiro que saiu de uma conta e entrou em outra do mesmo espaco. Nao e' gasto nem ganho.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Transferencia {
    /// O identificador.
    pub id: Id,
    /// O espaco a que pertence.
    pub espaco: Id,
    /// A conta de onde o dinheiro saiu.
    pub origem: Id,
    /// A conta em que o dinheiro entrou.
    pub destino: Id,
    /// O valor transferido, sempre positivo.
    pub valor: Dinheiro,
    /// O dia em que aconteceu.
    pub data: Data,
    /// O que quem usa escreveu sobre ela.
    pub descricao: String,
    /// Quando foi criada.
    pub criado_em: Instante,
    /// Quando mudou pela ultima vez.
    pub alterado_em: Instante,
    /// Esta' marcada como excluida.
    pub excluido: bool,
}

/// Os campos de uma mudanca de [`Transferencia`]. Para criar: `origem`, `destino`, `valor` e `data`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct CamposTransferencia {
    /// A conta de onde o dinheiro sai.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub origem: Option<Id>,
    /// A conta em que o dinheiro entra.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub destino: Option<Id>,
    /// O valor transferido.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub valor: Option<Dinheiro>,
    /// O dia em que aconteceu.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub data: Option<Data>,
    /// A descricao.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub descricao: Option<String>,
    /// A marca de exclusao.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub excluido: Option<bool>,
}

impl Registro for Transferencia {
    type Campos = CamposTransferencia;

    fn id(&self) -> Id {
        self.id
    }

    fn espaco(&self) -> Id {
        self.espaco
    }

    fn excluido(&self) -> bool {
        self.excluido
    }

    fn conferir(&self) -> Result<(), Invalido> {
        if self.valor <= Dinheiro::ZERO {
            return Err(Invalido::ValorNaoPositivo);
        }
        if self.origem == self.destino {
            return Err(Invalido::MesmaConta);
        }
        dentro_do_limite(self.valor)
    }
}

impl Campos for CamposTransferencia {
    type Registro = Transferencia;

    fn normalizar(mut self) -> Result<Self, Invalido> {
        self.descricao = descricao_opcional(self.descricao)?;
        Ok(self)
    }

    fn sobre(
        &self,
        atual: Option<&Transferencia>,
        id: Id,
        espaco: Id,
        quando: Instante,
    ) -> Result<Transferencia, Invalido> {
        Ok(Transferencia {
            id: atual.map_or(id, |a| a.id),
            espaco: atual.map_or(espaco, |a| a.espaco),
            origem: manter(self.origem, atual.map(|a| a.origem))?,
            destino: manter(self.destino, atual.map(|a| a.destino))?,
            valor: manter(self.valor, atual.map(|a| a.valor))?,
            data: manter(self.data, atual.map(|a| a.data))?,
            descricao: self
                .descricao
                .clone()
                .or_else(|| atual.map(|a| a.descricao.clone()))
                .unwrap_or_default(),
            criado_em: atual.map_or(quando, |a| a.criado_em),
            alterado_em: quando,
            excluido: self.excluido.or(atual.map(|a| a.excluido)).unwrap_or(false),
        })
    }

    fn marca(&self) -> Option<bool> {
        self.excluido
    }

    fn so_a_marca(excluido: bool) -> Self {
        Self {
            excluido: Some(excluido),
            ..Self::default()
        }
    }

    fn mudanca(self) -> Mudanca {
        Mudanca::Transferencia(self)
    }
}
