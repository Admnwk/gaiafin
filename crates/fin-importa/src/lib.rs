// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Os leitores de extrato do gaiafin: os bytes de um arquivo de banco viram linhas (data, valor, descricao).
//!
//! Aqui so' se le: nada e' gravado, nada e' decidido sobre repeticao nem categoria (isso e' do nucleo). A regra
//! que vale para todo leitor: **nenhuma linha some calada**. O que nao deu para ler (valor ilegivel, data que nao
//! existe, linha de saldo ou de total) volta em [`Leitura::nao_lidas`], com o texto cru, para quem usa conferir.
//!
//! * [`ler_ofx`]: OFX 1.x (SGML) e 2.x (XML), uma ou mais contas por arquivo;
//! * [`ler_csv`]: planilha de texto, pelo [`Molde`] que diz onde esta' cada coisa;
//! * [`adivinhar_molde`]: o molde provavel de uma planilha, para quem usa confirmar;
//! * [`e_ofx`]: o formato pelo conteudo (banco manda `.txt` com OFX e `.csv` que e' OFX).

mod csv;
mod leitura;
mod molde;
mod ofx;
mod texto;
mod valor;

pub use csv::ler_csv;
pub use leitura::{
    Aviso, ContaDoArquivo, ErroDeLeitura, Leitura, Linha, Motivo, NaoLida, Saldo, TipoNoArquivo,
};
pub use molde::{
    adivinhar_molde, assinatura, ColunaDeValor, Decimal, FormatoDeData, Molde, Sugestao,
};
pub use ofx::{e_ofx, ler_ofx};
pub use texto::decodificar;

/// O maior arquivo aceito: 20 MiB. Extrato de um ano inteiro tem bem menos; acima disso o arquivo e' recusado
/// com [`ErroDeLeitura::Grande`], nunca lido pela metade.
pub const ARQUIVO_MAXIMO: usize = 20 * 1024 * 1024;
