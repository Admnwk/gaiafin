// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Cada registro e a tabela dele: como e' lido, como e' gravado e o que ele exige dos outros registros.

use crate::fixas::cadastro_com_o_dia_novo;
use crate::Erro;
use fin_tipos::texto::para_busca;
use fin_tipos::{
    Campos, CamposConta, CamposLancamento, CamposRecorrencia, CamposTransferencia, Categoria,
    Competencia, Conta, Data, Dinheiro, Espaco, Frequencia, Id, Instante, Invalido, Lancamento,
    Mes, MoldePlanilha, Natureza, Objetivo, Pulo, Recorrencia, Registro, RegraDeCategoria, Teto,
    TipoConta, TipoEspaco, Transferencia,
};
use rusqlite::types::Type;
use rusqlite::{Connection, OptionalExtension, Params, Row};

/// Um registro que o banco guarda: espaco, conta, categoria, lancamento, transferencia, conta fixa ou pulo.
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

    /// Completa a mudanca com o que o nucleo calcula a partir dos outros registros (a fatura de um lancamento de
    /// cartao), antes de ela virar operacao: assim a operacao gravada ja' leva o resultado, e quem a recebe em
    /// outro aparelho chega ao mesmo registro sem refazer a conta. `agora` e' a hora do aparelho.
    fn completar(
        campos: Self::Campos,
        _antes: Option<&Self>,
        _espaco: Id,
        _con: &Connection,
        _agora: Instante,
    ) -> Result<Self::Campos, Erro> {
        Ok(campos)
    }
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
pub(crate) fn vivo_no_espaco<T: Tabela>(con: &Connection, id: Id, espaco: Id) -> Result<T, Erro> {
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

fn data_opcional(l: &Row<'_>, coluna: usize) -> rusqlite::Result<Option<Data>> {
    let texto: Option<String> = l.get(coluna)?;
    texto
        .map(|t| convertido(coluna, Data::de_iso(&t)))
        .transpose()
}

fn mes_opcional(l: &Row<'_>, coluna: usize) -> rusqlite::Result<Option<Mes>> {
    let texto: Option<String> = l.get(coluna)?;
    texto
        .map(|t| convertido(coluna, Mes::de_iso(&t)))
        .transpose()
}

fn competencia(l: &Row<'_>, coluna: usize) -> rusqlite::Result<Competencia> {
    let texto: String = l.get(coluna)?;
    convertido(coluna, Competencia::de_texto(&texto))
}

fn competencia_opcional(l: &Row<'_>, coluna: usize) -> rusqlite::Result<Option<Competencia>> {
    let texto: Option<String> = l.get(coluna)?;
    texto
        .map(|t| convertido(coluna, Competencia::de_texto(&t)))
        .transpose()
}

/// A competencia pertence a' regra da conta fixa: e' uma das ocorrencias dela.
pub(crate) fn competencia_da_regra(
    recorrencia: &Recorrencia,
    competencia: Competencia,
) -> Result<(), Erro> {
    if recorrencia.regra().ocorrencia(competencia).is_some() {
        Ok(())
    } else {
        Err(Erro::Competencia)
    }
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
         criado_em, alterado_em, excluido, cor, icone, dia_fechamento, dia_vencimento, limite, \
         conta_pagamento_id, ref_banco FROM conta";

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
            dia_fechamento: l.get(11)?,
            dia_vencimento: l.get(12)?,
            limite: l.get::<_, Option<i64>>(13)?.map(Dinheiro::de_centavos),
            conta_pagamento: id_opcional(l, 14)?,
            ref_banco: l.get(15)?,
        })
    }

    fn gravar(&self, con: &Connection) -> rusqlite::Result<usize> {
        con.execute(
            "INSERT INTO conta
                (id, espaco_id, nome, tipo, saldo_inicial, arquivada, criado_em, alterado_em, excluido,
                 cor, icone, dia_fechamento, dia_vencimento, limite, conta_pagamento_id, ref_banco)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16)
             ON CONFLICT (id) DO UPDATE SET
                nome = excluded.nome, tipo = excluded.tipo, saldo_inicial = excluded.saldo_inicial,
                arquivada = excluded.arquivada, alterado_em = excluded.alterado_em,
                excluido = excluded.excluido, cor = excluded.cor, icone = excluded.icone,
                dia_fechamento = excluded.dia_fechamento, dia_vencimento = excluded.dia_vencimento,
                limite = excluded.limite, conta_pagamento_id = excluded.conta_pagamento_id,
                ref_banco = excluded.ref_banco",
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
                self.dia_fechamento,
                self.dia_vencimento,
                self.limite.map(Dinheiro::centavos),
                self.conta_pagamento.map(|c| c.to_string()),
                &self.ref_banco,
            ),
        )
    }

    fn em_uso(&self, con: &Connection) -> Result<bool, Erro> {
        existe(
            con,
            "SELECT 1 FROM lancamento WHERE conta_id = ?1 AND excluido = 0
             UNION ALL
             SELECT 1 FROM transferencia
             WHERE (origem_id = ?1 OR destino_id = ?1) AND excluido = 0
             UNION ALL
             SELECT 1 FROM recorrencia WHERE conta_id = ?1 AND excluido = 0
             UNION ALL
             SELECT 1 FROM conta WHERE conta_pagamento_id = ?1 AND excluido = 0
             UNION ALL
             SELECT 1 FROM objetivo WHERE conta_id = ?1 AND excluido = 0
             UNION ALL
             SELECT 1 FROM caixa WHERE conta_id = ?1 AND situacao = 'pendente'",
            [self.id.to_string()],
        )
    }

    /// A conta que paga a fatura existe, esta' viva, e' do mesmo espaco e nao e' outro cartao.
    fn validar(&self, con: &Connection) -> Result<(), Erro> {
        espaco_vivo(con, self.espaco)?;
        if let Some(paga) = self.conta_pagamento {
            let pagadora: Self = vivo_no_espaco(con, paga, self.espaco)?;
            if pagadora.tipo == TipoConta::Cartao {
                return Err(Erro::Referencia);
            }
        }
        Ok(())
    }

    /// A conta que guarda uma meta ou paga um cartao nao vira cartao: o saldo dela passaria a ser divida, e a meta e o
    /// cartao que a citam nao se alterariam mais. Conferido so' quando o tipo muda.
    fn completar(
        campos: CamposConta,
        antes: Option<&Self>,
        _espaco: Id,
        con: &Connection,
        _agora: Instante,
    ) -> Result<CamposConta, Erro> {
        let vira_cartao = campos.tipo == Some(TipoConta::Cartao)
            && antes.is_some_and(|a| a.tipo != TipoConta::Cartao);
        let (true, Some(conta)) = (vira_cartao, antes) else {
            return Ok(campos);
        };
        let citada = existe(
            con,
            "SELECT 1 FROM objetivo WHERE conta_id = ?1 AND excluido = 0
             UNION ALL
             SELECT 1 FROM conta WHERE conta_pagamento_id = ?1 AND excluido = 0",
            [conta.id.to_string()],
        )?;
        if citada {
            return Err(Erro::TipoDaConta);
        }
        Ok(campos)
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
             SELECT 1 FROM lancamento WHERE categoria_id = ?1 AND excluido = 0
             UNION ALL
             SELECT 1 FROM recorrencia WHERE categoria_id = ?1 AND excluido = 0",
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
         criado_em, alterado_em, excluido, fatura, grupo_id, parcela, parcelas, recorrencia_id, \
         competencia, fitid, chave FROM lancamento";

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
            fatura: mes_opcional(l, 10)?,
            grupo: id_opcional(l, 11)?,
            parcela: l.get(12)?,
            parcelas: l.get(13)?,
            recorrencia: id_opcional(l, 14)?,
            competencia: competencia_opcional(l, 15)?,
            fitid: l.get(16)?,
            chave: l.get(17)?,
        })
    }

    fn gravar(&self, con: &Connection) -> rusqlite::Result<usize> {
        con.execute(
            "INSERT INTO lancamento
                (id, espaco_id, conta_id, categoria_id, valor, data, descricao,
                 criado_em, alterado_em, excluido, fatura, grupo_id, parcela, parcelas,
                 recorrencia_id, competencia, fitid, chave, busca)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19)
             ON CONFLICT (id) DO UPDATE SET
                conta_id = excluded.conta_id, categoria_id = excluded.categoria_id,
                valor = excluded.valor, data = excluded.data, descricao = excluded.descricao,
                alterado_em = excluded.alterado_em, excluido = excluded.excluido,
                fatura = excluded.fatura, grupo_id = excluded.grupo_id, parcela = excluded.parcela,
                parcelas = excluded.parcelas, recorrencia_id = excluded.recorrencia_id,
                competencia = excluded.competencia, fitid = excluded.fitid, chave = excluded.chave,
                busca = excluded.busca",
            rusqlite::params![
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
                self.fatura.map(|f| f.to_string()),
                self.grupo.map(|g| g.to_string()),
                self.parcela,
                self.parcelas,
                self.recorrencia.map(|r| r.to_string()),
                self.competencia.map(|c| c.to_string()),
                &self.fitid,
                &self.chave,
                para_busca(&self.descricao),
            ],
        )
    }

    fn em_uso(&self, _con: &Connection) -> Result<bool, Erro> {
        Ok(false)
    }

    /// Fatura so' em cartao. A conta fixa citada existe no espaco (excluida tambem: o que ja' foi confirmado
    /// continua valendo) e nenhum outro lancamento vivo confirma a mesma competencia, nem ha' pulo vivo dela. Que
    /// a competencia e' uma das da regra e' conferido ao confirmar: a regra pode mudar depois, e o lancamento
    /// antigo continua podendo ser editado.
    fn validar(&self, con: &Connection) -> Result<(), Erro> {
        espaco_vivo(con, self.espaco)?;
        let conta: Conta = vivo_no_espaco(con, self.conta, self.espaco)?;
        if self.fatura.is_some() && conta.tipo != TipoConta::Cartao {
            return Err(Erro::Fatura);
        }
        if let Some(categoria) = self.categoria {
            vivo_no_espaco::<Categoria>(con, categoria, self.espaco)?;
        }
        let (Some(recorrencia), Some(competencia)) = (self.recorrencia, self.competencia) else {
            return Ok(());
        };
        if !ler::<Recorrencia>(con, recorrencia)?.is_some_and(|fixa| fixa.espaco == self.espaco) {
            return Err(Erro::Referencia);
        }
        if self.excluido {
            return Ok(());
        }
        let ja_resolvida = existe(
            con,
            "SELECT 1 FROM lancamento
             WHERE recorrencia_id = ?1 AND competencia = ?2 AND excluido = 0 AND id <> ?3
             UNION ALL
             SELECT 1 FROM pulo WHERE recorrencia_id = ?1 AND competencia = ?2 AND excluido = 0",
            (
                recorrencia.to_string(),
                competencia.to_string(),
                self.id.to_string(),
            ),
        )?;
        if ja_resolvida {
            Err(Erro::JaResolvida)
        } else {
            Ok(())
        }
    }

    /// Lancamento em cartao com ciclo recebe a fatura da data dele quando nasce, ou quando muda de conta ou de data
    /// sem trazer a fatura; saindo do cartao, perde a fatura. Fatura trazida pela mudanca e' respeitada. A conta que
    /// deixou de ser cartao fica com as compras como estavam; cada uma perde a fatura na primeira mudanca, senao nem a
    /// descricao dela se editaria.
    ///
    /// A identidade do extrato (do banco ou a chave da linha) e' de um lancamento vivo so' na conta: conferido
    /// quando a mudanca da' a identidade, muda a conta de quem a tem ou restaura quem a tem. Editar outro campo nao
    /// confere: a duplicata que chegou de outro aparelho continua editavel (e excluivel).
    fn completar(
        mut campos: CamposLancamento,
        antes: Option<&Self>,
        espaco: Id,
        con: &Connection,
        _agora: Instante,
    ) -> Result<CamposLancamento, Erro> {
        let restaura = campos.excluido == Some(false) && antes.is_some_and(|a| a.excluido);
        let muda_a_conta = campos
            .conta
            .is_some_and(|c| antes.is_none_or(|a| a.conta != c));
        if campos.fitid.is_some() || campos.chave.is_some() || muda_a_conta || restaura {
            let conta = campos.conta.or(antes.map(|a| a.conta));
            let fitid = campos
                .fitid
                .clone()
                .or_else(|| antes.and_then(|a| a.fitid.clone()));
            let chave = campos
                .chave
                .clone()
                .or_else(|| antes.and_then(|a| a.chave.clone()));
            let vivo =
                campos.excluido != Some(true) && (restaura || antes.is_none_or(|a| !a.excluido));
            if let Some(conta) = conta.filter(|_| vivo) {
                if identidade_em_uso(
                    con,
                    conta,
                    antes.map(|a| a.id),
                    fitid.as_ref(),
                    chave.as_ref(),
                )? {
                    return Err(Erro::JaImportada);
                }
            }
        }
        let mudou_conta_ou_data = campos.conta.is_some() || campos.data.is_some();
        if campos.fatura.is_some() {
            return Ok(campos);
        }
        if let (Some(antes), false) = (antes, mudou_conta_ou_data) {
            // excluir nao confere nada, e so' poe a marca
            if antes.fatura.is_some()
                && campos.excluido != Some(true)
                && ler::<Conta>(con, antes.conta)?.is_some_and(|c| c.tipo != TipoConta::Cartao)
            {
                campos.fatura = Some(None);
            }
            return Ok(campos);
        }
        let (Some(conta), Some(data)) = (
            campos.conta.or(antes.map(|a| a.conta)),
            campos.data.or(antes.map(|a| a.data)),
        ) else {
            return Ok(campos);
        };
        let conta: Conta = vivo_no_espaco(con, conta, espaco)?;
        let fatura = match conta.ciclo() {
            Some(ciclo) => Some(ciclo.fatura_da_compra(data)?),
            None => None,
        };
        if fatura.is_some() || antes.is_some_and(|a| a.fatura.is_some()) {
            campos.fatura = Some(fatura);
        }
        Ok(campos)
    }
}

/// Um registro vivo da conta com a identidade. Uma procura por coluna: juntas num `OR`, elas nao usavam os indices da
/// identidade, e cada linha confirmada lia a conta inteira.
pub(crate) const IDENTIDADE_EM_USO: &str = "SELECT 1 FROM lancamento
     WHERE conta_id = ?1 AND fitid = ?3 AND excluido = 0 AND id IS NOT ?2
     UNION ALL
     SELECT 1 FROM lancamento
     WHERE conta_id = ?1 AND chave = ?4 AND excluido = 0 AND id IS NOT ?2
     UNION ALL
     SELECT 1 FROM transferencia
     WHERE origem_id = ?1 AND fitid_origem = ?3 AND excluido = 0 AND id IS NOT ?2
     UNION ALL
     SELECT 1 FROM transferencia
     WHERE origem_id = ?1 AND chave_origem = ?4 AND excluido = 0 AND id IS NOT ?2
     UNION ALL
     SELECT 1 FROM transferencia
     WHERE destino_id = ?1 AND fitid_destino = ?3 AND excluido = 0 AND id IS NOT ?2
     UNION ALL
     SELECT 1 FROM transferencia
     WHERE destino_id = ?1 AND chave_destino = ?4 AND excluido = 0 AND id IS NOT ?2";

/// Outro registro vivo da conta (que nao seja `proprio`) ja' tem esta identidade do extrato: um lancamento dela ou
/// o lado dela numa transferencia.
pub(crate) fn identidade_em_uso(
    con: &Connection,
    conta: Id,
    proprio: Option<Id>,
    fitid: Option<&String>,
    chave: Option<&String>,
) -> Result<bool, Erro> {
    if fitid.is_none() && chave.is_none() {
        return Ok(false);
    }
    existe(
        con,
        IDENTIDADE_EM_USO,
        (
            conta.to_string(),
            proprio.map(|p| p.to_string()),
            fitid,
            chave,
        ),
    )
}

// ---------------------------------------------------------------- transferencia

impl Tabela for Transferencia {
    const SELECAO: &'static str =
        "SELECT id, espaco_id, origem_id, destino_id, valor, data, descricao, \
         criado_em, alterado_em, excluido, fitid_origem, chave_origem, fitid_destino, chave_destino \
         FROM transferencia";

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
            fitid_origem: l.get(10)?,
            chave_origem: l.get(11)?,
            fitid_destino: l.get(12)?,
            chave_destino: l.get(13)?,
        })
    }

    fn gravar(&self, con: &Connection) -> rusqlite::Result<usize> {
        con.execute(
            "INSERT INTO transferencia
                (id, espaco_id, origem_id, destino_id, valor, data, descricao,
                 criado_em, alterado_em, excluido, fitid_origem, chave_origem, fitid_destino, chave_destino)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14)
             ON CONFLICT (id) DO UPDATE SET
                origem_id = excluded.origem_id, destino_id = excluded.destino_id,
                valor = excluded.valor, data = excluded.data, descricao = excluded.descricao,
                alterado_em = excluded.alterado_em, excluido = excluded.excluido,
                fitid_origem = excluded.fitid_origem, chave_origem = excluded.chave_origem,
                fitid_destino = excluded.fitid_destino, chave_destino = excluded.chave_destino",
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
                &self.fitid_origem,
                &self.chave_origem,
                &self.fitid_destino,
                &self.chave_destino,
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

    /// A identidade do extrato de cada lado e' de um vivo so' na conta daquele lado (lancamento ou lado de
    /// transferencia): conferida quando a mudanca da' a identidade do lado, muda a conta do lado ou restaura. Como
    /// no lancamento, editar outro campo nao confere.
    fn completar(
        campos: CamposTransferencia,
        antes: Option<&Self>,
        _espaco: Id,
        con: &Connection,
        _agora: Instante,
    ) -> Result<CamposTransferencia, Erro> {
        let restaura = campos.excluido == Some(false) && antes.is_some_and(|a| a.excluido);
        let vivo = campos.excluido != Some(true) && (restaura || antes.is_none_or(|a| !a.excluido));
        if !vivo {
            return Ok(campos);
        }
        let lados = [
            (
                campos.origem,
                antes.map(|a| a.origem),
                (&campos.fitid_origem, &campos.chave_origem),
                antes.map(|a| (&a.fitid_origem, &a.chave_origem)),
            ),
            (
                campos.destino,
                antes.map(|a| a.destino),
                (&campos.fitid_destino, &campos.chave_destino),
                antes.map(|a| (&a.fitid_destino, &a.chave_destino)),
            ),
        ];
        for (conta_nova, conta_antes, (fitid, chave), identidade_antes) in lados {
            let muda_a_conta = conta_nova.is_some_and(|c| conta_antes != Some(c));
            if !(fitid.is_some() || chave.is_some() || muda_a_conta || restaura) {
                continue;
            }
            let Some(conta) = conta_nova.or(conta_antes) else {
                continue;
            };
            let fitid = fitid
                .clone()
                .or_else(|| identidade_antes.and_then(|(f, _)| f.clone()));
            let chave = chave
                .clone()
                .or_else(|| identidade_antes.and_then(|(_, c)| c.clone()));
            if identidade_em_uso(
                con,
                conta,
                antes.map(|a| a.id),
                fitid.as_ref(),
                chave.as_ref(),
            )? {
                return Err(Erro::JaImportada);
            }
        }
        Ok(campos)
    }
}

// ---------------------------------------------------------------- conta fixa

impl Tabela for Recorrencia {
    const SELECAO: &'static str =
        "SELECT id, espaco_id, conta_id, categoria_id, valor, descricao, frequencia, intervalo, dia, \
         inicio, fim, criado_em, alterado_em, excluido, cadastro FROM recorrencia";

    fn da_linha(l: &Row<'_>) -> rusqlite::Result<Self> {
        Ok(Self {
            id: id(l, 0)?,
            espaco: id(l, 1)?,
            conta: id(l, 2)?,
            categoria: id_opcional(l, 3)?,
            valor: dinheiro(l, 4)?,
            descricao: l.get(5)?,
            frequencia: opcao(l, 6, Frequencia::de_texto)?,
            intervalo: l.get(7)?,
            dia: l.get(8)?,
            inicio: data(l, 9)?,
            fim: data_opcional(l, 10)?,
            criado_em: instante(l, 11)?,
            alterado_em: instante(l, 12)?,
            excluido: l.get(13)?,
            cadastro: l.get::<_, Option<i64>>(14)?.map(Instante::de_ms),
        })
    }

    fn gravar(&self, con: &Connection) -> rusqlite::Result<usize> {
        con.execute(
            "INSERT INTO recorrencia
                (id, espaco_id, conta_id, categoria_id, valor, descricao, frequencia, intervalo, dia,
                 inicio, fim, criado_em, alterado_em, excluido, cadastro)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15)
             ON CONFLICT (id) DO UPDATE SET
                conta_id = excluded.conta_id, categoria_id = excluded.categoria_id,
                valor = excluded.valor, descricao = excluded.descricao,
                frequencia = excluded.frequencia, intervalo = excluded.intervalo, dia = excluded.dia,
                inicio = excluded.inicio, fim = excluded.fim, alterado_em = excluded.alterado_em,
                excluido = excluded.excluido, cadastro = excluded.cadastro",
            (
                self.id.to_string(),
                self.espaco.to_string(),
                self.conta.to_string(),
                self.categoria.map(|c| c.to_string()),
                self.valor.centavos(),
                &self.descricao,
                self.frequencia.texto(),
                self.intervalo,
                self.dia,
                self.inicio.to_string(),
                self.fim.map(|f| f.to_string()),
                self.criado_em.ms(),
                self.alterado_em.ms(),
                self.excluido,
                self.cadastro.map(Instante::ms),
            ),
        )
    }

    /// Excluir a conta fixa nao mexe no que ja' foi confirmado: os lancamentos continuam, so' as previstas somem.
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

    /// Mudada a repeticao (de mensal para semanal, de dois em dois meses para todo mes), as ocorrencias passam a ser
    /// outras, e as do passado nunca foram devidas: a conta fixa conta de novo a partir de agora, como a recem
    /// cadastrada. Mudar o dia do vencimento, o valor ou o fim nao mexe nisso: a atrasada continua devida, e a que ja'
    /// estava paga antes do cadastro nao volta, a nao ser que com o dia novo ela venca de ontem em diante.
    fn completar(
        mut campos: CamposRecorrencia,
        antes: Option<&Self>,
        espaco: Id,
        _con: &Connection,
        agora: Instante,
    ) -> Result<CamposRecorrencia, Erro> {
        let Some(antes) = antes else {
            return Ok(campos);
        };
        let depois = campos.sobre(Some(antes), antes.id, espaco, agora)?;
        // a regra que nao passa na conferencia e' recusada logo adiante, com o erro dela
        let nova = depois.regra();
        if nova.conferir().is_ok() {
            if !antes.regra().mesma_sequencia(&nova) {
                campos.cadastro = Some(agora.ms());
            } else if let Some(cadastro) = cadastro_com_o_dia_novo(antes, &nova, agora)? {
                campos.cadastro = Some(cadastro.ms());
            }
        }
        Ok(campos)
    }
}

// ---------------------------------------------------------------- pulo

impl Tabela for Pulo {
    const SELECAO: &'static str = "SELECT id, espaco_id, recorrencia_id, competencia, criado_em, \
         alterado_em, excluido FROM pulo";

    fn da_linha(l: &Row<'_>) -> rusqlite::Result<Self> {
        Ok(Self {
            id: id(l, 0)?,
            espaco: id(l, 1)?,
            recorrencia: id(l, 2)?,
            competencia: competencia(l, 3)?,
            criado_em: instante(l, 4)?,
            alterado_em: instante(l, 5)?,
            excluido: l.get(6)?,
        })
    }

    fn gravar(&self, con: &Connection) -> rusqlite::Result<usize> {
        con.execute(
            "INSERT INTO pulo
                (id, espaco_id, recorrencia_id, competencia, criado_em, alterado_em, excluido)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
             ON CONFLICT (id) DO UPDATE SET
                recorrencia_id = excluded.recorrencia_id, competencia = excluded.competencia,
                alterado_em = excluded.alterado_em, excluido = excluded.excluido",
            (
                self.id.to_string(),
                self.espaco.to_string(),
                self.recorrencia.to_string(),
                self.competencia.to_string(),
                self.criado_em.ms(),
                self.alterado_em.ms(),
                self.excluido,
            ),
        )
    }

    fn em_uso(&self, _con: &Connection) -> Result<bool, Erro> {
        Ok(false)
    }

    /// A conta fixa esta' viva no espaco, a competencia e' dela e ainda nao foi confirmada nem pulada.
    fn validar(&self, con: &Connection) -> Result<(), Erro> {
        espaco_vivo(con, self.espaco)?;
        let fixa: Recorrencia = vivo_no_espaco(con, self.recorrencia, self.espaco)?;
        competencia_da_regra(&fixa, self.competencia)?;
        if self.excluido {
            return Ok(());
        }
        let ja_resolvida = existe(
            con,
            "SELECT 1 FROM lancamento
             WHERE recorrencia_id = ?1 AND competencia = ?2 AND excluido = 0
             UNION ALL
             SELECT 1 FROM pulo
             WHERE recorrencia_id = ?1 AND competencia = ?2 AND excluido = 0 AND id <> ?3",
            (
                self.recorrencia.to_string(),
                self.competencia.to_string(),
                self.id.to_string(),
            ),
        )?;
        if ja_resolvida {
            Err(Erro::JaResolvida)
        } else {
            Ok(())
        }
    }
}

fn mes(l: &Row<'_>, coluna: usize) -> rusqlite::Result<Mes> {
    let texto: String = l.get(coluna)?;
    convertido(coluna, Mes::de_iso(&texto))
}

// ---------------------------------------------------------------- teto

impl Tabela for Teto {
    const SELECAO: &'static str = "SELECT id, espaco_id, categoria_id, valor, desde, criado_em, \
         alterado_em, excluido FROM teto";

    fn da_linha(l: &Row<'_>) -> rusqlite::Result<Self> {
        let valor: Option<i64> = l.get(3)?;
        Ok(Self {
            id: id(l, 0)?,
            espaco: id(l, 1)?,
            categoria: id_opcional(l, 2)?,
            valor: valor.map(Dinheiro::de_centavos),
            desde: mes(l, 4)?,
            criado_em: instante(l, 5)?,
            alterado_em: instante(l, 6)?,
            excluido: l.get(7)?,
        })
    }

    fn gravar(&self, con: &Connection) -> rusqlite::Result<usize> {
        con.execute(
            "INSERT INTO teto
                (id, espaco_id, categoria_id, valor, desde, criado_em, alterado_em, excluido)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
             ON CONFLICT (id) DO UPDATE SET
                categoria_id = excluded.categoria_id, valor = excluded.valor, desde = excluded.desde,
                alterado_em = excluded.alterado_em, excluido = excluded.excluido",
            (
                self.id.to_string(),
                self.espaco.to_string(),
                self.categoria.map(|c| c.to_string()),
                self.valor.map(Dinheiro::centavos),
                self.desde.to_string(),
                self.criado_em.ms(),
                self.alterado_em.ms(),
                self.excluido,
            ),
        )
    }

    fn em_uso(&self, _con: &Connection) -> Result<bool, Erro> {
        Ok(false)
    }

    /// A categoria, se houver, e' uma mae de despesa viva no espaco: a filha soma na mae, e receita nao tem teto.
    fn validar(&self, con: &Connection) -> Result<(), Erro> {
        espaco_vivo(con, self.espaco)?;
        if let Some(categoria) = self.categoria {
            let categoria: Categoria = vivo_no_espaco(con, categoria, self.espaco)?;
            if categoria.pai.is_some() {
                return Err(Erro::CategoriaNivel);
            }
            if categoria.natureza != Natureza::Despesa {
                return Err(Erro::CategoriaNatureza);
            }
        }
        Ok(())
    }
}

// ---------------------------------------------------------------- meta

impl Tabela for Objetivo {
    const SELECAO: &'static str =
        "SELECT id, espaco_id, nome, alvo, inicio, prazo, conta_id, cor, \
         icone, criado_em, alterado_em, excluido FROM objetivo";

    fn da_linha(l: &Row<'_>) -> rusqlite::Result<Self> {
        Ok(Self {
            id: id(l, 0)?,
            espaco: id(l, 1)?,
            nome: l.get(2)?,
            alvo: dinheiro(l, 3)?,
            inicio: mes(l, 4)?,
            prazo: mes(l, 5)?,
            conta: id(l, 6)?,
            cor: l.get(7)?,
            icone: l.get(8)?,
            criado_em: instante(l, 9)?,
            alterado_em: instante(l, 10)?,
            excluido: l.get(11)?,
        })
    }

    fn gravar(&self, con: &Connection) -> rusqlite::Result<usize> {
        con.execute(
            "INSERT INTO objetivo
                (id, espaco_id, nome, alvo, inicio, prazo, conta_id, cor, icone, criado_em, alterado_em,
                 excluido)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)
             ON CONFLICT (id) DO UPDATE SET
                nome = excluded.nome, alvo = excluded.alvo, inicio = excluded.inicio,
                prazo = excluded.prazo, conta_id = excluded.conta_id, cor = excluded.cor,
                icone = excluded.icone, alterado_em = excluded.alterado_em, excluido = excluded.excluido",
            (
                self.id.to_string(),
                self.espaco.to_string(),
                &self.nome,
                self.alvo.centavos(),
                self.inicio.to_string(),
                self.prazo.to_string(),
                self.conta.to_string(),
                &self.cor,
                &self.icone,
                self.criado_em.ms(),
                self.alterado_em.ms(),
                self.excluido,
            ),
        )
    }

    fn em_uso(&self, _con: &Connection) -> Result<bool, Erro> {
        Ok(false)
    }

    /// A conta e' viva no espaco, nao e' cartao (o saldo dele e' divida) e nao e' de outra meta viva.
    fn validar(&self, con: &Connection) -> Result<(), Erro> {
        espaco_vivo(con, self.espaco)?;
        let conta: Conta = vivo_no_espaco(con, self.conta, self.espaco)?;
        if conta.tipo == TipoConta::Cartao {
            return Err(Erro::Referencia);
        }
        if self.excluido {
            return Ok(());
        }
        let de_outra = existe(
            con,
            "SELECT 1 FROM objetivo WHERE conta_id = ?1 AND excluido = 0 AND id <> ?2",
            (self.conta.to_string(), self.id.to_string()),
        )?;
        if de_outra {
            Err(Erro::EmUso)
        } else {
            Ok(())
        }
    }
}

// ---------------------------------------------------------------- regra de categoria

impl Tabela for RegraDeCategoria {
    const SELECAO: &'static str = "SELECT id, espaco_id, contem, categoria_id, criado_em, \
         alterado_em, excluido FROM regra_categoria";

    fn da_linha(l: &Row<'_>) -> rusqlite::Result<Self> {
        Ok(Self {
            id: id(l, 0)?,
            espaco: id(l, 1)?,
            contem: l.get(2)?,
            categoria: id(l, 3)?,
            criado_em: instante(l, 4)?,
            alterado_em: instante(l, 5)?,
            excluido: l.get(6)?,
        })
    }

    fn gravar(&self, con: &Connection) -> rusqlite::Result<usize> {
        con.execute(
            "INSERT INTO regra_categoria
                (id, espaco_id, contem, categoria_id, criado_em, alterado_em, excluido)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
             ON CONFLICT (id) DO UPDATE SET
                contem = excluded.contem, categoria_id = excluded.categoria_id,
                alterado_em = excluded.alterado_em, excluido = excluded.excluido",
            (
                self.id.to_string(),
                self.espaco.to_string(),
                &self.contem,
                self.categoria.to_string(),
                self.criado_em.ms(),
                self.alterado_em.ms(),
                self.excluido,
            ),
        )
    }

    fn em_uso(&self, _con: &Connection) -> Result<bool, Erro> {
        Ok(false)
    }

    /// A categoria e' viva no espaco.
    fn validar(&self, con: &Connection) -> Result<(), Erro> {
        espaco_vivo(con, self.espaco)?;
        vivo_no_espaco::<Categoria>(con, self.categoria, self.espaco)?;
        Ok(())
    }
}

// ---------------------------------------------------------------- molde de planilha

impl Tabela for MoldePlanilha {
    const SELECAO: &'static str = "SELECT id, espaco_id, assinatura, molde, criado_em, \
         alterado_em, excluido FROM molde_planilha";

    fn da_linha(l: &Row<'_>) -> rusqlite::Result<Self> {
        Ok(Self {
            id: id(l, 0)?,
            espaco: id(l, 1)?,
            assinatura: l.get(2)?,
            molde: l.get(3)?,
            criado_em: instante(l, 4)?,
            alterado_em: instante(l, 5)?,
            excluido: l.get(6)?,
        })
    }

    fn gravar(&self, con: &Connection) -> rusqlite::Result<usize> {
        con.execute(
            "INSERT INTO molde_planilha
                (id, espaco_id, assinatura, molde, criado_em, alterado_em, excluido)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
             ON CONFLICT (id) DO UPDATE SET
                assinatura = excluded.assinatura, molde = excluded.molde,
                alterado_em = excluded.alterado_em, excluido = excluded.excluido",
            (
                self.id.to_string(),
                self.espaco.to_string(),
                &self.assinatura,
                &self.molde,
                self.criado_em.ms(),
                self.alterado_em.ms(),
                self.excluido,
            ),
        )
    }

    fn em_uso(&self, _con: &Connection) -> Result<bool, Erro> {
        Ok(false)
    }

    /// O molde e' um molde que o leitor aceita, e a assinatura e' de um molde vivo so' no espaco.
    fn validar(&self, con: &Connection) -> Result<(), Erro> {
        espaco_vivo(con, self.espaco)?;
        serde_json::from_str::<fin_importa::Molde>(&self.molde).map_err(|_| Erro::MoldeInvalido)?;
        let repetida = !self.excluido
            && existe(
                con,
                "SELECT 1 FROM molde_planilha
                 WHERE espaco_id = ?1 AND assinatura = ?2 AND excluido = 0 AND id <> ?3",
                (
                    self.espaco.to_string(),
                    &self.assinatura,
                    self.id.to_string(),
                ),
            )?;
        if repetida {
            Err(Erro::MoldeInvalido)
        } else {
            Ok(())
        }
    }
}
