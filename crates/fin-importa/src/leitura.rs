// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! O que um leitor devolve: as contas do arquivo com as linhas lidas, o que nao foi lido e os avisos.

use fin_tipos::{Data, Dinheiro};
use serde::{Deserialize, Serialize};

/// Uma linha lida do extrato.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Linha {
    /// O dia do lancamento, como o banco escreveu (sem fuso: e' o dia do extrato).
    pub data: Data,
    /// O valor: negativo e' saida, positivo e' entrada; nunca zero.
    pub valor: Dinheiro,
    /// O texto do banco, com os espacos juntados e no maximo o tamanho de uma descricao.
    pub descricao: String,
    /// A identidade que o banco deu a linha (`FITID` do OFX, ou a coluna escolhida no molde).
    pub fitid: Option<String>,
    /// O numero do documento ou do cheque, quando o banco manda.
    pub numero: Option<String>,
}

/// O tipo da conta segundo o arquivo.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TipoNoArquivo {
    /// Conta corrente.
    Corrente,
    /// Poupanca.
    Poupanca,
    /// Cartao de credito.
    Cartao,
    /// Outro tipo que o arquivo nomeia (investimento, linha de credito).
    Outra,
    /// O arquivo nao diz (toda planilha).
    Desconhecida,
}

/// O saldo que o arquivo informa.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Saldo {
    /// O valor do saldo.
    pub valor: Dinheiro,
    /// O dia a que o saldo se refere.
    pub data: Data,
}

/// Uma conta do arquivo e as linhas dela.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ContaDoArquivo {
    /// O codigo do banco, quando o arquivo traz.
    pub banco: Option<String>,
    /// O numero da conta (ou do cartao) no banco, quando o arquivo traz: serve para lembrar a conta do app.
    pub conta: Option<String>,
    /// O tipo da conta.
    pub tipo: TipoNoArquivo,
    /// A moeda dos valores, quando o arquivo diz que nao e' o real (`USD`): o aplicativo so' soma reais, e quem usa
    /// decide antes de importar.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub moeda: Option<String>,
    /// O saldo informado, quando o arquivo traz.
    pub saldo: Option<Saldo>,
    /// As linhas lidas, na ordem do arquivo.
    pub linhas: Vec<Linha>,
}

/// Por que uma linha nao foi lida.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Motivo {
    /// A data falta, nao existe no calendario ou esta' fora dos anos aceitos.
    Data,
    /// O valor falta, esta' ilegivel, tem mais casas do que centavos ou passa do maior valor.
    Valor,
    /// O valor e' zero: nao ha' o que lancar.
    ValorZero,
    /// E' uma linha de saldo (saldo anterior, saldo do dia), nao um lancamento.
    Saldo,
    /// A linha nao tem as colunas que o molde pede.
    Colunas,
    /// O valor da linha esta' em outra moeda que nao a da conta.
    Moeda,
}

/// Uma linha que ficou de fora, com o texto como veio no arquivo.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NaoLida {
    /// Onde ela esta': no OFX, a ordem da transacao no arquivo (1, 2, 3...); na planilha, a linha do arquivo.
    pub onde: u32,
    /// Por que ficou de fora.
    pub motivo: Motivo,
    /// O trecho do arquivo, cru (cortado em [`NaoLida::TEXTO_MAXIMO`] caracteres).
    pub texto: String,
}

impl NaoLida {
    /// O tamanho maximo do trecho guardado.
    pub const TEXTO_MAXIMO: usize = 500;

    pub(crate) fn nova(onde: u32, motivo: Motivo, texto: &str) -> Self {
        Self {
            onde,
            motivo,
            texto: texto.trim().chars().take(Self::TEXTO_MAXIMO).collect(),
        }
    }
}

/// Algo do arquivo que quem usa precisa saber, mas que nao impediu a leitura.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Aviso {
    /// Quantas transacoes do OFX nao estavam fechadas (`</STMTTRN>` faltando): foram lidas ate' a seguinte.
    SemFechamento(u32),
    /// Quantas descricoes passavam do tamanho maximo e foram cortadas.
    DescricaoCortada(u32),
    /// Quantas contas trazem o saldo (`LEDGERBAL`) com valor ou data que nao deu para ler: o saldo fica de fora.
    SaldoIlegivel(u32),
}

/// O que um leitor devolve.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Leitura {
    /// As contas do arquivo (a planilha tem sempre uma).
    pub contas: Vec<ContaDoArquivo>,
    /// O que nao foi lido, na ordem do arquivo.
    pub nao_lidas: Vec<NaoLida>,
    /// Os avisos.
    pub avisos: Vec<Aviso>,
}

/// O arquivo inteiro recusado.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum ErroDeLeitura {
    /// O arquivo passa do maior tamanho aceito.
    #[error("o arquivo e' grande demais para um extrato")]
    Grande,
    /// O conteudo nao e' OFX.
    #[error("o arquivo nao e' um extrato OFX")]
    NaoEOfx,
    /// O molde nao serve: separador que nao pode, nenhuma coluna de descricao ou coluna repetida.
    #[error("o molde da planilha nao serve")]
    MoldeInvalido,
}

/// Conta as descricoes cortadas e devolve o aviso, se houve alguma.
pub(crate) fn aviso_de_corte(cortadas: u32) -> Option<Aviso> {
    (cortadas > 0).then_some(Aviso::DescricaoCortada(cortadas))
}
