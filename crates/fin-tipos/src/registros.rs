// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Os registros do gaiafin e os campos que uma mudanca traz.
//!
//! Cada registro tem um tipo de campos (`Campos...`) em que tudo e' opcional: o que vem preenchido e' o que a
//! mudanca grava, o resto fica como estava. Criar e' uma mudanca sobre nada, e por isso pede os campos
//! obrigatorios. Excluir e' marcar o registro como excluido; nada e' apagado, e desfazer e' tirar a marca.

use crate::{
    texto, Ciclo, Competencia, Data, Dinheiro, Frequencia, Id, Instante, Invalido, Mes, Mudanca,
    Regra,
};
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

    /// Os campos de um registro que nasce agora, com a hora do aparelho. O relogio das operacoes nunca volta (depois
    /// de um dia com a data errada ele segue no futuro): o registro que precisa do dia de verdade guarda este.
    #[must_use]
    fn ao_nascer(self, _agora: Instante) -> Self {
        self
    }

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
    /// Cartao: o dia (1 a 31) em que a fatura fecha; `None` enquanto ninguem informou.
    pub dia_fechamento: Option<u8>,
    /// Cartao: o dia (1 a 31) em que a fatura vence; `None` enquanto ninguem informou.
    pub dia_vencimento: Option<u8>,
    /// Cartao: o limite de credito; `None` quando nao foi informado.
    pub limite: Option<Dinheiro>,
    /// Cartao: a conta que costuma pagar a fatura.
    pub conta_pagamento: Option<Id>,
    /// O numero da conta no banco, como o extrato traz: o proximo arquivo da mesma conta ja' cai nela.
    pub ref_banco: Option<String>,
    /// Quando foi criada.
    pub criado_em: Instante,
    /// Quando mudou pela ultima vez.
    pub alterado_em: Instante,
    /// Esta' marcada como excluida.
    pub excluido: bool,
}

impl Conta {
    /// O ciclo da fatura, se a conta for cartao com os dois dias informados.
    #[must_use]
    pub fn ciclo(&self) -> Option<Ciclo> {
        if self.tipo != TipoConta::Cartao {
            return None;
        }
        Ciclo::novo(self.dia_fechamento?, self.dia_vencimento?).ok()
    }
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
    /// Cartao: o dia do fechamento; `Some(None)` apaga.
    #[serde(skip_serializing_if = "Option::is_none", deserialize_with = "presente")]
    pub dia_fechamento: Option<Option<u8>>,
    /// Cartao: o dia do vencimento; `Some(None)` apaga.
    #[serde(skip_serializing_if = "Option::is_none", deserialize_with = "presente")]
    pub dia_vencimento: Option<Option<u8>>,
    /// Cartao: o limite; `Some(None)` apaga.
    #[serde(skip_serializing_if = "Option::is_none", deserialize_with = "presente")]
    pub limite: Option<Option<Dinheiro>>,
    /// Cartao: a conta que paga a fatura; `Some(None)` apaga.
    #[serde(skip_serializing_if = "Option::is_none", deserialize_with = "presente")]
    pub conta_pagamento: Option<Option<Id>>,
    /// O numero da conta no banco; `Some(None)` esquece.
    #[serde(skip_serializing_if = "Option::is_none", deserialize_with = "presente")]
    pub ref_banco: Option<Option<String>>,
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

    /// Os dias do fechamento e do vencimento vem juntos e formam um [`Ciclo`]; dias, limite e conta de pagamento
    /// so' existem em cartao; o limite e' positivo e o cartao nao paga a si mesmo.
    fn conferir(&self) -> Result<(), Invalido> {
        dentro_do_limite(self.saldo_inicial)?;
        let cartao = self.tipo == TipoConta::Cartao;
        match (self.dia_fechamento, self.dia_vencimento) {
            (None, None) => {}
            (Some(fechamento), Some(vencimento)) if cartao => {
                Ciclo::novo(fechamento, vencimento)?;
            }
            _ => return Err(Invalido::Ciclo),
        }
        if let Some(limite) = self.limite {
            if !cartao || limite <= Dinheiro::ZERO {
                return Err(Invalido::Cartao);
            }
            dentro_do_limite(limite)?;
        }
        if self
            .conta_pagamento
            .is_some_and(|paga| !cartao || paga == self.id)
        {
            return Err(Invalido::Cartao);
        }
        Ok(())
    }
}

impl Campos for CamposConta {
    type Registro = Conta;

    fn normalizar(mut self) -> Result<Self, Invalido> {
        self.nome = nome_opcional(self.nome)?;
        self.cor = simbolo_opcional(self.cor)?;
        self.icone = simbolo_opcional(self.icone)?;
        self.ref_banco = self
            .ref_banco
            .map(|r| r.as_deref().map(texto::nome).transpose())
            .transpose()?;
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
            dia_fechamento: manter_opcional(&self.dia_fechamento, atual.map(|a| &a.dia_fechamento)),
            dia_vencimento: manter_opcional(&self.dia_vencimento, atual.map(|a| &a.dia_vencimento)),
            limite: manter_opcional(&self.limite, atual.map(|a| &a.limite)),
            conta_pagamento: manter_opcional(
                &self.conta_pagamento,
                atual.map(|a| &a.conta_pagamento),
            ),
            ref_banco: manter_opcional(&self.ref_banco, atual.map(|a| &a.ref_banco)),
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
    /// Em cartao: a fatura (o mes do vencimento) em que ele entra.
    pub fatura: Option<Mes>,
    /// Numa compra parcelada: o identificador que as parcelas da mesma compra dividem.
    pub grupo: Option<Id>,
    /// Numa compra parcelada: qual parcela e' esta, a partir de 1.
    pub parcela: Option<u16>,
    /// Numa compra parcelada: quantas parcelas a compra tem.
    pub parcelas: Option<u16>,
    /// Quando confirma uma conta fixa: a conta fixa.
    pub recorrencia: Option<Id>,
    /// Quando confirma uma conta fixa: a competencia que ele confirma.
    pub competencia: Option<Competencia>,
    /// Quando veio de extrato: a identidade que o banco deu a linha, se deu.
    pub fitid: Option<String>,
    /// Quando veio de extrato (ou foi casado com uma linha dele): a chave da linha. A mesma linha nao entra de novo.
    pub chave: Option<String>,
    /// Quando foi criado.
    pub criado_em: Instante,
    /// Quando mudou pela ultima vez.
    pub alterado_em: Instante,
    /// Esta' marcado como excluido.
    pub excluido: bool,
}

impl Lancamento {
    /// O maior numero de parcelas de uma compra.
    pub const PARCELAS_MAXIMAS: u16 = 120;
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
    /// A fatura do cartao: `Some(None)` tira o lancamento de fatura.
    #[serde(skip_serializing_if = "Option::is_none", deserialize_with = "presente")]
    pub fatura: Option<Option<Mes>>,
    /// O grupo da compra parcelada (gravado na criacao).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub grupo: Option<Id>,
    /// Qual parcela e' (gravado na criacao).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub parcela: Option<u16>,
    /// Quantas parcelas a compra tem (gravado na criacao).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub parcelas: Option<u16>,
    /// A conta fixa que ele confirma (gravado na criacao).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub recorrencia: Option<Id>,
    /// A competencia que ele confirma (gravado na criacao).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub competencia: Option<Competencia>,
    /// A identidade do banco (gravada na criacao ou ao casar com o extrato; nao se apaga).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fitid: Option<String>,
    /// A chave da linha do extrato (gravada na criacao ou ao casar; nao se apaga).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub chave: Option<String>,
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

    /// Alem do valor: parcela, quantas e grupo vem juntos, com 1 <= parcela <= parcelas, de 2 a
    /// [`Lancamento::PARCELAS_MAXIMAS`]; conta fixa e competencia vem juntas; identidade do banco so' com a chave.
    fn conferir(&self) -> Result<(), Invalido> {
        if self.valor == Dinheiro::ZERO {
            return Err(Invalido::ValorZero);
        }
        dentro_do_limite(self.valor)?;
        match (self.grupo, self.parcela, self.parcelas) {
            (None, None, None) => {}
            (Some(_), Some(parcela), Some(parcelas))
                if (1..=parcelas).contains(&parcela)
                    && (2..=Self::PARCELAS_MAXIMAS).contains(&parcelas) => {}
            _ => return Err(Invalido::Parcela),
        }
        if self.recorrencia.is_some() != self.competencia.is_some() {
            return Err(Invalido::Competencia);
        }
        if self.fitid.is_some() && self.chave.is_none() {
            return Err(Invalido::Identidade);
        }
        Ok(())
    }
}

impl Campos for CamposLancamento {
    type Registro = Lancamento;

    fn normalizar(mut self) -> Result<Self, Invalido> {
        self.descricao = descricao_opcional(self.descricao)?;
        self.fitid = self.fitid.as_deref().map(texto::identidade).transpose()?;
        self.chave = self.chave.as_deref().map(texto::identidade).transpose()?;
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
            fatura: manter_opcional(&self.fatura, atual.map(|a| &a.fatura)),
            grupo: self.grupo.or(atual.and_then(|a| a.grupo)),
            parcela: self.parcela.or(atual.and_then(|a| a.parcela)),
            parcelas: self.parcelas.or(atual.and_then(|a| a.parcelas)),
            recorrencia: self.recorrencia.or(atual.and_then(|a| a.recorrencia)),
            competencia: self.competencia.or(atual.and_then(|a| a.competencia)),
            fitid: self
                .fitid
                .clone()
                .or_else(|| atual.and_then(|a| a.fitid.clone())),
            chave: self
                .chave
                .clone()
                .or_else(|| atual.and_then(|a| a.chave.clone())),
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
    /// Quando o lado da origem veio do extrato dela (ou foi casado com uma linha dele): a identidade do banco, se
    /// a linha tinha.
    pub fitid_origem: Option<String>,
    /// A chave da linha do extrato da origem: a mesma linha nao entra de novo naquela conta.
    pub chave_origem: Option<String>,
    /// A identidade do banco do lado do destino, se a linha tinha.
    pub fitid_destino: Option<String>,
    /// A chave da linha do extrato do destino.
    pub chave_destino: Option<String>,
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
    /// A identidade do banco do lado da origem (gravada na criacao ou ao casar; nao se apaga).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fitid_origem: Option<String>,
    /// A chave da linha do extrato da origem (gravada na criacao ou ao casar; nao se apaga).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub chave_origem: Option<String>,
    /// A identidade do banco do lado do destino (gravada na criacao ou ao casar; nao se apaga).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fitid_destino: Option<String>,
    /// A chave da linha do extrato do destino (gravada na criacao ou ao casar; nao se apaga).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub chave_destino: Option<String>,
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
        if (self.fitid_origem.is_some() && self.chave_origem.is_none())
            || (self.fitid_destino.is_some() && self.chave_destino.is_none())
        {
            return Err(Invalido::Identidade);
        }
        dentro_do_limite(self.valor)
    }
}

/// A identidade do extrato da mudanca, ou a que o registro ja' tinha: uma vez dada, nao se apaga.
fn guardada(nova: &Option<String>, atual: Option<&Option<String>>) -> Option<String> {
    nova.clone().or_else(|| atual.and_then(Clone::clone))
}

impl Campos for CamposTransferencia {
    type Registro = Transferencia;

    fn normalizar(mut self) -> Result<Self, Invalido> {
        self.descricao = descricao_opcional(self.descricao)?;
        for campo in [
            &mut self.fitid_origem,
            &mut self.chave_origem,
            &mut self.fitid_destino,
            &mut self.chave_destino,
        ] {
            *campo = campo.as_deref().map(texto::identidade).transpose()?;
        }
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
            fitid_origem: guardada(&self.fitid_origem, atual.map(|a| &a.fitid_origem)),
            chave_origem: guardada(&self.chave_origem, atual.map(|a| &a.chave_origem)),
            fitid_destino: guardada(&self.fitid_destino, atual.map(|a| &a.fitid_destino)),
            chave_destino: guardada(&self.chave_destino, atual.map(|a| &a.chave_destino)),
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

// ---------------------------------------------------------------- recorrencia

/// Uma conta fixa: o que se repete (aluguel, salario, assinatura). Nao e' dinheiro que entrou ou saiu: cada
/// ocorrencia aparece como prevista e vira [`Lancamento`] so' quando quem usa confirma.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Recorrencia {
    /// O identificador.
    pub id: Id,
    /// O espaco a que pertence.
    pub espaco: Id,
    /// A conta em que o dinheiro entra ou de que sai.
    pub conta: Id,
    /// A categoria; `None` enquanto ninguem escolheu.
    pub categoria: Option<Id>,
    /// O valor de cada ocorrencia: negativo e' saida, positivo e' entrada.
    pub valor: Dinheiro,
    /// O que quem usa escreveu sobre ela.
    pub descricao: String,
    /// De quanto em quanto tempo.
    pub frequencia: Frequencia,
    /// A cada quantos periodos.
    pub intervalo: u8,
    /// O dia do mes (mensal e anual); `None` usa o dia do inicio.
    pub dia: Option<u8>,
    /// A partir de quando.
    pub inicio: Data,
    /// Ate' quando; `None` e' sem fim.
    pub fim: Option<Data>,
    /// Quando foi cadastrada, pela hora do aparelho; `None` na de antes deste campo (vale o `criado_em`, que e' do
    /// relogio das operacoes).
    pub cadastro: Option<Instante>,
    /// Quando foi criada.
    pub criado_em: Instante,
    /// Quando mudou pela ultima vez.
    pub alterado_em: Instante,
    /// Esta' marcada como excluida.
    pub excluido: bool,
}

impl Recorrencia {
    /// A regra de repeticao.
    #[must_use]
    pub const fn regra(&self) -> Regra {
        Regra {
            frequencia: self.frequencia,
            intervalo: self.intervalo,
            dia: self.dia,
            inicio: self.inicio,
            fim: self.fim,
        }
    }
}

/// Os campos de uma mudanca de [`Recorrencia`]. Para criar: `conta`, `valor`, `frequencia` e `inicio`; o intervalo
/// nasce em 1.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct CamposRecorrencia {
    /// A conta.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub conta: Option<Id>,
    /// A categoria: `Some(None)` deixa sem categoria.
    #[serde(skip_serializing_if = "Option::is_none", deserialize_with = "presente")]
    pub categoria: Option<Option<Id>>,
    /// O valor de cada ocorrencia.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub valor: Option<Dinheiro>,
    /// A descricao.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub descricao: Option<String>,
    /// De quanto em quanto tempo.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub frequencia: Option<Frequencia>,
    /// A cada quantos periodos.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub intervalo: Option<u8>,
    /// O dia do mes: `Some(None)` volta para o dia do inicio.
    #[serde(skip_serializing_if = "Option::is_none", deserialize_with = "presente")]
    pub dia: Option<Option<u8>>,
    /// A partir de quando.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub inicio: Option<Data>,
    /// Ate' quando: `Some(None)` tira o fim.
    #[serde(skip_serializing_if = "Option::is_none", deserialize_with = "presente")]
    pub fim: Option<Option<Data>>,
    /// Desde quando conta, em milissegundos desde 1970 pela hora do aparelho: quando foi cadastrada ou quando a
    /// repeticao mudou. Quem preenche e' o nucleo.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cadastro: Option<i64>,
    /// A marca de exclusao.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub excluido: Option<bool>,
}

impl Registro for Recorrencia {
    type Campos = CamposRecorrencia;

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
        dentro_do_limite(self.valor)?;
        self.regra().conferir()
    }
}

impl Campos for CamposRecorrencia {
    type Registro = Recorrencia;

    fn ao_nascer(mut self, agora: Instante) -> Self {
        self.cadastro = Some(agora.ms());
        self
    }

    fn normalizar(mut self) -> Result<Self, Invalido> {
        self.descricao = descricao_opcional(self.descricao)?;
        Ok(self)
    }

    fn sobre(
        &self,
        atual: Option<&Recorrencia>,
        id: Id,
        espaco: Id,
        quando: Instante,
    ) -> Result<Recorrencia, Invalido> {
        Ok(Recorrencia {
            id: atual.map_or(id, |a| a.id),
            espaco: atual.map_or(espaco, |a| a.espaco),
            conta: manter(self.conta, atual.map(|a| a.conta))?,
            categoria: manter_opcional(&self.categoria, atual.map(|a| &a.categoria)),
            valor: manter(self.valor, atual.map(|a| a.valor))?,
            descricao: self
                .descricao
                .clone()
                .or_else(|| atual.map(|a| a.descricao.clone()))
                .unwrap_or_default(), // CALADO-OK: fixa criada sem descricao fica com descricao vazia
            frequencia: manter(self.frequencia, atual.map(|a| a.frequencia))?,
            intervalo: self.intervalo.or(atual.map(|a| a.intervalo)).unwrap_or(1),
            dia: manter_opcional(&self.dia, atual.map(|a| &a.dia)),
            inicio: manter(self.inicio, atual.map(|a| a.inicio))?,
            fim: manter_opcional(&self.fim, atual.map(|a| &a.fim)),
            cadastro: self
                .cadastro
                .map(Instante::de_ms)
                .or(atual.and_then(|a| a.cadastro)),
            criado_em: atual.map_or(quando, |a| a.criado_em),
            alterado_em: quando,
            excluido: self.excluido.or(atual.map(|a| a.excluido)).unwrap_or(false), // CALADO-OK: registro sem a marca nasce nao excluido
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
        Mudanca::Recorrencia(self)
    }
}

// ---------------------------------------------------------------- pulo

/// Uma ocorrencia de conta fixa que nao vai acontecer ("este mes nao tem"). Sai das previstas; excluir o pulo a
/// traz de volta.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pulo {
    /// O identificador.
    pub id: Id,
    /// O espaco a que pertence.
    pub espaco: Id,
    /// A conta fixa.
    pub recorrencia: Id,
    /// A competencia pulada.
    pub competencia: Competencia,
    /// Quando foi criado.
    pub criado_em: Instante,
    /// Quando mudou pela ultima vez.
    pub alterado_em: Instante,
    /// Esta' marcado como excluido.
    pub excluido: bool,
}

/// Os campos de uma mudanca de [`Pulo`]. Para criar: `recorrencia` e `competencia`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct CamposPulo {
    /// A conta fixa.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub recorrencia: Option<Id>,
    /// A competencia pulada.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub competencia: Option<Competencia>,
    /// A marca de exclusao.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub excluido: Option<bool>,
}

impl Registro for Pulo {
    type Campos = CamposPulo;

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

impl Campos for CamposPulo {
    type Registro = Pulo;

    fn normalizar(self) -> Result<Self, Invalido> {
        Ok(self)
    }

    fn sobre(
        &self,
        atual: Option<&Pulo>,
        id: Id,
        espaco: Id,
        quando: Instante,
    ) -> Result<Pulo, Invalido> {
        Ok(Pulo {
            id: atual.map_or(id, |a| a.id),
            espaco: atual.map_or(espaco, |a| a.espaco),
            recorrencia: manter(self.recorrencia, atual.map(|a| a.recorrencia))?,
            competencia: manter(self.competencia, atual.map(|a| a.competencia))?,
            criado_em: atual.map_or(quando, |a| a.criado_em),
            alterado_em: quando,
            excluido: self.excluido.or(atual.map(|a| a.excluido)).unwrap_or(false), // CALADO-OK: registro sem a marca nasce nao excluido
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
        Mudanca::Pulo(self)
    }
}

// ---------------------------------------------------------------- teto

/// Um teto do plano do mes: o global (sem categoria) ou o de uma categoria, valendo do mes `desde` em diante ate'
/// outro teto da mesma categoria com `desde` mais novo. Mudar o teto e' criar outro a partir do mes da mudanca: os
/// meses de antes continuam com o teto que tinham.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Teto {
    /// O identificador.
    pub id: Id,
    /// O espaco a que pertence.
    pub espaco: Id,
    /// A categoria (mae); `None` e' o teto do mes inteiro.
    pub categoria: Option<Id>,
    /// O valor, positivo; `None` tira o teto a partir de `desde`.
    pub valor: Option<Dinheiro>,
    /// O primeiro mes em que vale.
    pub desde: Mes,
    /// Quando foi criado.
    pub criado_em: Instante,
    /// Quando mudou pela ultima vez.
    pub alterado_em: Instante,
    /// Esta' marcado como excluido.
    pub excluido: bool,
}

/// Os campos de uma mudanca de [`Teto`]. Para criar: `desde`; sem `categoria` e' o global, sem `valor` tira o teto.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct CamposTeto {
    /// A categoria: `Some(None)` e' o global.
    #[serde(skip_serializing_if = "Option::is_none", deserialize_with = "presente")]
    pub categoria: Option<Option<Id>>,
    /// O valor: `Some(None)` tira o teto.
    #[serde(skip_serializing_if = "Option::is_none", deserialize_with = "presente")]
    pub valor: Option<Option<Dinheiro>>,
    /// O primeiro mes em que vale.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub desde: Option<Mes>,
    /// A marca de exclusao.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub excluido: Option<bool>,
}

impl Registro for Teto {
    type Campos = CamposTeto;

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
        match self.valor {
            Some(valor) if valor <= Dinheiro::ZERO => Err(Invalido::Teto),
            Some(valor) => dentro_do_limite(valor),
            None => Ok(()),
        }
    }
}

impl Campos for CamposTeto {
    type Registro = Teto;

    fn normalizar(self) -> Result<Self, Invalido> {
        Ok(self)
    }

    fn sobre(
        &self,
        atual: Option<&Teto>,
        id: Id,
        espaco: Id,
        quando: Instante,
    ) -> Result<Teto, Invalido> {
        Ok(Teto {
            id: atual.map_or(id, |a| a.id),
            espaco: atual.map_or(espaco, |a| a.espaco),
            categoria: manter_opcional(&self.categoria, atual.map(|a| &a.categoria)),
            valor: manter_opcional(&self.valor, atual.map(|a| &a.valor)),
            desde: manter(self.desde, atual.map(|a| a.desde))?,
            criado_em: atual.map_or(quando, |a| a.criado_em),
            alterado_em: quando,
            excluido: self.excluido.or(atual.map(|a| a.excluido)).unwrap_or(false), // CALADO-OK: registro sem a marca nasce nao excluido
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
        Mudanca::Teto(self)
    }
}

// ---------------------------------------------------------------- objetivo (meta)

/// Uma meta com prazo ("viagem em junho"). O dinheiro dela fica numa conta: o guardado e' o saldo da conta, e
/// aportar e' transferir para ela. (A tabela `meta` do banco e' a configuracao dele; por isso o nome.)
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Objetivo {
    /// O identificador.
    pub id: Id,
    /// O espaco a que pertence.
    pub espaco: Id,
    /// O nome que quem usa deu.
    pub nome: String,
    /// Quanto se quer juntar, positivo.
    pub alvo: Dinheiro,
    /// O mes em que comeca.
    pub inicio: Mes,
    /// O ultimo mes para chegar ao alvo; nao antes do inicio.
    pub prazo: Mes,
    /// A conta em que o dinheiro da meta fica.
    pub conta: Id,
    /// O simbolo da cor que o aplicativo mostra.
    pub cor: Option<String>,
    /// O simbolo do icone que o aplicativo mostra.
    pub icone: Option<String>,
    /// Quando foi criada.
    pub criado_em: Instante,
    /// Quando mudou pela ultima vez.
    pub alterado_em: Instante,
    /// Esta' marcada como excluida.
    pub excluido: bool,
}

/// Os campos de uma mudanca de [`Objetivo`]. Para criar: `nome`, `alvo`, `inicio`, `prazo` e `conta`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct CamposObjetivo {
    /// O nome.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub nome: Option<String>,
    /// Quanto se quer juntar.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub alvo: Option<Dinheiro>,
    /// O mes em que comeca.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub inicio: Option<Mes>,
    /// O ultimo mes.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub prazo: Option<Mes>,
    /// A conta da meta.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub conta: Option<Id>,
    /// A cor: `Some(None)` tira.
    #[serde(skip_serializing_if = "Option::is_none", deserialize_with = "presente")]
    pub cor: Option<Option<String>>,
    /// O icone: `Some(None)` tira.
    #[serde(skip_serializing_if = "Option::is_none", deserialize_with = "presente")]
    pub icone: Option<Option<String>>,
    /// A marca de exclusao.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub excluido: Option<bool>,
}

impl Registro for Objetivo {
    type Campos = CamposObjetivo;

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
        if self.alvo <= Dinheiro::ZERO || self.prazo < self.inicio {
            return Err(Invalido::Meta);
        }
        dentro_do_limite(self.alvo)
    }
}

impl Campos for CamposObjetivo {
    type Registro = Objetivo;

    fn normalizar(mut self) -> Result<Self, Invalido> {
        self.nome = nome_opcional(self.nome)?;
        self.cor = simbolo_opcional(self.cor)?;
        self.icone = simbolo_opcional(self.icone)?;
        Ok(self)
    }

    fn sobre(
        &self,
        atual: Option<&Objetivo>,
        id: Id,
        espaco: Id,
        quando: Instante,
    ) -> Result<Objetivo, Invalido> {
        Ok(Objetivo {
            id: atual.map_or(id, |a| a.id),
            espaco: atual.map_or(espaco, |a| a.espaco),
            nome: manter(self.nome.clone(), atual.map(|a| a.nome.clone()))?,
            alvo: manter(self.alvo, atual.map(|a| a.alvo))?,
            inicio: manter(self.inicio, atual.map(|a| a.inicio))?,
            prazo: manter(self.prazo, atual.map(|a| a.prazo))?,
            conta: manter(self.conta, atual.map(|a| a.conta))?,
            cor: manter_opcional(&self.cor, atual.map(|a| &a.cor)),
            icone: manter_opcional(&self.icone, atual.map(|a| &a.icone)),
            criado_em: atual.map_or(quando, |a| a.criado_em),
            alterado_em: quando,
            excluido: self.excluido.or(atual.map(|a| a.excluido)).unwrap_or(false), // CALADO-OK: registro sem a marca nasce nao excluido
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
        Mudanca::Objetivo(self)
    }
}

// ---------------------------------------------------------------- regra de categoria

/// Uma regra de categoria: a linha de extrato cuja descricao contem o texto ganha a categoria como sugestao. Nasce
/// quando quem usa confirma uma linha trocando a categoria sugerida, e se edita numa tela propria.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RegraDeCategoria {
    /// O identificador.
    pub id: Id,
    /// O espaco a que pertence.
    pub espaco: Id,
    /// O texto procurado na descricao, dobrado (sem acento e em minusculas).
    pub contem: String,
    /// A categoria sugerida.
    pub categoria: Id,
    /// Quando foi criada.
    pub criado_em: Instante,
    /// Quando mudou pela ultima vez.
    pub alterado_em: Instante,
    /// Esta' marcada como excluida.
    pub excluido: bool,
}

impl RegraDeCategoria {
    /// O menor texto aceito, em letras: uma letra so' casaria com quase toda descricao.
    pub const CONTEM_MINIMO: usize = 2;
}

/// Os campos de uma mudanca de [`RegraDeCategoria`]. Para criar: `contem` e `categoria`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct CamposRegraDeCategoria {
    /// O texto procurado (e' gravado dobrado).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub contem: Option<String>,
    /// A categoria sugerida.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub categoria: Option<Id>,
    /// A marca de exclusao.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub excluido: Option<bool>,
}

impl Registro for RegraDeCategoria {
    type Campos = CamposRegraDeCategoria;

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

impl Campos for CamposRegraDeCategoria {
    type Registro = RegraDeCategoria;

    /// O texto sem espacos nas pontas e dobrado, com de [`RegraDeCategoria::CONTEM_MINIMO`] a
    /// [`texto::NOME_MAXIMO`] letras.
    fn normalizar(mut self) -> Result<Self, Invalido> {
        self.contem = self
            .contem
            .as_deref()
            .map(|c| {
                let dobrado = texto::dobrar(&texto::nome(c)?);
                if dobrado.chars().count() < RegraDeCategoria::CONTEM_MINIMO {
                    Err(Invalido::Texto)
                } else {
                    Ok(dobrado)
                }
            })
            .transpose()?;
        Ok(self)
    }

    fn sobre(
        &self,
        atual: Option<&RegraDeCategoria>,
        id: Id,
        espaco: Id,
        quando: Instante,
    ) -> Result<RegraDeCategoria, Invalido> {
        Ok(RegraDeCategoria {
            id: atual.map_or(id, |a| a.id),
            espaco: atual.map_or(espaco, |a| a.espaco),
            contem: manter(self.contem.clone(), atual.map(|a| a.contem.clone()))?,
            categoria: manter(self.categoria, atual.map(|a| a.categoria))?,
            criado_em: atual.map_or(quando, |a| a.criado_em),
            alterado_em: quando,
            excluido: self.excluido.or(atual.map(|a| a.excluido)).unwrap_or(false), // CALADO-OK: registro sem a marca nasce nao excluido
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
        Mudanca::RegraDeCategoria(self)
    }
}

// ---------------------------------------------------------------- molde de planilha

/// O molde de uma planilha de extrato (onde esta' cada coisa), lembrado pela assinatura do cabecalho: a proxima
/// planilha com o mesmo cabecalho e' lida sem perguntar de novo. O molde e' guardado como o leitor o descreve
/// (JSON); quem confere a forma dele e' o nucleo.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MoldePlanilha {
    /// O identificador.
    pub id: Id,
    /// O espaco a que pertence.
    pub espaco: Id,
    /// A assinatura do cabecalho (os nomes das colunas dobrados, juntos por `|`).
    pub assinatura: String,
    /// O molde, em JSON.
    pub molde: String,
    /// Quando foi criado.
    pub criado_em: Instante,
    /// Quando mudou pela ultima vez.
    pub alterado_em: Instante,
    /// Esta' marcado como excluido.
    pub excluido: bool,
}

impl MoldePlanilha {
    /// O maior texto aceito na assinatura e no molde.
    pub const TEXTO_MAXIMO: usize = 4000;
}

/// Os campos de uma mudanca de [`MoldePlanilha`]. Para criar: `assinatura` e `molde`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct CamposMoldePlanilha {
    /// A assinatura do cabecalho.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub assinatura: Option<String>,
    /// O molde, em JSON.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub molde: Option<String>,
    /// A marca de exclusao.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub excluido: Option<bool>,
}

impl Registro for MoldePlanilha {
    type Campos = CamposMoldePlanilha;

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

/// Texto do molde: nao vazio, sem caractere de controle (a nao ser a tabulacao, separador de planilha) e no
/// maximo [`MoldePlanilha::TEXTO_MAXIMO`] letras.
fn texto_do_molde(t: &str) -> Result<String, Invalido> {
    let controle = t.chars().any(|c| c.is_control() && c != '\t');
    if t.is_empty() || controle || t.chars().count() > MoldePlanilha::TEXTO_MAXIMO {
        return Err(Invalido::Texto);
    }
    Ok(t.to_string())
}

impl Campos for CamposMoldePlanilha {
    type Registro = MoldePlanilha;

    fn normalizar(mut self) -> Result<Self, Invalido> {
        self.assinatura = self.assinatura.as_deref().map(texto_do_molde).transpose()?;
        self.molde = self.molde.as_deref().map(texto_do_molde).transpose()?;
        Ok(self)
    }

    fn sobre(
        &self,
        atual: Option<&MoldePlanilha>,
        id: Id,
        espaco: Id,
        quando: Instante,
    ) -> Result<MoldePlanilha, Invalido> {
        Ok(MoldePlanilha {
            id: atual.map_or(id, |a| a.id),
            espaco: atual.map_or(espaco, |a| a.espaco),
            assinatura: manter(self.assinatura.clone(), atual.map(|a| a.assinatura.clone()))?,
            molde: manter(self.molde.clone(), atual.map(|a| a.molde.clone()))?,
            criado_em: atual.map_or(quando, |a| a.criado_em),
            alterado_em: quando,
            excluido: self.excluido.or(atual.map(|a| a.excluido)).unwrap_or(false), // CALADO-OK: registro sem a marca nasce nao excluido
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
        Mudanca::MoldePlanilha(self)
    }
}
