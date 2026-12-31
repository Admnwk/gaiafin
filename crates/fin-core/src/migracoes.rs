// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! O desenho das tabelas, versao por versao.
//!
//! Cada passo leva o arquivo de uma versao para a seguinte dentro de uma transacao: ou o passo inteiro entra, com
//! o numero da versao, ou nada muda. Passo ja' publicado nao se edita; mudanca de desenho e' passo novo no fim.

use crate::{banco, Erro};
use fin_tipos::Relogio;
use rusqlite::{Connection, Transaction, TransactionBehavior};

/// A versao do desenho das tabelas que este programa conhece.
pub const ESQUEMA: u32 = 11;

type Passo = fn(&Transaction<'_>) -> Result<(), Erro>;

/// Um passo por versao, na ordem; o tamanho da lista e' a propria versao.
const PASSOS: [Passo; ESQUEMA as usize] = [
    configuracao,
    registros,
    aparencia,
    cartao_e_fixas,
    plano_e_metas,
    importacao,
    transferencia_do_extrato,
    captura,
    nota_lida,
    cadastro_da_fixa,
    leituras_rapidas,
];

/// Leva o arquivo ate' o desenho de tabelas deste programa.
///
/// Cada passo le a versao e grava dentro da mesma transacao, que ja' nasce com a escrita reservada: duas aberturas
/// ao mesmo tempo (dois programas, a biometria junto com o PIN) fazem cada passo uma vez so', e a segunda encontra o
/// passo feito.
pub(crate) fn migrar(con: &mut Connection) -> Result<(), Erro> {
    loop {
        let tx = con
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|e| banco::no_passo("migrar/reserva", e))?;
        let atual: u32 = tx
            .pragma_query_value(None, "user_version", |l| l.get(0))
            .map_err(|e| banco::no_passo("migrar/versao", e))?;
        if atual > ESQUEMA {
            return Err(Erro::VersaoMaisNova);
        }
        let Some(passo) = PASSOS.get(atual as usize) else {
            return Ok(());
        };
        let proxima = atual + 1;
        let no_passo = |e| banco::no_passo(&format!("migrar/v{proxima}"), e);
        passo(&tx).map_err(no_passo)?;
        tx.pragma_update(None, "user_version", proxima)
            .map_err(|e| no_passo(e.into()))?;
        tx.commit().map_err(|e| no_passo(e.into()))?;
    }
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

/// Versao 4: o cartao de credito, a compra parcelada e as contas fixas.
///
/// A conta de cartao ganha os dias do fechamento e do vencimento, o limite e a conta que paga a fatura. O
/// lancamento ganha a fatura em que entra (`AAAA-MM`), o grupo e o numero da parcela, e a conta fixa e a
/// competencia que ele confirma. As tabelas `recorrencia` (a regra da conta fixa) e `pulo` (a ocorrencia que nao
/// vai acontecer) sao novas. Uma competencia de uma conta fixa so' e' confirmada ou pulada uma vez entre os
/// registros vivos: os dois indices unicos garantem isso mesmo para o que chega de outro aparelho.
fn cartao_e_fixas(tx: &Transaction<'_>) -> Result<(), Erro> {
    tx.execute_batch(
        "ALTER TABLE conta ADD COLUMN dia_fechamento INTEGER
            CHECK (dia_fechamento IS NULL OR dia_fechamento BETWEEN 1 AND 31);
        ALTER TABLE conta ADD COLUMN dia_vencimento INTEGER
            CHECK (dia_vencimento IS NULL OR dia_vencimento BETWEEN 1 AND 31);
        ALTER TABLE conta ADD COLUMN limite INTEGER CHECK (limite IS NULL OR limite > 0);
        ALTER TABLE conta ADD COLUMN conta_pagamento_id TEXT REFERENCES conta (id);

        CREATE TABLE recorrencia (
            id TEXT NOT NULL PRIMARY KEY,
            espaco_id TEXT NOT NULL REFERENCES espaco (id),
            conta_id TEXT NOT NULL REFERENCES conta (id),
            categoria_id TEXT REFERENCES categoria (id),
            valor INTEGER NOT NULL CHECK (valor <> 0),
            descricao TEXT NOT NULL,
            frequencia TEXT NOT NULL CHECK (frequencia IN ('semanal', 'mensal', 'anual')),
            intervalo INTEGER NOT NULL CHECK (intervalo BETWEEN 1 AND 12),
            dia INTEGER CHECK (dia IS NULL OR dia BETWEEN 1 AND 31),
            inicio TEXT NOT NULL CHECK (inicio IS date(inicio)),
            fim TEXT CHECK (fim IS NULL OR (fim IS date(fim) AND fim >= inicio)),
            criado_em INTEGER NOT NULL,
            alterado_em INTEGER NOT NULL,
            excluido INTEGER NOT NULL CHECK (excluido IN (0, 1))
        ) STRICT, WITHOUT ROWID;
        CREATE INDEX recorrencia_espaco ON recorrencia (espaco_id);
        CREATE INDEX recorrencia_conta ON recorrencia (conta_id);
        CREATE INDEX recorrencia_categoria ON recorrencia (categoria_id);

        ALTER TABLE lancamento ADD COLUMN fatura TEXT CHECK (
            fatura IS NULL OR (fatura GLOB '[0-9][0-9][0-9][0-9]-[0-9][0-9]'
                               AND date(fatura || '-01') IS fatura || '-01')
        );
        ALTER TABLE lancamento ADD COLUMN grupo_id TEXT;
        ALTER TABLE lancamento ADD COLUMN parcela INTEGER CHECK (parcela IS NULL OR parcela >= 1);
        ALTER TABLE lancamento ADD COLUMN parcelas INTEGER
            CHECK (parcelas IS NULL OR parcelas BETWEEN 2 AND 120);
        ALTER TABLE lancamento ADD COLUMN recorrencia_id TEXT REFERENCES recorrencia (id);
        ALTER TABLE lancamento ADD COLUMN competencia TEXT;
        CREATE INDEX lancamento_fatura ON lancamento (conta_id, fatura);
        CREATE INDEX lancamento_grupo ON lancamento (grupo_id);
        CREATE UNIQUE INDEX lancamento_competencia ON lancamento (recorrencia_id, competencia)
            WHERE excluido = 0 AND recorrencia_id IS NOT NULL;

        CREATE TABLE pulo (
            id TEXT NOT NULL PRIMARY KEY,
            espaco_id TEXT NOT NULL REFERENCES espaco (id),
            recorrencia_id TEXT NOT NULL REFERENCES recorrencia (id),
            competencia TEXT NOT NULL,
            criado_em INTEGER NOT NULL,
            alterado_em INTEGER NOT NULL,
            excluido INTEGER NOT NULL CHECK (excluido IN (0, 1))
        ) STRICT, WITHOUT ROWID;
        CREATE UNIQUE INDEX pulo_competencia ON pulo (recorrencia_id, competencia)
            WHERE excluido = 0;",
    )?;
    Ok(())
}

/// Versao 5: o plano do mes e as metas.
///
/// O `teto` vale do mes `desde` em diante, ate' outro da mesma categoria com `desde` mais novo; sem categoria e' o do
/// mes inteiro, e valor nulo tira o teto. O `objetivo` e' a meta com prazo; o dinheiro dela fica numa conta, e uma
/// conta serve a uma meta viva so'.
fn plano_e_metas(tx: &Transaction<'_>) -> Result<(), Erro> {
    tx.execute_batch(
        "CREATE TABLE teto (
            id TEXT NOT NULL PRIMARY KEY,
            espaco_id TEXT NOT NULL REFERENCES espaco (id),
            categoria_id TEXT REFERENCES categoria (id),
            valor INTEGER CHECK (valor IS NULL OR valor > 0),
            desde TEXT NOT NULL CHECK (
                desde GLOB '[0-9][0-9][0-9][0-9]-[0-9][0-9]' AND date(desde || '-01') IS desde || '-01'
            ),
            criado_em INTEGER NOT NULL,
            alterado_em INTEGER NOT NULL,
            excluido INTEGER NOT NULL CHECK (excluido IN (0, 1))
        ) STRICT, WITHOUT ROWID;
        CREATE INDEX teto_espaco ON teto (espaco_id, desde);

        CREATE TABLE objetivo (
            id TEXT NOT NULL PRIMARY KEY,
            espaco_id TEXT NOT NULL REFERENCES espaco (id),
            nome TEXT NOT NULL,
            alvo INTEGER NOT NULL CHECK (alvo > 0),
            inicio TEXT NOT NULL CHECK (
                inicio GLOB '[0-9][0-9][0-9][0-9]-[0-9][0-9]' AND date(inicio || '-01') IS inicio || '-01'
            ),
            prazo TEXT NOT NULL CHECK (
                prazo GLOB '[0-9][0-9][0-9][0-9]-[0-9][0-9]' AND date(prazo || '-01') IS prazo || '-01'
                AND prazo >= inicio
            ),
            conta_id TEXT NOT NULL REFERENCES conta (id),
            cor TEXT,
            icone TEXT,
            criado_em INTEGER NOT NULL,
            alterado_em INTEGER NOT NULL,
            excluido INTEGER NOT NULL CHECK (excluido IN (0, 1))
        ) STRICT, WITHOUT ROWID;
        CREATE INDEX objetivo_espaco ON objetivo (espaco_id);
        CREATE UNIQUE INDEX objetivo_conta ON objetivo (conta_id) WHERE excluido = 0;",
    )?;
    Ok(())
}

/// Versao 6: a importacao de extrato.
///
/// O lancamento ganha a identidade da linha do extrato (a do banco, `fitid`, e a `chave` da linha): entre os vivos
/// de uma conta, cada uma e' de um lancamento so' -- conferido pelo nucleo na mesma transacao da escrita, e NAO por
/// indice unico: dois aparelhos que confirmam a mesma linha antes de sincronizar gerariam operacoes que o indice
/// recusaria, e o recebimento travaria; assim chegam os dois lancamentos, e quem usa exclui um. O mesmo vale para
/// a assinatura do molde. A conta lembra o numero dela no banco (`ref_banco`). A
/// `regra_categoria` e o `molde_planilha` entram no registro de operacoes (valem em todo aparelho); a `importacao`
/// (o resumo de cada arquivo) e a `caixa` (as linhas "A confirmar") sao so' deste aparelho: o que sai da caixa vira
/// lancamento, e o lancamento e' que viaja. O item da caixa nunca e' apagado: o resolvido (confirmado, casado ou
/// descartado) guarda a identidade, e a mesma linha nao volta no proximo arquivo.
fn importacao(tx: &Transaction<'_>) -> Result<(), Erro> {
    tx.execute_batch(
        "ALTER TABLE lancamento ADD COLUMN fitid TEXT;
        ALTER TABLE lancamento ADD COLUMN chave TEXT;
        CREATE INDEX lancamento_fitid ON lancamento (conta_id, fitid) WHERE fitid IS NOT NULL;
        CREATE INDEX lancamento_chave ON lancamento (conta_id, chave) WHERE chave IS NOT NULL;

        ALTER TABLE conta ADD COLUMN ref_banco TEXT;

        CREATE TABLE regra_categoria (
            id TEXT NOT NULL PRIMARY KEY,
            espaco_id TEXT NOT NULL REFERENCES espaco (id),
            contem TEXT NOT NULL CHECK (length(contem) >= 2),
            categoria_id TEXT NOT NULL REFERENCES categoria (id),
            criado_em INTEGER NOT NULL,
            alterado_em INTEGER NOT NULL,
            excluido INTEGER NOT NULL CHECK (excluido IN (0, 1))
        ) STRICT, WITHOUT ROWID;
        CREATE INDEX regra_categoria_espaco ON regra_categoria (espaco_id);

        CREATE TABLE molde_planilha (
            id TEXT NOT NULL PRIMARY KEY,
            espaco_id TEXT NOT NULL REFERENCES espaco (id),
            assinatura TEXT NOT NULL CHECK (assinatura <> ''),
            molde TEXT NOT NULL,
            criado_em INTEGER NOT NULL,
            alterado_em INTEGER NOT NULL,
            excluido INTEGER NOT NULL CHECK (excluido IN (0, 1))
        ) STRICT, WITHOUT ROWID;
        CREATE INDEX molde_planilha_assinatura ON molde_planilha (espaco_id, assinatura);

        CREATE TABLE importacao (
            id TEXT NOT NULL PRIMARY KEY,
            espaco_id TEXT NOT NULL REFERENCES espaco (id),
            conta_id TEXT NOT NULL REFERENCES conta (id),
            arquivo TEXT NOT NULL,
            formato TEXT NOT NULL CHECK (formato IN ('ofx', 'planilha')),
            quando INTEGER NOT NULL,
            lidas INTEGER NOT NULL CHECK (lidas >= 0),
            novas INTEGER NOT NULL CHECK (novas >= 0),
            repetidas INTEGER NOT NULL CHECK (repetidas >= 0),
            instaveis INTEGER NOT NULL CHECK (instaveis >= 0),
            nao_lidas TEXT NOT NULL
        ) STRICT, WITHOUT ROWID;
        CREATE INDEX importacao_arquivo ON importacao (espaco_id, arquivo);

        CREATE TABLE caixa (
            id TEXT NOT NULL PRIMARY KEY,
            espaco_id TEXT NOT NULL REFERENCES espaco (id),
            conta_id TEXT NOT NULL REFERENCES conta (id),
            importacao_id TEXT NOT NULL REFERENCES importacao (id),
            valor INTEGER NOT NULL CHECK (valor <> 0),
            data TEXT NOT NULL CHECK (data IS date(data)),
            descricao TEXT NOT NULL,
            fitid TEXT,
            chave TEXT NOT NULL,
            candidatos TEXT NOT NULL,
            situacao TEXT NOT NULL
                CHECK (situacao IN ('pendente', 'confirmada', 'casada', 'descartada')),
            lancamento_id TEXT REFERENCES lancamento (id),
            criado_em INTEGER NOT NULL,
            resolvido_em INTEGER,
            CHECK ((situacao IN ('confirmada', 'casada')) = (lancamento_id IS NOT NULL)),
            CHECK ((situacao = 'pendente') = (resolvido_em IS NULL))
        ) STRICT, WITHOUT ROWID;
        CREATE UNIQUE INDEX caixa_chave ON caixa (conta_id, chave);
        CREATE UNIQUE INDEX caixa_fitid ON caixa (conta_id, fitid) WHERE fitid IS NOT NULL;
        CREATE INDEX caixa_situacao ON caixa (espaco_id, situacao, data);",
    )?;
    Ok(())
}

/// Versao 7: a linha do extrato que e' transferencia entre contas do espaco (o pagamento da fatura, a TED para a
/// reserva).
///
/// A transferencia ganha a identidade do extrato de cada lado (`fitid_origem`/`chave_origem`, `fitid_destino`/
/// `chave_destino`), conferida pelo nucleo como a do lancamento: de um vivo so' na conta, contando os dois tipos.
/// O item da caixa resolvido aponta para o lancamento OU para a transferencia que ele virou (ou com que casou):
/// a tabela e' refeita, porque o `CHECK` nao muda com `ALTER`, e os itens sao copiados como estavam.
fn transferencia_do_extrato(tx: &Transaction<'_>) -> Result<(), Erro> {
    tx.execute_batch(
        "ALTER TABLE transferencia ADD COLUMN fitid_origem TEXT;
        ALTER TABLE transferencia ADD COLUMN chave_origem TEXT;
        ALTER TABLE transferencia ADD COLUMN fitid_destino TEXT;
        ALTER TABLE transferencia ADD COLUMN chave_destino TEXT;
        CREATE INDEX transferencia_chave_origem ON transferencia (origem_id, chave_origem)
            WHERE chave_origem IS NOT NULL;
        CREATE INDEX transferencia_chave_destino ON transferencia (destino_id, chave_destino)
            WHERE chave_destino IS NOT NULL;

        CREATE TABLE caixa_7 (
            id TEXT NOT NULL PRIMARY KEY,
            espaco_id TEXT NOT NULL REFERENCES espaco (id),
            conta_id TEXT NOT NULL REFERENCES conta (id),
            importacao_id TEXT NOT NULL REFERENCES importacao (id),
            valor INTEGER NOT NULL CHECK (valor <> 0),
            data TEXT NOT NULL CHECK (data IS date(data)),
            descricao TEXT NOT NULL,
            fitid TEXT,
            chave TEXT NOT NULL,
            candidatos TEXT NOT NULL,
            situacao TEXT NOT NULL
                CHECK (situacao IN ('pendente', 'confirmada', 'casada', 'descartada')),
            lancamento_id TEXT REFERENCES lancamento (id),
            transferencia_id TEXT REFERENCES transferencia (id),
            criado_em INTEGER NOT NULL,
            resolvido_em INTEGER,
            CHECK ((situacao IN ('confirmada', 'casada'))
                   = ((lancamento_id IS NOT NULL) + (transferencia_id IS NOT NULL) = 1)),
            CHECK (lancamento_id IS NULL OR transferencia_id IS NULL),
            CHECK ((situacao = 'pendente') = (resolvido_em IS NULL))
        ) STRICT, WITHOUT ROWID;
        INSERT INTO caixa_7 (id, espaco_id, conta_id, importacao_id, valor, data, descricao, fitid, chave,
                             candidatos, situacao, lancamento_id, criado_em, resolvido_em)
            SELECT id, espaco_id, conta_id, importacao_id, valor, data, descricao, fitid, chave,
                   candidatos, situacao, lancamento_id, criado_em, resolvido_em
            FROM caixa;
        DROP TABLE caixa;
        ALTER TABLE caixa_7 RENAME TO caixa;
        CREATE UNIQUE INDEX caixa_chave ON caixa (conta_id, chave);
        CREATE UNIQUE INDEX caixa_fitid ON caixa (conta_id, fitid) WHERE fitid IS NOT NULL;
        CREATE INDEX caixa_situacao ON caixa (espaco_id, situacao, data);",
    )?;
    Ok(())
}

/// Versao 8: o aviso do aplicativo do banco no celular vira sugestao na caixa.
///
/// `fonte_de_captura` diz quais aplicativos quem usa ligou e em que conta cai o aviso de cada um; `captura` guarda a
/// identidade de cada aviso que virou item e o conteudo dele sem o momento (o mesmo aviso de novo, ou reposto em
/// seguida, e' reconhecido). A `importacao` nao muda de forma
/// (ela e' a mae da `caixa`, com a chave estrangeira ligada): ganha so' a contagem dos avisos que o extrato
/// substituiu. A `caixa` e' refeita: o item vem de uma importacao OU de uma captura, e ganha a situacao
/// `substituida` (o aviso pendente que a linha do extrato tomou o lugar).
fn captura(tx: &Transaction<'_>) -> Result<(), Erro> {
    tx.execute_batch(
        "CREATE TABLE fonte_de_captura (
            pacote TEXT NOT NULL PRIMARY KEY,
            espaco_id TEXT NOT NULL REFERENCES espaco (id),
            conta_id TEXT NOT NULL REFERENCES conta (id),
            rotulo TEXT NOT NULL,
            ligada INTEGER NOT NULL CHECK (ligada IN (0, 1)),
            alterado_em INTEGER NOT NULL
        ) STRICT, WITHOUT ROWID;

        CREATE TABLE captura (
            id TEXT NOT NULL PRIMARY KEY,
            espaco_id TEXT NOT NULL REFERENCES espaco (id),
            conta_id TEXT NOT NULL REFERENCES conta (id),
            pacote TEXT NOT NULL,
            identidade TEXT NOT NULL UNIQUE,
            conteudo TEXT NOT NULL,
            quando INTEGER NOT NULL,
            recebida_em INTEGER NOT NULL
        ) STRICT, WITHOUT ROWID;
        CREATE INDEX captura_conteudo ON captura (conteudo, quando);

        ALTER TABLE importacao ADD COLUMN substituidas INTEGER NOT NULL DEFAULT 0 CHECK (substituidas >= 0);

        CREATE TABLE caixa_8 (
            id TEXT NOT NULL PRIMARY KEY,
            espaco_id TEXT NOT NULL REFERENCES espaco (id),
            conta_id TEXT NOT NULL REFERENCES conta (id),
            importacao_id TEXT REFERENCES importacao (id),
            captura_id TEXT REFERENCES captura (id),
            valor INTEGER NOT NULL CHECK (valor <> 0),
            data TEXT NOT NULL CHECK (data IS date(data)),
            descricao TEXT NOT NULL,
            fitid TEXT,
            chave TEXT NOT NULL,
            candidatos TEXT NOT NULL,
            situacao TEXT NOT NULL
                CHECK (situacao IN ('pendente', 'confirmada', 'casada', 'descartada', 'substituida')),
            lancamento_id TEXT REFERENCES lancamento (id),
            transferencia_id TEXT REFERENCES transferencia (id),
            criado_em INTEGER NOT NULL,
            resolvido_em INTEGER,
            CHECK ((importacao_id IS NULL) <> (captura_id IS NULL)),
            CHECK (situacao <> 'substituida' OR captura_id IS NOT NULL),
            CHECK ((situacao IN ('confirmada', 'casada'))
                   = ((lancamento_id IS NOT NULL) + (transferencia_id IS NOT NULL) = 1)),
            CHECK (lancamento_id IS NULL OR transferencia_id IS NULL),
            CHECK ((situacao = 'pendente') = (resolvido_em IS NULL))
        ) STRICT, WITHOUT ROWID;
        INSERT INTO caixa_8 (id, espaco_id, conta_id, importacao_id, valor, data, descricao, fitid, chave,
                             candidatos, situacao, lancamento_id, transferencia_id, criado_em, resolvido_em)
            SELECT id, espaco_id, conta_id, importacao_id, valor, data, descricao, fitid, chave,
                   candidatos, situacao, lancamento_id, transferencia_id, criado_em, resolvido_em
            FROM caixa;
        DROP TABLE caixa;
        ALTER TABLE caixa_8 RENAME TO caixa;
        CREATE UNIQUE INDEX caixa_chave ON caixa (conta_id, chave);
        CREATE UNIQUE INDEX caixa_fitid ON caixa (conta_id, fitid) WHERE fitid IS NOT NULL;
        CREATE INDEX caixa_situacao ON caixa (espaco_id, situacao, data);",
    )?;
    Ok(())
}

/// Versao 9: as notas fiscais lidas pelo QR Code, cada uma com o lancamento feito com ela (a loja e' o ultimo
/// lancamento vivo do mesmo CNPJ, ver `notas.rs`).
fn nota_lida(tx: &Transaction<'_>) -> Result<(), Erro> {
    tx.execute_batch(
        "CREATE TABLE nota_lida (
            chave TEXT NOT NULL PRIMARY KEY CHECK (length(chave) = 44),
            espaco_id TEXT NOT NULL REFERENCES espaco (id),
            cnpj TEXT NOT NULL CHECK (length(cnpj) = 14),
            lancamento_id TEXT NOT NULL REFERENCES lancamento (id),
            lida_em INTEGER NOT NULL
        ) STRICT, WITHOUT ROWID;
        CREATE INDEX nota_lida_loja ON nota_lida (espaco_id, cnpj, lida_em);",
    )?;
    Ok(())
}

/// Versao 10: a conta fixa guarda quando foi cadastrada, pela hora do aparelho. O `criado_em` vem do relogio das
/// operacoes, que nao volta: num banco que ja' viu a data adiantada ele fica no futuro, e a conta fixa sumia da agenda.
/// A que esta' assim passa a contar de agora; nas outras o `criado_em` continua valendo.
fn cadastro_da_fixa(tx: &Transaction<'_>) -> Result<(), Erro> {
    tx.execute_batch("ALTER TABLE recorrencia ADD COLUMN cadastro INTEGER;")?;
    let agora = banco::agora_ms();
    tx.execute(
        "UPDATE recorrencia SET cadastro = ?1 WHERE criado_em > ?2",
        (
            agora,
            agora.saturating_add(crate::operacoes::TOLERANCIA_DO_RELOGIO_MS),
        ),
    )?;
    Ok(())
}

/// Versao 11: o banco de anos responde na hora.
///
/// O lancamento guarda em `busca` a descricao dobrada ([`fin_tipos::texto::para_busca`]), que a linha digitada e a busca
/// comparam: dobrar cada descricao a cada letra digitada lia o banco inteiro. Mudou a `para_busca`? Um passo novo refaz
/// a coluna.
///
/// Os indices respondem sozinhos o que as telas pedem a cada gravacao, sem ir a' linha: a soma do saldo e das faturas
/// (`lancamento_saldo`, e as duas pontas da transferencia), os habitos (`lancamento_criacao`), a identidade do extrato no
/// lado da transferencia e o item da caixa que virou um registro. Tres deles tomam o lugar dos que so' tinham a conta e
/// a data; o `id` logo depois da data mantem a ordem da lista de uma conta.
fn leituras_rapidas(tx: &Transaction<'_>) -> Result<(), Erro> {
    tx.execute_batch(
        "DROP INDEX lancamento_conta_data;
        DROP INDEX transferencia_origem_data;
        DROP INDEX transferencia_destino_data;

        ALTER TABLE lancamento ADD COLUMN busca TEXT NOT NULL DEFAULT '';
        UPDATE lancamento SET busca = dobra(descricao);

        CREATE INDEX lancamento_saldo ON lancamento (conta_id, data, id, excluido, valor, fatura);
        CREATE INDEX lancamento_criacao ON lancamento (espaco_id, id, excluido, valor, categoria_id);
        CREATE INDEX lancamento_busca ON lancamento (espaco_id, busca);
        CREATE INDEX transferencia_origem ON transferencia (origem_id, data, id, excluido, valor);
        CREATE INDEX transferencia_destino ON transferencia (destino_id, data, id, excluido, valor);
        CREATE INDEX transferencia_fitid_origem ON transferencia (origem_id, fitid_origem)
            WHERE fitid_origem IS NOT NULL;
        CREATE INDEX transferencia_fitid_destino ON transferencia (destino_id, fitid_destino)
            WHERE fitid_destino IS NOT NULL;
        CREATE INDEX caixa_lancamento ON caixa (lancamento_id) WHERE lancamento_id IS NOT NULL;
        CREATE INDEX caixa_transferencia ON caixa (transferencia_id) WHERE transferencia_id IS NOT NULL;",
    )?;
    Ok(())
}
