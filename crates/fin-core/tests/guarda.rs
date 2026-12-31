// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A guarda da chave: o que abre, o que e' recusado, quanto se espera depois de errar e o que fica no arquivo.

use fin_core::banco::{Banco, Chave};
use fin_core::guarda::{
    completar, conferir_segredo, espera_s, Custo, Frase, Guarda, Situacao, Tipo, ERROS_SEM_ESPERA,
    ESPERA_INICIAL_S, ESPERA_MAXIMA_S, PALAVRAS, PIN_ANTIGO, PIN_MAXIMO, PIN_MINIMO, SENHA_MAXIMA,
    SENHA_MINIMA,
};
use fin_core::Erro;
use std::path::PathBuf;
use std::sync::{Arc, Barrier};

const PIN: &str = "28041793";
const OUTRO_PIN: &str = "90516284";
const SENHA: &str = "cavalo azul 7";
const AGORA: i64 = 1_800_000_000_000;
/// A lista sem palavra nenhuma.
const NENHUMA: [&str; 0] = [];
/// As palavras da lista que a frase nao usa.
const EVITADAS: [&str; 12] = [
    "crioulo", "ereto", "excitar", "libido", "mamilo", "motel", "mulata", "nudez", "orgasmo",
    "sensual", "veado", "vibrador",
];

/// Uma pasta temporaria com o lugar do banco e a guarda dele no custo do piso (os testes nao precisam do padrao).
struct Bancada {
    pasta: tempfile::TempDir,
}

impl Bancada {
    fn banco(&self) -> PathBuf {
        self.pasta.path().join("banco.db")
    }

    fn arquivo(&self) -> PathBuf {
        self.pasta.path().join("banco.db.guarda")
    }

    fn guarda(&self) -> Guarda {
        let piso = Custo::novo(Custo::MEMORIA_MINIMA_KIB, Custo::VOLTAS_MINIMAS).expect("piso");
        Guarda::do_banco(&self.banco()).com_custo(piso)
    }

    fn json(&self) -> serde_json::Value {
        serde_json::from_slice(&std::fs::read(self.arquivo()).expect("ler")).expect("json")
    }

    fn gravar_json(&self, valor: &serde_json::Value) {
        std::fs::write(self.arquivo(), serde_json::to_vec(valor).expect("json")).expect("gravar");
    }
}

fn bancada() -> Bancada {
    Bancada {
        pasta: tempfile::tempdir().expect("pasta temporaria"),
    }
}

/// A guarda criada com o PIN de teste: a bancada, a chave e a frase.
fn criada() -> (Bancada, Chave, Frase) {
    let b = bancada();
    let (chave, frase) = b.guarda().criar(PIN, Tipo::Pin).expect("criar");
    (b, chave, frase)
}

fn situacao(b: &Bancada, agora: i64) -> Situacao {
    b.guarda()
        .situacao(agora)
        .expect("situacao")
        .expect("a guarda existe")
}

fn erra(b: &Bancada, vezes: u32, agora: i64) {
    for _ in 0..vezes {
        assert_eq!(
            b.guarda().abrir(OUTRO_PIN, agora).map(|c| *c.expor()),
            Err(Erro::SegredoErrado)
        );
    }
}

// ---------------------------------------------------------------- criar e abrir

#[test]
fn a_chave_da_guarda_abre_o_banco_e_volta_igual_pelo_segredo() {
    let b = bancada();
    assert!(!b.guarda().existe());
    assert_eq!(b.guarda().situacao(AGORA), Ok(None));
    assert_eq!(
        b.guarda().abrir(PIN, AGORA).map(|c| *c.expor()),
        Err(Erro::SemGuarda)
    );

    let (chave, frase) = b.guarda().criar(PIN, Tipo::Pin).expect("criar");
    assert!(b.guarda().existe());
    assert_eq!(
        situacao(&b, AGORA),
        Situacao {
            tipo: Tipo::Pin,
            erros: 0,
            espera_s: 0,
            digitos: 8
        }
    );
    {
        let banco = Banco::abrir(&b.banco(), &chave).expect("criar o banco");
        banco.gravar_meta("saudacao", "bom dia").expect("gravar");
    }

    let de_volta = b.guarda().abrir(PIN, AGORA).expect("abrir");
    assert_eq!(*de_volta.expor(), *chave.expor());
    let banco = Banco::abrir(&b.banco(), &de_volta).expect("abrir o banco");
    assert_eq!(banco.ler_meta("saudacao"), Ok(Some("bom dia".to_string())));

    // a frase sao 24 palavras da lista, separadas por um espaco
    let palavras: Vec<&str> = frase.texto().split(' ').collect();
    assert_eq!(PALAVRAS, 24);
    assert_eq!(palavras.len(), PALAVRAS);
    for palavra in &palavras {
        assert_eq!(completar(palavra, 1), [*palavra], "{palavra}");
    }
    // nem a frase nem a chave aparecem em registro
    assert_eq!(format!("{frase:?}"), "Frase(..)");
    assert_eq!(format!("{chave:?}"), "Chave(..)");
}

#[test]
fn duas_guardas_nao_sorteiam_a_mesma_chave_nem_a_mesma_frase() {
    let (_a, chave_a, frase_a) = criada();
    let (_b, chave_b, frase_b) = criada();
    assert_ne!(*chave_a.expor(), *chave_b.expor());
    assert_ne!(frase_a.texto(), frase_b.texto());
    assert_ne!(*chave_a.expor(), [0u8; 32]);
}

#[test]
fn nao_nasce_chave_nova_por_cima_de_guarda_nem_de_banco() {
    let (b, chave, _frase) = criada();
    assert_eq!(
        b.guarda().criar(OUTRO_PIN, Tipo::Pin).map(|_| ()),
        Err(Erro::GuardaJaExiste)
    );
    // a guarda que estava continua abrindo
    assert_eq!(
        b.guarda().abrir(PIN, AGORA).map(|c| *c.expor()),
        Ok(*chave.expor())
    );

    // banco sem guarda: a chave dele se perdeu, e uma nova nao abriria nada
    let so_banco = bancada();
    drop(Banco::abrir(&so_banco.banco(), &Chave::de_bytes([5u8; 32])).expect("banco"));
    assert_eq!(
        so_banco.guarda().criar(PIN, Tipo::Pin).map(|_| ()),
        Err(Erro::GuardaJaExiste)
    );
    assert!(!so_banco.guarda().existe());
}

#[test]
fn a_guarda_nasce_no_custo_padrao_e_o_arquivo_nao_traz_segredo_nem_chave() {
    let b = bancada();
    // sem `com_custo`: o custo e' o padrao, 64 MiB e tres voltas
    let (chave, frase) = Guarda::do_banco(&b.banco())
        .criar(SENHA, Tipo::Senha)
        .expect("criar");
    assert_eq!(
        (
            Custo::PADRAO.memoria_kib(),
            Custo::PADRAO.voltas(),
            Custo::MEMORIA_MINIMA_KIB,
            Custo::VOLTAS_MINIMAS
        ),
        (65_536, 3, 19_456, 2)
    );
    let json = b.json();
    assert_eq!(json["versao"], 1);
    assert_eq!(json["tipo"], "senha");
    assert_eq!(json["erros"], 0);
    assert_eq!(json["ultimo_erro_ms"], 0);
    for lugar in ["segredo", "frase"] {
        assert_eq!(json[lugar]["memoria_kib"], 65_536, "{lugar}");
        assert_eq!(json[lugar]["voltas"], 3, "{lugar}");
        assert_eq!(json[lugar]["sal"].as_str().map(str::len), Some(32));
        assert_eq!(json[lugar]["nonce"].as_str().map(str::len), Some(24));
        // a chave de 32 bytes mais os 16 da conferencia da cifra
        assert_eq!(json[lugar]["chave"].as_str().map(str::len), Some(96));
    }
    // cada embrulho tem o seu sal e o seu nonce
    assert_ne!(json["segredo"]["sal"], json["frase"]["sal"]);
    assert_ne!(json["segredo"]["nonce"], json["frase"]["nonce"]);
    assert_ne!(json["segredo"]["chave"], json["frase"]["chave"]);

    let texto = std::fs::read_to_string(b.arquivo()).expect("ler");
    let hex: String = chave.expor().iter().map(|x| format!("{x:02x}")).collect();
    assert!(!texto.contains(SENHA));
    assert!(!texto.contains(&hex));
    assert!(!texto.contains(frase.texto()));
    // o arquivo temporario da troca nao sobra; o da trava fica, vazio
    let mut sobras: Vec<String> = std::fs::read_dir(b.pasta.path())
        .expect("listar")
        .map(|e| {
            e.expect("entrada")
                .file_name()
                .to_string_lossy()
                .to_string()
        })
        .collect();
    sobras.sort();
    assert_eq!(sobras, ["banco.db.guarda", "banco.db.guarda.trava"]);
    assert_eq!(
        std::fs::metadata(b.pasta.path().join("banco.db.guarda.trava"))
            .expect("trava")
            .len(),
        0
    );

    // o custo padrao gravado abre com a guarda de qualquer custo
    assert_eq!(
        b.guarda().abrir(SENHA, AGORA).map(|c| *c.expor()),
        Ok(*chave.expor())
    );
}

// ---------------------------------------------------------------- segredo aceito

#[test]
fn pin_e_senha_tem_tamanho_e_o_pin_facil_e_recusado() {
    assert_eq!(
        (PIN_MINIMO, PIN_MAXIMO, SENHA_MINIMA, SENHA_MAXIMA),
        (8, 12, 8, 128)
    );
    for bom in [
        "28041793",
        "13579024",
        "11223344",
        "12345679",
        "87654320",
        "00000001",
        "280417280417",
    ] {
        assert_eq!(conferir_segredo(bom, Tipo::Pin), Ok(()), "{bom}");
    }
    for ruim in [
        "",
        "28041",
        "280417",
        "2804179",
        "2804172804172",
        "00000000",
        "777777777",
        "12345678",
        "01234567",
        "23456789",
        "98765432",
        "76543210",
        "28a41793",
        "2804 793",
        "２８０４１７９３",
    ] {
        assert_eq!(
            conferir_segredo(ruim, Tipo::Pin),
            Err(Erro::SegredoFraco),
            "{ruim}"
        );
    }

    for boa in ["abc12345", "çççççççç", "12345678", "123456 a"] {
        assert_eq!(conferir_segredo(boa, Tipo::Senha), Ok(()), "{boa}");
    }
    assert_eq!(conferir_segredo(&"ç".repeat(128), Tipo::Senha), Ok(()));
    for ruim in ["", "abc1234", "ççççççç", "abc\n12345", "abc\t12345"] {
        assert_eq!(
            conferir_segredo(ruim, Tipo::Senha),
            Err(Erro::SegredoFraco),
            "{ruim:?}"
        );
    }
    assert_eq!(
        conferir_segredo(&"ç".repeat(129), Tipo::Senha),
        Err(Erro::SegredoFraco)
    );
    // o que vale para a senha nao vale para o PIN
    assert_eq!(
        conferir_segredo("abc12345", Tipo::Pin),
        Err(Erro::SegredoFraco)
    );
}

#[test]
fn segredo_fraco_nao_cria_a_guarda() {
    let b = bancada();
    assert_eq!(
        b.guarda().criar("12345678", Tipo::Pin).map(|_| ()),
        Err(Erro::SegredoFraco)
    );
    assert_eq!(
        b.guarda().criar("curta", Tipo::Senha).map(|_| ()),
        Err(Erro::SegredoFraco)
    );
    assert!(!b.guarda().existe());
}

#[test]
fn o_custo_tem_piso_e_teto() {
    assert_eq!(Custo::novo(19_455, 2), Err(Erro::Custo));
    assert_eq!(Custo::novo(19_456, 1), Err(Erro::Custo));
    assert_eq!(Custo::novo(1_048_577, 2), Err(Erro::Custo));
    assert_eq!(Custo::novo(19_456, 65), Err(Erro::Custo));
    assert_eq!(Custo::novo(0, 0), Err(Erro::Custo));
    let piso = Custo::novo(19_456, 2).expect("piso");
    assert_eq!((piso.memoria_kib(), piso.voltas()), (19_456, 2));
    let teto = Custo::novo(1_048_576, 64).expect("teto");
    assert_eq!((teto.memoria_kib(), teto.voltas()), (1_048_576, 64));
    assert_eq!(
        Custo::novo(65_536, 3),
        Ok(Custo::PADRAO),
        "o padrao esta' dentro do aceito"
    );
}

// ---------------------------------------------------------------- erros e espera

#[test]
fn a_espera_comeca_no_quinto_erro_e_dobra_ate_o_teto() {
    assert_eq!(
        (ERROS_SEM_ESPERA, ESPERA_INICIAL_S, ESPERA_MAXIMA_S),
        (5, 30, 3600)
    );
    for erros in 0..5 {
        assert_eq!(espera_s(erros, AGORA, AGORA), 0, "{erros}");
    }
    let esperas = [
        (5, 30),
        (6, 60),
        (7, 120),
        (8, 240),
        (9, 480),
        (10, 960),
        (11, 1920),
        (12, 3600),
        (13, 3600),
        (21, 3600),
        (22, 3600),
        (1000, 3600),
        (u32::MAX, 3600),
    ];
    for (erros, espera) in esperas {
        assert_eq!(espera_s(erros, AGORA, AGORA), espera, "{erros}");
    }
    // o tempo que passou desconta; a fracao de segundo que falta conta como um segundo
    assert_eq!(espera_s(5, AGORA, AGORA + 1), 30);
    assert_eq!(espera_s(5, AGORA, AGORA + 1000), 29);
    assert_eq!(espera_s(5, AGORA, AGORA + 29_000), 1);
    assert_eq!(espera_s(5, AGORA, AGORA + 29_001), 1);
    assert_eq!(espera_s(5, AGORA, AGORA + 29_999), 1);
    assert_eq!(espera_s(5, AGORA, AGORA + 30_000), 0);
    assert_eq!(espera_s(5, AGORA, AGORA + 999_000), 0);
    assert_eq!(espera_s(6, AGORA, AGORA + 30_000), 30);
    assert_eq!(espera_s(12, AGORA, AGORA + 3_599_000), 1);
    // relogio que voltou: nenhum tempo passou
    assert_eq!(espera_s(5, AGORA, AGORA - 1), 30);
    assert_eq!(espera_s(5, AGORA, 0), 30);
    assert_eq!(espera_s(7, i64::MAX, i64::MIN), 120);
    assert_eq!(espera_s(5, i64::MIN, i64::MAX), 0);
}

#[test]
fn segredo_errado_conta_e_depois_do_quinto_a_tentativa_espera() {
    let (b, chave, _frase) = criada();
    for erros in 1..=4 {
        erra(&b, 1, AGORA);
        assert_eq!(
            situacao(&b, AGORA),
            Situacao {
                tipo: Tipo::Pin,
                erros,
                espera_s: 0,
                digitos: 8
            }
        );
    }
    erra(&b, 1, AGORA);
    assert_eq!(
        situacao(&b, AGORA),
        Situacao {
            tipo: Tipo::Pin,
            erros: 5,
            espera_s: 30,
            digitos: 8
        }
    );
    let json = b.json();
    assert_eq!(json["erros"], 5);
    assert_eq!(json["ultimo_erro_ms"], AGORA);

    // durante a espera nem o segredo certo e' conferido, e a tentativa nao conta
    assert_eq!(
        b.guarda().abrir(PIN, AGORA + 29_000).map(|c| *c.expor()),
        Err(Erro::Aguarde(1))
    );
    assert_eq!(
        b.guarda()
            .abrir(OUTRO_PIN, AGORA + 10_000)
            .map(|c| *c.expor()),
        Err(Erro::Aguarde(20))
    );
    assert_eq!(situacao(&b, AGORA + 29_000).erros, 5);
    assert_eq!(b.json()["ultimo_erro_ms"], AGORA);

    // passada a espera, o erro seguinte dobra a proxima
    erra(&b, 1, AGORA + 30_000);
    assert_eq!(
        situacao(&b, AGORA + 30_000),
        Situacao {
            tipo: Tipo::Pin,
            erros: 6,
            espera_s: 60,
            digitos: 8
        }
    );
    assert_eq!(
        b.guarda().abrir(PIN, AGORA + 89_999).map(|c| *c.expor()),
        Err(Erro::Aguarde(1))
    );

    // o acerto depois da espera zera a contagem
    assert_eq!(
        b.guarda().abrir(PIN, AGORA + 90_000).map(|c| *c.expor()),
        Ok(*chave.expor())
    );
    assert_eq!(
        situacao(&b, AGORA + 90_000),
        Situacao {
            tipo: Tipo::Pin,
            erros: 0,
            espera_s: 0,
            digitos: 8
        }
    );
    assert_eq!(b.json()["ultimo_erro_ms"], 0);
}

#[test]
fn o_acerto_antes_do_quinto_erro_zera_a_contagem() {
    let (b, chave, _frase) = criada();
    erra(&b, 4, AGORA);
    assert_eq!(
        b.guarda().abrir(PIN, AGORA).map(|c| *c.expor()),
        Ok(*chave.expor())
    );
    assert_eq!(situacao(&b, AGORA).erros, 0);
    // e a contagem recomeca do zero: mais quatro erros ainda nao esperam
    erra(&b, 4, AGORA);
    assert_eq!(situacao(&b, AGORA).espera_s, 0);
}

#[test]
fn relogio_que_voltou_recomeca_a_espera_em_vez_de_esperar_para_sempre() {
    let (b, chave, _frase) = criada();
    erra(&b, 5, AGORA);
    // o relogio do aparelho volta um dia: a espera inteira vale de novo, contada de agora
    let ontem = AGORA - 86_400_000;
    assert_eq!(
        b.guarda().abrir(PIN, ontem).map(|c| *c.expor()),
        Err(Erro::Aguarde(30))
    );
    assert_eq!(b.json()["ultimo_erro_ms"], ontem);
    assert_eq!(situacao(&b, ontem).erros, 5);
    assert_eq!(
        b.guarda().abrir(PIN, ontem + 29_000).map(|c| *c.expor()),
        Err(Erro::Aguarde(1))
    );
    assert_eq!(
        b.guarda().abrir(PIN, ontem + 30_000).map(|c| *c.expor()),
        Ok(*chave.expor())
    );
}

// ---------------------------------------------------------------- trocar o segredo

#[test]
fn trocar_o_segredo_mantem_a_chave_e_aposenta_o_antigo() {
    let (b, chave, _frase) = criada();
    // o novo e' conferido antes: segredo fraco nao gasta tentativa
    assert_eq!(
        b.guarda().trocar_segredo(PIN, "curta", Tipo::Senha, AGORA),
        Err(Erro::SegredoFraco)
    );
    assert_eq!(situacao(&b, AGORA).erros, 0);
    // o atual errado conta como qualquer erro
    assert_eq!(
        b.guarda()
            .trocar_segredo(OUTRO_PIN, SENHA, Tipo::Senha, AGORA),
        Err(Erro::SegredoErrado)
    );
    assert_eq!(situacao(&b, AGORA).erros, 1);
    assert_eq!(situacao(&b, AGORA).tipo, Tipo::Pin);

    assert_eq!(
        b.guarda().trocar_segredo(PIN, SENHA, Tipo::Senha, AGORA),
        Ok(())
    );
    assert_eq!(
        situacao(&b, AGORA),
        Situacao {
            tipo: Tipo::Senha,
            erros: 0,
            espera_s: 0,
            digitos: 0
        }
    );
    assert_eq!(
        b.guarda().abrir(PIN, AGORA).map(|c| *c.expor()),
        Err(Erro::SegredoErrado)
    );
    assert_eq!(
        b.guarda().abrir(SENHA, AGORA).map(|c| *c.expor()),
        Ok(*chave.expor())
    );
}

#[test]
fn trocar_o_segredo_tambem_espera() {
    let (b, _chave, _frase) = criada();
    erra(&b, 5, AGORA);
    assert_eq!(
        b.guarda().trocar_segredo(PIN, SENHA, Tipo::Senha, AGORA),
        Err(Erro::Aguarde(30))
    );
    assert_eq!(
        frase_nova(&b.guarda(), PIN).map(|_| ()),
        Err(Erro::Aguarde(30))
    );
    assert_eq!(situacao(&b, AGORA).tipo, Tipo::Pin);
}

// ---------------------------------------------------------------- frase de recuperacao

#[test]
fn a_frase_abre_grava_o_segredo_novo_e_zera_os_erros() {
    let (b, chave, frase) = criada();
    erra(&b, 5, AGORA);
    erra(&b, 1, AGORA + 30_000);
    assert_eq!(situacao(&b, AGORA + 30_000).espera_s, 60);

    // maiusculas, espacos a mais e quebras de linha nao atrapalham
    let digitada = format!(
        "  {} \n",
        frase.texto().to_uppercase().replace(' ', " \t  ")
    );
    let recuperada = b
        .guarda()
        .recuperar(&digitada, SENHA, Tipo::Senha)
        .expect("recuperar");
    assert_eq!(*recuperada.expor(), *chave.expor());
    assert_eq!(
        situacao(&b, AGORA),
        Situacao {
            tipo: Tipo::Senha,
            erros: 0,
            espera_s: 0,
            digitos: 0
        }
    );
    assert_eq!(b.json()["ultimo_erro_ms"], 0);
    assert_eq!(
        b.guarda().abrir(PIN, AGORA).map(|c| *c.expor()),
        Err(Erro::SegredoErrado)
    );
    assert_eq!(
        b.guarda().abrir(SENHA, AGORA).map(|c| *c.expor()),
        Ok(*chave.expor())
    );
    // colada de uma pagina ou de um documento, ela pode trazer caractere que ninguem ve
    let colada = format!(
        "\u{FEFF}{}\u{200B}",
        frase.texto().replace(' ', "\u{200B} ")
    );
    assert_eq!(
        b.guarda()
            .recuperar(&colada, SENHA, Tipo::Senha)
            .map(|c| *c.expor()),
        Ok(*chave.expor())
    );
    // a frase continua valendo para a proxima vez
    assert_eq!(
        b.guarda()
            .recuperar(frase.texto(), PIN, Tipo::Pin)
            .map(|c| *c.expor()),
        Ok(*chave.expor())
    );
}

#[test]
fn frase_que_nao_e_a_frase_e_recusada() {
    let (b, _chave, frase) = criada();
    let palavras: Vec<&str> = frase.texto().split(' ').collect();
    let sem_a_ultima = palavras[..23].join(" ");
    let com_uma_a_mais = format!("{} abacate", frase.texto());
    let mut trocada = palavras.clone();
    trocada[3] = if palavras[3] == "abacate" {
        "zumbido"
    } else {
        "abacate"
    };
    let trocada = trocada.join(" ");
    let mut fora_da_lista = palavras.clone();
    fora_da_lista[0] = "paralelepipedo";
    let fora_da_lista = fora_da_lista.join(" ");
    // a frase de outra guarda e' uma frase valida, mas nao abre esta
    let (_outra, _chave_da_outra, de_outra) = criada();

    for ruim in [
        "",
        "abacate",
        sem_a_ultima.as_str(),
        com_uma_a_mais.as_str(),
        trocada.as_str(),
        fora_da_lista.as_str(),
        de_outra.texto(),
    ] {
        assert_eq!(
            b.guarda()
                .recuperar(ruim, SENHA, Tipo::Senha)
                .map(|c| *c.expor()),
            Err(Erro::FraseErrada),
            "{}",
            ruim.len()
        );
    }
    // nada mudou: o segredo de antes continua abrindo
    assert_eq!(situacao(&b, AGORA).tipo, Tipo::Pin);
    assert!(b.guarda().abrir(PIN, AGORA).is_ok());

    // segredo novo fraco e' recusado antes de a frase ser conferida
    assert_eq!(
        b.guarda()
            .recuperar(frase.texto(), "12345678", Tipo::Pin)
            .map(|c| *c.expor()),
        Err(Erro::SegredoFraco)
    );
    assert_eq!(
        bancada()
            .guarda()
            .recuperar(frase.texto(), SENHA, Tipo::Senha)
            .map(|c| *c.expor()),
        Err(Erro::SemGuarda)
    );
}

/// O caminho inteiro da frase nova: sorteada, anotada e posta a valer.
fn frase_nova(guarda: &Guarda, segredo: &str) -> Result<Frase, Erro> {
    let frase = guarda.sortear_frase(segredo, AGORA)?;
    guarda.trocar_frase(segredo, frase.texto(), AGORA)?;
    Ok(frase)
}

/// Quem parou no meio da anotacao (bloqueou, voltou, o programa caiu) nao pode ficar sem frase nenhuma.
#[test]
fn a_frase_sorteada_so_vale_depois_de_trocada() {
    let (b, chave, antiga) = criada();
    let sorteada = b.guarda().sortear_frase(PIN, AGORA).expect("sortear");
    assert_eq!(
        b.guarda()
            .recuperar(sorteada.texto(), PIN, Tipo::Pin)
            .map(|c| *c.expor()),
        Err(Erro::FraseErrada)
    );
    assert_eq!(
        b.guarda()
            .recuperar(antiga.texto(), PIN, Tipo::Pin)
            .map(|c| *c.expor()),
        Ok(*chave.expor())
    );
    // a troca pede o segredo e uma frase de verdade; recusada, a antiga segue
    assert_eq!(
        b.guarda().trocar_frase(OUTRO_PIN, sorteada.texto(), AGORA),
        Err(Erro::SegredoErrado)
    );
    assert_eq!(
        b.guarda().trocar_frase(PIN, "abacate abaixo", AGORA),
        Err(Erro::FraseErrada)
    );
    assert!(b.guarda().recuperar(antiga.texto(), PIN, Tipo::Pin).is_ok());
    b.guarda()
        .trocar_frase(PIN, sorteada.texto(), AGORA)
        .expect("trocar");
    assert!(b
        .guarda()
        .recuperar(sorteada.texto(), PIN, Tipo::Pin)
        .is_ok());
    assert_eq!(
        b.guarda()
            .recuperar(antiga.texto(), PIN, Tipo::Pin)
            .map(|c| *c.expor()),
        Err(Erro::FraseErrada)
    );
}

#[test]
fn a_frase_nova_aposenta_a_anterior() {
    let (b, chave, primeira) = criada();
    assert_eq!(
        frase_nova(&b.guarda(), OUTRO_PIN).map(|_| ()),
        Err(Erro::SegredoErrado)
    );
    assert_eq!(situacao(&b, AGORA).erros, 1);
    let segunda = frase_nova(&b.guarda(), PIN).expect("nova frase");
    assert_eq!(situacao(&b, AGORA).erros, 0);
    assert_ne!(primeira.texto(), segunda.texto());
    assert_eq!(segunda.texto().split(' ').count(), 24);
    assert_eq!(
        b.guarda()
            .recuperar(primeira.texto(), SENHA, Tipo::Senha)
            .map(|c| *c.expor()),
        Err(Erro::FraseErrada)
    );
    // o segredo nao mudou com a frase nova
    assert_eq!(
        b.guarda().abrir(PIN, AGORA).map(|c| *c.expor()),
        Ok(*chave.expor())
    );
    assert_eq!(
        b.guarda()
            .recuperar(segunda.texto(), SENHA, Tipo::Senha)
            .map(|c| *c.expor()),
        Ok(*chave.expor())
    );
}

/// A pasta que nao deixa ser lida recusa a sincronizacao, e o arquivo dentro dela troca de nome do mesmo jeito: a frase
/// nova ja' e' a que abre, e quem pediu tem de receber.
#[cfg(unix)]
#[test]
fn a_frase_nova_e_entregue_mesmo_com_a_pasta_sem_sincronizar() {
    use std::os::unix::fs::PermissionsExt;
    let (b, chave, antiga) = criada();
    let permitir = |modo: u32| {
        std::fs::set_permissions(b.pasta.path(), std::fs::Permissions::from_mode(modo))
            .expect("permissao da pasta");
    };
    permitir(0o300);
    // o administrador le a pasta de qualquer jeito: ali a falha nao acontece e nao ha' o que provar
    let recusa = std::fs::File::open(b.pasta.path()).is_err();
    let nova = frase_nova(&b.guarda(), PIN);
    permitir(0o700);
    if !recusa {
        eprintln!("a pasta foi lida sem permissao: o teste nao provou nada");
        return;
    }
    let nova = nova.expect("a frase nova");
    assert_ne!(nova.texto(), antiga.texto());
    let aberta = b
        .guarda()
        .recuperar(nova.texto(), OUTRO_PIN, Tipo::Pin)
        .expect("a frase nova abre");
    assert_eq!(*aberta.expor(), *chave.expor());
}

#[test]
fn guarda_que_nao_da_para_ler_nao_e_guarda_ausente() {
    let b = bancada();
    // sem o arquivo: nao ha guarda
    assert_eq!(
        b.guarda().abrir(PIN, AGORA).map(|c| *c.expor()),
        Err(Erro::SemGuarda)
    );
    // uma pasta no lugar do arquivo: a leitura falha, e a falha nao se passa por guarda ausente
    std::fs::create_dir(b.arquivo()).expect("pasta");
    let erro = b
        .guarda()
        .abrir(PIN, AGORA)
        .map(|c| *c.expor())
        .expect_err("tem de falhar");
    assert!(matches!(erro, Erro::Arquivo(_)), "{erro:?}");
}

#[test]
fn palavra_evitada_nao_e_sugerida_nem_sorteada() {
    for palavra in EVITADAS {
        assert_eq!(completar(palavra, 5), NENHUMA, "{palavra}");
    }
    // as vizinhas continuam na lista
    assert_eq!(completar("mam", 5), ["mamoeiro", "mamute"]);
    assert_eq!(completar("mot", 5), ["motim", "moto", "motriz"]);
    assert_eq!(completar("vib", 5), NENHUMA);

    // amostra: nenhuma frase sorteada traz palavra evitada
    let (b, _, primeira) = criada();
    let mut frases = vec![primeira];
    for _ in 0..7 {
        frases.push(frase_nova(&b.guarda(), PIN).expect("frase nova"));
    }
    for frase in &frases {
        for palavra in frase.texto().split(' ') {
            assert!(!EVITADAS.contains(&palavra), "{palavra}");
        }
    }
}

#[test]
fn completar_acha_as_palavras_da_lista_pelo_comeco() {
    assert_eq!(
        completar("aba", 10),
        ["abacate", "abaixo", "abalar", "abater"]
    );
    assert_eq!(completar("aba", 2), ["abacate", "abaixo"]);
    assert_eq!(completar("aba", 0), NENHUMA);
    assert_eq!(completar("  ABAC ", 5), ["abacate"]);
    assert_eq!(completar("zumbido", 5), ["zumbido"]);
    assert_eq!(completar("sol", 5), ["solda", "soletrar", "solteiro"]);
    assert_eq!(completar("", 5), NENHUMA);
    assert_eq!(completar("   ", 5), NENHUMA);
    assert_eq!(completar("zz", 5), NENHUMA);
    assert_eq!(completar("a", 3).len(), 3);
}

// ---------------------------------------------------------------- o formato do arquivo

fn de_hex(texto: &str) -> Vec<u8> {
    (0..texto.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&texto[i..i + 2], 16).expect("hex"))
        .collect()
}

/// Abre um embrulho do arquivo pelas bibliotecas da cifra, sem passar pela guarda: Argon2id (versao 0x13, uma
/// faixa, 32 bytes) com o custo e o sal gravados, e AES-256-GCM com o nonce gravado e os dados associados pedidos.
fn abrir_por_fora(
    embrulho: &serde_json::Value,
    segredo: &[u8],
    associados: &[u8],
) -> Option<Vec<u8>> {
    use aes_gcm::aead::{Aead, KeyInit, Payload};
    let numero =
        |campo: &str| u32::try_from(embrulho[campo].as_u64().expect("numero")).expect("u32");
    let texto = |campo: &str| de_hex(embrulho[campo].as_str().expect("texto"));
    let parametros =
        argon2::Params::new(numero("memoria_kib"), numero("voltas"), 1, Some(32)).expect("custo");
    let mut derivada = [0u8; 32];
    argon2::Argon2::new(
        argon2::Algorithm::Argon2id,
        argon2::Version::V0x13,
        parametros,
    )
    .hash_password_into(segredo, &texto("sal"), &mut derivada)
    .expect("derivar");
    let nonce: [u8; 12] = texto("nonce").try_into().expect("nonce");
    aes_gcm::Aes256Gcm::new(&aes_gcm::Key::<aes_gcm::Aes256Gcm>::from(derivada))
        .decrypt(
            &aes_gcm::Nonce::from(nonce),
            Payload {
                msg: &texto("chave"),
                aad: associados,
            },
        )
        .ok()
}

#[test]
fn cada_embrulho_so_abre_com_os_dados_associados_do_lugar_dele() {
    let (b, chave, frase) = criada();
    let json = b.json();
    let a_chave = Some(chave.expor().to_vec());
    let do_segredo: &[u8] = b"gaiafin guarda v1 segredo";
    let da_frase: &[u8] = b"gaiafin guarda v1 frase";

    let pin = PIN.as_bytes();
    assert_eq!(abrir_por_fora(&json["segredo"], pin, do_segredo), a_chave);
    assert_eq!(abrir_por_fora(&json["segredo"], pin, da_frase), None);
    assert_eq!(abrir_por_fora(&json["segredo"], pin, b""), None);
    assert_eq!(
        abrir_por_fora(&json["segredo"], OUTRO_PIN.as_bytes(), do_segredo),
        None
    );

    // o que embrulha pela frase sao os 32 bytes que as 24 palavras escrevem
    let palavras = bip39::Mnemonic::parse_in_normalized(bip39::Language::Portuguese, frase.texto())
        .expect("frase");
    let (bytes, tamanho) = palavras.to_entropy_array();
    assert_eq!(tamanho, 32);
    let semente = &bytes[..32];
    assert_eq!(abrir_por_fora(&json["frase"], semente, da_frase), a_chave);
    assert_eq!(abrir_por_fora(&json["frase"], semente, do_segredo), None);
    assert_eq!(abrir_por_fora(&json["frase"], semente, b""), None);
    assert_eq!(abrir_por_fora(&json["frase"], pin, da_frase), None);
}

// ---------------------------------------------------------------- arquivo estragado ou mexido

#[test]
fn um_embrulho_nao_vale_no_lugar_do_outro() {
    let (b, _chave, frase) = criada();
    let mut json = b.json();
    let segredo = json["segredo"].take();
    json["segredo"] = json["frase"].take();
    json["frase"] = segredo;
    b.gravar_json(&json);
    assert_eq!(
        b.guarda().abrir(PIN, AGORA).map(|c| *c.expor()),
        Err(Erro::SegredoErrado)
    );
    assert_eq!(
        b.guarda()
            .recuperar(frase.texto(), SENHA, Tipo::Senha)
            .map(|c| *c.expor()),
        Err(Erro::FraseErrada)
    );
}

#[test]
fn embrulho_mexido_nao_abre() {
    for campo in ["chave", "nonce", "sal"] {
        let (b, _chave, _frase) = criada();
        let mut json = b.json();
        let antigo = json["segredo"][campo].as_str().expect("texto").to_string();
        // troca o primeiro digito por outro digito valido
        let primeiro = if antigo.starts_with('0') { "1" } else { "0" };
        json["segredo"][campo] = format!("{primeiro}{}", &antigo[1..]).into();
        b.gravar_json(&json);
        assert_eq!(
            b.guarda().abrir(PIN, AGORA).map(|c| *c.expor()),
            Err(Erro::SegredoErrado),
            "{campo}"
        );
    }
    // custo diferente do que embrulhou deriva outra chave
    let (b, _chave, _frase) = criada();
    let mut json = b.json();
    json["segredo"]["voltas"] = 3.into();
    b.gravar_json(&json);
    assert_eq!(
        b.guarda().abrir(PIN, AGORA).map(|c| *c.expor()),
        Err(Erro::SegredoErrado)
    );
}

#[test]
fn arquivo_estragado_e_ilegivel_e_nao_pede_memoria_sem_fim() {
    let (b, _chave, _frase) = criada();
    let inteiro = b.json();
    let estragos: [(&str, serde_json::Value); 10] = [
        ("versao", 0.into()),
        ("tipo", "digital".into()),
        ("erros", (-1).into()),
        ("segredo", serde_json::Value::Null),
        ("segredo.sal", "abc".into()),
        ("segredo.nonce", "zz".repeat(12).into()),
        ("segredo.chave", "0".repeat(95).into()),
        ("segredo.chave", "AB".repeat(48).into()),
        ("segredo.memoria_kib", 1_048_577.into()),
        ("segredo.voltas", 65.into()),
    ];
    for (campo, valor) in estragos {
        let mut json = inteiro.clone();
        match campo.split_once('.') {
            Some((lugar, dentro)) => json[lugar][dentro] = valor.clone(),
            None => json[campo] = valor.clone(),
        }
        b.gravar_json(&json);
        assert_eq!(
            b.guarda().abrir(PIN, AGORA).map(|c| *c.expor()),
            Err(Erro::GuardaIlegivel),
            "{campo} = {valor}"
        );
    }
    // custo que a conta aceitaria, mas abaixo do piso que a guarda grava, tambem e' arquivo estragado
    for (campo, valor) in [("memoria_kib", 19_455), ("voltas", 1)] {
        let mut json = inteiro.clone();
        json["segredo"][campo] = valor.into();
        b.gravar_json(&json);
        assert_eq!(
            b.guarda().abrir(PIN, AGORA).map(|c| *c.expor()),
            Err(Erro::GuardaIlegivel),
            "{campo} = {valor}"
        );
    }
    // custo abaixo do que a conta aceita tambem e' arquivo estragado
    let mut json = inteiro.clone();
    json["segredo"]["memoria_kib"] = 4.into();
    b.gravar_json(&json);
    assert_eq!(
        b.guarda().abrir(PIN, AGORA).map(|c| *c.expor()),
        Err(Erro::GuardaIlegivel)
    );
    let mut json = inteiro.clone();
    json["segredo"]["voltas"] = 0.into();
    b.gravar_json(&json);
    assert_eq!(
        b.guarda().abrir(PIN, AGORA).map(|c| *c.expor()),
        Err(Erro::GuardaIlegivel)
    );

    std::fs::write(b.arquivo(), b"isto nao e' a guarda").expect("gravar");
    assert_eq!(b.guarda().situacao(AGORA), Err(Erro::GuardaIlegivel));
    assert_eq!(
        b.guarda().abrir(PIN, AGORA).map(|c| *c.expor()),
        Err(Erro::GuardaIlegivel)
    );
    assert_eq!(
        b.guarda().trocar_segredo(PIN, SENHA, Tipo::Senha, AGORA),
        Err(Erro::GuardaIlegivel)
    );

    // o arquivo inteiro de volta: abre como antes
    b.gravar_json(&inteiro);
    assert!(b.guarda().abrir(PIN, AGORA).is_ok());
}

#[test]
fn a_guarda_de_um_programa_mais_novo_pede_para_atualizar() {
    let b = bancada();
    b.guarda().criar(PIN, Tipo::Pin).expect("criar");
    let inteiro = b.json();
    // o formato novo pode ate' ter outra forma: a versao se le antes do resto
    for json in [
        {
            let mut json = inteiro.clone();
            json["versao"] = 2.into();
            json
        },
        serde_json::json!({"versao": 9, "outro_formato": true}),
    ] {
        b.gravar_json(&json);
        assert_eq!(b.guarda().situacao(AGORA), Err(Erro::VersaoMaisNova));
        assert_eq!(
            b.guarda().abrir(PIN, AGORA).map(|c| *c.expor()),
            Err(Erro::VersaoMaisNova)
        );
        assert_eq!(
            b.json(),
            json,
            "o arquivo do programa novo fica como estava"
        );
    }
    // versao que nunca existiu e' arquivo estragado
    let mut json = inteiro;
    json["versao"] = 0.into();
    b.gravar_json(&json);
    assert_eq!(b.guarda().situacao(AGORA), Err(Erro::GuardaIlegivel));
}

#[test]
fn o_campo_que_um_programa_mais_novo_pos_sobrevive_a_cada_gravacao() {
    let b = bancada();
    b.guarda().criar(PIN, Tipo::Pin).expect("criar");
    let mut json = b.json();
    json["campo_novo"] = serde_json::json!({"a": [1, 2], "b": "x"});
    json["segredo"]["dentro"] = 5.into();
    b.gravar_json(&json);
    // errar, acertar e trocar o PIN regravam o arquivo inteiro
    assert!(b.guarda().abrir(OUTRO_PIN, AGORA).is_err());
    assert!(b.guarda().abrir(PIN, AGORA).is_ok());
    assert_eq!(b.json()["segredo"]["dentro"], 5);
    b.guarda()
        .trocar_segredo(PIN, OUTRO_PIN, Tipo::Pin, AGORA)
        .expect("trocar");
    assert_eq!(b.json()["campo_novo"], json["campo_novo"]);
}

#[test]
fn cada_erro_da_guarda_tem_o_seu_codigo() {
    let codigos = [
        (Erro::SegredoErrado, "guarda.segredo_errado"),
        (Erro::FraseErrada, "guarda.frase_errada"),
        (Erro::Aguarde(30), "guarda.aguarde"),
        (Erro::SegredoFraco, "guarda.segredo_fraco"),
        (Erro::Custo, "guarda.custo"),
        (Erro::GuardaJaExiste, "guarda.ja_existe"),
        (Erro::SemGuarda, "guarda.ausente"),
        (Erro::GuardaIlegivel, "guarda.ilegivel"),
    ];
    for (erro, codigo) in codigos {
        assert_eq!(erro.codigo(), codigo);
        assert!(!erro.to_string().is_empty());
    }
    // a espera aparece no texto do erro, e so' ela
    assert_eq!(Erro::Aguarde(45).to_string(), "erros demais: aguarde 45 s");
}

// ---------------------------------------------------------------- chamadas ao mesmo tempo

/// Roda a tarefa em `n` linhas de execucao soltas juntas por uma barreira e devolve o que cada uma devolveu, na
/// ordem do indice. E' o duplo toque, a biometria junto com o PIN, dois programas na mesma pasta.
fn juntas<T: Send + 'static>(
    n: usize,
    tarefa: impl Fn(usize) -> T + Send + Sync + 'static,
) -> Vec<T> {
    let barreira = Arc::new(Barrier::new(n));
    let tarefa = Arc::new(tarefa);
    let filhas: Vec<_> = (0..n)
        .map(|i| {
            let barreira = Arc::clone(&barreira);
            let tarefa = Arc::clone(&tarefa);
            std::thread::spawn(move || {
                barreira.wait();
                tarefa(i)
            })
        })
        .collect();
    filhas
        .into_iter()
        .map(|f| f.join().expect("linha de execucao"))
        .collect()
}

#[test]
fn criar_ao_mesmo_tempo_deixa_uma_guarda_so_e_ela_abre_com_a_chave_devolvida() {
    for _ in 0..3 {
        let b = bancada();
        let g = b.guarda();
        let criadas = juntas(4, move |_| {
            g.criar(PIN, Tipo::Pin).map(|(chave, _)| *chave.expor())
        });
        let chaves: Vec<[u8; 32]> = criadas
            .iter()
            .filter_map(|c| c.as_ref().ok().copied())
            .collect();
        assert_eq!(chaves.len(), 1, "{criadas:?}");
        assert!(criadas
            .iter()
            .all(|c| c.is_ok() || *c == Err(Erro::GuardaJaExiste)));
        assert_eq!(
            b.guarda().abrir(PIN, AGORA).map(|c| *c.expor()),
            Ok(chaves[0])
        );
    }
}

#[test]
fn erros_ao_mesmo_tempo_contam_um_por_um() {
    let (b, _, _) = criada();
    let n = ERROS_SEM_ESPERA - 1;
    for _ in 0..3 {
        let g = b.guarda();
        let tentativas = juntas(n as usize, move |_| {
            g.abrir(OUTRO_PIN, AGORA).map(|c| *c.expor())
        });
        assert!(tentativas.iter().all(|t| *t == Err(Erro::SegredoErrado)));
        assert_eq!(situacao(&b, AGORA).erros, n);
        // o acerto zera para a proxima rodada
        assert!(b.guarda().abrir(PIN, AGORA).is_ok());
    }
}

#[test]
fn tentativas_ao_mesmo_tempo_nao_estragam_o_arquivo() {
    let (b, chave, _) = criada();
    let esperada = *chave.expor();
    for _ in 0..3 {
        let g = b.guarda();
        let tentativas = juntas(8, move |i| {
            let segredo = if i % 2 == 0 { PIN } else { OUTRO_PIN };
            g.abrir(segredo, AGORA).map(|c| *c.expor())
        });
        for (i, t) in tentativas.iter().enumerate() {
            let certo = if i % 2 == 0 {
                Ok(esperada)
            } else {
                Err(Erro::SegredoErrado)
            };
            assert_eq!(*t, certo, "tentativa {i}");
        }
        assert!(b.guarda().abrir(PIN, AGORA).is_ok());
    }
}

#[test]
fn a_frase_nova_vale_mesmo_com_tentativas_ao_mesmo_tempo() {
    let (b, chave, _) = criada();
    for _ in 0..3 {
        let g = b.guarda();
        let feitas = juntas(4, move |i| {
            if i == 0 {
                frase_nova(&g, PIN).map(|f| Some(f.texto().to_string()))
            } else {
                g.abrir(PIN, AGORA).map(|_| None)
            }
        });
        let frase = feitas
            .into_iter()
            .find_map(|f| f.expect("abre"))
            .expect("a frase nova");
        assert_eq!(
            b.guarda()
                .recuperar(&frase, PIN, Tipo::Pin)
                .map(|c| *c.expor()),
            Ok(*chave.expor())
        );
    }
}

// ---------------------------------------------------------------- tamanho do PIN

#[test]
fn a_situacao_diz_os_digitos_do_pin_e_a_guarda_antiga_e_de_seis() {
    let (b, chave, _frase) = criada();
    assert_eq!(situacao(&b, AGORA).digitos, 8);
    assert_eq!(b.json()["digitos"], 8);

    // guarda de antes do campo: o aplicativo so' criava PIN de 6, e ele continua abrindo
    let mut json = b.json();
    json.as_object_mut().expect("objeto").remove("digitos");
    b.gravar_json(&json);
    assert_eq!(PIN_ANTIGO, 6);
    assert_eq!(situacao(&b, AGORA).digitos, PIN_ANTIGO);
    assert_eq!(
        b.guarda().abrir(PIN, AGORA).map(|c| *c.expor()),
        Ok(*chave.expor())
    );

    // trocar para senha: zero digitos e o campo sai do arquivo; voltar para um PIN de 10 anota 10
    b.guarda()
        .trocar_segredo(PIN, SENHA, Tipo::Senha, AGORA)
        .expect("trocar");
    assert_eq!(situacao(&b, AGORA).digitos, 0);
    assert!(b.json().get("digitos").is_none());
    b.guarda()
        .trocar_segredo(SENHA, "2804179351", Tipo::Pin, AGORA)
        .expect("trocar");
    assert_eq!(situacao(&b, AGORA).digitos, 10);
}
