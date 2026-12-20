// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! O registro de operacoes: toda escrita vira uma operacao, e as operacoes refazem o banco em outro aparelho.

mod comum;

use comum::{
    bancada, c, campos_da_conta, campos_do_lancamento, categoria, conta, dia, espaco,
    id_que_nao_existe, lancamento, relogio_de_teste, transferencia, Bancada,
};
use fin_core::banco::Banco;
use fin_core::tipos::{
    Campos, CamposConta, CamposEspaco, CamposLancamento, Categoria, Conta, Espaco, Id, Lancamento,
    Mudanca, Operacao, Relogio, TipoEspaco, Transferencia,
};
use fin_core::{Erro, TOLERANCIA_DO_RELOGIO_MS};
use std::sync::atomic::{AtomicUsize, Ordering};

fn inicio() -> fin_core::tipos::Data {
    dia("1900-01-01")
}

fn fim() -> fin_core::tipos::Data {
    dia("2999-12-31")
}

/// Um historico com todo tipo de registro e de mudanca. Devolve o espaco e as duas contas.
fn historico(banco: &mut Banco) -> (Id, Id, Id) {
    let casa = espaco(banco, "Casa");
    let carteira = conta(banco, casa.id, "Carteira");
    let reserva: Conta = banco
        .criar(
            casa.id,
            CamposConta {
                saldo_inicial: Some(c(100_000)),
                ..campos_da_conta("Reserva")
            },
        )
        .expect("conta");
    let mercado = categoria(banco, casa.id, "Mercado", None);
    let feira = categoria(banco, casa.id, "Feira", Some(mercado.id));
    let compra = lancamento(banco, casa.id, carteira.id, -8490, "2026-12-10");
    lancamento(banco, casa.id, reserva.id, 250_000, "2026-12-05");
    banco
        .alterar(
            compra.id,
            CamposLancamento {
                categoria: Some(Some(feira.id)),
                descricao: Some("feira de sabado".to_string()),
                ..Default::default()
            },
        )
        .expect("alterar");
    let saque = transferencia(
        banco,
        casa.id,
        reserva.id,
        carteira.id,
        30_000,
        "2026-12-12",
    );
    let engano = lancamento(banco, casa.id, carteira.id, -1, "2026-12-13");
    banco.excluir::<Lancamento>(engano.id).expect("excluir");
    banco.excluir::<Transferencia>(saque.id).expect("excluir");
    banco
        .restaurar::<Transferencia>(saque.id)
        .expect("restaurar");
    banco
        .alterar(
            compra.id,
            CamposLancamento {
                categoria: Some(None),
                ..Default::default()
            },
        )
        .expect("alterar");
    let vazio = espaco(banco, "Vazio");
    banco.excluir::<Espaco>(vazio.id).expect("excluir");
    (casa.id, carteira.id, reserva.id)
}

/// Tudo o que as leituras mostram de um banco, para comparar dois bancos.
fn retrato(banco: &Banco, espaco: Id, contas: [Id; 2]) -> String {
    format!(
        "{:?}\n{:?}\n{:?}\n{:?}\n{:?}\n{:?}\n{:?}\n{:?}",
        banco.espacos().expect("espacos"),
        banco.contas(espaco).expect("contas"),
        banco.categorias(espaco).expect("categorias"),
        banco
            .lancamentos(espaco, inicio(), fim())
            .expect("lancamentos"),
        banco
            .transferencias(espaco, inicio(), fim())
            .expect("transferencias"),
        banco.saldo(contas[0], None).expect("saldo"),
        banco.saldo(contas[1], None).expect("saldo"),
        banco.totais(espaco, inicio(), fim()).expect("totais"),
    )
}

// ---------------------------------------------------------------- escrever

#[test]
fn cada_escrita_e_uma_operacao_deste_aparelho_em_ordem() {
    let mut b = bancada();
    let banco = &mut b.banco;
    assert!(banco.operacoes().expect("operacoes").is_empty());
    let aparelho = banco.aparelho().expect("aparelho");

    let casa = banco
        .criar_espaco(CamposEspaco {
            nome: Some("  Casa ".to_string()),
            tipo: Some(TipoEspaco::Casa),
            excluido: None,
        })
        .expect("espaco");
    let carteira = conta(banco, casa.id, "Carteira");
    let compra = lancamento(banco, casa.id, carteira.id, -8490, "2026-12-14");
    let so_a_descricao = CamposLancamento {
        descricao: Some("mercado".to_string()),
        ..Default::default()
    };
    banco
        .alterar(compra.id, so_a_descricao.clone())
        .expect("alterar");
    banco.excluir::<Lancamento>(compra.id).expect("excluir");
    banco.restaurar::<Lancamento>(compra.id).expect("restaurar");

    let operacoes = banco.operacoes().expect("operacoes");
    assert_eq!(operacoes.len(), 6);
    let seqs: Vec<i64> = operacoes.iter().map(|o| o.seq).collect();
    assert_eq!(seqs, [1, 2, 3, 4, 5, 6]);
    assert!(operacoes.iter().all(|o| o.aparelho == aparelho));
    assert!(operacoes.iter().all(|o| o.espaco == casa.id));
    assert!(
        operacoes.windows(2).all(|j| j[0].relogio < j[1].relogio),
        "o relogio das operacoes nao e' crescente"
    );
    let alvos: Vec<Id> = operacoes.iter().map(|o| o.alvo).collect();
    assert_eq!(
        alvos,
        [
            casa.id,
            carteira.id,
            compra.id,
            compra.id,
            compra.id,
            compra.id
        ]
    );
    // a operacao leva os campos como foram gravados (o nome ja' sem os espacos) e so' os que mudaram
    assert_eq!(
        operacoes[0].mudanca,
        Mudanca::Espaco(CamposEspaco {
            nome: Some("Casa".to_string()),
            tipo: Some(TipoEspaco::Casa),
            excluido: None,
        })
    );
    assert_eq!(
        operacoes[1].mudanca,
        Mudanca::Conta(campos_da_conta("Carteira"))
    );
    assert_eq!(
        operacoes[2].mudanca,
        Mudanca::Lancamento(campos_do_lancamento(carteira.id, -8490, "2026-12-14"))
    );
    assert_eq!(operacoes[3].mudanca, Mudanca::Lancamento(so_a_descricao));
    assert_eq!(
        operacoes[4].mudanca,
        CamposLancamento::so_a_marca(true).mudanca()
    );
    assert_eq!(
        operacoes[5].mudanca,
        CamposLancamento::so_a_marca(false).mudanca()
    );
    // a hora do registro e' a do relogio da operacao
    assert_eq!(operacoes[0].relogio.instante(), casa.criado_em);
    let agora: Lancamento = banco.obter(compra.id).expect("obter");
    assert_eq!(operacoes[2].relogio.instante(), agora.criado_em);
    assert_eq!(operacoes[5].relogio.instante(), agora.alterado_em);
}

#[test]
fn escrita_recusada_nao_deixa_operacao_nem_muda_o_banco() {
    let mut b = bancada();
    let banco = &mut b.banco;
    let (casa, carteira, reserva) = historico(banco);
    let antes = retrato(banco, casa, [carteira, reserva]);
    let operacoes = banco.operacoes().expect("operacoes");

    assert_eq!(
        banco.criar(casa, campos_do_lancamento(carteira, 0, "2026-12-14")),
        Err(Erro::Invalido(fin_core::tipos::Invalido::ValorZero))
    );
    assert_eq!(
        banco.criar(
            casa,
            campos_do_lancamento(id_que_nao_existe(), -100, "2026-12-14")
        ),
        Err(Erro::Referencia)
    );
    assert_eq!(banco.excluir::<Conta>(carteira), Err(Erro::EmUso));
    assert_eq!(
        banco.restaurar::<Conta>(id_que_nao_existe()),
        Err(Erro::NaoEncontrado)
    );

    assert_eq!(banco.operacoes().expect("operacoes"), operacoes);
    assert_eq!(retrato(banco, casa, [carteira, reserva]), antes);
}

fn parado() -> i64 {
    1000
}

/// O relogio dos testes parado seis horas antes do inicio deles.
fn horas_atras() -> i64 {
    static PARADO: std::sync::OnceLock<i64> = std::sync::OnceLock::new();
    *PARADO.get_or_init(|| relogio_de_teste() - 6 * 60 * 60 * 1000)
}

#[test]
fn com_o_relogio_do_aparelho_parado_a_ordem_se_mantem() {
    let mut b = bancada();
    b.banco = b.banco.com_relogio(parado);
    let banco = &mut b.banco;
    let criados: Vec<Espaco> = (0..40)
        .map(|i| espaco(banco, &format!("Espaco {i}")))
        .collect();

    let operacoes = banco.operacoes().expect("operacoes");
    let relogios: Vec<Relogio> = operacoes.iter().map(|o| o.relogio).collect();
    let esperados: Vec<Relogio> = (0..40).map(|i| Relogio::novo(1000, i)).collect();
    assert_eq!(relogios, esperados);
    // os identificadores e a lista seguem a ordem de criacao, mesmo no mesmo milissegundo
    assert!(criados.windows(2).all(|j| j[0].id < j[1].id));
    assert_eq!(banco.espacos().expect("listar"), criados);
    assert!(criados.iter().all(|e| e.criado_em.ms() == 1000));
}

static PASSO_DO_ATRASADO: AtomicUsize = AtomicUsize::new(0);

/// Um relogio que anda para tras: 5000, 3000, 3000, 9000 e fica.
fn atrasado() -> i64 {
    const HORAS: [i64; 4] = [5000, 3000, 3000, 9000];
    let passo = PASSO_DO_ATRASADO.fetch_add(1, Ordering::SeqCst);
    HORAS[passo.min(HORAS.len() - 1)]
}

#[test]
fn com_o_relogio_do_aparelho_atrasando_a_ordem_se_mantem() {
    let mut b = bancada();
    b.banco = b.banco.com_relogio(atrasado);
    let banco = &mut b.banco;
    let casa = espaco(banco, "Casa");
    let renomeado: Espaco = banco
        .alterar(
            casa.id,
            CamposEspaco {
                nome: Some("Casa nova".to_string()),
                ..Default::default()
            },
        )
        .expect("alterar");
    let carteira = conta(banco, casa.id, "Carteira");
    let depois = conta(banco, casa.id, "Depois");

    let relogios: Vec<Relogio> = banco
        .operacoes()
        .expect("operacoes")
        .iter()
        .map(|o| o.relogio)
        .collect();
    assert_eq!(
        relogios,
        [
            Relogio::novo(5000, 0),
            Relogio::novo(5000, 1),
            Relogio::novo(5000, 2),
            Relogio::novo(9000, 0)
        ]
    );
    // a hora gravada no registro nunca volta
    assert_eq!(casa.criado_em.ms(), 5000);
    assert_eq!(renomeado.criado_em.ms(), 5000);
    assert_eq!(renomeado.alterado_em.ms(), 5000);
    assert_eq!(carteira.criado_em.ms(), 5000);
    assert_eq!(depois.criado_em.ms(), 9000);
    assert!(casa.id < carteira.id && carteira.id < depois.id);
}

#[test]
fn o_aparelho_e_o_mesmo_a_cada_abertura_e_diferente_em_cada_banco() {
    let b = bancada();
    let outro = bancada();
    let aparelho = b.banco.aparelho().expect("aparelho");
    assert_ne!(aparelho, outro.banco.aparelho().expect("aparelho"));
    let b = b.reabrir();
    assert_eq!(b.banco.aparelho().expect("aparelho"), aparelho);
}

// ---------------------------------------------------------------- refazer em outro aparelho

#[test]
fn as_operacoes_refazem_o_banco_em_outro_aparelho() {
    let mut origem = bancada();
    let (casa, carteira, reserva) = historico(&mut origem.banco);
    let operacoes = origem.banco.operacoes().expect("operacoes");
    assert_eq!(operacoes.len(), 16);

    let mut destino = bancada();
    assert_eq!(destino.banco.receber(&operacoes), Ok(16));
    assert_eq!(
        retrato(&destino.banco, casa, [carteira, reserva]),
        retrato(&origem.banco, casa, [carteira, reserva])
    );
    assert_eq!(destino.banco.operacoes().expect("operacoes"), operacoes);
    // o saldo confere com a conta feita a mao: 1000,00 + 2500,00 - 300,00 e 0 - 84,90 + 300,00
    assert_eq!(destino.banco.saldo(reserva, None), Ok(c(320_000)));
    assert_eq!(destino.banco.saldo(carteira, None), Ok(c(21_510)));

    // receber de novo nao muda nada
    assert_eq!(destino.banco.receber(&operacoes), Ok(0));
    assert_eq!(destino.banco.operacoes().expect("operacoes"), operacoes);
    assert_eq!(
        retrato(&destino.banco, casa, [carteira, reserva]),
        retrato(&origem.banco, casa, [carteira, reserva])
    );

    // sobrevive a fechar e abrir
    let destino = destino.reabrir();
    assert_eq!(
        retrato(&destino.banco, casa, [carteira, reserva]),
        retrato(&origem.banco, casa, [carteira, reserva])
    );
}

#[test]
fn receber_em_partes_so_conta_as_operacoes_novas() {
    let mut origem = bancada();
    let (casa, carteira, reserva) = historico(&mut origem.banco);
    let operacoes = origem.banco.operacoes().expect("operacoes");

    let mut destino = bancada();
    assert_eq!(destino.banco.receber(&operacoes[..5]), Ok(5));
    assert_eq!(destino.banco.receber(&operacoes[..9]), Ok(4));
    assert_eq!(destino.banco.receber(&operacoes), Ok(7));
    assert_eq!(destino.banco.receber(&[]), Ok(0));
    assert_eq!(
        retrato(&destino.banco, casa, [carteira, reserva]),
        retrato(&origem.banco, casa, [carteira, reserva])
    );
}

#[test]
fn depois_de_receber_a_escrita_local_fica_depois_de_tudo() {
    let mut origem = bancada();
    let (casa, carteira, _) = historico(&mut origem.banco);
    let operacoes = origem.banco.operacoes().expect("operacoes");
    let ultima = operacoes.last().expect("ha' operacoes").relogio;

    // o destino com o relogio parado em 1970 recusa: aceitar prenderia o relogio dele num futuro que, para ele,
    // esta' a 56 anos (o aparelho com a hora zerada tem de acertar a hora antes de receber)
    let mut zerado = bancada();
    zerado.banco = zerado.banco.com_relogio(parado);
    assert_eq!(zerado.banco.receber(&operacoes), Err(Erro::RelogioAdiante));

    // o destino tem o relogio parado algumas horas atras, dentro da folga
    let mut destino = bancada();
    destino.banco = destino.banco.com_relogio(horas_atras);
    destino.banco.receber(&operacoes).expect("receber");
    let compra = lancamento(&mut destino.banco, casa, carteira, -500, "2026-12-20");

    let todas = destino.banco.operacoes().expect("operacoes");
    let local = todas.last().expect("ha' operacoes");
    assert_eq!(local.alvo, compra.id);
    assert_eq!(local.aparelho, destino.banco.aparelho().expect("aparelho"));
    assert_ne!(local.aparelho, operacoes[0].aparelho);
    assert_eq!(local.seq, 1);
    assert!(local.relogio > ultima);
    assert_eq!(local.relogio, Relogio::de_inteiro(ultima.inteiro() + 1));

    // e a origem recebe de volta so' a operacao que nao tinha
    assert_eq!(origem.banco.receber(&todas), Ok(1));
    assert_eq!(origem.banco.obter::<Lancamento>(compra.id), Ok(compra));
}

fn nada_recebido(destino: &Bancada) {
    assert!(destino.banco.operacoes().expect("operacoes").is_empty());
    assert!(destino.banco.espacos().expect("espacos").is_empty());
}

#[test]
fn operacao_fora_de_ordem_e_recusada_e_nada_e_recebido() {
    let mut origem = bancada();
    historico(&mut origem.banco);
    let operacoes = origem.banco.operacoes().expect("operacoes");

    // de tras para frente
    let mut destino = bancada();
    let invertidas: Vec<Operacao> = operacoes.iter().rev().cloned().collect();
    assert_eq!(destino.banco.receber(&invertidas), Err(Erro::ForaDeOrdem));
    nada_recebido(&destino);

    // pulando a primeira
    assert_eq!(
        destino.banco.receber(&operacoes[1..]),
        Err(Erro::ForaDeOrdem)
    );
    nada_recebido(&destino);

    // a lista comeca certa e pula uma no meio: as primeiras tambem nao ficam
    let mut com_buraco = operacoes.clone();
    com_buraco.remove(3);
    assert_eq!(destino.banco.receber(&com_buraco), Err(Erro::ForaDeOrdem));
    nada_recebido(&destino);
}

#[test]
fn operacao_com_o_relogio_no_futuro_e_recusada_e_nao_prende_o_relogio_daqui() {
    let mut b = bancada();
    let banco = &mut b.banco;
    let casa = espaco(banco, "Casa");
    let carteira = conta(banco, casa.id, "Carteira");
    let de_outro = |seq: i64, relogio: Relogio, nome: &str| Operacao {
        aparelho: id_que_nao_existe(),
        seq,
        relogio,
        espaco: casa.id,
        alvo: carteira.id,
        mudanca: Mudanca::Conta(CamposConta {
            nome: Some(nome.to_string()),
            ..Default::default()
        }),
    };
    // o "ano 6000" e um dia e um segundo adiante: recusadas, e nada entra
    let ano_6000 = Relogio::novo(Relogio::MS_MAXIMO, 0);
    let um_dia_e_um_segundo =
        Relogio::novo(relogio_de_teste() + TOLERANCIA_DO_RELOGIO_MS + 1000, 0);
    for futuro in [ano_6000, um_dia_e_um_segundo] {
        assert_eq!(
            banco.receber(&[de_outro(1, futuro, "Futuro")]),
            Err(Erro::RelogioAdiante)
        );
        assert_eq!(banco.operacoes().expect("operacoes").len(), 2);
    }
    // a operacao seguinte daqui segue no relogio do aparelho
    let antes = relogio_de_teste();
    let outra = conta(banco, casa.id, "Reserva");
    assert!(outra.criado_em.ms() >= antes);
    assert!(
        outra.criado_em.ms() < antes + 60_000,
        "{:?}",
        outra.criado_em
    );

    // dentro da folga (fuso, relogio desacertado) entra
    let uma_hora = Relogio::novo(relogio_de_teste() + 60 * 60 * 1000, 0);
    assert_eq!(banco.receber(&[de_outro(1, uma_hora, "Adiantada")]), Ok(1));
    assert_eq!(
        banco.obter::<Conta>(carteira.id).expect("obter").nome,
        "Adiantada"
    );
}

#[test]
fn reentregar_a_operacao_ja_recebida_nao_falha_com_o_relogio_daqui_atrasado() {
    let mut b = bancada();
    let casa = espaco(&mut b.banco, "Casa");
    let carteira = conta(&mut b.banco, casa.id, "Carteira");
    let adiantada = Operacao {
        aparelho: id_que_nao_existe(),
        seq: 1,
        relogio: Relogio::novo(relogio_de_teste() + 20 * 60 * 60 * 1000, 0),
        espaco: casa.id,
        alvo: carteira.id,
        mudanca: Mudanca::Conta(CamposConta {
            nome: Some("Adiantada".to_string()),
            ..Default::default()
        }),
    };
    assert_eq!(b.banco.receber(std::slice::from_ref(&adiantada)), Ok(1));
    // o relogio daqui recua 6 h: a operacao fica fora da folga, mas ja' foi recebida e passa sem erro
    b.banco = b.banco.com_relogio(horas_atras);
    assert_eq!(b.banco.receber(&[adiantada]), Ok(0));
}

#[test]
fn operacao_mais_velha_que_o_que_o_banco_sabe_do_registro_e_recusada() {
    let mut b = bancada();
    let banco = &mut b.banco;
    let casa = espaco(banco, "Casa");
    let carteira = conta(banco, casa.id, "Carteira");
    let criacao = banco.operacoes().expect("operacoes")[1].clone();
    assert_eq!(criacao.alvo, carteira.id);

    // outro aparelho mexeu na mesma conta
    let de_outro = |seq: i64, relogio: Relogio, nome: &str| Operacao {
        aparelho: id_que_nao_existe(),
        seq,
        relogio,
        espaco: casa.id,
        alvo: carteira.id,
        mudanca: Mudanca::Conta(CamposConta {
            nome: Some(nome.to_string()),
            ..Default::default()
        }),
    };
    let antes_da_criacao = Relogio::de_inteiro(criacao.relogio.inteiro() - 1);
    for velho in [antes_da_criacao, criacao.relogio] {
        assert_eq!(
            banco.receber(&[de_outro(1, velho, "Velha")]),
            Err(Erro::ForaDeOrdem)
        );
    }
    assert_eq!(banco.obter::<Conta>(carteira.id), Ok(carteira.clone()));
    assert_eq!(banco.operacoes().expect("operacoes").len(), 2);

    // mais nova que tudo o que se sabe da conta: entra, e a conta muda
    let depois = Relogio::de_inteiro(criacao.relogio.inteiro() + 1);
    assert_eq!(banco.receber(&[de_outro(1, depois, "Bolso")]), Ok(1));
    let mudada: Conta = banco.obter(carteira.id).expect("obter");
    assert_eq!(mudada.nome, "Bolso");
    assert_eq!(mudada.alterado_em, depois.instante());
    assert_eq!(mudada.criado_em, carteira.criado_em);
    // a seguinte do outro aparelho tem de ser a de ordem 2
    let mais_tarde = Relogio::de_inteiro(depois.inteiro() + 10);
    assert_eq!(
        banco.receber(&[de_outro(3, mais_tarde, "Pulou")]),
        Err(Erro::ForaDeOrdem)
    );
    assert_eq!(banco.receber(&[de_outro(2, mais_tarde, "Certa")]), Ok(1));
    assert_eq!(
        banco.obter::<Conta>(carteira.id).expect("obter").nome,
        "Certa"
    );
}

#[test]
fn operacao_que_as_tabelas_recusam_nao_entra_nem_deixa_as_anteriores() {
    let mut origem = bancada();
    let casa = espaco(&mut origem.banco, "Casa");
    let mut operacoes = origem.banco.operacoes().expect("operacoes");
    // um lancamento numa conta que o destino nunca viu
    operacoes.push(Operacao {
        aparelho: operacoes[0].aparelho,
        seq: 2,
        relogio: Relogio::de_inteiro(operacoes[0].relogio.inteiro() + 1),
        espaco: casa.id,
        alvo: Id::v7(2, [0xCD; 10]),
        mudanca: Mudanca::Lancamento(campos_do_lancamento(
            id_que_nao_existe(),
            -100,
            "2026-12-14",
        )),
    });
    let mut destino = bancada();
    assert!(matches!(
        destino.banco.receber(&operacoes),
        Err(Erro::Banco(_))
    ));
    nada_recebido(&destino);
    // criacao sem os campos obrigatorios tambem
    operacoes[1].mudanca = Mudanca::Lancamento(CamposLancamento::default());
    assert_eq!(
        destino.banco.receber(&operacoes),
        Err(Erro::Invalido(fin_core::tipos::Invalido::Incompleto))
    );
    nada_recebido(&destino);
}

#[test]
fn operacao_estragada_no_arquivo_e_erro_e_nao_lista_pela_metade() {
    for (coluna, valor) in [
        (
            "mudanca",
            "{\"entidade\":\"lancamento\",\"campos\":{\"data\":\"2026-02-30\"}}",
        ),
        ("mudanca", "nao e' json"),
        ("aparelho", "nao e' identificador"),
        ("espaco_id", "x"),
        ("alvo", ""),
    ] {
        let mut b = bancada();
        let casa = espaco(&mut b.banco, "Casa");
        conta(&mut b.banco, casa.id, "Carteira");
        let (con, pasta) = b.cru();
        let mudadas = con
            .execute(
                &format!("UPDATE operacao SET {coluna} = ?1 WHERE seq = 2"),
                [valor],
            )
            .expect("estragar");
        assert_eq!(mudadas, 1);
        drop(con);
        let banco = Banco::abrir(
            &pasta.path().join("banco.db"),
            &fin_core::banco::Chave::de_bytes(comum::CHAVE),
        )
        .expect("reabrir");
        assert_eq!(banco.operacoes(), Err(Erro::OperacaoIlegivel), "{coluna}");
    }
}

#[test]
fn identificador_do_aparelho_estragado_e_erro() {
    let b = bancada();
    let (con, pasta) = b.cru();
    con.execute("UPDATE aparelho SET id = 'estragado'", [])
        .expect("estragar");
    drop(con);
    let mut banco = Banco::abrir(
        &pasta.path().join("banco.db"),
        &fin_core::banco::Chave::de_bytes(comum::CHAVE),
    )
    .expect("reabrir");
    assert_eq!(banco.aparelho(), Err(Erro::OperacaoIlegivel));
    // sem saber de que aparelho e', nada e' gravado
    assert_eq!(
        banco.criar_espaco(CamposEspaco {
            nome: Some("Casa".to_string()),
            tipo: Some(TipoEspaco::Casa),
            excluido: None
        }),
        Err(Erro::OperacaoIlegivel)
    );
    assert!(banco.espacos().expect("listar").is_empty());
}

#[test]
fn o_historico_cobre_todos_os_registros() {
    let mut b = bancada();
    let (casa, carteira, _) = historico(&mut b.banco);
    let banco = &b.banco;
    assert_eq!(banco.espacos().expect("espacos").len(), 1);
    assert_eq!(banco.contas(casa).expect("contas").len(), 2);
    let categorias: Vec<Categoria> = banco.categorias(casa).expect("categorias");
    assert_eq!(categorias.len(), 2);
    let lancamentos = banco
        .lancamentos(casa, inicio(), fim())
        .expect("lancamentos");
    assert_eq!(lancamentos.len(), 2);
    assert_eq!(lancamentos[0].conta, carteira);
    assert_eq!(lancamentos[0].categoria, None);
    assert_eq!(lancamentos[0].descricao, "feira de sabado");
    assert_eq!(
        banco
            .transferencias(casa, inicio(), fim())
            .expect("transferencias")
            .len(),
        1
    );
}

// ---------------------------------------------------------------- marca (o backup automatico so' grava se mudou)

#[test]
fn a_marca_anda_a_cada_escrita_e_so_nela() {
    let mut b = bancada();
    let vazio = b.banco.marca().expect("marca");
    assert_eq!(
        bancada().banco.marca(),
        Ok(vazio),
        "todo banco vazio e' igual"
    );
    let (casa, carteira, reserva) = historico(&mut b.banco);
    assert_ne!(b.banco.marca(), Ok(vazio));

    // leitura e escrita recusada nao mexem na marca
    let marca = b.banco.marca().expect("marca");
    retrato(&b.banco, casa, [carteira, reserva]);
    assert!(b
        .banco
        .criar(casa, campos_do_lancamento(carteira, 0, "2026-12-14"))
        .is_err());
    assert_eq!(b.banco.marca(), Ok(marca));

    // uma escrita aceita muda
    lancamento(&mut b.banco, casa, carteira, -100, "2026-12-14");
    let depois = b.banco.marca().expect("marca");
    assert_ne!(depois, marca);

    // sobrevive a fechar e abrir
    let b = b.reabrir();
    assert_eq!(b.banco.marca(), Ok(depois));
}

#[test]
fn a_marca_conta_tambem_o_que_veio_de_outro_aparelho() {
    let mut origem = bancada();
    historico(&mut origem.banco);
    let mut destino = bancada();
    destino
        .banco
        .receber(&origem.banco.operacoes().expect("operacoes"))
        .expect("receber");
    assert_eq!(destino.banco.marca(), origem.banco.marca());
}

fn uma_hora_adiante() -> i64 {
    relogio_de_teste() + 60 * 60 * 1000
}

#[test]
fn a_operacao_recebida_com_relogio_atras_do_maior_tambem_muda_a_marca() {
    // `receber` aceita a operacao mais velha que o maior relogio do banco: so' tem de ser a mais nova do alvo dela
    let mut origem = bancada();
    espaco(&mut origem.banco, "Casa");
    let mut destino = bancada();
    destino.banco = destino.banco.com_relogio(uma_hora_adiante);
    espaco(&mut destino.banco, "Depois");
    let antes = destino.banco.marca().expect("marca");
    let recebidas = origem.banco.operacoes().expect("operacoes");
    let maior = destino.banco.operacoes().expect("operacoes");
    assert!(recebidas
        .iter()
        .all(|r| maior.iter().all(|m| r.relogio < m.relogio)));
    assert_eq!(destino.banco.receber(&recebidas), Ok(recebidas.len()));
    assert_ne!(destino.banco.marca(), Ok(antes));
}
