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
    assert_eq!(ESQUEMA, 2);
    assert_eq!(banco.esquema(), Ok(2));
    assert_eq!(banco.ler_meta("saudacao"), Ok(Some("bom dia".to_string())));
    let aparelho = banco.aparelho().expect("aparelho");
    let casa = banco.criar_espaco(espaco_de_teste()).expect("criar");
    drop(banco);

    // abrir de novo nao refaz nada: o aparelho e os dados sao os mesmos
    let banco = Banco::abrir(&caminho, &chave).expect("reabrir");
    assert_eq!(banco.esquema(), Ok(2));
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
    recusa("INSERT INTO conta VALUES ('x', ?1, 'Cofre', 'cofre', 0, 0, 0, 0, 0)");
    recusa("INSERT INTO conta VALUES ('x', ?1, 'Cofre', 'corrente', 'muito', 0, 0, 0, 0)");
    recusa("INSERT INTO conta VALUES ('x', ?1, 'Cofre', 'corrente', 0, 2, 0, 0, 0)");
    recusa("INSERT INTO conta VALUES ('x', 'y' || ?1, 'Cofre', 'corrente', 0, 0, 0, 0, 0)");
    recusa("INSERT INTO categoria VALUES ('x', ?1, 'Outra', 'outra', NULL, 0, 0, 0, 0)");
    recusa("INSERT INTO categoria VALUES ('x', ?1, 'Mae de si', 'despesa', 'x', 0, 0, 0, 0)");
    recusa("INSERT INTO operacao VALUES (?1, 0, 1, ?1, ?1, '{}')");
    // e aceitam o que esta' certo
    assert_eq!(
        con.execute(
            "INSERT INTO conta VALUES ('x', ?1, 'Cofre', 'corrente', 0, 0, 0, 0, 0)",
            [&casa]
        ),
        Ok(1)
    );
    assert_eq!(
        con.execute(
            "INSERT INTO categoria VALUES ('x', ?1, 'Outra', 'despesa', NULL, 0, 0, 0, 0)",
            [&casa]
        ),
        Ok(1)
    );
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
