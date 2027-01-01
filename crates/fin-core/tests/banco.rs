// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! O banco cifrado: o que abre, o que e' recusado e o que fica no disco.

use fin_core::banco::{em_claro, Banco, Chave, ESQUEMA};
use fin_core::diagnostico::autoteste;
use fin_core::Erro;

fn pasta() -> tempfile::TempDir {
    tempfile::tempdir().expect("pasta temporaria")
}

#[test]
fn grava_fecha_e_le_com_a_mesma_chave() {
    let pasta = pasta();
    let caminho = pasta.path().join("banco.db");
    let chave = Chave::de_bytes([7u8; 32]);
    {
        let banco = Banco::abrir(&caminho, &chave).expect("criar");
        assert_eq!(banco.esquema().expect("esquema"), ESQUEMA);
        assert_eq!(banco.ler_meta("saudacao").expect("ler"), None);
        banco.gravar_meta("saudacao", "bom dia").expect("gravar");
        banco.gravar_meta("saudacao", "boa noite").expect("trocar");
    }
    let banco = Banco::abrir(&caminho, &chave).expect("reabrir");
    assert_eq!(
        banco.ler_meta("saudacao").expect("ler"),
        Some("boa noite".to_string())
    );
    // a cifra se apresenta pelo numero da versao, como em `4.21.0 community`
    let cifra = banco.versao_da_cifra().expect("cifra");
    assert!(
        cifra.starts_with(|c: char| c.is_ascii_digit()) && cifra.contains('.'),
        "{cifra}"
    );
}

#[test]
fn o_arquivo_no_disco_nao_e_legivel() {
    let pasta = pasta();
    let caminho = pasta.path().join("banco.db");
    {
        let banco = Banco::abrir(&caminho, &Chave::de_bytes([1u8; 32])).expect("criar");
        banco
            .gravar_meta("segredo", "texto-que-nao-pode-aparecer-no-disco")
            .expect("gravar");
    }
    assert!(!em_claro(&caminho).expect("ler o inicio"));
    let bytes = std::fs::read(&caminho).expect("ler o arquivo");
    assert!(bytes.len() >= 4096, "o arquivo foi gravado");
    let trecho = b"texto-que-nao-pode-aparecer-no-disco";
    assert!(
        !bytes.windows(trecho.len()).any(|j| j == trecho),
        "o valor gravado aparece em claro no arquivo"
    );
    assert!(
        !bytes.windows(4).any(|j| j == b"meta"),
        "o nome da tabela aparece em claro no arquivo"
    );
}

#[test]
fn outra_chave_nao_abre() {
    let pasta = pasta();
    let caminho = pasta.path().join("banco.db");
    drop(Banco::abrir(&caminho, &Chave::de_bytes([1u8; 32])).expect("criar"));
    let erro = Banco::abrir(&caminho, &Chave::de_bytes([2u8; 32])).expect_err("tem de recusar");
    assert_eq!(erro, Erro::ChaveErrada);
    assert_eq!(erro.codigo(), "banco.chave_errada");
}

#[test]
fn abrir_o_que_ja_existe_nao_cria_banco_no_lugar_do_que_sumiu() {
    let pasta = pasta();
    let caminho = pasta.path().join("banco.db");
    let chave = Chave::de_bytes([3u8; 32]);
    let recusa = |caminho: &std::path::Path| {
        Banco::abrir_existente(caminho, &chave).expect_err("tem de recusar")
    };
    assert_eq!(recusa(&caminho), Erro::BancoSumiu);
    assert!(!caminho.exists());
    // o arquivo vazio e' o banco que perdeu tudo: continua vazio, nao vira um novo
    std::fs::write(&caminho, []).expect("arquivo vazio");
    assert_eq!(recusa(&caminho), Erro::BancoSumiu);
    assert_eq!(std::fs::metadata(&caminho).expect("arquivo").len(), 0);
    std::fs::remove_file(&caminho).expect("tirar o vazio");
    // a falha que nao e' de arquivo ausente se diz como ela e'
    assert_eq!(
        recusa(std::path::Path::new("banco\0.db")),
        Erro::Arquivo(std::io::ErrorKind::InvalidInput)
    );

    Banco::abrir(&caminho, &chave)
        .expect("criar")
        .gravar_meta("saudacao", "bom dia")
        .expect("gravar");
    let banco = Banco::abrir_existente(&caminho, &chave).expect("abrir o que existe");
    assert_eq!(
        banco.ler_meta("saudacao").expect("ler"),
        Some("bom dia".to_string())
    );
}

#[test]
fn banco_em_claro_e_recusado_e_fica_intacto() {
    let pasta = pasta();
    let caminho = pasta.path().join("claro.db");
    // um banco sem chave, como qualquer programa gravaria
    {
        let con = rusqlite::Connection::open(&caminho).expect("abrir em claro");
        con.execute_batch("CREATE TABLE t (x TEXT); INSERT INTO t VALUES ('visivel');")
            .expect("gravar em claro");
    }
    assert!(em_claro(&caminho).expect("ler o inicio"));
    let antes = std::fs::read(&caminho).expect("ler");
    let erro = Banco::abrir(&caminho, &Chave::de_bytes([1u8; 32])).expect_err("tem de recusar");
    assert_eq!(erro, Erro::NaoCifrado);
    assert_eq!(std::fs::read(&caminho).expect("ler"), antes);
}

#[test]
fn banco_de_programa_mais_novo_e_recusado() {
    let pasta = pasta();
    let caminho = pasta.path().join("banco.db");
    let chave = Chave::de_bytes([9u8; 32]);
    drop(Banco::abrir(&caminho, &chave).expect("criar"));
    {
        // a mesma chave, pela biblioteca do banco, para simular um programa mais novo
        let con = rusqlite::Connection::open(&caminho).expect("abrir");
        let hex: String = [9u8; 32].iter().map(|b| format!("{b:02x}")).collect();
        con.pragma_update(None, "key", format!("x'{hex}'"))
            .expect("chave");
        con.pragma_update(None, "user_version", ESQUEMA + 1)
            .expect("versao");
    }
    assert_eq!(
        Banco::abrir(&caminho, &chave).expect_err("tem de recusar"),
        Erro::VersaoMaisNova
    );
}

#[test]
fn chave_sorteada_nunca_repete_e_nao_aparece_no_debug() {
    let a = Chave::sortear().expect("sortear");
    let b = Chave::sortear().expect("sortear");
    let pasta = pasta();
    let caminho = pasta.path().join("banco.db");
    drop(Banco::abrir(&caminho, &a).expect("criar"));
    assert_eq!(
        Banco::abrir(&caminho, &b).expect_err("tem de recusar"),
        Erro::ChaveErrada
    );
    assert_eq!(format!("{a:?}"), "Chave(..)");
}

#[test]
fn a_chave_exposta_e_a_mesma_que_entrou() {
    let mut bytes = [0u8; 32];
    for (i, b) in bytes.iter_mut().enumerate() {
        *b = u8::try_from(i).expect("cabe") + 3;
    }
    assert_eq!(*Chave::de_bytes(bytes).expor(), bytes);
}

#[test]
fn o_erro_do_banco_nao_leva_o_caminho() {
    let pasta = pasta();
    // uma pasta no lugar do arquivo: o banco nao consegue abrir
    let erro = Banco::abrir(pasta.path(), &Chave::de_bytes([1u8; 32])).expect_err("tem de falhar");
    let texto = format!("{erro} {erro:?}");
    let nome_da_pasta = pasta
        .path()
        .file_name()
        .and_then(|n| n.to_str())
        .expect("nome da pasta");
    assert!(
        !texto.contains(nome_da_pasta),
        "o erro traz o caminho: {texto}"
    );
}

#[test]
fn autoteste_passa_e_nao_deixa_arquivo() {
    let pasta = pasta();
    let r = autoteste(pasta.path()).expect("autoteste");
    assert!(r.passou(), "{r:?}");
    assert_eq!(r.esquema, ESQUEMA);
    assert_eq!(r.linha, "gravado e lido pelo núcleo");
    assert!(r.arquivo_ilegivel && r.outra_chave_recusada);
    assert_eq!(
        std::fs::read_dir(pasta.path()).expect("listar").count(),
        0,
        "o banco descartavel ficou na pasta"
    );
}

// ---------------------------------------------------------------- versoes do desenho das tabelas

fn abrir_cru(caminho: &std::path::Path, chave: [u8; 32]) -> rusqlite::Connection {
    let con = rusqlite::Connection::open(caminho).expect("abrir");
    let hex: String = chave.iter().map(|b| format!("{b:02x}")).collect();
    con.pragma_update(None, "key", format!("x'{hex}'"))
        .expect("chave");
    con.pragma_update(None, "foreign_keys", true)
        .expect("chaves estrangeiras");
    con
}

fn espaco_de_teste() -> fin_core::tipos::CamposEspaco {
    fin_core::tipos::CamposEspaco {
        nome: Some("Casa".to_string()),
        tipo: Some(fin_core::tipos::TipoEspaco::Casa),
        excluido: None,
    }
}

#[test]
fn banco_da_versao_anterior_e_atualizado_sem_perder_nada() {
    let pasta = pasta();
    let caminho = pasta.path().join("banco.db");
    {
        // o arquivo como a versao 1 do programa deixava: so' a tabela de configuracao
        let con = abrir_cru(&caminho, [9u8; 32]);
        con.execute_batch(
            "CREATE TABLE meta (
                chave TEXT NOT NULL PRIMARY KEY,
                valor TEXT NOT NULL
            ) STRICT, WITHOUT ROWID;
            INSERT INTO meta (chave, valor) VALUES ('saudacao', 'bom dia');
            PRAGMA user_version = 1;",
        )
        .expect("versao 1");
    }
    let chave = Chave::de_bytes([9u8; 32]);
    let mut banco = Banco::abrir(&caminho, &chave).expect("atualizar");
    assert_eq!(ESQUEMA, 11);
    assert_eq!(banco.esquema(), Ok(ESQUEMA));
    assert_eq!(banco.ler_meta("saudacao"), Ok(Some("bom dia".to_string())));
    let aparelho = banco.aparelho().expect("aparelho");
    let casa = banco.criar_espaco(espaco_de_teste()).expect("criar");
    drop(banco);

    // abrir de novo nao refaz nada: o aparelho e os dados sao os mesmos
    let banco = Banco::abrir(&caminho, &chave).expect("reabrir");
    assert_eq!(banco.esquema(), Ok(ESQUEMA));
    assert_eq!(banco.aparelho(), Ok(aparelho));
    assert_eq!(banco.espacos(), Ok(vec![casa]));
    assert_eq!(banco.ler_meta("saudacao"), Ok(Some("bom dia".to_string())));
}

#[test]
fn banco_novo_nasce_na_versao_atual_com_aparelho_e_sem_registros() {
    let pasta = pasta();
    let caminho = pasta.path().join("banco.db");
    let banco = Banco::abrir(&caminho, &Chave::de_bytes([3u8; 32])).expect("criar");
    assert_eq!(banco.esquema(), Ok(ESQUEMA));
    assert!(banco.espacos().expect("listar").is_empty());
    assert!(banco.operacoes().expect("operacoes").is_empty());
    // o identificador do aparelho e' da versao 7 e foi sorteado agora
    let aparelho = banco.aparelho().expect("aparelho").to_string();
    assert_eq!(aparelho.as_bytes()[14], b'7', "{aparelho}");
    assert!(
        matches!(aparelho.as_bytes()[19], b'8' | b'9' | b'a' | b'b'),
        "{aparelho}"
    );
    drop(banco);
    let con = abrir_cru(&caminho, [3u8; 32]);
    let aparelhos: i64 = con
        .query_row("SELECT count(*) FROM aparelho", [], |l| l.get(0))
        .expect("contar");
    assert_eq!(aparelhos, 1);
}

#[test]
fn as_tabelas_tambem_recusam_valor_e_data_que_o_programa_recusa() {
    let pasta = pasta();
    let caminho = pasta.path().join("banco.db");
    let (casa, corrente, carteira) = {
        let mut banco = Banco::abrir(&caminho, &Chave::de_bytes([3u8; 32])).expect("criar");
        let casa = banco.criar_espaco(espaco_de_teste()).expect("espaco");
        let conta = |nome: &str| fin_core::tipos::CamposConta {
            nome: Some(nome.to_string()),
            tipo: Some(fin_core::tipos::TipoConta::Corrente),
            ..Default::default()
        };
        let corrente = banco.criar(casa.id, conta("Corrente")).expect("conta");
        let carteira = banco.criar(casa.id, conta("Carteira")).expect("conta");
        (
            casa.id.to_string(),
            corrente.id.to_string(),
            carteira.id.to_string(),
        )
    };
    // direto no arquivo, sem passar pelo programa
    let con = abrir_cru(&caminho, [3u8; 32]);
    let mut numero = 0u8;
    let mut novo = || {
        numero += 1;
        fin_core::tipos::Id::v7(u64::from(numero), [numero; 10]).to_string()
    };

    let mut lancar = |conta: &str, valor: i64, data: &str| {
        con.execute(
            "INSERT INTO lancamento
                (id, espaco_id, conta_id, categoria_id, valor, data, descricao,
                 criado_em, alterado_em, excluido)
             VALUES (?1, ?2, ?3, NULL, ?4, ?5, '', 0, 0, 0)",
            (novo(), &casa, conta, valor, data),
        )
    };
    assert_eq!(lancar(&corrente, -100, "2026-12-14"), Ok(1));
    assert_eq!(lancar(&corrente, 100, "2024-02-29"), Ok(1));
    assert!(lancar(&corrente, 0, "2026-12-14").is_err(), "valor zero");
    for data in [
        "2026-02-30",
        "2023-02-29",
        "2026-2-3",
        "2026-12-14 10:00:00",
        "14/12/2026",
        "20261214",
        "now",
        "",
    ] {
        assert!(lancar(&corrente, -100, data).is_err(), "data `{data}`");
    }
    assert!(
        lancar(&casa, -100, "2026-12-14").is_err(),
        "conta que nao existe"
    );

    let mut transferir = |origem: &str, destino: &str, valor: i64, data: &str| {
        con.execute(
            "INSERT INTO transferencia
                (id, espaco_id, origem_id, destino_id, valor, data, descricao,
                 criado_em, alterado_em, excluido)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, '', 0, 0, 0)",
            (novo(), &casa, origem, destino, valor, data),
        )
    };
    assert_eq!(transferir(&corrente, &carteira, 100, "2026-12-14"), Ok(1));
    assert!(transferir(&corrente, &carteira, 0, "2026-12-14").is_err());
    assert!(transferir(&corrente, &carteira, -100, "2026-12-14").is_err());
    assert!(transferir(&corrente, &corrente, 100, "2026-12-14").is_err());
    assert!(transferir(&corrente, &carteira, 100, "2026-02-30").is_err());
    assert!(transferir(&corrente, &casa, 100, "2026-12-14").is_err());

    let recusa = |sql: &str| {
        assert!(con.execute(sql, [&casa]).is_err(), "{sql}");
    };
    recusa("INSERT INTO espaco VALUES ('x' || ?1, 'Outro', 'empresa', 0, 0, 0)");
    recusa("INSERT INTO espaco VALUES ('x' || ?1, 'Outro', 'casa', 0, 0, 2)");
    recusa("INSERT INTO conta (id, espaco_id, nome, tipo, saldo_inicial, arquivada, criado_em, alterado_em, excluido, cor, icone) VALUES ('x', ?1, 'Cofre', 'cofre', 0, 0, 0, 0, 0, NULL, NULL)");
    recusa(
        "INSERT INTO conta (id, espaco_id, nome, tipo, saldo_inicial, arquivada, criado_em, alterado_em, excluido, cor, icone) VALUES ('x', ?1, 'Cofre', 'corrente', 'muito', 0, 0, 0, 0, NULL, NULL)",
    );
    recusa("INSERT INTO conta (id, espaco_id, nome, tipo, saldo_inicial, arquivada, criado_em, alterado_em, excluido, cor, icone) VALUES ('x', ?1, 'Cofre', 'corrente', 0, 2, 0, 0, 0, NULL, NULL)");
    recusa(
        "INSERT INTO conta (id, espaco_id, nome, tipo, saldo_inicial, arquivada, criado_em, alterado_em, excluido, cor, icone) VALUES ('x', 'y' || ?1, 'Cofre', 'corrente', 0, 0, 0, 0, 0, NULL, NULL)",
    );
    recusa(
        "INSERT INTO categoria VALUES ('x', ?1, 'Outra', 'outra', NULL, 0, 0, 0, 0, NULL, NULL)",
    );
    recusa(
        "INSERT INTO categoria VALUES ('x', ?1, 'Mae de si', 'despesa', 'x', 0, 0, 0, 0, NULL, NULL)",
    );
    recusa("INSERT INTO operacao VALUES (?1, 0, 1, ?1, ?1, '{}')");
    // cor e icone sao simbolos: minusculas sem acento, digitos e sublinhado, de 1 a 24
    for ruim in [
        "''",
        "'Verde'",
        "'azul claro'",
        "'aço'",
        "'a-b'",
        "'aaaaaaaaaaaaaaaaaaaaaaaaa'",
        "x'00'",
    ] {
        for (cor, icone) in [(ruim, "NULL"), ("NULL", ruim)] {
            recusa(&format!(
                "INSERT INTO conta (id, espaco_id, nome, tipo, saldo_inicial, arquivada, criado_em, alterado_em, excluido, cor, icone) VALUES ('x', ?1, 'Cofre', 'corrente', 0, 0, 0, 0, 0, {cor}, {icone})"
            ));
            recusa(&format!(
                "INSERT INTO categoria VALUES ('x', ?1, 'Outra', 'despesa', NULL, 0, 0, 0, 0, {cor}, {icone})"
            ));
        }
    }
    // e aceitam o que esta' certo
    assert_eq!(
        con.execute(
            "INSERT INTO conta (id, espaco_id, nome, tipo, saldo_inicial, arquivada, criado_em, alterado_em, excluido, cor, icone) VALUES ('x', ?1, 'Cofre', 'corrente', 0, 0, 0, 0, 0, NULL, NULL)",
            [&casa]
        ),
        Ok(1)
    );
    assert_eq!(
        con.execute(
            "INSERT INTO conta (id, espaco_id, nome, tipo, saldo_inicial, arquivada, criado_em, alterado_em, excluido, cor, icone) VALUES
                ('y', ?1, 'Cofre', 'corrente', 0, 0, 0, 0, 0, 'verde_2', 'aaaaaaaaaaaaaaaaaaaaaaaa')",
            [&casa]
        ),
        Ok(1)
    );
    assert_eq!(
        con.execute(
            "INSERT INTO categoria VALUES ('x', ?1, 'Outra', 'despesa', NULL, 0, 0, 0, 0, 'a', '0')",
            [&casa]
        ),
        Ok(1)
    );
    // versao 4: os dias e o limite do cartao, a fatura e as parcelas do lancamento, a conta fixa e o pulo
    let cartao = |colunas: &str| format!("UPDATE conta SET {colunas} WHERE id = 'x'");
    for ruim in [
        "dia_fechamento = 0",
        "dia_fechamento = 32",
        "dia_vencimento = 0",
        "dia_vencimento = 32",
        "limite = 0",
        "limite = -1",
        "conta_pagamento_id = 'nao existe'",
    ] {
        assert!(con.execute(&cartao(ruim), []).is_err(), "{ruim}");
    }
    assert_eq!(
        con.execute(
            &cartao(
                "dia_fechamento = 31, dia_vencimento = 1, limite = 1, conta_pagamento_id = 'y'"
            ),
            []
        ),
        Ok(1)
    );
    let mut lancar_com = |colunas: &str, valores: &str| {
        con.execute(
            &format!(
                "INSERT INTO lancamento
                    (id, espaco_id, conta_id, categoria_id, valor, data, descricao,
                     criado_em, alterado_em, excluido, {colunas})
                 VALUES (?1, ?2, ?3, NULL, -100, '2026-12-14', '', 0, 0, 0, {valores})"
            ),
            (novo(), &casa, &corrente),
        )
    };
    for fatura in [
        "'2026-13'",
        "'2026-1'",
        "'2026-12-01'",
        "'26-12'",
        "'abcd-ef'",
        "''",
    ] {
        assert!(lancar_com("fatura", fatura).is_err(), "fatura {fatura}");
    }
    assert_eq!(lancar_com("fatura", "'2026-12'"), Ok(1));
    assert!(lancar_com("parcela", "0").is_err());
    assert!(lancar_com("parcelas", "1").is_err());
    assert!(lancar_com("parcelas", "121").is_err());
    assert_eq!(
        lancar_com("parcela, parcelas, grupo_id", "120, 120, 'g'"),
        Ok(1)
    );
    assert!(lancar_com("recorrencia_id", "'nao existe'").is_err());

    let mut fixa = |valores: &str| {
        con.execute(
            &format!(
                "INSERT INTO recorrencia
                    (id, espaco_id, conta_id, categoria_id, valor, descricao, frequencia, intervalo, dia,
                     inicio, fim, criado_em, alterado_em, excluido)
                 VALUES (?1, ?2, ?3, NULL, {valores}, 0, 0, 0)"
            ),
            (novo(), &casa, &corrente),
        )
    };
    for ruim in [
        "0, '', 'mensal', 1, NULL, '2026-12-01', NULL",
        "-1, '', 'diaria', 1, NULL, '2026-12-01', NULL",
        "-1, '', 'mensal', 0, NULL, '2026-12-01', NULL",
        "-1, '', 'mensal', 13, NULL, '2026-12-01', NULL",
        "-1, '', 'mensal', 1, 0, '2026-12-01', NULL",
        "-1, '', 'mensal', 1, 32, '2026-12-01', NULL",
        "-1, '', 'mensal', 1, NULL, '2026-02-30', NULL",
        "-1, '', 'mensal', 1, NULL, '2026-12-01', '2026-11-30'",
        "-1, '', 'mensal', 1, NULL, '2026-12-01', '2026-13-01'",
    ] {
        assert!(fixa(ruim).is_err(), "{ruim}");
    }
    assert_eq!(
        fixa("-1, '', 'anual', 12, 31, '2026-12-01', '2026-12-01'"),
        Ok(1)
    );
    let id_da_fixa: String = con
        .query_row("SELECT id FROM recorrencia", [], |l| l.get(0))
        .expect("fixa");
    // a mesma competencia: uma vez entre os vivos, quantas vezes for entre os excluidos
    let mut confirmar = |excluido: u8| {
        con.execute(
            "INSERT INTO lancamento
                (id, espaco_id, conta_id, categoria_id, valor, data, descricao,
                 criado_em, alterado_em, excluido, recorrencia_id, competencia)
             VALUES (?1, ?2, ?3, NULL, -1, '2026-12-01', '', 0, 0, ?4, ?5, '2026')",
            (novo(), &casa, &corrente, excluido, &id_da_fixa),
        )
    };
    assert_eq!(confirmar(1), Ok(1));
    assert_eq!(confirmar(0), Ok(1));
    assert!(confirmar(0).is_err(), "segunda confirmacao viva");
    assert_eq!(confirmar(1), Ok(1));
    let mut pular = |excluido: u8| {
        con.execute(
            "INSERT INTO pulo (id, espaco_id, recorrencia_id, competencia, criado_em, alterado_em, excluido)
             VALUES (?1, ?2, ?3, '2027', 0, 0, ?4)",
            (novo(), &casa, &id_da_fixa, excluido),
        )
    };
    assert_eq!(pular(0), Ok(1));
    assert!(pular(0).is_err(), "segundo pulo vivo");
    assert_eq!(pular(1), Ok(1));
}

/// Volta o arquivo da versao 11 para a 10 (a migracao refaz).
const DESFAZ_A_VERSAO_11: &str = "DROP INDEX lancamento_saldo;
     DROP INDEX lancamento_criacao;
     DROP INDEX lancamento_busca;
     DROP INDEX transferencia_origem;
     DROP INDEX transferencia_destino;
     DROP INDEX transferencia_fitid_origem;
     DROP INDEX transferencia_fitid_destino;
     DROP INDEX caixa_lancamento;
     DROP INDEX caixa_transferencia;
     ALTER TABLE lancamento DROP COLUMN busca;
     CREATE INDEX lancamento_conta_data ON lancamento (conta_id, data);
     CREATE INDEX transferencia_origem_data ON transferencia (origem_id, data);
     CREATE INDEX transferencia_destino_data ON transferencia (destino_id, data);
     PRAGMA user_version = 10;";

/// Leva um banco do desenho atual ao da versao 3: tira o que as versoes 5 e 4 puseram.
/// Leva um banco da versao 8 de volta a' 7: sem os avisos do banco (os itens que vieram de aviso saem da caixa).
/// Volta o arquivo da versao 10 para a 9: a conta fixa sem o dia do cadastro.
const DESFAZ_A_VERSAO_10: &str =
    "ALTER TABLE recorrencia DROP COLUMN cadastro; PRAGMA user_version = 9;";

/// Volta o arquivo da versao 9 para a 8 (a migracao refaz).
const DESFAZ_A_VERSAO_9: &str = "DROP TABLE nota_lida; PRAGMA user_version = 8;";

const DESFAZ_A_VERSAO_8: &str = "CREATE TABLE caixa_7 (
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
     INSERT INTO caixa_7 SELECT id, espaco_id, conta_id, importacao_id, valor, data, descricao, fitid, chave,
         candidatos, situacao, lancamento_id, transferencia_id, criado_em, resolvido_em
         FROM caixa WHERE captura_id IS NULL;
     DROP TABLE caixa;
     ALTER TABLE caixa_7 RENAME TO caixa;
     CREATE UNIQUE INDEX caixa_chave ON caixa (conta_id, chave);
     CREATE UNIQUE INDEX caixa_fitid ON caixa (conta_id, fitid) WHERE fitid IS NOT NULL;
     CREATE INDEX caixa_situacao ON caixa (espaco_id, situacao, data);
     DROP TABLE captura;
     DROP TABLE fonte_de_captura;
     ALTER TABLE importacao DROP COLUMN substituidas;
     PRAGMA user_version = 7;";

#[test]
fn banco_da_versao_7_ganha_os_avisos_sem_perder_a_caixa() {
    let pasta = pasta();
    let caminho = pasta.path().join("banco.db");
    let chave = [11u8; 32];
    let dia = |t: &str| fin_core::tipos::Data::de_iso(t).expect("data");
    let linha = |data: &str, centavos: i64, texto: &str| fin_importa::Linha {
        data: dia(data),
        valor: fin_core::tipos::Dinheiro::de_centavos(centavos),
        descricao: texto.to_string(),
        fitid: None,
        numero: None,
    };
    let (casa, corrente) = {
        let mut banco = Banco::abrir(&caminho, &Chave::de_bytes(chave)).expect("criar");
        let casa = banco.criar_espaco(espaco_de_teste()).expect("espaco");
        let corrente: fin_core::tipos::Conta = banco
            .criar(
                casa.id,
                fin_core::tipos::CamposConta {
                    nome: Some("Corrente".to_string()),
                    tipo: Some(fin_core::tipos::TipoConta::Corrente),
                    ..Default::default()
                },
            )
            .expect("conta");
        banco
            .importar(
                casa.id,
                corrente.id,
                fin_core::Formato::Planilha,
                b"x",
                &[
                    linha("2026-12-10", -2000, "CONFIRMADA"),
                    linha("2026-12-11", -3000, "PENDENTE"),
                ],
                &[],
            )
            .expect("importar");
        let confirmada = banco
            .caixa(casa.id)
            .expect("caixa")
            .into_iter()
            .find(|i| i.descricao == "CONFIRMADA")
            .expect("item");
        banco
            .confirmar_item(confirmada.id, fin_core::tipos::CamposLancamento::default())
            .expect("confirmar");
        (casa, corrente)
    };
    {
        let con = abrir_cru(&caminho, chave);
        con.execute_batch(DESFAZ_A_VERSAO_11)
            .expect("desfazer a versao 11");
        con.execute_batch(DESFAZ_A_VERSAO_10)
            .expect("desfazer a versao 10");
        con.execute_batch(DESFAZ_A_VERSAO_9)
            .expect("desfazer a versao 9");
        con.execute_batch(DESFAZ_A_VERSAO_8)
            .expect("voltar para a versao 7");
    }
    let mut banco = Banco::abrir(&caminho, &Chave::de_bytes(chave)).expect("atualizar");
    assert_eq!(banco.esquema(), Ok(ESQUEMA));
    // o pendente continua na caixa, vindo da importacao; o resumo antigo tem zero substituidos
    let caixa = banco.caixa(casa.id).expect("caixa");
    assert_eq!(caixa.len(), 1);
    assert_eq!(caixa[0].descricao, "PENDENTE");
    assert!(caixa[0].importacao.is_some() && caixa[0].captura.is_none());
    assert_eq!(
        banco
            .importacoes_do_arquivo(casa.id, b"x")
            .expect("importacoes")[0]
            .substituidas,
        0
    );
    // e o aviso ja' entra
    banco
        .guardar_fonte("com.exemplo.banco", corrente.id, "Banco", true)
        .expect("ligar");
    let recebido = banco
        .receber_avisos(&[fin_core::Aviso {
            pacote: "com.exemplo.banco".to_string(),
            chave: "k".to_string(),
            quando: fin_core::tipos::Instante::de_ms(0),
            data: dia("2026-12-12"),
            titulo: "Compra".to_string(),
            texto: "Compra de R$ 5,00 em LOJA".to_string(),
        }])
        .expect("receber");
    assert_eq!(recebido.novos, 1);
}

/// Leva um banco da versao 7 de volta a' 6: a transferencia sem identidade do extrato, a caixa so' com lancamento.
const DESFAZ_A_VERSAO_7: &str = "DROP INDEX transferencia_chave_origem;
     DROP INDEX transferencia_chave_destino;
     ALTER TABLE transferencia DROP COLUMN fitid_origem;
     ALTER TABLE transferencia DROP COLUMN chave_origem;
     ALTER TABLE transferencia DROP COLUMN fitid_destino;
     ALTER TABLE transferencia DROP COLUMN chave_destino;
     CREATE TABLE caixa_6 (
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
     INSERT INTO caixa_6 SELECT id, espaco_id, conta_id, importacao_id, valor, data, descricao, fitid, chave,
         candidatos, situacao, lancamento_id, criado_em, resolvido_em FROM caixa;
     DROP TABLE caixa;
     ALTER TABLE caixa_6 RENAME TO caixa;
     CREATE UNIQUE INDEX caixa_chave ON caixa (conta_id, chave);
     CREATE UNIQUE INDEX caixa_fitid ON caixa (conta_id, fitid) WHERE fitid IS NOT NULL;
     CREATE INDEX caixa_situacao ON caixa (espaco_id, situacao, data);
     PRAGMA user_version = 6;";

/// Leva um banco da versao 6 de volta a' 5: sem a importacao de extrato.
const DESFAZ_A_VERSAO_6: &str = "DROP TABLE caixa;
     DROP TABLE importacao;
     DROP TABLE molde_planilha;
     DROP TABLE regra_categoria;
     DROP INDEX lancamento_fitid;
     DROP INDEX lancamento_chave;
     ALTER TABLE lancamento DROP COLUMN fitid;
     ALTER TABLE lancamento DROP COLUMN chave;
     ALTER TABLE conta DROP COLUMN ref_banco;
     PRAGMA user_version = 5;";

const DESFAZ_A_VERSAO_4: &str = "DROP TABLE objetivo;
     DROP TABLE teto;
     DROP INDEX lancamento_competencia;
     DROP INDEX lancamento_fatura;
     DROP INDEX lancamento_grupo;
     DROP TABLE pulo;
     ALTER TABLE lancamento DROP COLUMN fatura;
     ALTER TABLE lancamento DROP COLUMN grupo_id;
     ALTER TABLE lancamento DROP COLUMN parcela;
     ALTER TABLE lancamento DROP COLUMN parcelas;
     ALTER TABLE lancamento DROP COLUMN recorrencia_id;
     ALTER TABLE lancamento DROP COLUMN competencia;
     DROP TABLE recorrencia;
     ALTER TABLE conta DROP COLUMN dia_fechamento;
     ALTER TABLE conta DROP COLUMN dia_vencimento;
     ALTER TABLE conta DROP COLUMN limite;
     ALTER TABLE conta DROP COLUMN conta_pagamento_id;
     PRAGMA user_version = 3;";

#[test]
fn banco_da_versao_6_ganha_a_transferencia_do_extrato_sem_perder_a_caixa() {
    let pasta = pasta();
    let caminho = pasta.path().join("banco.db");
    let chave = [10u8; 32];
    let dia = |t: &str| fin_core::tipos::Data::de_iso(t).expect("data");
    let linha = |data: &str, centavos: i64, texto: &str| fin_importa::Linha {
        data: dia(data),
        valor: fin_core::tipos::Dinheiro::de_centavos(centavos),
        descricao: texto.to_string(),
        fitid: None,
        numero: None,
    };
    let extrato = vec![
        linha("2026-12-10", -2000, "CONFIRMADA"),
        linha("2026-12-11", -3000, "PENDENTE"),
    ];
    let (casa, corrente, reserva, guardar) = {
        let mut banco = Banco::abrir(&caminho, &Chave::de_bytes(chave)).expect("criar");
        let casa = banco.criar_espaco(espaco_de_teste()).expect("espaco");
        let nova = |banco: &mut Banco, nome: &str| -> fin_core::tipos::Conta {
            banco
                .criar(
                    casa.id,
                    fin_core::tipos::CamposConta {
                        nome: Some(nome.to_string()),
                        tipo: Some(fin_core::tipos::TipoConta::Corrente),
                        ..Default::default()
                    },
                )
                .expect("conta")
        };
        let corrente = nova(&mut banco, "Corrente");
        let reserva = nova(&mut banco, "Reserva");
        let guardar: fin_core::tipos::Transferencia = banco
            .criar(
                casa.id,
                fin_core::tipos::CamposTransferencia {
                    origem: Some(corrente.id),
                    destino: Some(reserva.id),
                    valor: Some(fin_core::tipos::Dinheiro::de_centavos(3000)),
                    data: Some(dia("2026-12-11")),
                    ..Default::default()
                },
            )
            .expect("transferencia");
        banco
            .importar(
                casa.id,
                corrente.id,
                fin_core::Formato::Planilha,
                b"x",
                &extrato,
                &[],
            )
            .expect("importar");
        let confirmada = banco
            .caixa(casa.id)
            .expect("caixa")
            .into_iter()
            .find(|i| i.descricao == "CONFIRMADA")
            .expect("item");
        banco
            .confirmar_item(confirmada.id, fin_core::tipos::CamposLancamento::default())
            .expect("confirmar");
        (casa, corrente, reserva, guardar)
    };
    {
        let con = abrir_cru(&caminho, chave);
        con.execute_batch(DESFAZ_A_VERSAO_11)
            .expect("desfazer a versao 11");
        con.execute_batch(DESFAZ_A_VERSAO_10)
            .expect("desfazer a versao 10");
        con.execute_batch(DESFAZ_A_VERSAO_9)
            .expect("desfazer a versao 9");
        con.execute_batch(DESFAZ_A_VERSAO_8)
            .expect("desfazer a versao 8");
        con.execute_batch(DESFAZ_A_VERSAO_7)
            .expect("voltar para a versao 6");
    }
    let mut banco = Banco::abrir(&caminho, &Chave::de_bytes(chave)).expect("atualizar");
    assert_eq!(banco.esquema(), Ok(ESQUEMA));
    assert_eq!(
        banco.obter::<fin_core::tipos::Transferencia>(guardar.id),
        Ok(guardar.clone())
    );
    // o pendente continua na caixa, agora com a transferencia oferecida; o confirmado continua resolvido
    let caixa = banco.caixa(casa.id).expect("caixa");
    assert_eq!(caixa.len(), 1);
    assert_eq!(caixa[0].descricao, "PENDENTE");
    assert_eq!(caixa[0].transferencias, vec![guardar.id]);
    let de_novo = banco
        .importar(
            casa.id,
            corrente.id,
            fin_core::Formato::Planilha,
            b"x",
            &extrato,
            &[],
        )
        .expect("importar de novo");
    assert_eq!((de_novo.novas, de_novo.repetidas), (0, 2));
    let casada = banco
        .casar_transferencia(caixa[0].id, guardar.id)
        .expect("casar na tabela nova");
    assert_eq!(
        casada.chave_origem.as_deref(),
        Some("2026-12-11|-3000|pendente")
    );
    assert_eq!(casada.destino, reserva.id);
}

#[test]
fn banco_da_versao_5_ganha_a_importacao_sem_perder_o_que_tinha() {
    let pasta = pasta();
    let caminho = pasta.path().join("banco.db");
    let chave = [8u8; 32];
    let (casa, conta, compra) = {
        let mut banco = Banco::abrir(&caminho, &Chave::de_bytes(chave)).expect("criar");
        let casa = banco.criar_espaco(espaco_de_teste()).expect("espaco");
        let conta: fin_core::tipos::Conta = banco
            .criar(
                casa.id,
                fin_core::tipos::CamposConta {
                    nome: Some("Banco".to_string()),
                    tipo: Some(fin_core::tipos::TipoConta::Corrente),
                    ..Default::default()
                },
            )
            .expect("conta");
        let compra: fin_core::tipos::Lancamento = banco
            .criar(
                casa.id,
                fin_core::tipos::CamposLancamento {
                    conta: Some(conta.id),
                    valor: Some(fin_core::tipos::Dinheiro::de_centavos(-5000)),
                    data: Some(fin_core::tipos::Data::de_iso("2026-12-10").expect("data")),
                    ..Default::default()
                },
            )
            .expect("compra");
        (casa, conta, compra)
    };
    {
        let con = abrir_cru(&caminho, chave);
        con.execute_batch(DESFAZ_A_VERSAO_11)
            .expect("desfazer a versao 11");
        con.execute_batch(DESFAZ_A_VERSAO_10)
            .expect("desfazer a versao 10");
        con.execute_batch(DESFAZ_A_VERSAO_9)
            .expect("desfazer a versao 9");
        con.execute_batch(DESFAZ_A_VERSAO_8)
            .expect("desfazer a versao 8");
        con.execute_batch(DESFAZ_A_VERSAO_7)
            .expect("desfazer a versao 7");
        con.execute_batch(DESFAZ_A_VERSAO_6)
            .expect("voltar para a versao 5");
    }
    let mut banco = Banco::abrir(&caminho, &Chave::de_bytes(chave)).expect("atualizar");
    assert_eq!(banco.esquema(), Ok(ESQUEMA));
    assert_eq!(banco.contas(casa.id), Ok(vec![conta.clone()]));
    assert_eq!(
        banco.obter::<fin_core::tipos::Lancamento>(compra.id),
        Ok(compra.clone())
    );
    assert_eq!(
        (conta.ref_banco, compra.fitid, compra.chave),
        (None, None, None)
    );
    assert_eq!(banco.itens_na_caixa(casa.id), Ok(0));
    assert_eq!(banco.regras(casa.id), Ok(vec![]));
    let lembrada = banco.lembrar_conta(conta.id, "1234-5").expect("lembrar");
    assert_eq!(lembrada.ref_banco.as_deref(), Some("1234-5"));
}

#[test]
fn banco_da_versao_4_ganha_teto_e_meta_sem_perder_o_que_tinha() {
    let pasta = pasta();
    let caminho = pasta.path().join("banco.db");
    let chave = [6u8; 32];
    let casa = {
        let mut banco = Banco::abrir(&caminho, &Chave::de_bytes(chave)).expect("criar");
        banco.criar_espaco(espaco_de_teste()).expect("espaco")
    };
    {
        let con = abrir_cru(&caminho, chave);
        con.execute_batch(DESFAZ_A_VERSAO_11)
            .expect("desfazer a versao 11");
        con.execute_batch(DESFAZ_A_VERSAO_10)
            .expect("desfazer a versao 10");
        con.execute_batch(DESFAZ_A_VERSAO_9)
            .expect("desfazer a versao 9");
        con.execute_batch(DESFAZ_A_VERSAO_8)
            .expect("desfazer a versao 8");
        con.execute_batch(DESFAZ_A_VERSAO_7)
            .expect("desfazer a versao 7");
        con.execute_batch(DESFAZ_A_VERSAO_6)
            .expect("voltar para a versao 5");
        con.execute_batch("DROP TABLE objetivo; DROP TABLE teto; PRAGMA user_version = 4;")
            .expect("voltar para a versao 4");
    }
    let mut banco = Banco::abrir(&caminho, &Chave::de_bytes(chave)).expect("atualizar");
    assert_eq!(banco.esquema(), Ok(ESQUEMA));
    assert_eq!(banco.espacos(), Ok(vec![casa.clone()]));
    let teto: fin_core::tipos::Teto = banco
        .criar(
            casa.id,
            fin_core::tipos::CamposTeto {
                valor: Some(Some(fin_core::tipos::Dinheiro::de_centavos(100))),
                desde: Some(fin_core::tipos::Mes::de_iso("2026-12").expect("mes")),
                ..Default::default()
            },
        )
        .expect("teto na tabela nova");
    assert_eq!(banco.tetos(casa.id), Ok(vec![teto]));
    assert_eq!(banco.metas(casa.id), Ok(vec![]));
}

#[test]
fn banco_da_versao_3_ganha_cartao_e_fixas_sem_perder_o_que_tinha() {
    let pasta = pasta();
    let caminho = pasta.path().join("banco.db");
    let chave = [5u8; 32];
    let (casa, cartao, compra) = {
        let mut banco = Banco::abrir(&caminho, &Chave::de_bytes(chave)).expect("criar");
        let casa = banco.criar_espaco(espaco_de_teste()).expect("espaco");
        let cartao: fin_core::tipos::Conta = banco
            .criar(
                casa.id,
                fin_core::tipos::CamposConta {
                    nome: Some("Cartao".to_string()),
                    tipo: Some(fin_core::tipos::TipoConta::Cartao),
                    ..Default::default()
                },
            )
            .expect("cartao");
        let compra: fin_core::tipos::Lancamento = banco
            .criar(
                casa.id,
                fin_core::tipos::CamposLancamento {
                    conta: Some(cartao.id),
                    valor: Some(fin_core::tipos::Dinheiro::de_centavos(-5000)),
                    data: Some(fin_core::tipos::Data::de_iso("2026-12-10").expect("data")),
                    ..Default::default()
                },
            )
            .expect("compra");
        (casa, cartao, compra)
    };
    {
        let con = abrir_cru(&caminho, chave);
        con.execute_batch(DESFAZ_A_VERSAO_11)
            .expect("desfazer a versao 11");
        con.execute_batch(DESFAZ_A_VERSAO_10)
            .expect("desfazer a versao 10");
        con.execute_batch(DESFAZ_A_VERSAO_9)
            .expect("desfazer a versao 9");
        con.execute_batch(DESFAZ_A_VERSAO_8)
            .expect("desfazer a versao 8");
        con.execute_batch(DESFAZ_A_VERSAO_7)
            .expect("desfazer a versao 7");
        con.execute_batch(DESFAZ_A_VERSAO_6)
            .expect("desfazer a versao 6");
        con.execute_batch(DESFAZ_A_VERSAO_4)
            .expect("voltar para a versao 3");
        let colunas: i64 = con
            .query_row(
                "SELECT count(*) FROM pragma_table_info('lancamento')",
                [],
                |l| l.get(0),
            )
            .expect("colunas");
        assert_eq!(colunas, 10);
    }

    let mut banco = Banco::abrir(&caminho, &Chave::de_bytes(chave)).expect("atualizar");
    assert_eq!(banco.esquema(), Ok(ESQUEMA));
    assert_eq!(banco.contas(casa.id), Ok(vec![cartao.clone()]));
    assert_eq!(
        banco.obter::<fin_core::tipos::Lancamento>(compra.id),
        Ok(compra.clone())
    );
    assert_eq!((cartao.dia_fechamento, compra.fatura), (None, None));
    // o cartao ganha os dias e a compra antiga, sem fatura gravada, entra na fatura da data dela
    banco
        .alterar::<fin_core::tipos::CamposConta>(
            cartao.id,
            fin_core::tipos::CamposConta {
                dia_fechamento: Some(Some(5)),
                dia_vencimento: Some(Some(12)),
                ..Default::default()
            },
        )
        .expect("dias");
    let hoje = fin_core::tipos::Data::de_iso("2026-12-14").expect("hoje");
    let faturas = banco.cartao(cartao.id, hoje).expect("cartao").faturas;
    assert_eq!(faturas.len(), 1);
    assert_eq!(faturas[0].mes.to_string(), "2027-01");
    assert_eq!(faturas[0].valor.centavos(), 5000);
    assert!(banco.recorrencias(casa.id).expect("fixas").is_empty());
}

#[test]
fn banco_da_versao_2_ganha_cor_e_icone_sem_perder_o_que_tinha() {
    let pasta = pasta();
    let caminho = pasta.path().join("banco.db");
    let chave = [4u8; 32];
    // um banco como o da versao 2 deixava: as tabelas sem as colunas novas, com uma conta e uma categoria
    let (casa, conta, categoria) = {
        let mut banco = Banco::abrir(&caminho, &Chave::de_bytes(chave)).expect("criar");
        let casa = banco.criar_espaco(espaco_de_teste()).expect("espaco");
        let conta: fin_core::tipos::Conta = banco
            .criar(
                casa.id,
                fin_core::tipos::CamposConta {
                    nome: Some("Carteira".to_string()),
                    tipo: Some(fin_core::tipos::TipoConta::Dinheiro),
                    saldo_inicial: Some(fin_core::tipos::Dinheiro::de_centavos(1234)),
                    ..Default::default()
                },
            )
            .expect("conta");
        let categoria: fin_core::tipos::Categoria = banco
            .criar(
                casa.id,
                fin_core::tipos::CamposCategoria {
                    nome: Some("Mercado".to_string()),
                    natureza: Some(fin_core::tipos::Natureza::Despesa),
                    ..Default::default()
                },
            )
            .expect("categoria");
        (casa, conta, categoria)
    };
    {
        let con = abrir_cru(&caminho, chave);
        con.execute_batch(DESFAZ_A_VERSAO_11)
            .expect("desfazer a versao 11");
        con.execute_batch(DESFAZ_A_VERSAO_10)
            .expect("desfazer a versao 10");
        con.execute_batch(DESFAZ_A_VERSAO_9)
            .expect("desfazer a versao 9");
        con.execute_batch(DESFAZ_A_VERSAO_8)
            .expect("desfazer a versao 8");
        con.execute_batch(DESFAZ_A_VERSAO_7)
            .expect("desfazer a versao 7");
        con.execute_batch(DESFAZ_A_VERSAO_6)
            .expect("desfazer a versao 6");
        con.execute_batch(DESFAZ_A_VERSAO_4)
            .expect("desfazer a versao 4");
        con.execute_batch(
            "ALTER TABLE conta DROP COLUMN cor;
             ALTER TABLE conta DROP COLUMN icone;
             ALTER TABLE categoria DROP COLUMN cor;
             ALTER TABLE categoria DROP COLUMN icone;
             PRAGMA user_version = 2;",
        )
        .expect("voltar para a versao 2");
        let colunas: i64 = con
            .query_row("SELECT count(*) FROM pragma_table_info('conta')", [], |l| {
                l.get(0)
            })
            .expect("colunas");
        assert_eq!(colunas, 9);
    }

    let mut banco = Banco::abrir(&caminho, &Chave::de_bytes(chave)).expect("atualizar");
    assert_eq!(banco.esquema(), Ok(ESQUEMA));
    assert_eq!(banco.espacos(), Ok(vec![casa.clone()]));
    // os registros de antes voltam iguais, sem cor e sem icone
    assert_eq!((conta.cor.as_deref(), conta.icone.as_deref()), (None, None));
    assert_eq!(banco.contas(casa.id), Ok(vec![conta.clone()]));
    assert_eq!(banco.categorias(casa.id), Ok(vec![categoria.clone()]));
    assert_eq!(
        banco.saldo(conta.id, None),
        Ok(fin_core::tipos::Dinheiro::de_centavos(1234))
    );
    // e as colunas novas gravam e leem
    let pintada: fin_core::tipos::Conta = banco
        .alterar(
            conta.id,
            fin_core::tipos::CamposConta {
                cor: Some(Some("verde".to_string())),
                icone: Some(Some("carteira".to_string())),
                ..Default::default()
            },
        )
        .expect("pintar");
    assert_eq!(
        (pintada.cor.as_deref(), pintada.icone.as_deref()),
        (Some("verde"), Some("carteira"))
    );
    let pintada: fin_core::tipos::Categoria = banco
        .alterar(
            categoria.id,
            fin_core::tipos::CamposCategoria {
                cor: Some(Some("laranja".to_string())),
                icone: Some(Some("cesta".to_string())),
                ..Default::default()
            },
        )
        .expect("pintar");
    drop(banco);
    let banco = Banco::abrir(&caminho, &Chave::de_bytes(chave)).expect("reabrir");
    assert_eq!(
        banco.obter::<fin_core::tipos::Categoria>(categoria.id),
        Ok(pintada.clone())
    );
    assert_eq!(
        (pintada.cor.as_deref(), pintada.icone.as_deref()),
        (Some("laranja"), Some("cesta"))
    );
    let tirada: fin_core::tipos::Conta = banco.obter(conta.id).expect("obter");
    assert_eq!(tirada.cor.as_deref(), Some("verde"));
}

// ---------------------------------------------------------------- o inicio do arquivo

#[test]
fn so_e_banco_em_claro_o_arquivo_que_comeca_como_um() {
    let pasta = pasta();
    let caminho = pasta.path().join("arquivo");
    assert_eq!(em_claro(&caminho), Ok(false), "arquivo que nao existe");
    let inicio = b"SQLite format 3\0";
    for (conteudo, esperado) in [
        (&b""[..], false),
        (&b"SQLit"[..], false),
        (&inicio[..15], false),
        (&inicio[..], true),
        (&b"SQLite format 3\0e o resto do arquivo"[..], true),
        (&b"SQLite format 4\0e o resto do arquivo"[..], false),
    ] {
        std::fs::write(&caminho, conteudo).expect("gravar");
        assert_eq!(em_claro(&caminho), Ok(esperado), "{conteudo:?}");
    }
}

#[test]
fn arquivo_que_nao_pode_ser_lido_e_erro_e_nao_resposta() {
    let pasta = pasta();
    // uma pasta no lugar do arquivo: ha' sistema que nao a abre e ha' sistema que abre e nao le
    assert!(matches!(em_claro(pasta.path()), Err(Erro::Arquivo(_))));
}

/// No Windows a trava de outro programa faz a leitura falhar com o arquivo ja' aberto.
#[cfg(windows)]
#[test]
fn arquivo_travado_por_outro_programa_e_erro_e_nao_resposta() {
    let pasta = pasta();
    let caminho = pasta.path().join("arquivo");
    std::fs::write(&caminho, b"SQLite format 3\0e o resto do arquivo").expect("gravar");
    let trava = std::fs::File::open(&caminho).expect("abrir");
    trava.lock().expect("travar");
    assert!(matches!(em_claro(&caminho), Err(Erro::Arquivo(_))));
    trava.unlock().expect("soltar");
    assert_eq!(em_claro(&caminho), Ok(true));
}

/// Duas aberturas ao mesmo tempo (a biometria junto com o PIN, dois programas) do banco que ainda nao tem as
/// tabelas: cada passo da migracao roda uma vez so', e as duas abrem.
#[test]
fn aberturas_ao_mesmo_tempo_do_banco_novo_migram_uma_vez_so() {
    for _ in 0..5 {
        let pasta = pasta();
        let caminho = std::sync::Arc::new(pasta.path().join("banco.db"));
        let barreira = std::sync::Arc::new(std::sync::Barrier::new(4));
        let filhas: Vec<_> = (0..4)
            .map(|_| {
                let caminho = std::sync::Arc::clone(&caminho);
                let barreira = std::sync::Arc::clone(&barreira);
                std::thread::spawn(move || {
                    barreira.wait();
                    Banco::abrir(&caminho, &Chave::de_bytes([7u8; 32])).map(|b| b.esquema())
                })
            })
            .collect();
        for filha in filhas {
            assert_eq!(filha.join().expect("linha de execucao"), Ok(Ok(ESQUEMA)));
        }
    }
}

// ---------------------------------------------------------------- modo WAL

/// O modo do diario gravado no arquivo, lido por uma conexao crua.
fn modo_do_diario(caminho: &std::path::Path, chave: [u8; 32]) -> String {
    abrir_cru(caminho, chave)
        .query_row("PRAGMA journal_mode", [], |l| l.get(0))
        .expect("modo do diario")
}

/// Um banco atual que voltou ao diario antigo (o WAL fica no arquivo: so' assim a troca acontece de novo).
fn banco_sem_wal(caminho: &std::path::Path, chave: [u8; 32]) {
    drop(Banco::abrir(caminho, &Chave::de_bytes(chave)).expect("criar"));
    let modo: String = abrir_cru(caminho, chave)
        .query_row("PRAGMA journal_mode = DELETE", [], |l| l.get(0))
        .expect("voltar ao diario antigo");
    assert_eq!(modo, "delete");
}

/// Uma leitura aberta em outra conexao: segura a trava que a troca para o WAL precisa.
fn leitor_com_a_trava(caminho: &std::path::Path, chave: [u8; 32]) -> rusqlite::Connection {
    let con = abrir_cru(caminho, chave);
    con.execute_batch("BEGIN").expect("abrir a transacao");
    let _: i64 = con
        .query_row("SELECT count(*) FROM sqlite_master", [], |l| l.get(0))
        .expect("ler");
    con
}

#[test]
fn banco_novo_fica_no_modo_wal() {
    let pasta = pasta();
    let caminho = pasta.path().join("banco.db");
    drop(Banco::abrir(&caminho, &Chave::de_bytes([4u8; 32])).expect("criar"));
    assert_eq!(modo_do_diario(&caminho, [4u8; 32]), "wal");
}

#[test]
fn a_troca_para_o_wal_espera_a_leitura_de_outra_conexao_acabar() {
    let pasta = pasta();
    let caminho = pasta.path().join("banco.db");
    banco_sem_wal(&caminho, [5u8; 32]);
    // quanto esta maquina leva, agora, para abrir sem ninguem na frente: a espera abaixo e' bem maior que isso, senao a
    // maquina ocupada soltaria a trava antes de a abertura chegar a ela
    let inicio = std::time::Instant::now();
    drop(Banco::abrir(&caminho, &Chave::de_bytes([5u8; 32])).expect("medir"));
    let sozinha = inicio.elapsed();
    banco_sem_wal(&caminho, [5u8; 32]);
    let leitor = leitor_com_a_trava(&caminho, [5u8; 32]);
    let (comecou, espera) = std::sync::mpsc::channel();
    let abrindo = {
        let caminho = caminho.clone();
        std::thread::spawn(move || {
            comecou.send(()).expect("avisar");
            Banco::abrir(&caminho, &Chave::de_bytes([5u8; 32])).map(drop)
        })
    };
    espera.recv().expect("a abertura comecou");
    // o teto fica longe dos ~5 s em que a abertura desiste
    std::thread::sleep((sozinha * 5).clamp(
        std::time::Duration::from_millis(300),
        std::time::Duration::from_secs(3),
    ));
    assert!(!abrindo.is_finished(), "abriu com a trava presa");
    leitor.execute_batch("COMMIT").expect("soltar a trava");
    assert_eq!(abrindo.join().expect("thread"), Ok(()));
    drop(leitor);
    assert_eq!(modo_do_diario(&caminho, [5u8; 32]), "wal");
}

#[test]
fn a_troca_para_o_wal_desiste_se_a_trava_nao_sai() {
    let pasta = pasta();
    let caminho = pasta.path().join("banco.db");
    banco_sem_wal(&caminho, [6u8; 32]);
    let leitor = leitor_com_a_trava(&caminho, [6u8; 32]);
    let inicio = std::time::Instant::now();
    let erro = Banco::abrir(&caminho, &Chave::de_bytes([6u8; 32])).expect_err("tem de desistir");
    let levou = inicio.elapsed();
    drop(leitor);
    match erro {
        Erro::Banco(texto) => assert!(texto.starts_with("abrir/wal: "), "{texto}"),
        outro => panic!("erro inesperado: {outro:?}"),
    }
    // a espera e' a dos outros comandos (~5 s), nao para sempre
    assert!(levou < std::time::Duration::from_secs(30), "{levou:?}");
}

/// O banco que ja' viu a data adiantada: a conta fixa de `criado_em` no futuro ganha o cadastro na atualizacao (senao
/// continuaria fora da agenda), e a de data boa fica como estava.
#[test]
fn da_versao_9_a_conta_fixa_criada_no_futuro_ganha_o_cadastro() {
    fn no_futuro() -> i64 {
        fin_core::banco::agora_ms() + 4 * 365 * 86_400_000
    }
    let pasta = pasta();
    let caminho = pasta.path().join("banco.db");
    let chave = [5u8; 32];
    let campos = |conta| fin_core::tipos::CamposRecorrencia {
        conta: Some(conta),
        valor: Some(fin_core::tipos::Dinheiro::de_centavos(-5000)),
        frequencia: Some(fin_core::tipos::Frequencia::Mensal),
        inicio: Some(fin_core::tipos::Data::de_iso("2026-12-05").expect("data")),
        ..Default::default()
    };
    let (boa, adiantada) = {
        let mut banco = Banco::abrir(&caminho, &Chave::de_bytes(chave)).expect("criar");
        let casa = banco.criar_espaco(espaco_de_teste()).expect("espaco").id;
        let conta: fin_core::tipos::Conta = banco
            .criar(
                casa,
                fin_core::tipos::CamposConta {
                    nome: Some("Carteira".to_string()),
                    tipo: Some(fin_core::tipos::TipoConta::Dinheiro),
                    ..Default::default()
                },
            )
            .expect("conta");
        let boa: fin_core::tipos::Recorrencia = banco.criar(casa, campos(conta.id)).expect("fixa");
        let mut banco = banco.com_relogio(no_futuro);
        let adiantada: fin_core::tipos::Recorrencia =
            banco.criar(casa, campos(conta.id)).expect("fixa");
        (boa, adiantada)
    };
    {
        let con = abrir_cru(&caminho, chave);
        con.execute_batch(DESFAZ_A_VERSAO_11)
            .expect("desfazer a versao 11");
        con.execute_batch(DESFAZ_A_VERSAO_10)
            .expect("desfazer a versao 10");
    }

    let antes = fin_core::banco::agora_ms();
    let banco = Banco::abrir(&caminho, &Chave::de_bytes(chave)).expect("atualizar");
    let ler = |id| -> fin_core::tipos::Recorrencia { banco.obter(id).expect("ler") };
    assert_eq!(ler(boa.id).cadastro, None);
    let cadastro = ler(adiantada.id).cadastro.expect("o cadastro").ms();
    assert!((antes..=fin_core::banco::agora_ms()).contains(&cadastro));
}

/// O banco de quem ja' usava: o que foi lancado antes e' achado pela busca e pela linha digitada, e as somas nao mudam.
#[test]
fn da_versao_10_a_busca_e_a_linha_digitada_acham_o_que_ja_estava_lancado() {
    use fin_core::tipos::{
        CamposCategoria, CamposConta, CamposLancamento, Categoria, Conta, Data, Dinheiro,
        Lancamento, Natureza, TipoConta,
    };
    let pasta = pasta();
    let caminho = pasta.path().join("banco.db");
    let chave = [12u8; 32];
    let dia = Data::de_iso("2026-12-05").expect("data");
    let (casa, conta, feira, antigo) = {
        let mut banco = Banco::abrir(&caminho, &Chave::de_bytes(chave)).expect("criar");
        let casa = banco.criar_espaco(espaco_de_teste()).expect("espaco").id;
        let conta: Conta = banco
            .criar(
                casa,
                CamposConta {
                    nome: Some("Carteira".to_string()),
                    tipo: Some(TipoConta::Dinheiro),
                    ..Default::default()
                },
            )
            .expect("conta");
        let feira: Categoria = banco
            .criar(
                casa,
                CamposCategoria {
                    nome: Some("Compras".to_string()),
                    natureza: Some(Natureza::Despesa),
                    ..Default::default()
                },
            )
            .expect("categoria");
        let antigo: Lancamento = banco
            .criar(
                casa,
                CamposLancamento {
                    conta: Some(conta.id),
                    categoria: Some(Some(feira.id)),
                    valor: Some(Dinheiro::de_centavos(-1290)),
                    data: Some(dia),
                    descricao: Some("P\u{00e3}o de A\u{00e7}\u{00fa}car".to_string()),
                    ..Default::default()
                },
            )
            .expect("lancamento");
        (casa, conta.id, feira.id, antigo)
    };
    abrir_cru(&caminho, chave)
        .execute_batch(DESFAZ_A_VERSAO_11)
        .expect("voltar para a versao 10");

    let mut banco = Banco::abrir(&caminho, &Chave::de_bytes(chave)).expect("atualizar");
    assert_eq!(banco.esquema(), Ok(ESQUEMA));
    assert_eq!(banco.obter::<Lancamento>(antigo.id), Ok(antigo.clone()));
    assert_eq!(banco.saldo(conta, None), Ok(Dinheiro::de_centavos(-1290)));
    let achados = |banco: &Banco, texto: &str| {
        banco
            .movimentos(
                casa,
                &fin_core::Filtro {
                    texto: Some(texto.to_string()),
                    ..Default::default()
                },
            )
            .expect("buscar")
            .len()
    };
    assert_eq!(achados(&banco, "acucar"), 1);
    let lida = banco.interpretar(casa, "pao de acucar 9,90").expect("ler");
    assert_eq!((lida.conta, lida.categoria), (Some(conta), Some(feira)));
    // a descricao trocada troca o que a busca acha
    banco
        .alterar::<CamposLancamento>(
            antigo.id,
            CamposLancamento {
                descricao: Some("Padaria".to_string()),
                ..Default::default()
            },
        )
        .expect("alterar");
    assert_eq!(
        (achados(&banco, "acucar"), achados(&banco, "padaria")),
        (0, 1)
    );
}
