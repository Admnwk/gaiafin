// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! O desenho das tabelas, versao por versao.
//!
//! Cada passo leva o arquivo de uma versao para a seguinte dentro de uma transacao: ou o passo inteiro entra, com
//! o numero da versao, ou nada muda. Passo ja' publicado nao se edita; mudanca de desenho e' passo novo no fim.

use crate::{banco, Erro};
use fin_tipos::Relogio;
use rusqlite::{Connection, Transaction};

/// A versao do desenho das tabelas que este programa conhece.
pub const ESQUEMA: u32 = 3;

type Passo = fn(&Transaction<'_>) -> Result<(), Erro>;

/// Um passo por versao, na ordem; o tamanho da lista e' a propria versao.
const PASSOS: [Passo; ESQUEMA as usize] = [configuracao, registros, aparencia];

/// Leva o arquivo ate' o desenho de tabelas deste programa.
pub(crate) fn migrar(con: &mut Connection) -> Result<(), Erro> {
    let atual: u32 = con.pragma_query_value(None, "user_version", |l| l.get(0))?;
    if atual > ESQUEMA {
        return Err(Erro::VersaoMaisNova);
    }
    for (versao, passo) in (1..=ESQUEMA).zip(PASSOS).skip(atual as usize) {
        let tx = con.transaction()?;
        passo(&tx)?;
        tx.pragma_update(None, "user_version", versao)?;
        tx.commit()?;
    }
    Ok(())
}

/// Versao 1: a configuracao do proprio banco.
fn configuracao(tx: &Transaction<'_>) -> Result<(), Erro> {
    tx.execute_batch(
        "CREATE TABLE meta (
            chave TEXT NOT NULL PRIMARY KEY,
            valor TEXT NOT NULL
        ) STRICT, WITHOUT ROWID;",
    )?;
    Ok(())
}

/// Versao 2: os registros (espaco, conta, categoria, lancamento, transferencia), o registro de operacoes e o
/// identificador deste aparelho.
///
/// Valor e' sempre centavo inteiro e data e' sempre `AAAA-MM-DD` de um dia que existe: as tabelas conferem as duas
/// coisas, alem do programa. Nada e' apagado: excluir e' marcar a linha.
fn registros(tx: &Transaction<'_>) -> Result<(), Erro> {
    tx.execute_batch(
        "CREATE TABLE aparelho (
            id TEXT NOT NULL PRIMARY KEY
        ) STRICT, WITHOUT ROWID;

        CREATE TABLE espaco (
            id TEXT NOT NULL PRIMARY KEY,
            nome TEXT NOT NULL,
            tipo TEXT NOT NULL CHECK (tipo IN ('pessoal', 'casa', 'negocio')),
            criado_em INTEGER NOT NULL,
            alterado_em INTEGER NOT NULL,
            excluido INTEGER NOT NULL CHECK (excluido IN (0, 1))
        ) STRICT, WITHOUT ROWID;

        CREATE TABLE conta (
            id TEXT NOT NULL PRIMARY KEY,
            espaco_id TEXT NOT NULL REFERENCES espaco (id),
            nome TEXT NOT NULL,
            tipo TEXT NOT NULL
                CHECK (tipo IN ('corrente', 'poupanca', 'dinheiro', 'cartao', 'investimento')),
            saldo_inicial INTEGER NOT NULL,
            arquivada INTEGER NOT NULL CHECK (arquivada IN (0, 1)),
            criado_em INTEGER NOT NULL,
            alterado_em INTEGER NOT NULL,
            excluido INTEGER NOT NULL CHECK (excluido IN (0, 1))
        ) STRICT, WITHOUT ROWID;
        CREATE INDEX conta_espaco ON conta (espaco_id);

        CREATE TABLE categoria (
            id TEXT NOT NULL PRIMARY KEY,
            espaco_id TEXT NOT NULL REFERENCES espaco (id),
            nome TEXT NOT NULL,
            natureza TEXT NOT NULL CHECK (natureza IN ('despesa', 'receita')),
            pai_id TEXT REFERENCES categoria (id) CHECK (pai_id <> id),
            arquivada INTEGER NOT NULL CHECK (arquivada IN (0, 1)),
            criado_em INTEGER NOT NULL,
            alterado_em INTEGER NOT NULL,
            excluido INTEGER NOT NULL CHECK (excluido IN (0, 1))
        ) STRICT, WITHOUT ROWID;
        CREATE INDEX categoria_espaco ON categoria (espaco_id);
        CREATE INDEX categoria_pai ON categoria (pai_id);

        CREATE TABLE lancamento (
            id TEXT NOT NULL PRIMARY KEY,
            espaco_id TEXT NOT NULL REFERENCES espaco (id),
            conta_id TEXT NOT NULL REFERENCES conta (id),
            categoria_id TEXT REFERENCES categoria (id),
            valor INTEGER NOT NULL CHECK (valor <> 0),
            data TEXT NOT NULL CHECK (data IS date(data)),
            descricao TEXT NOT NULL,
            criado_em INTEGER NOT NULL,
            alterado_em INTEGER NOT NULL,
            excluido INTEGER NOT NULL CHECK (excluido IN (0, 1))
        ) STRICT, WITHOUT ROWID;
        CREATE INDEX lancamento_espaco_data ON lancamento (espaco_id, data);
        CREATE INDEX lancamento_conta_data ON lancamento (conta_id, data);
        CREATE INDEX lancamento_categoria ON lancamento (categoria_id);

        CREATE TABLE transferencia (
            id TEXT NOT NULL PRIMARY KEY,
            espaco_id TEXT NOT NULL REFERENCES espaco (id),
            origem_id TEXT NOT NULL REFERENCES conta (id),
            destino_id TEXT NOT NULL REFERENCES conta (id),
            valor INTEGER NOT NULL CHECK (valor > 0),
            data TEXT NOT NULL CHECK (data IS date(data)),
            descricao TEXT NOT NULL,
            criado_em INTEGER NOT NULL,
            alterado_em INTEGER NOT NULL,
            excluido INTEGER NOT NULL CHECK (excluido IN (0, 1)),
            CHECK (origem_id <> destino_id)
        ) STRICT, WITHOUT ROWID;
        CREATE INDEX transferencia_espaco_data ON transferencia (espaco_id, data);
        CREATE INDEX transferencia_origem_data ON transferencia (origem_id, data);
        CREATE INDEX transferencia_destino_data ON transferencia (destino_id, data);

        CREATE TABLE operacao (
            aparelho TEXT NOT NULL,
            seq INTEGER NOT NULL CHECK (seq > 0),
            relogio INTEGER NOT NULL,
            espaco_id TEXT NOT NULL,
            alvo TEXT NOT NULL,
            mudanca TEXT NOT NULL,
            PRIMARY KEY (aparelho, seq)
        ) STRICT, WITHOUT ROWID;
        CREATE INDEX operacao_relogio ON operacao (relogio, aparelho);
        CREATE INDEX operacao_alvo ON operacao (alvo, relogio);",
    )?;
    let aparelho = banco::novo_id(Relogio::novo(banco::agora_ms(), 0))?;
    tx.execute(
        "INSERT INTO aparelho (id) VALUES (?1)",
        [aparelho.to_string()],
    )?;
    Ok(())
}

/// Versao 3: a cor e o icone que quem usa escolhe para a conta e para a categoria. Sao simbolos (nomes curtos
/// de minusculas sem acento, digitos e sublinhado, que as tabelas tambem conferem); quem sabe o que eles mostram
/// e' o aplicativo. As linhas que ja' existiam ficam sem cor e sem icone.
fn aparencia(tx: &Transaction<'_>) -> Result<(), Erro> {
    for tabela in ["conta", "categoria"] {
        for coluna in ["cor", "icone"] {
            tx.execute_batch(&format!(
                "ALTER TABLE {tabela} ADD COLUMN {coluna} TEXT CHECK (
                    {coluna} IS NULL
                    OR (length({coluna}) BETWEEN 1 AND 24 AND {coluna} NOT GLOB '*[^a-z0-9_]*')
                 );"
            ))?;
        }
    }
    Ok(())
}
