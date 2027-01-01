// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Nucleo do gaiafin: as regras e o banco cifrado.
//!
//! Nao conhece tela nem transporte. Quem mostra (o aplicativo) so' le a entrada, chama o nucleo e escreve a saida.
//!
//! Os registros (espaco, conta, categoria, lancamento, transferencia) sao criados, alterados, excluidos e
//! restaurados pelo [`banco::Banco`]. Toda escrita e' uma operacao anotada no registro de operacoes do aparelho;
//! as leituras (listas, saldo, totais, a linha do tempo com busca) so' veem os registros vivos.
//!
//! O extrato importado (OFX ou planilha, lido pelo `fin-importa`) vira itens da caixa "A confirmar": nada e'
//! lancado sem quem usa confirmar, e a linha que a conta ja' viu nao entra de novo.
//!
//! A chave do banco mora na [`guarda`]: embrulhada pelo PIN ou pela senha de quem usa e pela frase de recuperacao.
//! O [`copia`] faz e restaura o backup: um arquivo cifrado que a frase (ou a senha propria do backup) abre.

pub mod banco;
mod captura;
mod cartao;
mod comeco;
mod consultas;
#[cfg(test)]
mod consultas_rapidas;
pub mod copia;
pub mod diagnostico;
mod erro;
mod fixas;
mod futuro;
pub mod guarda;
mod importacao;
mod migracoes;
mod movimentos;
mod notas;
mod operacoes;
mod plano;
mod rascunho;
mod registros;
mod tabelas;

/// Os tipos de valor e do contrato: dinheiro, data, identificador, os registros e a operacao.
pub use fin_tipos as tipos;

pub use captura::{
    conteudo_do_aviso, identidade_do_aviso, Aviso, FonteDeCaptura, ResumoDosAvisos, MESMO_AVISO_MS,
    PACOTE_MAXIMO, TEXTO_DO_AVISO_MAXIMO,
};
pub use cartao::{Cartao, Fatura, SituacaoDaFatura};
pub use comeco::CategoriaDeComeco;
pub use consultas::{Habitos, Posicao, Totais};
pub use erro::Erro;
pub use fixas::{Prevista, Sugestao};
pub use futuro::{DiaProjetado, PROJECAO_MAXIMA_DIAS};
pub use importacao::{identidade_do_arquivo, ContaDoArquivo, Formato, Importacao, ItemDaCaixa};
pub use movimentos::{Filtro, Movimento, Sentido, PAGINA_MAXIMA};
pub use notas::{Loja, NotaConhecida, CHAVE_DA_NOTA, CNPJ};
pub use operacoes::TOLERANCIA_DO_RELOGIO_MS;
pub use rascunho::{Escolhido, Rascunho, ValorEmDuvida};
pub use tabelas::Guardado;
