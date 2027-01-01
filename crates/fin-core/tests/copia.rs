// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! O backup: o que vai no arquivo, o que o abre, o que e' recusado e a troca do banco ao restaurar.

mod comum;

use comum::{conta, espaco, lancamento, relogio_de_teste, transferencia};
use fin_core::banco::{em_claro, Banco, Chave};
use fin_core::copia::{
    self, abrir, conferir, gerar, restaurar, resumo, terminar_restauracao, Abertura, Quem,
    CABECALHO_MAXIMO, PREFIXO,
};
use fin_core::guarda::{Custo, Frase, Guarda, Tipo};
use fin_core::tipos::Id;
use fin_core::Erro;
use std::path::{Path, PathBuf};
use std::sync::Barrier;

const PIN: &str = "28041793";
const OUTRO_PIN: &str = "90516284";
const SENHA_DO_BACKUP: &str = "uma senha longa do backup";
const AGORA: i64 = 1_800_000_000_000;

/// Um lugar de banco: a pasta, o banco e a guarda no custo do piso.
struct Lugar {
    pasta: tempfile::TempDir,
}

impl Lugar {
    fn novo() -> Self {
        Self {
            pasta: tempfile::tempdir().expect("pasta temporaria"),
        }
    }

    fn banco(&self) -> PathBuf {
        self.pasta.path().join("fin.db")
    }

    fn guarda(&self) -> Guarda {
        let piso = Custo::novo(Custo::MEMORIA_MINIMA_KIB, Custo::VOLTAS_MINIMAS).expect("piso");
        Guarda::do_banco(&self.banco()).com_custo(piso)
    }

    fn abrir(&self, chave: &Chave) -> Banco {
        Banco::abrir(&self.banco(), chave)
            .expect("abrir")
            .com_relogio(relogio_de_teste)
    }

    /// Os arquivos da pasta, em ordem, fora a trava da guarda.
    fn arquivos(&self) -> Vec<String> {
        let mut nomes: Vec<String> = std::fs::read_dir(self.pasta.path())
            .expect("ler pasta")
            .map(|e| {
                e.expect("entrada")
                    .file_name()
                    .to_string_lossy()
                    .into_owned()
            })
            .filter(|n| !n.ends_with(".trava"))
            .collect();
        nomes.sort();
        nomes
    }
}

/// Um banco com guarda e alguns registros: o lugar, a chave, a frase e o espaco.
fn com_dados() -> (Lugar, Chave, Frase, Id) {
    let lugar = Lugar::novo();
    let (chave, frase) = lugar.guarda().criar(PIN, Tipo::Pin).expect("criar guarda");
    let mut banco = lugar.abrir(&chave);
    let e = espaco(&mut banco, "Casa").id;
    let corrente = conta(&mut banco, e, "Conta do dia a dia").id;
    let poupanca = conta(&mut banco, e, "Reserva").id;
    lancamento(&mut banco, e, corrente, 523_407, "2026-12-01");
    lancamento(&mut banco, e, corrente, -12_990, "2026-12-03");
    transferencia(&mut banco, e, corrente, poupanca, 50_000, "2026-12-05");
    (lugar, chave, frase, e)
}

fn backup(lugar: &Lugar, chave: &Chave) -> Vec<u8> {
    let banco = lugar.abrir(chave);
    gerar(&banco, chave, &lugar.guarda()).expect("gerar")
}

fn aparelho(banco: &Path, chave: &Chave) -> String {
    let con = rusqlite::Connection::open(banco).expect("abrir");
    let hex: String = chave.expor().iter().map(|b| format!("{b:02x}")).collect();
    con.pragma_update(None, "key", format!("x'{hex}'"))
        .expect("chave");
    con.query_row("SELECT id FROM aparelho", [], |l| l.get(0))
        .expect("aparelho")
}

fn contem(bytes: &[u8], trecho: &[u8]) -> bool {
    bytes.windows(trecho.len()).any(|j| j == trecho)
}

/// Os bytes do backup com o cabecalho trocado pelo que `mudar` fizer no JSON dele.
fn com_cabecalho(bytes: &[u8], mudar: impl FnOnce(&mut serde_json::Value)) -> Vec<u8> {
    let resto = &bytes[PREFIXO.len()..];
    let tamanho = u32::from_le_bytes(resto[..4].try_into().expect("4 bytes")) as usize;
    let mut cabecalho: serde_json::Value =
        serde_json::from_slice(&resto[4..4 + tamanho]).expect("json");
    mudar(&mut cabecalho);
    let texto = serde_json::to_vec(&cabecalho).expect("json");
    let mut saida = PREFIXO.to_vec();
    saida.extend_from_slice(&u32::try_from(texto.len()).expect("u32").to_le_bytes());
    saida.extend_from_slice(&texto);
    saida.extend_from_slice(&resto[4 + tamanho..]);
    saida
}

#[test]
fn restaurar_em_pasta_nova_pela_frase_traz_o_mesmo_banco_com_outro_aparelho() {
    let (origem, chave, frase, e) = com_dados();
    let bytes = backup(&origem, &chave);
    assert!(bytes.starts_with(PREFIXO));

    let destino = Lugar::novo();
    let aberto = abrir(&bytes, Abertura::Frase(frase.texto())).expect("abrir pela frase");
    let restaurada = restaurar(
        aberto,
        &destino.guarda(),
        Quem::Novo {
            segredo: OUTRO_PIN,
            tipo: Tipo::Pin,
        },
    )
    .expect("restaurar");
    assert_eq!(restaurada.expor(), chave.expor());

    let antes = origem.abrir(&chave);
    let depois = destino.abrir(&restaurada);
    assert_eq!(
        depois.posicao(e, None).expect("posicao"),
        antes.posicao(e, None).expect("posicao")
    );
    assert_eq!(
        depois.espacos().expect("espacos"),
        antes.espacos().expect("espacos")
    );
    assert_eq!(
        depois.operacoes().expect("operacoes"),
        antes.operacoes().expect("operacoes")
    );
    assert_eq!(
        depois.posicao(e, None).expect("posicao").total.centavos(),
        510_417
    );
    drop((antes, depois));
    assert_ne!(
        aparelho(&destino.banco(), &restaurada),
        aparelho(&origem.banco(), &chave),
        "o restaurado ganha outro aparelho"
    );
    assert_eq!(
        destino.arquivos(),
        ["fin.db", "fin.db.guarda"],
        "nada fica ao lado"
    );
    assert!(!em_claro(&destino.banco()).expect("ler"));

    // o PIN novo abre o restaurado, e a frase de quem fez o backup continua recuperando
    let pelo_pin = destino.guarda().abrir(OUTRO_PIN, AGORA).expect("PIN novo");
    assert_eq!(pelo_pin.expor(), chave.expor());
    destino
        .guarda()
        .recuperar(frase.texto(), PIN, Tipo::Pin)
        .expect("a frase de origem recupera");
}

#[test]
fn as_escritas_depois_de_restaurar_saem_com_o_aparelho_novo() {
    let (origem, chave, frase, e) = com_dados();
    let bytes = backup(&origem, &chave);
    let destino = Lugar::novo();
    let aberto = abrir(&bytes, Abertura::Frase(frase.texto())).expect("abrir");
    let restaurada = restaurar(
        aberto,
        &destino.guarda(),
        Quem::Novo {
            segredo: PIN,
            tipo: Tipo::Pin,
        },
    )
    .expect("restaurar");
    let mut banco = destino.abrir(&restaurada);
    let anteriores = banco.operacoes().expect("operacoes").len();
    conta(&mut banco, e, "Conta nova");
    let operacoes = banco.operacoes().expect("operacoes");
    assert_eq!(operacoes.len(), anteriores + 1);
    let nova = operacoes.last().expect("a nova");
    assert_eq!(nova.seq, 1, "o aparelho novo comeca a propria sequencia");
    assert!(operacoes[..anteriores]
        .iter()
        .all(|o| o.aparelho != nova.aparelho));
}

#[test]
fn o_arquivo_nao_leva_nada_em_claro() {
    let (origem, chave, frase, _) = com_dados();
    let bytes = backup(&origem, &chave);
    let hex: String = chave.expor().iter().map(|b| format!("{b:02x}")).collect();
    assert!(!contem(&bytes, b"SQLite format 3"));
    assert!(!contem(&bytes, b"Conta do dia a dia"));
    assert!(!contem(&bytes, hex.as_bytes()));
    assert!(!contem(&bytes, frase.texto().as_bytes()));
    let primeira = frase.texto().split(' ').next().expect("palavra");
    assert!(!contem(&bytes, format!("\"{primeira}").as_bytes()));
    assert!(!format!(
        "{:?}",
        abrir(&bytes, Abertura::Frase(frase.texto())).expect("abrir")
    )
    .contains(&hex));
    assert!(
        origem.arquivos().iter().all(|n| !n.contains("copia")),
        "o arquivo de passagem nao fica: {:?}",
        origem.arquivos()
    );
}

#[test]
fn o_resumo_le_o_cabecalho_sem_abrir() {
    let (origem, chave, _, _) = com_dados();
    let bytes = backup(&origem, &chave);
    let lido = resumo(&bytes).expect("resumo");
    assert_eq!(lido.esquema, fin_core::banco::ESQUEMA);
    assert!(!lido.tem_senha);
    assert!(lido.criado_ms >= 1_767_225_600_000);
}

#[test]
fn a_senha_do_backup_abre_e_o_pin_nao() {
    let (origem, chave, frase, _) = com_dados();
    let guarda = origem.guarda();
    assert!(!guarda.tem_senha_do_backup().expect("ler"));
    assert_eq!(
        guarda.definir_senha_do_backup(PIN, Some("onze letras"), AGORA),
        Err(Erro::SegredoFraco)
    );
    assert_eq!(
        guarda.definir_senha_do_backup(OUTRO_PIN, Some(SENHA_DO_BACKUP), AGORA),
        Err(Erro::SegredoErrado)
    );
    guarda
        .definir_senha_do_backup(PIN, Some(SENHA_DO_BACKUP), AGORA)
        .expect("definir");
    assert!(guarda.tem_senha_do_backup().expect("ler"));
    let bytes = backup(&origem, &chave);
    assert!(resumo(&bytes).expect("resumo").tem_senha);

    let pela_senha = abrir(&bytes, Abertura::Senha(SENHA_DO_BACKUP)).expect("pela senha");
    assert!(pela_senha.resumo().tem_senha);
    assert!(
        abrir(&bytes, Abertura::Frase(frase.texto())).is_ok(),
        "a frase segue abrindo"
    );
    for errada in [PIN, "uma senha longa do backuq", ""] {
        assert_eq!(
            abrir(&bytes, Abertura::Senha(errada)).map(|_| ()),
            Err(Erro::CopiaSenhaErrada)
        );
    }
    // a senha do backup nao abre o aplicativo
    assert_eq!(
        guarda.abrir(SENHA_DO_BACKUP, AGORA).map(|_| ()),
        Err(Erro::SegredoErrado)
    );

    // restaurado pela senha, o restaurado leva a senha e a frase de origem
    let destino = Lugar::novo();
    restaurar(
        pela_senha,
        &destino.guarda(),
        Quem::Novo {
            segredo: PIN,
            tipo: Tipo::Pin,
        },
    )
    .expect("restaurar");
    assert!(destino.guarda().tem_senha_do_backup().expect("ler"));
    destino
        .guarda()
        .recuperar(frase.texto(), OUTRO_PIN, Tipo::Pin)
        .expect("a frase de origem recupera");

    // tirar a senha: o proximo backup so' abre pela frase
    guarda
        .definir_senha_do_backup(PIN, None, AGORA)
        .expect("tirar");
    let sem = backup(&origem, &chave);
    assert!(!resumo(&sem).expect("resumo").tem_senha);
    assert_eq!(
        abrir(&sem, Abertura::Senha(SENHA_DO_BACKUP)).map(|_| ()),
        Err(Erro::CopiaSemSenha)
    );
}

#[test]
fn a_frase_de_outro_banco_ou_invalida_nao_abre() {
    let (origem, chave, _, _) = com_dados();
    let bytes = backup(&origem, &chave);
    let (_, _, outra, _) = com_dados();
    assert_eq!(
        abrir(&bytes, Abertura::Frase(outra.texto())).map(|_| ()),
        Err(Erro::FraseErrada)
    );
    assert_eq!(
        abrir(&bytes, Abertura::Frase("nao e uma frase")).map(|_| ()),
        Err(Erro::FraseErrada)
    );
}

#[test]
fn qualquer_byte_trocado_e_recusado() {
    let (origem, chave, _, _) = com_dados();
    let bytes = backup(&origem, &chave);
    let rascunho = tempfile::tempdir().expect("rascunho");
    conferir(&bytes, &chave, rascunho.path()).expect("o original confere");
    let cabecalho = PREFIXO.len() + 4 + 600;
    let passo = (bytes.len() / 300).max(1);
    let posicoes = (0..cabecalho.min(bytes.len())).chain((cabecalho..bytes.len()).step_by(passo));
    for i in posicoes.chain([bytes.len() - 1]) {
        let mut mexido = bytes.clone();
        mexido[i] ^= 0x01;
        assert!(
            conferir(&mexido, &chave, rascunho.path()).is_err(),
            "o byte {i} trocado passou"
        );
    }
    assert_eq!(
        conferir(&bytes[..bytes.len() - 1], &chave, rascunho.path()).map(|_| ()),
        Err(Erro::CopiaIlegivel),
        "truncado"
    );
    assert_eq!(std::fs::read_dir(rascunho.path()).expect("ler").count(), 0);
}

#[test]
fn o_que_nao_e_backup_e_recusado_pelo_conteudo() {
    let ofx = b"OFXHEADER:100\nDATA:OFXSGML\n<OFX>";
    for bytes in [&b""[..], &ofx[..], &PREFIXO[..], &PREFIXO[..10]] {
        assert!(matches!(
            resumo(bytes),
            Err(Erro::NaoECopia | Erro::CopiaIlegivel)
        ));
    }
    assert_eq!(resumo(&ofx[..]).map(|_| ()), Err(Erro::NaoECopia));
    let mut tamanho_falso = PREFIXO.to_vec();
    tamanho_falso.extend_from_slice(&u32::MAX.to_le_bytes());
    assert_eq!(resumo(&tamanho_falso).map(|_| ()), Err(Erro::CopiaIlegivel));
}

#[test]
fn formato_mais_novo_e_teto_sao_recusados_no_cabecalho() {
    let (origem, chave, _, _) = com_dados();
    let bytes = backup(&origem, &chave);
    let mais_novo = com_cabecalho(&bytes, |c| c["versao"] = 2.into());
    assert_eq!(resumo(&mais_novo).map(|_| ()), Err(Erro::VersaoMaisNova));
    // o formato novo pode ter trocado os campos: ainda assim quem le diz que falta atualizar, e nao que estragou
    let outros_campos = com_cabecalho(&bytes, |c| {
        *c = serde_json::json!({ "versao": 2, "tamanho": "em blocos" });
    });
    assert_eq!(
        resumo(&outros_campos).map(|_| ()),
        Err(Erro::VersaoMaisNova)
    );
    for sem_versao in [
        serde_json::json!({}),
        serde_json::json!({ "versao": "2" }),
        serde_json::json!({ "versao": 0 }),
        serde_json::json!({ "versao": 1 }),
    ] {
        let estragado = com_cabecalho(&bytes, |c| *c = sem_versao.clone());
        assert_eq!(
            resumo(&estragado).map(|_| ()),
            Err(Erro::CopiaIlegivel),
            "{sem_versao}"
        );
    }
    let antigo = com_cabecalho(&bytes, |c| c["versao"] = 0.into());
    assert_eq!(resumo(&antigo).map(|_| ()), Err(Erro::CopiaIlegivel));
    let grande = com_cabecalho(&bytes, |c| c["tamanho"] = (copia::TETO_BYTES + 1).into());
    assert_eq!(resumo(&grande).map(|_| ()), Err(Erro::CopiaGrande));
    let no_teto = com_cabecalho(&bytes, |c| c["tamanho"] = copia::TETO_BYTES.into());
    assert!(resumo(&no_teto).is_ok(), "o banco do tamanho do teto passa");
    // o cabecalho refeito com o mesmo conteudo nao confere: ele vai nos dados associados
    let igual = com_cabecalho(&bytes, |c| c["criado_ms"] = 1.into());
    let rascunho = tempfile::tempdir().expect("rascunho");
    assert_eq!(
        conferir(&igual, &chave, rascunho.path()).map(|_| ()),
        Err(Erro::CopiaIlegivel)
    );
}

#[test]
fn conferir_com_a_chave_de_outro_banco_e_recusado() {
    let (origem, chave, _, _) = com_dados();
    let bytes = backup(&origem, &chave);
    let rascunho = tempfile::tempdir().expect("rascunho");
    assert_eq!(
        conferir(&bytes, &Chave::sortear().expect("chave"), rascunho.path()).map(|_| ()),
        Err(Erro::CopiaIlegivel)
    );
    assert_eq!(
        conferir(&bytes, &chave, rascunho.path()).expect("confere"),
        resumo(&bytes).expect("resumo")
    );
}

#[test]
fn restaurar_por_cima_pede_o_segredo_atual_e_troca_tudo() {
    let (origem, chave, frase, e) = com_dados();
    let bytes = backup(&origem, &chave);

    // outro banco no destino, com os proprios dados
    let destino = Lugar::novo();
    let (chave_daqui, _) = destino.guarda().criar(OUTRO_PIN, Tipo::Pin).expect("criar");
    {
        let mut banco = destino.abrir(&chave_daqui);
        espaco(&mut banco, "Outro");
    }
    let aberto = abrir(&bytes, Abertura::Frase(frase.texto())).expect("abrir");
    assert_eq!(
        restaurar(
            aberto,
            &destino.guarda(),
            Quem::Novo {
                segredo: PIN,
                tipo: Tipo::Pin
            }
        )
        .map(|_| ()),
        Err(Erro::GuardaJaExiste)
    );
    let aberto = abrir(&bytes, Abertura::Frase(frase.texto())).expect("abrir");
    assert_eq!(
        restaurar(
            aberto,
            &destino.guarda(),
            Quem::Atual {
                segredo: PIN,
                agora_ms: AGORA
            }
        )
        .map(|_| ()),
        Err(Erro::SegredoErrado)
    );
    // nada mudou no destino
    assert_eq!(
        destino
            .guarda()
            .abrir(OUTRO_PIN, AGORA)
            .expect("abre")
            .expor(),
        chave_daqui.expor()
    );
    assert_eq!(
        destino
            .abrir(&chave_daqui)
            .espacos()
            .expect("espacos")
            .len(),
        1
    );

    let aberto = abrir(&bytes, Abertura::Frase(frase.texto())).expect("abrir");
    let restaurada = restaurar(
        aberto,
        &destino.guarda(),
        Quem::Atual {
            segredo: OUTRO_PIN,
            agora_ms: AGORA,
        },
    )
    .expect("restaurar");
    assert_eq!(restaurada.expor(), chave.expor());
    let banco = destino.abrir(&restaurada);
    assert_eq!(
        banco.posicao(e, None).expect("posicao").total.centavos(),
        510_417
    );
    let nomes: Vec<String> = banco
        .espacos()
        .expect("espacos")
        .into_iter()
        .map(|e| e.nome)
        .collect();
    assert_eq!(nomes, ["Casa"]);
    drop(banco);
    assert_eq!(
        destino
            .guarda()
            .abrir(OUTRO_PIN, AGORA)
            .expect("o PIN daqui segue")
            .expor(),
        chave.expor()
    );
}

#[test]
fn falha_ao_preparar_deixa_o_que_havia() {
    let (origem, chave, frase, _) = com_dados();
    let bytes = backup(&origem, &chave);
    let destino = Lugar::novo();
    let aberto = abrir(&bytes, Abertura::Frase(frase.texto())).expect("abrir");
    // o segredo fraco so' e' recusado depois de o banco ter sido gravado e conferido ao lado
    assert_eq!(
        restaurar(
            aberto,
            &destino.guarda(),
            Quem::Novo {
                segredo: "1234",
                tipo: Tipo::Pin
            }
        )
        .map(|_| ()),
        Err(Erro::SegredoFraco)
    );
    assert!(!destino.guarda().existe());
    assert!(
        destino.arquivos().is_empty(),
        "sobrou {:?}",
        destino.arquivos()
    );
}

#[test]
fn a_troca_que_ficou_no_meio_termina_ou_desfaz() {
    let (lugar, chave, _, _) = com_dados();
    let guarda = lugar.guarda();
    let banco_novo = lugar.pasta.path().join("fin.db.restaurando");
    let guarda_nova = lugar.pasta.path().join("fin.db.guarda.restaurando");
    let arquivo = lugar.pasta.path().join("fin.db.guarda");
    let original = std::fs::read(&arquivo).expect("guarda");

    // a troca nao comecou: o que havia fica
    std::fs::write(&banco_novo, b"meio banco").expect("gravar");
    std::fs::write(&guarda_nova, b"meia guarda").expect("gravar");
    terminar_restauracao(&guarda).expect("terminar");
    assert!(!banco_novo.exists() && !guarda_nova.exists());
    assert_eq!(std::fs::read(&arquivo).expect("guarda"), original);
    assert_eq!(
        guarda.abrir(PIN, AGORA).expect("abre").expor(),
        chave.expor()
    );

    // o banco ja' foi trocado: a guarda nova toma o lugar
    guarda
        .trocar_segredo(PIN, OUTRO_PIN, Tipo::Pin, AGORA)
        .expect("trocar");
    std::fs::write(&guarda_nova, &original).expect("gravar");
    terminar_restauracao(&guarda).expect("terminar");
    assert!(!guarda_nova.exists());
    assert_eq!(
        guarda
            .abrir(PIN, AGORA)
            .expect("a guarda nova abre")
            .expor(),
        chave.expor()
    );

    // sem nada pendente, nada muda
    terminar_restauracao(&guarda).expect("terminar");
}

#[test]
fn dois_backups_ao_mesmo_tempo_saem_inteiros() {
    let (origem, chave, _, _) = com_dados();
    let rascunho = tempfile::tempdir().expect("rascunho");
    for _ in 0..4 {
        let largada = Barrier::new(2);
        let feitos: Vec<Vec<u8>> = std::thread::scope(|s| {
            let lados: Vec<_> = (0..2)
                .map(|_| {
                    s.spawn(|| {
                        let banco = origem.abrir(&chave);
                        largada.wait();
                        gerar(&banco, &chave, &origem.guarda()).expect("gerar")
                    })
                })
                .collect();
            lados.into_iter().map(|l| l.join().expect("lado")).collect()
        });
        for bytes in &feitos {
            conferir(bytes, &chave, rascunho.path()).expect("cada backup confere");
        }
    }
    assert!(
        origem.arquivos().iter().all(|n| !n.contains("copia")),
        "{:?}",
        origem.arquivos()
    );
    assert_eq!(std::fs::read_dir(rascunho.path()).expect("ler").count(), 0);
}

#[test]
fn trocar_o_segredo_durante_a_restauracao_nao_se_perde() {
    for _ in 0..3 {
        let (lugar, chave, frase, _) = com_dados();
        let bytes = backup(&lugar, &chave);
        // aberto antes das linhas: um panico dentro de uma deixaria a outra esperando na largada
        let aberto = abrir(&bytes, Abertura::Frase(frase.texto())).expect("abrir");
        let largada = Barrier::new(2);
        std::thread::scope(|s| {
            let troca = s.spawn(|| {
                largada.wait();
                lugar
                    .guarda()
                    .trocar_segredo(PIN, OUTRO_PIN, Tipo::Pin, AGORA)
            });
            let restauracao = s.spawn(|| {
                largada.wait();
                restaurar(
                    aberto,
                    &lugar.guarda(),
                    Quem::Atual {
                        segredo: PIN,
                        agora_ms: AGORA,
                    },
                )
                .map(|_| ())
            });
            let trocou = troca.join().expect("troca");
            let restaurou = restauracao.join().expect("restauracao");
            assert_eq!(
                trocou,
                Ok(()),
                "a troca sempre passa: o PIN atual e' o certo"
            );
            // restaurou antes da troca, ou recusou por ja' ser outro o PIN: nos dois casos vale o PIN novo
            assert!(
                matches!(restaurou, Ok(()) | Err(Erro::SegredoErrado)),
                "{restaurou:?}"
            );
        });
        assert!(
            lugar.guarda().abrir(OUTRO_PIN, AGORA).is_ok(),
            "o PIN trocado continua abrindo"
        );
    }
}

#[test]
fn o_teto_do_banco_e_meio_giga() {
    assert_eq!(copia::TETO_BYTES, 536_870_912);
    assert_eq!(CABECALHO_MAXIMO, 65_536);
}

#[test]
fn o_cabecalho_pode_ter_ate_64_kib() {
    let (origem, chave, _, _) = com_dados();
    let bytes = backup(&origem, &chave);
    // o JSON do cabecalho cresce com um campo que o leitor ignora, ate' o tamanho pedido
    let com_tamanho = |alvo: usize| {
        let base = com_cabecalho(&bytes, |c| c["enchimento"] = "".into());
        let resto = &base[PREFIXO.len()..];
        let atual = u32::from_le_bytes(resto[..4].try_into().expect("4")) as usize;
        com_cabecalho(&bytes, |c| {
            c["enchimento"] = " ".repeat(alvo - atual).into()
        })
    };
    assert!(
        resumo(&com_tamanho(CABECALHO_MAXIMO)).is_ok(),
        "no limite passa"
    );
    assert_eq!(
        resumo(&com_tamanho(CABECALHO_MAXIMO + 1)).map(|_| ()),
        Err(Erro::CopiaIlegivel)
    );
}

#[test]
fn o_cabecalho_se_le_sem_o_conteudo_e_nao_se_le_cortado() {
    let (origem, chave, _, _) = com_dados();
    let bytes = backup(&origem, &chave);
    let tamanho = u32::from_le_bytes(
        bytes[PREFIXO.len()..PREFIXO.len() + 4]
            .try_into()
            .expect("4"),
    ) as usize;
    let so_o_cabecalho = &bytes[..PREFIXO.len() + 4 + tamanho];
    assert_eq!(
        resumo(so_o_cabecalho).expect("o cabecalho inteiro se le"),
        resumo(&bytes).expect("resumo")
    );
    assert_eq!(
        resumo(&so_o_cabecalho[..so_o_cabecalho.len() - 1]).map(|_| ()),
        Err(Erro::CopiaIlegivel)
    );
}

#[test]
fn o_que_nao_aparece_no_registro() {
    assert_eq!(format!("{:?}", Abertura::Frase("palavra")), "Frase(..)");
    assert_eq!(format!("{:?}", Abertura::Senha("senha")), "Senha(..)");
    assert_eq!(
        format!(
            "{:?}",
            Quem::Novo {
                segredo: PIN,
                tipo: Tipo::Pin
            }
        ),
        "Novo(..)"
    );
    assert_eq!(
        format!(
            "{:?}",
            Quem::Atual {
                segredo: PIN,
                agora_ms: AGORA
            }
        ),
        "Atual(..)"
    );
    let (origem, chave, frase, _) = com_dados();
    let bytes = backup(&origem, &chave);
    let aberto = abrir(&bytes, Abertura::Frase(frase.texto())).expect("abrir");
    let texto = format!("{aberto:?}");
    assert!(texto.starts_with("Aberto { resumo: Resumo {"), "{texto}");
    assert!(texto.ends_with(".. }"), "{texto}");
}

#[test]
fn primeira_vez_recusa_banco_ou_guarda_que_ja_existe() {
    let (origem, chave, frase, _) = com_dados();
    let bytes = backup(&origem, &chave);
    let novo = Quem::Novo {
        segredo: PIN,
        tipo: Tipo::Pin,
    };
    // so' o banco, sem guarda
    let so_banco = Lugar::novo();
    drop(so_banco.abrir(&Chave::sortear().expect("chave")));
    let aberto = abrir(&bytes, Abertura::Frase(frase.texto())).expect("abrir");
    assert_eq!(
        restaurar(aberto, &so_banco.guarda(), novo).map(|_| ()),
        Err(Erro::GuardaJaExiste)
    );
    // so' a guarda, sem banco
    let so_guarda = Lugar::novo();
    so_guarda.guarda().criar(PIN, Tipo::Pin).expect("criar");
    let aberto = abrir(&bytes, Abertura::Frase(frase.texto())).expect("abrir");
    assert_eq!(
        restaurar(aberto, &so_guarda.guarda(), novo).map(|_| ()),
        Err(Erro::GuardaJaExiste)
    );
    assert!(!so_guarda.banco().exists());
}

#[test]
fn a_restauracao_que_caiu_antes_da_guarda_nova_e_desfeita() {
    let (lugar, chave, _, _) = com_dados();
    let banco_novo = lugar.pasta.path().join("fin.db.restaurando");
    std::fs::write(&banco_novo, b"meio banco").expect("gravar");
    terminar_restauracao(&lugar.guarda()).expect("terminar");
    assert!(!banco_novo.exists());
    assert_eq!(
        lugar.guarda().abrir(PIN, AGORA).expect("abre").expor(),
        chave.expor()
    );
}

/// Fecha o banco como quem cai: a ultima gravacao fica so' no registro auxiliar, ao lado do arquivo.
fn com_a_ultima_gravacao_no_registro_auxiliar(lugar: &Lugar, chave: &Chave, e: Id) {
    let wal = lugar.pasta.path().join("fin.db-wal");
    let guardar = |de: &Path| std::fs::read(de).expect("ler");
    let mut banco = lugar.abrir(chave);
    let conta = banco.contas(e).expect("contas")[0].id;
    lancamento(&mut banco, e, conta, -777, "2026-12-09");
    let (principal, auxiliar) = (guardar(&lugar.banco()), guardar(&wal));
    drop(banco);
    assert!(!auxiliar.is_empty());
    std::fs::write(lugar.banco(), principal).expect("gravar");
    std::fs::write(&wal, auxiliar).expect("gravar");
}

fn tem_a_ultima_gravacao(lugar: &Lugar, chave: &Chave, e: Id) -> bool {
    lugar
        .abrir(chave)
        .lancamentos(e, comum::dia("2026-12-09"), comum::dia("2026-12-09"))
        .expect("lancamentos")
        .iter()
        .any(|l| l.valor.centavos() == -777)
}

/// O arquivo do banco preso por outro programa recusa a troca de nome: o que havia fica inteiro, com a gravacao que
/// ainda estava no registro auxiliar.
#[cfg(windows)]
#[test]
fn restauracao_recusada_na_troca_nao_perde_a_ultima_gravacao() {
    use std::os::windows::fs::OpenOptionsExt;
    const SO_LEITURA_COMPARTILHADA: u32 = 1;
    let (lugar, chave, frase, e) = com_dados();
    let bytes = backup(&lugar, &chave);
    com_a_ultima_gravacao_no_registro_auxiliar(&lugar, &chave, e);
    let preso = std::fs::OpenOptions::new()
        .read(true)
        .share_mode(SO_LEITURA_COMPARTILHADA)
        .open(lugar.banco())
        .expect("prender");
    let aberto = abrir(&bytes, Abertura::Frase(frase.texto())).expect("abrir");
    let quem = Quem::Atual {
        segredo: PIN,
        agora_ms: AGORA,
    };
    let feito = restaurar(aberto, &lugar.guarda(), quem);
    drop(preso);
    assert!(feito.is_err(), "o banco preso nao troca de nome");
    assert_eq!(
        lugar.arquivos(),
        ["fin.db", "fin.db-wal", "fin.db.guarda"],
        "nada da restauracao fica ao lado"
    );
    assert!(tem_a_ultima_gravacao(&lugar, &chave, e));
}

/// A queda com o registro auxiliar ja' posto de lado: antes da troca do banco ele volta; depois, sai.
#[test]
fn o_registro_auxiliar_posto_de_lado_volta_ou_sai_com_a_troca() {
    let (lugar, chave, _, e) = com_dados();
    com_a_ultima_gravacao_no_registro_auxiliar(&lugar, &chave, e);
    let em = |nome: &str| lugar.pasta.path().join(nome);
    std::fs::rename(em("fin.db-wal"), em("fin.db-wal.restaurando")).expect("de lado");
    std::fs::write(em("fin.db.restaurando"), b"novo").expect("gravar");
    std::fs::write(em("fin.db.guarda.restaurando"), b"nova").expect("gravar");
    terminar_restauracao(&lugar.guarda()).expect("desfaz");
    assert_eq!(lugar.arquivos(), ["fin.db", "fin.db-wal", "fin.db.guarda"]);
    assert!(tem_a_ultima_gravacao(&lugar, &chave, e));

    // sem o banco ao lado a troca valeu: o registro do banco que saiu nao pode ser lido pelo que entrou
    std::fs::write(em("fin.db-wal.restaurando"), b"do banco que saiu").expect("gravar");
    terminar_restauracao(&lugar.guarda()).expect("termina");
    assert_eq!(lugar.arquivos(), ["fin.db", "fin.db.guarda"]);
}

/// A sobra de uma restauracao que valeu nao volta como registro do banco de agora quando a seguinte e' recusada.
#[test]
fn sobra_do_registro_auxiliar_nao_volta_na_restauracao_seguinte() {
    let (origem, chave, frase, _) = com_dados();
    let bytes = backup(&origem, &chave);
    let destino = Lugar::novo();
    std::fs::write(
        destino.pasta.path().join("fin.db-wal.restaurando"),
        b"de outro banco",
    )
    .expect("gravar");
    let aberto = abrir(&bytes, Abertura::Frase(frase.texto())).expect("abrir");
    let quem = Quem::Novo {
        segredo: "1234",
        tipo: Tipo::Pin,
    };
    assert!(restaurar(aberto, &destino.guarda(), quem).is_err());
    assert!(
        destino.arquivos().is_empty(),
        "sobrou {:?}",
        destino.arquivos()
    );
}

/// Voltar a um backup do proprio aparelho nao traz de volta a frase que quem usa ja' trocou (talvez porque alguem a viu),
/// nem a senha do backup daquela epoca: o papel e a senha de agora continuam valendo.
#[test]
fn restaurar_o_backup_do_mesmo_banco_mantem_a_frase_e_a_senha_de_agora() {
    let (lugar, chave, antiga, _) = com_dados();
    let guarda = lugar.guarda();
    guarda
        .definir_senha_do_backup(PIN, Some(SENHA_DO_BACKUP), AGORA)
        .expect("definir");
    let bytes = backup(&lugar, &chave);
    let nova = guarda.sortear_frase(PIN, AGORA).expect("sortear");
    guarda
        .trocar_frase(PIN, nova.texto(), AGORA)
        .expect("trocar");
    guarda
        .definir_senha_do_backup(PIN, None, AGORA)
        .expect("tirar a senha");

    let aberto = abrir(&bytes, Abertura::Frase(antiga.texto())).expect("a frase do backup abre");
    assert!(aberto.e_do_banco(&chave));
    restaurar(
        aberto,
        &guarda,
        Quem::Atual {
            segredo: PIN,
            agora_ms: AGORA,
        },
    )
    .expect("restaurar");
    assert!(!guarda.tem_senha_do_backup().expect("ler"));
    assert_eq!(
        guarda.recuperar(antiga.texto(), PIN, Tipo::Pin).map(|_| ()),
        Err(Erro::FraseErrada)
    );
    assert_eq!(
        guarda
            .recuperar(nova.texto(), PIN, Tipo::Pin)
            .expect("a frase de agora segue")
            .expor(),
        chave.expor()
    );
}

/// De outro banco, quem abre e' a frase do backup: a de agora embrulha outra chave.
#[test]
fn restaurar_o_backup_de_outro_banco_traz_a_frase_dele() {
    let (origem, chave, frase, _) = com_dados();
    let bytes = backup(&origem, &chave);
    let (destino, daqui, frase_daqui, _) = com_dados();
    let aberto = abrir(&bytes, Abertura::Frase(frase.texto())).expect("abrir");
    assert!(!aberto.e_do_banco(&daqui));
    let guarda = destino.guarda();
    restaurar(
        aberto,
        &guarda,
        Quem::Atual {
            segredo: PIN,
            agora_ms: AGORA,
        },
    )
    .expect("restaurar");
    assert_eq!(
        guarda
            .recuperar(frase_daqui.texto(), PIN, Tipo::Pin)
            .map(|_| ()),
        Err(Erro::FraseErrada)
    );
    assert!(guarda.recuperar(frase.texto(), PIN, Tipo::Pin).is_ok());
}
