// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Cada registro e a tabela dele: como e' lido, como e' gravado e o que ele exige dos outros registros.

use crate::Erro;
use fin_tipos::{
    Categoria, Conta, Data, Dinheiro, Espaco, Id, Instante, Invalido, Lancamento, Natureza,
    Registro, TipoConta, TipoEspaco, Transferencia,
};
use rusqlite::types::Type;
use rusqlite::{Connection, OptionalExtension, Params, Row};

/// Um registro que o banco guarda: espaco, conta, categoria, lancamento ou transferencia.
pub trait Guardado: Tabela {}

impl<T: Tabela> Guardado for T {}

/// O registro visto pela tabela dele.
pub trait Tabela: Registro {
    /// O registro e' a raiz: nao pertence a um espaco, ele e' o espaco.
    const RAIZ: bool = false;

    /// A consulta que le o registro inteiro, sem filtro.
    const SELECAO: &'static str;

    /// O registro a partir de uma linha da [`Tabela::SELECAO`].
    fn da_linha(l: &Row<'_>) -> rusqlite::Result<Self>;

    /// Grava o registro inteiro, criando a linha ou trocando a que existe.
    fn gravar(&self, con: &Connection) -> rusqlite::Result<usize>;

    /// Outro registro vivo depende deste (e por isso ele nao pode ser excluido).
    fn em_uso(&self, con: &Connection) -> Result<bool, Erro>;

    /// Confere o que o registro exige dos outros: o espaco, a conta e a categoria citados existem e estao vivos.
    fn validar(&self, con: &Connection) -> Result<(), Erro>;
}

/// Le o registro pelo identificador, excluido ou nao.
pub(crate) fn ler<T: Tabela>(con: &Connection, id: Id) -> Result<Option<T>, Erro> {
    Ok(con
        .query_row(
            &format!("{} WHERE id = ?1", T::SELECAO),
            [id.to_string()],
            T::da_linha,
        )
        .optional()?)
}

/// Lista os registros vivos que passam no filtro (o trecho depois do `WHERE`, com a ordem).
pub(crate) fn listar<T: Tabela, P: Params>(
    con: &Connection,
    filtro: &str,
    parametros: P,
) -> Result<Vec<T>, Erro> {
    let mut consulta = con.prepare(&format!("{} WHERE excluido = 0 AND {filtro}", T::SELECAO))?;
    let linhas = consulta.query_map(parametros, T::da_linha)?;
    Ok(linhas.collect::<rusqlite::Result<Vec<T>>>()?)
}

/// A consulta devolve alguma linha.
pub(crate) fn existe<P: Params>(con: &Connection, sql: &str, parametros: P) -> Result<bool, Erro> {
    Ok(con.query_row(&format!("SELECT EXISTS ({sql})"), parametros, |l| l.get(0))?)
}

fn espaco_vivo(con: &Connection, espaco: Id) -> Result<(), Erro> {
    if existe(
        con,
        "SELECT 1 FROM espaco WHERE id = ?1 AND excluido = 0",
        [espaco.to_string()],
    )? {
        Ok(())
    } else {
        Err(Erro::Referencia)
    }
}

/// O registro citado, se ele existir, estiver vivo e for do mesmo espaco.
fn vivo_no_espaco<T: Tabela>(con: &Connection, id: Id, espaco: Id) -> Result<T, Erro> {
    match ler::<T>(con, id)? {
        Some(registro) if !registro.excluido() && registro.espaco() == espaco => Ok(registro),
        _ => Err(Erro::Referencia),
    }
}

// ---------------------------------------------------------------- leitura das colunas

fn convertido<T>(coluna: usize, valor: Result<T, Invalido>) -> rusqlite::Result<T> {
    valor.map_err(|e| rusqlite::Error::FromSqlConversionFailure(coluna, Type::Text, Box::new(e)))
}

fn id(l: &Row<'_>, coluna: usize) -> rusqlite::Result<Id> {
    let texto: String = l.get(coluna)?;
    convertido(coluna, Id::de_texto(&texto))
}

fn id_opcional(l: &Row<'_>, coluna: usize) -> rusqlite::Result<Option<Id>> {
    let texto: Option<String> = l.get(coluna)?;
    texto
        .map(|t| convertido(coluna, Id::de_texto(&t)))
        .transpose()
}

fn data(l: &Row<'_>, coluna: usize) -> rusqlite::Result<Data> {
    let texto: String = l.get(coluna)?;
    convertido(coluna, Data::de_iso(&texto))
}

fn opcao<T>(l: &Row<'_>, coluna: usize, ler: fn(&str) -> Option<T>) -> rusqlite::Result<T> {
    let texto: String = l.get(coluna)?;
    convertido(coluna, ler(&texto).ok_or(Invalido::Texto))
}

fn dinheiro(l: &Row<'_>, coluna: usize) -> rusqlite::Result<Dinheiro> {
    Ok(Dinheiro::de_centavos(l.get(coluna)?))
}

fn instante(l: &Row<'_>, coluna: usize) -> rusqlite::Result<Instante> {
    Ok(Instante::de_ms(l.get(coluna)?))
}

// ---------------------------------------------------------------- espaco

impl Tabela for Espaco {
    const RAIZ: bool = true;

    const SELECAO: &'static str =
        "SELECT id, nome, tipo, criado_em, alterado_em, excluido FROM espaco";

    fn da_linha(l: &Row<'_>) -> rusqlite::Result<Self> {
        Ok(Self {
            id: id(l, 0)?,
            nome: l.get(1)?,
            tipo: opcao(l, 2, TipoEspaco::de_texto)?,
            criado_em: instante(l, 3)?,
            alterado_em: instante(l, 4)?,
            excluido: l.get(5)?,
        })
    }

    fn gravar(&self, con: &Connection) -> rusqlite::Result<usize> {
        con.execute(
            "INSERT INTO espaco (id, nome, tipo, criado_em, alterado_em, excluido)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)
             ON CONFLICT (id) DO UPDATE SET
                nome = excluded.nome, tipo = excluded.tipo, alterado_em = excluded.alterado_em,
                excluido = excluded.excluido",
            (
                self.id.to_string(),
                &self.nome,
                self.tipo.texto(),
                self.criado_em.ms(),
                self.alterado_em.ms(),
                self.excluido,
            ),
        )
    }

    fn em_uso(&self, con: &Connection) -> Result<bool, Erro> {
        existe(
            con,
            "SELECT 1 FROM conta WHERE espaco_id = ?1 AND excluido = 0",
            [self.id.to_string()],
        )
    }

    fn validar(&self, _con: &Connection) -> Result<(), Erro> {
        Ok(())
    }
}

// ---------------------------------------------------------------- conta

impl Tabela for Conta {
    const SELECAO: &'static str = "SELECT id, espaco_id, nome, tipo, saldo_inicial, arquivada, \
         criado_em, alterado_em, excluido, cor, icone FROM conta";

    fn da_linha(l: &Row<'_>) -> rusqlite::Result<Self> {
        Ok(Self {
            id: id(l, 0)?,
            espaco: id(l, 1)?,
            nome: l.get(2)?,
            tipo: opcao(l, 3, TipoConta::de_texto)?,
            saldo_inicial: dinheiro(l, 4)?,
            arquivada: l.get(5)?,
            criado_em: instante(l, 6)?,
            alterado_em: instante(l, 7)?,
            excluido: l.get(8)?,
            cor: l.get(9)?,
            icone: l.get(10)?,
        })
    }

    fn gravar(&self, con: &Connection) -> rusqlite::Result<usize> {
        con.execute(
            "INSERT INTO conta
                (id, espaco_id, nome, tipo, saldo_inicial, arquivada, criado_em, alterado_em, excluido,
                 cor, icone)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)
             ON CONFLICT (id) DO UPDATE SET
                nome = excluded.nome, tipo = excluded.tipo, saldo_inicial = excluded.saldo_inicial,
                arquivada = excluded.arquivada, alterado_em = excluded.alterado_em,
                excluido = excluded.excluido, cor = excluded.cor, icone = excluded.icone",
            (
                self.id.to_string(),
                self.espaco.to_string(),
                &self.nome,
                self.tipo.texto(),
                self.saldo_inicial.centavos(),
                self.arquivada,
                self.criado_em.ms(),
                self.alterado_em.ms(),
                self.excluido,
                &self.cor,
                &self.icone,
            ),
        )
    }

    fn em_uso(&self, con: &Connection) -> Result<bool, Erro> {
        existe(
            con,
            "SELECT 1 FROM lancamento WHERE conta_id = ?1 AND excluido = 0
             UNION ALL
             SELECT 1 FROM transferencia
             WHERE (origem_id = ?1 OR destino_id = ?1) AND excluido = 0",
            [self.id.to_string()],
        )
    }

    fn validar(&self, con: &Connection) -> Result<(), Erro> {
        espaco_vivo(con, self.espaco)
    }
}

// ---------------------------------------------------------------- categoria

impl Tabela for Categoria {
    const SELECAO: &'static str = "SELECT id, espaco_id, nome, natureza, pai_id, arquivada, \
         criado_em, alterado_em, excluido, cor, icone FROM categoria";

    fn da_linha(l: &Row<'_>) -> rusqlite::Result<Self> {
        Ok(Self {
            id: id(l, 0)?,
            espaco: id(l, 1)?,
            nome: l.get(2)?,
            natureza: opcao(l, 3, Natureza::de_texto)?,
            pai: id_opcional(l, 4)?,
            arquivada: l.get(5)?,
            criado_em: instante(l, 6)?,
            alterado_em: instante(l, 7)?,
            excluido: l.get(8)?,
            cor: l.get(9)?,
            icone: l.get(10)?,
        })
    }

    fn gravar(&self, con: &Connection) -> rusqlite::Result<usize> {
        con.execute(
            "INSERT INTO categoria
                (id, espaco_id, nome, natureza, pai_id, arquivada, criado_em, alterado_em, excluido,
                 cor, icone)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)
             ON CONFLICT (id) DO UPDATE SET
                nome = excluded.nome, natureza = excluded.natureza, pai_id = excluded.pai_id,
                arquivada = excluded.arquivada, alterado_em = excluded.alterado_em,
                excluido = excluded.excluido, cor = excluded.cor, icone = excluded.icone",
            (
                self.id.to_string(),
                self.espaco.to_string(),
                &self.nome,
                self.natureza.texto(),
                self.pai.map(|p| p.to_string()),
                self.arquivada,
                self.criado_em.ms(),
                self.alterado_em.ms(),
                self.excluido,
                &self.cor,
                &self.icone,
            ),
        )
    }

    fn em_uso(&self, con: &Connection) -> Result<bool, Erro> {
        existe(
            con,
            "SELECT 1 FROM categoria WHERE pai_id = ?1 AND excluido = 0
             UNION ALL
             SELECT 1 FROM lancamento WHERE categoria_id = ?1 AND excluido = 0",
            [self.id.to_string()],
        )
    }

    /// Sao dois niveis: a mae nao tem mae, e quem tem filhas nao vira filha. Mae e filha tem a mesma natureza.
    fn validar(&self, con: &Connection) -> Result<(), Erro> {
        espaco_vivo(con, self.espaco)?;
        let Some(pai) = self.pai else {
            let filha_de_outra_natureza = existe(
                con,
                "SELECT 1 FROM categoria WHERE pai_id = ?1 AND excluido = 0 AND natureza <> ?2",
                (self.id.to_string(), self.natureza.texto()),
            )?;
            return if filha_de_outra_natureza {
                Err(Erro::CategoriaNatureza)
            } else {
                Ok(())
            };
        };
        let tem_filhas = existe(
            con,
            "SELECT 1 FROM categoria WHERE pai_id = ?1 AND excluido = 0",
            [self.id.to_string()],
        )?;
        if pai == self.id || tem_filhas {
            return Err(Erro::CategoriaNivel);
        }
        let mae: Self = vivo_no_espaco(con, pai, self.espaco)?;
        if mae.pai.is_some() {
            return Err(Erro::CategoriaNivel);
        }
        if mae.natureza != self.natureza {
            return Err(Erro::CategoriaNatureza);
        }
        Ok(())
    }
}

// ---------------------------------------------------------------- lancamento

impl Tabela for Lancamento {
    const SELECAO: &'static str =
        "SELECT id, espaco_id, conta_id, categoria_id, valor, data, descricao, \
         criado_em, alterado_em, excluido FROM lancamento";

    fn da_linha(l: &Row<'_>) -> rusqlite::Result<Self> {
        Ok(Self {
            id: id(l, 0)?,
            espaco: id(l, 1)?,
            conta: id(l, 2)?,
            categoria: id_opcional(l, 3)?,
            valor: dinheiro(l, 4)?,
            data: data(l, 5)?,
            descricao: l.get(6)?,
            criado_em: instante(l, 7)?,
            alterado_em: instante(l, 8)?,
            excluido: l.get(9)?,
        })
    }

    fn gravar(&self, con: &Connection) -> rusqlite::Result<usize> {
        con.execute(
            "INSERT INTO lancamento
                (id, espaco_id, conta_id, categoria_id, valor, data, descricao,
                 criado_em, alterado_em, excluido)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)
             ON CONFLICT (id) DO UPDATE SET
                conta_id = excluded.conta_id, categoria_id = excluded.categoria_id,
                valor = excluded.valor, data = excluded.data, descricao = excluded.descricao,
                alterado_em = excluded.alterado_em, excluido = excluded.excluido",
            (
                self.id.to_string(),
                self.espaco.to_string(),
                self.conta.to_string(),
                self.categoria.map(|c| c.to_string()),
                self.valor.centavos(),
                self.data.to_string(),
                &self.descricao,
                self.criado_em.ms(),
                self.alterado_em.ms(),
                self.excluido,
            ),
        )
    }

    fn em_uso(&self, _con: &Connection) -> Result<bool, Erro> {
        Ok(false)
    }

    fn validar(&self, con: &Connection) -> Result<(), Erro> {
        espaco_vivo(con, self.espaco)?;
        vivo_no_espaco::<Conta>(con, self.conta, self.espaco)?;
        if let Some(categoria) = self.categoria {
            vivo_no_espaco::<Categoria>(con, categoria, self.espaco)?;
        }
        Ok(())
    }
}

// ---------------------------------------------------------------- transferencia

impl Tabela for Transferencia {
    const SELECAO: &'static str =
        "SELECT id, espaco_id, origem_id, destino_id, valor, data, descricao, \
         criado_em, alterado_em, excluido FROM transferencia";

    fn da_linha(l: &Row<'_>) -> rusqlite::Result<Self> {
        Ok(Self {
            id: id(l, 0)?,
            espaco: id(l, 1)?,
            origem: id(l, 2)?,
            destino: id(l, 3)?,
            valor: dinheiro(l, 4)?,
            data: data(l, 5)?,
            descricao: l.get(6)?,
            criado_em: instante(l, 7)?,
            alterado_em: instante(l, 8)?,
            excluido: l.get(9)?,
        })
    }

    fn gravar(&self, con: &Connection) -> rusqlite::Result<usize> {
        con.execute(
            "INSERT INTO transferencia
                (id, espaco_id, origem_id, destino_id, valor, data, descricao,
                 criado_em, alterado_em, excluido)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)
             ON CONFLICT (id) DO UPDATE SET
                origem_id = excluded.origem_id, destino_id = excluded.destino_id,
                valor = excluded.valor, data = excluded.data, descricao = excluded.descricao,
                alterado_em = excluded.alterado_em, excluido = excluded.excluido",
            (
                self.id.to_string(),
                self.espaco.to_string(),
                self.origem.to_string(),
                self.destino.to_string(),
                self.valor.centavos(),
                self.data.to_string(),
                &self.descricao,
                self.criado_em.ms(),
                self.alterado_em.ms(),
                self.excluido,
            ),
        )
    }

    fn em_uso(&self, _con: &Connection) -> Result<bool, Erro> {
        Ok(false)
    }

    fn validar(&self, con: &Connection) -> Result<(), Erro> {
        espaco_vivo(con, self.espaco)?;
        vivo_no_espaco::<Conta>(con, self.origem, self.espaco)?;
        vivo_no_espaco::<Conta>(con, self.destino, self.espaco)?;
        Ok(())
    }
}
