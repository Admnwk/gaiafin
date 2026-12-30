// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! O backup chamado como o aplicativo chama: fazer, conferir, ler o resumo, restaurar na primeira vez e por cima,
//! e a senha do backup.

use fin_ffi::api::copia::{
    conferir_backup, definir_senha_do_backup, fazer_backup, marca_do_banco,
    restaurar_backup_na_primeira_vez, restaurar_backup_por_cima, resumo_do_backup,
    senha_do_backup_aceita, tem_senha_do_backup, AberturaDoBackup,
};
use fin_ffi::api::{
    abrir_com_segredo, abrir_demonstracao, comecar_vazio, criar_espaco, criar_guarda, espacos,
    estado_da_sessao, fechar, posicao, salvar_conta, situacao_da_guarda, DadosDaConta,
    EstadoDaSessao, Falha, TipoDeConta, TipoDeEspaco, TipoDeSegredo,
};
use std::sync::{Mutex, MutexGuard, PoisonError};

const PIN: &str = "28041793";
const OUTRO_PIN: &str = "90516284";
const SENHA_DO_BACKUP: &str = "uma senha longa do backup";

/// A sessao da ponte e' uma so' no programa: os testes que a usam rodam um de cada vez.
static UM_DE_CADA_VEZ: Mutex<()> = Mutex::new(());

struct Vez {
    _vez: MutexGuard<'static, ()>,
}

impl Drop for Vez {
    fn drop(&mut self) {
        fechar();
    }
}

fn vez() -> Vez {
    let vez = UM_DE_CADA_VEZ
        .lock()
        .unwrap_or_else(PoisonError::into_inner);
    fechar();
    Vez { _vez: vez }
}

fn texto(pasta: &tempfile::TempDir) -> String {
    pasta.path().to_string_lossy().to_string()
}

fn codigo<T: std::fmt::Debug>(r: Result<T, Falha>) -> String {
    r.expect_err("devia falhar").codigo
}

/// Uma pasta com banco: o espaco "Casa" com uma conta de saldo `centavos`. Devolve a pasta, a frase e o espaco.
fn com_banco(centavos: i64, pin: &str, nome: &str) -> (tempfile::TempDir, String, String) {
    let pasta = tempfile::tempdir().expect("pasta");
    let frase = criar_guarda(texto(&pasta), pin.to_string(), TipoDeSegredo::Pin).expect("criar");
    let espaco = criar_espaco(nome.to_string(), TipoDeEspaco::Pessoal)
        .expect("espaco")
        .id;
    salvar_conta(
        espaco.clone(),
        None,
        DadosDaConta {
            nome: "Corrente".to_string(),
            tipo: TipoDeConta::Corrente,
            saldo_inicial: centavos,
            arquivada: false,
            cor: None,
            icone: None,
            dia_fechamento: None,
            dia_vencimento: None,
            limite: None,
            conta_pagamento: None,
        },
    )
    .expect("conta");
    (pasta, frase, espaco)
}

#[test]
fn fazer_conferir_e_restaurar_em_outra_pasta_pela_frase() {
    let _vez = vez();
    let (origem, frase, espaco) = com_banco(12_345, PIN, "Casa");
    let bytes = fazer_backup(texto(&origem)).expect("backup");
    let rascunho = tempfile::tempdir().expect("rascunho");
    let conferido = conferir_backup(texto(&rascunho), bytes.clone()).expect("confere");
    assert_eq!(conferido, resumo_do_backup(bytes.clone()).expect("resumo"));
    assert!(!conferido.tem_senha);
    fechar();

    let destino = tempfile::tempdir().expect("destino");
    assert_eq!(
        codigo(restaurar_backup_na_primeira_vez(
            texto(&destino),
            bytes.clone(),
            AberturaDoBackup::Senha,
            SENHA_DO_BACKUP.to_string(),
            OUTRO_PIN.to_string(),
            TipoDeSegredo::Pin,
        )),
        "backup.sem_senha"
    );
    restaurar_backup_na_primeira_vez(
        texto(&destino),
        bytes,
        AberturaDoBackup::Frase,
        frase,
        OUTRO_PIN.to_string(),
        TipoDeSegredo::Pin,
    )
    .expect("restaurar");
    assert_eq!(estado_da_sessao(), EstadoDaSessao::Aberta);
    assert_eq!(
        posicao(espaco.clone(), None).expect("posicao").total,
        12_345
    );
    fechar();
    abrir_com_segredo(texto(&destino), OUTRO_PIN.to_string()).expect("o PIN novo abre");
    assert_eq!(posicao(espaco, None).expect("posicao").total, 12_345);
}

#[test]
fn restaurar_por_cima_com_pin_errado_deixa_a_sessao_e_o_banco() {
    let _vez = vez();
    let (origem, frase, _) = com_banco(500, PIN, "Origem");
    let bytes = fazer_backup(texto(&origem)).expect("backup");
    fechar();

    let (destino, _, espaco_daqui) = com_banco(777, OUTRO_PIN, "Daqui");
    assert_eq!(
        codigo(restaurar_backup_por_cima(
            texto(&destino),
            bytes.clone(),
            AberturaDoBackup::Frase,
            frase.clone(),
            PIN.to_string(),
        )),
        "guarda.segredo_errado"
    );
    assert_eq!(estado_da_sessao(), EstadoDaSessao::Aberta);
    assert_eq!(
        posicao(espaco_daqui.clone(), None).expect("posicao").total,
        777
    );

    restaurar_backup_por_cima(
        texto(&destino),
        bytes,
        AberturaDoBackup::Frase,
        frase,
        OUTRO_PIN.to_string(),
    )
    .expect("restaurar");
    assert_eq!(estado_da_sessao(), EstadoDaSessao::Aberta);
    let nomes: Vec<String> = espacos()
        .expect("espacos")
        .into_iter()
        .map(|e| e.nome)
        .collect();
    assert_eq!(nomes, ["Origem"]);
    fechar();
    abrir_com_segredo(texto(&destino), OUTRO_PIN.to_string()).expect("o PIN daqui segue");
}

#[test]
fn a_senha_do_backup_pela_ponte() {
    let _vez = vez();
    let (origem, _, espaco) = com_banco(42, PIN, "Casa");
    assert!(!senha_do_backup_aceita("curta".to_string()));
    assert!(senha_do_backup_aceita(SENHA_DO_BACKUP.to_string()));
    assert!(!tem_senha_do_backup(texto(&origem)).expect("ler"));
    assert_eq!(
        codigo(definir_senha_do_backup(
            texto(&origem),
            OUTRO_PIN.to_string(),
            Some(SENHA_DO_BACKUP.to_string())
        )),
        "guarda.segredo_errado"
    );
    definir_senha_do_backup(
        texto(&origem),
        PIN.to_string(),
        Some(SENHA_DO_BACKUP.to_string()),
    )
    .expect("definir");
    assert!(tem_senha_do_backup(texto(&origem)).expect("ler"));
    let bytes = fazer_backup(texto(&origem)).expect("backup");
    assert!(resumo_do_backup(bytes.clone()).expect("resumo").tem_senha);
    fechar();

    let destino = tempfile::tempdir().expect("destino");
    assert_eq!(
        codigo(restaurar_backup_na_primeira_vez(
            texto(&destino),
            bytes.clone(),
            AberturaDoBackup::Senha,
            PIN.to_string(),
            PIN.to_string(),
            TipoDeSegredo::Pin,
        )),
        "backup.senha_errada"
    );
    restaurar_backup_na_primeira_vez(
        texto(&destino),
        bytes,
        AberturaDoBackup::Senha,
        SENHA_DO_BACKUP.to_string(),
        PIN.to_string(),
        TipoDeSegredo::Pin,
    )
    .expect("restaurar pela senha");
    assert_eq!(posicao(espaco, None).expect("posicao").total, 42);
}

#[test]
fn sem_sessao_ou_na_demonstracao_nao_ha_backup() {
    let _vez = vez();
    let pasta = tempfile::tempdir().expect("pasta");
    assert_eq!(codigo(fazer_backup(texto(&pasta))), "sessao.fechada");
    abrir_demonstracao(texto(&pasta)).expect("demonstracao");
    assert_eq!(codigo(fazer_backup(texto(&pasta))), "sessao.demonstracao");
    assert_eq!(
        codigo(conferir_backup(texto(&pasta), b"GAIAFIN-BACKUP\n".to_vec())),
        "sessao.demonstracao"
    );
    assert_eq!(
        codigo(resumo_do_backup(b"nao".to_vec())),
        "backup.nao_e_backup"
    );
}

#[test]
fn a_situacao_da_guarda_termina_a_restauracao_pendente() {
    let _vez = vez();
    let (pasta, _, _) = com_banco(1, PIN, "Casa");
    fechar();
    // a troca nao chegou a comecar: o banco novo ainda esta' ao lado
    let banco_novo = pasta.path().join("gaiafin.db.restaurando");
    let guarda_nova = pasta.path().join("gaiafin.db.guarda.restaurando");
    std::fs::write(&banco_novo, b"meio").expect("gravar");
    std::fs::write(&guarda_nova, b"meio").expect("gravar");
    assert!(situacao_da_guarda(texto(&pasta))
        .expect("situacao")
        .is_some());
    assert!(!banco_novo.exists() && !guarda_nova.exists());
    abrir_com_segredo(texto(&pasta), PIN.to_string()).expect("o banco que havia abre");
}

#[test]
fn dois_toques_em_restaurar_por_cima_terminam_com_a_sessao_no_backup() {
    let _vez = vez();
    let (origem, frase, espaco) = com_banco(900, PIN, "Origem");
    let bytes = fazer_backup(texto(&origem)).expect("backup");
    fechar();
    let (destino, _, _) = com_banco(777, OUTRO_PIN, "Daqui");
    let largada = std::sync::Barrier::new(2);
    let resultados: Vec<Result<(), Falha>> = std::thread::scope(|s| {
        let toques: Vec<_> = (0..2)
            .map(|_| {
                s.spawn(|| {
                    largada.wait();
                    restaurar_backup_por_cima(
                        texto(&destino),
                        bytes.clone(),
                        AberturaDoBackup::Frase,
                        frase.clone(),
                        OUTRO_PIN.to_string(),
                    )
                })
            })
            .collect();
        toques
            .into_iter()
            .map(|t| t.join().expect("toque"))
            .collect()
    });
    assert!(resultados.iter().all(Result::is_ok), "{resultados:?}");
    assert_eq!(estado_da_sessao(), EstadoDaSessao::Aberta);
    assert_eq!(posicao(espaco, None).expect("posicao").total, 900);
}

#[test]
fn a_marca_muda_com_a_escrita_e_volta_igual_ao_reabrir() {
    let _vez = vez();
    assert_eq!(codigo(marca_do_banco()), "sessao.fechada");
    let (pasta, _frase, espaco) = com_banco(10_000, PIN, "Casa");
    let marca = marca_do_banco().expect("marca");
    assert_eq!(marca_do_banco(), Ok(marca), "ler nao muda");
    salvar_conta(
        espaco,
        None,
        DadosDaConta {
            nome: "Outra".to_string(),
            tipo: TipoDeConta::Corrente,
            saldo_inicial: 0,
            arquivada: false,
            cor: None,
            icone: None,
            dia_fechamento: None,
            dia_vencimento: None,
            limite: None,
            conta_pagamento: None,
        },
    )
    .expect("conta");
    let depois = marca_do_banco().expect("marca");
    assert_ne!(depois, marca);
    fechar();
    abrir_com_segredo(texto(&pasta), PIN.to_string()).expect("abrir");
    assert_eq!(marca_do_banco(), Ok(depois));
}

/// A guarda esta' no lugar e o arquivo dos dados nao: abrir nao cria um banco vazio calado. So' quem escolhe comeca
/// de novo, e o banco que existe nunca e' trocado por um vazio.
#[test]
fn banco_que_sumiu_nao_vira_banco_vazio_calado() {
    let _vez = vez();
    let (pasta, frase, _) = com_banco(100, PIN, "Casa");
    let chave = fin_ffi::api::chave_para_o_aparelho().expect("chave");
    fechar();
    let banco = pasta.path().join("gaiafin.db");
    let abrir = || abrir_com_segredo(texto(&pasta), PIN.to_string());

    // com o banco no lugar, comecar vazio abre o que existe
    comecar_vazio(texto(&pasta), PIN.to_string()).expect("abre o que existe");
    assert_eq!(espacos().expect("espacos").len(), 1);
    fechar();

    std::fs::remove_file(&banco).expect("apagar");
    assert_eq!(codigo(abrir()), "banco.sumiu");
    assert_eq!(
        codigo(fin_ffi::api::abrir_com_chave(texto(&pasta), chave)),
        "banco.sumiu"
    );
    assert_eq!(
        codigo(fin_ffi::api::recuperar_com_frase(
            texto(&pasta),
            frase,
            PIN.to_string(),
            TipoDeSegredo::Pin
        )),
        "banco.sumiu"
    );
    assert!(!banco.exists(), "nenhuma recusa cria o arquivo");
    std::fs::write(&banco, b"").expect("vazio");
    assert_eq!(codigo(abrir()), "banco.sumiu", "arquivo sem nada dentro");

    assert_eq!(
        codigo(comecar_vazio(texto(&pasta), OUTRO_PIN.to_string())),
        "guarda.segredo_errado"
    );
    comecar_vazio(texto(&pasta), PIN.to_string()).expect("comecar vazio");
    assert!(espacos().expect("espacos").is_empty());
    fechar();
    abrir().expect("o banco novo abre como os outros");
}

/// A primeira abertura que caiu entre a guarda e o banco segue de onde parou: nunca houve dados para sumir. Depois
/// de o banco existir uma vez, a falta dele volta a ser `banco.sumiu`.
#[test]
fn primeira_abertura_interrompida_segue_sem_dizer_que_os_dados_sumiram() {
    let _vez = vez();
    let (pasta, _, _) = com_banco(100, PIN, "Casa");
    fechar();
    let banco = pasta.path().join("gaiafin.db");
    let marca = pasta.path().join("gaiafin.db.nova");
    let abrir = || abrir_com_segredo(texto(&pasta), PIN.to_string());
    assert!(!marca.exists(), "o banco nasceu: a marca saiu");

    std::fs::remove_file(&banco).expect("apagar");
    std::fs::write(&marca, b"").expect("como a queda deixa");
    abrir().expect("segue de onde parou");
    assert!(espacos().expect("espacos").is_empty());
    assert!(!marca.exists());
    fechar();

    std::fs::remove_file(&banco).expect("apagar");
    assert_eq!(codigo(abrir()), "banco.sumiu");
}

/// A primeira abertura que falha com a guarda ja' gravada deixa dito que o banco nunca existiu: a proxima cria o banco
/// em vez de dizer que os dados sumiram.
#[test]
fn o_banco_que_nao_chegou_a_nascer_nasce_na_proxima_abertura() {
    let _vez = vez();
    let pasta = tempfile::tempdir().expect("pasta");
    let estorvo = pasta.path().join("gaiafin.db-journal");
    std::fs::create_dir(&estorvo).expect("no lugar do registro do banco");
    criar_guarda(texto(&pasta), PIN.to_string(), TipoDeSegredo::Pin).expect_err("sem banco");
    assert!(
        matches!(situacao_da_guarda(texto(&pasta)), Ok(Some(_))),
        "a guarda foi gravada"
    );

    std::fs::remove_dir(&estorvo).expect("tirar");
    abrir_com_segredo(texto(&pasta), PIN.to_string()).expect("o banco nasce agora");
    assert!(espacos().expect("espacos").is_empty());
}

/// Com a guarda no lugar e o banco sumido, a criacao recusada nao muda nada: a abertura seguinte continua dizendo que
/// os dados sumiram, em vez de criar um banco vazio.
#[test]
fn criar_de_novo_com_o_banco_sumido_nao_esconde_que_ele_sumiu() {
    let _vez = vez();
    let (pasta, _, _) = com_banco(100, PIN, "Casa");
    fechar();
    let banco = pasta.path().join("gaiafin.db");
    std::fs::remove_file(&banco).expect("apagar");

    assert_eq!(
        codigo(criar_guarda(
            texto(&pasta),
            PIN.to_string(),
            TipoDeSegredo::Pin
        )),
        "guarda.ja_existe"
    );
    assert_eq!(
        codigo(abrir_com_segredo(texto(&pasta), PIN.to_string())),
        "banco.sumiu"
    );
    assert!(!banco.exists());
}

/// Com a restauracao por desfazer e o registro auxiliar ainda de lado, abrir o banco sem ele perderia o que so' esta'
/// nele: a abertura desfaz antes e, se nao conseguir, recusa.
#[cfg(windows)]
#[test]
fn abrir_espera_a_restauracao_pendente_se_desfazer() {
    use std::os::windows::fs::OpenOptionsExt;
    const SO_LEITURA_COMPARTILHADA: u32 = 1;
    let _vez = vez();
    let (pasta, _, _) = com_banco(100, PIN, "Casa");
    let chave = fin_ffi::api::chave_para_o_aparelho().expect("chave");
    fechar();
    let em = |nome: &str| pasta.path().join(nome);
    std::fs::write(em("gaiafin.db.restaurando"), b"novo").expect("gravar");
    std::fs::write(em("gaiafin.db-wal.restaurando"), b"").expect("gravar");
    let preso = std::fs::OpenOptions::new()
        .read(true)
        .share_mode(SO_LEITURA_COMPARTILHADA)
        .open(em("gaiafin.db-wal.restaurando"))
        .expect("prender");
    let abrir = || abrir_com_segredo(texto(&pasta), PIN.to_string());
    assert_eq!(codigo(abrir()), "arquivo.falha");
    assert_eq!(
        codigo(fin_ffi::api::abrir_com_chave(texto(&pasta), chave)),
        "arquivo.falha"
    );
    assert!(em("gaiafin.db-wal.restaurando").exists());
    drop(preso);
    abrir().expect("desfeita, abre");
    assert!(!em("gaiafin.db.restaurando").exists());
    assert!(!em("gaiafin.db-wal.restaurando").exists());
    assert_eq!(espacos().expect("espacos").len(), 1);
}
