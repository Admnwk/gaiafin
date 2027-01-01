// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! O que os testes do banco tem em comum: um banco descartavel e atalhos para criar registros.

#![allow(dead_code)]

use fin_core::banco::{Banco, Chave};
use fin_core::tipos::{
    CamposCategoria, CamposConta, CamposEspaco, CamposLancamento, CamposTransferencia, Categoria,
    Conta, Data, Dinheiro, Espaco, Id, Lancamento, Natureza, TipoConta, TipoEspaco, Transferencia,
};
use std::path::PathBuf;

/// A chave dos bancos de teste.
pub(crate) const CHAVE: [u8; 32] = [7u8; 32];

/// Um banco numa pasta temporaria. O banco vem antes da pasta para ser fechado antes de ela ser apagada.
pub(crate) struct Bancada {
    pub(crate) banco: Banco,
    pub(crate) pasta: tempfile::TempDir,
}

impl Bancada {
    pub(crate) fn caminho(&self) -> PathBuf {
        self.pasta.path().join("banco.db")
    }

    /// Fecha o banco e abre de novo o mesmo arquivo.
    pub(crate) fn reabrir(self) -> Self {
        let Self { banco, pasta } = self;
        drop(banco);
        let banco = Banco::abrir(&pasta.path().join("banco.db"), &Chave::de_bytes(CHAVE))
            .expect("reabrir")
            .com_relogio(relogio_de_teste);
        Self { banco, pasta }
    }

    /// Fecha o banco e abre o arquivo direto pela biblioteca do banco, com a mesma chave.
    pub(crate) fn cru(self) -> (rusqlite::Connection, tempfile::TempDir) {
        let Self { banco, pasta } = self;
        drop(banco);
        let con = rusqlite::Connection::open(pasta.path().join("banco.db")).expect("abrir");
        let hex: String = CHAVE.iter().map(|b| format!("{b:02x}")).collect();
        con.pragma_update(None, "key", format!("x'{hex}'"))
            .expect("chave");
        con.pragma_update(None, "foreign_keys", true)
            .expect("chaves estrangeiras");
        (con, pasta)
    }
}

/// O relogio dos testes: 2026-01-01 00:00 UTC mais o tempo desde o primeiro uso. Anda para a frente como o do
/// aparelho, mas as datas dos testes (dezembro de 2026) nao dependem do dia em que eles rodam. Nunca da' o mesmo
/// milissegundo duas vezes: numa maquina rapida duas importacoes caberiam nele, e quem chegou antes sairia no sorteio.
pub(crate) fn relogio_de_teste() -> i64 {
    static PARTIDA: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
    static ULTIMO: std::sync::Mutex<i64> = std::sync::Mutex::new(0);
    const INICIO_DE_2026: i64 = 1_767_225_600_000;
    let decorrido = PARTIDA.get_or_init(std::time::Instant::now).elapsed();
    let agora = INICIO_DE_2026 + i64::try_from(decorrido.as_millis()).expect("ms");
    let mut ultimo = ULTIMO.lock().expect("relogio");
    *ultimo = agora.max(*ultimo + 1);
    *ultimo
}

pub(crate) fn bancada() -> Bancada {
    let pasta = tempfile::tempdir().expect("pasta temporaria");
    let banco = Banco::abrir(&pasta.path().join("banco.db"), &Chave::de_bytes(CHAVE))
        .expect("criar")
        .com_relogio(relogio_de_teste);
    Bancada { banco, pasta }
}

pub(crate) fn dia(texto: &str) -> Data {
    Data::de_iso(texto).expect("data")
}

pub(crate) fn c(centavos: i64) -> Dinheiro {
    Dinheiro::de_centavos(centavos)
}

/// Um identificador que nenhum banco de teste sorteia.
pub(crate) fn id_que_nao_existe() -> Id {
    Id::v7(1, [0xAB; 10])
}

pub(crate) fn espaco(banco: &mut Banco, nome: &str) -> Espaco {
    banco
        .criar_espaco(CamposEspaco {
            nome: Some(nome.to_string()),
            tipo: Some(TipoEspaco::Pessoal),
            excluido: None,
        })
        .expect("criar espaco")
}

pub(crate) fn campos_da_conta(nome: &str) -> CamposConta {
    CamposConta {
        nome: Some(nome.to_string()),
        tipo: Some(TipoConta::Corrente),
        ..Default::default()
    }
}

pub(crate) fn conta(banco: &mut Banco, espaco: Id, nome: &str) -> Conta {
    banco
        .criar(espaco, campos_da_conta(nome))
        .expect("criar conta")
}

pub(crate) fn campos_da_categoria(
    nome: &str,
    natureza: Natureza,
    pai: Option<Id>,
) -> CamposCategoria {
    CamposCategoria {
        nome: Some(nome.to_string()),
        natureza: Some(natureza),
        pai: pai.map(Some),
        ..Default::default()
    }
}

pub(crate) fn categoria(banco: &mut Banco, espaco: Id, nome: &str, pai: Option<Id>) -> Categoria {
    banco
        .criar(espaco, campos_da_categoria(nome, Natureza::Despesa, pai))
        .expect("criar categoria")
}

pub(crate) fn campos_do_lancamento(conta: Id, centavos: i64, data: &str) -> CamposLancamento {
    CamposLancamento {
        conta: Some(conta),
        valor: Some(c(centavos)),
        data: Some(dia(data)),
        ..Default::default()
    }
}

pub(crate) fn lancamento(
    banco: &mut Banco,
    espaco: Id,
    conta: Id,
    centavos: i64,
    data: &str,
) -> Lancamento {
    banco
        .criar(espaco, campos_do_lancamento(conta, centavos, data))
        .expect("criar lancamento")
}

pub(crate) fn campos_da_transferencia(
    origem: Id,
    destino: Id,
    centavos: i64,
    data: &str,
) -> CamposTransferencia {
    CamposTransferencia {
        origem: Some(origem),
        destino: Some(destino),
        valor: Some(c(centavos)),
        data: Some(dia(data)),
        ..Default::default()
    }
}

pub(crate) fn transferencia(
    banco: &mut Banco,
    espaco: Id,
    origem: Id,
    destino: Id,
    centavos: i64,
    data: &str,
) -> Transferencia {
    banco
        .criar(
            espaco,
            campos_da_transferencia(origem, destino, centavos, data),
        )
        .expect("criar transferencia")
}

/// Um cartao com os dias do fechamento e do vencimento e, se vier, o limite.
pub(crate) fn cartao(
    banco: &mut Banco,
    espaco: Id,
    fechamento: u8,
    vencimento: u8,
    limite: Option<i64>,
) -> Conta {
    banco
        .criar(
            espaco,
            CamposConta {
                nome: Some("Cartao".to_string()),
                tipo: Some(TipoConta::Cartao),
                dia_fechamento: Some(Some(fechamento)),
                dia_vencimento: Some(Some(vencimento)),
                limite: Some(limite.map(c)),
                ..Default::default()
            },
        )
        .expect("criar cartao")
}
