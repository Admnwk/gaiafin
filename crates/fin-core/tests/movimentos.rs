// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A linha do tempo: a ordem, as paginas, cada filtro e a busca por texto.

mod comum;

use comum::{
    bancada, campos_da_categoria, campos_da_transferencia, campos_do_lancamento, conta, dia, espaco,
};
use fin_core::banco::Banco;
use fin_core::tipos::{
    CamposLancamento, CamposTransferencia, Categoria, Data, Id, Lancamento, Natureza, Transferencia,
};
use fin_core::{Filtro, Movimento, Sentido, PAGINA_MAXIMA};

/// A lista sem movimento nenhum.
const NADA: [Id; 0] = [];

/// O comeco de dezembro de uma casa, na ordem em que foi lancado:
///
/// | sigla | dia   | o que                       | conta                | categoria         |
/// |-------|-------|-----------------------------|----------------------|-------------------|
/// | L1    | 01/12 | +5.000,00 Salário de dezembro | Banco              | Salário (receita) |
/// | L2    | 03/12 | -84,90 Compra do mês        | Banco                | Mercado           |
/// | L3    | 03/12 | -23,00 Feira de sábado      | Carteira             | Feira (de Mercado)|
/// | T1    | 03/12 | 200,00 Saque                | Banco -> Carteira    |                   |
/// | L4    | 05/12 | -45,00 Cinema               | Carteira             | Lazer             |
/// | T2    | 06/12 | 10,00 (sem descricao)       | Carteira -> Banco    |                   |
/// | L5    | 07/12 | -12,00 Pão de açúcar        | Banco                | (sem categoria)   |
///
/// Na lista, do mais recente para o mais antigo: L5, T2, L4, T1, L3, L2, L1.
struct Mes {
    casa: Id,
    conta_do_banco: Id,
    carteira: Id,
    mercado: Id,
    feira: Id,
    salario: Id,
    l1: Id,
    l2: Id,
    l3: Id,
    l4: Id,
    l5: Id,
    t1: Id,
    t2: Id,
}

fn categoria(banco: &mut Banco, espaco: Id, nome: &str, natureza: Natureza, pai: Option<Id>) -> Id {
    let criada: Categoria = banco
        .criar(espaco, campos_da_categoria(nome, natureza, pai))
        .expect("categoria");
    criada.id
}

#[allow(clippy::too_many_arguments)]
fn lancar(
    banco: &mut Banco,
    espaco: Id,
    conta: Id,
    categoria: Option<Id>,
    centavos: i64,
    data: &str,
    descricao: &str,
) -> Id {
    let criado: Lancamento = banco
        .criar(
            espaco,
            CamposLancamento {
                categoria: Some(categoria),
                descricao: Some(descricao.to_string()),
                ..campos_do_lancamento(conta, centavos, data)
            },
        )
        .expect("lancamento");
    criado.id
}

fn transferir(
    banco: &mut Banco,
    espaco: Id,
    origem: Id,
    destino: Id,
    centavos: i64,
    data: &str,
    descricao: &str,
) -> Id {
    let criada: Transferencia = banco
        .criar(
            espaco,
            CamposTransferencia {
                descricao: Some(descricao.to_string()),
                ..campos_da_transferencia(origem, destino, centavos, data)
            },
        )
        .expect("transferencia");
    criada.id
}

fn mes(banco: &mut Banco) -> Mes {
    let casa = espaco(banco, "Casa").id;
    let conta_do_banco = conta(banco, casa, "Banco").id;
    let carteira = conta(banco, casa, "Carteira").id;
    let mercado = categoria(banco, casa, "Mercado", Natureza::Despesa, None);
    let feira = categoria(banco, casa, "Feira", Natureza::Despesa, Some(mercado));
    let salario = categoria(banco, casa, "Salário", Natureza::Receita, None);
    let lazer = categoria(banco, casa, "Lazer", Natureza::Despesa, None);
    let l1 = lancar(
        banco,
        casa,
        conta_do_banco,
        Some(salario),
        500_000,
        "2026-12-01",
        "Salário de dezembro",
    );
    let l2 = lancar(
        banco,
        casa,
        conta_do_banco,
        Some(mercado),
        -8490,
        "2026-12-03",
        "Compra do mês",
    );
    let l3 = lancar(
        banco,
        casa,
        carteira,
        Some(feira),
        -2300,
        "2026-12-03",
        "Feira de sábado",
    );
    let t1 = transferir(
        banco,
        casa,
        conta_do_banco,
        carteira,
        20_000,
        "2026-12-03",
        "Saque",
    );
    let l4 = lancar(
        banco,
        casa,
        carteira,
        Some(lazer),
        -4500,
        "2026-12-05",
        "Cinema",
    );
    let t2 = transferir(
        banco,
        casa,
        carteira,
        conta_do_banco,
        1000,
        "2026-12-06",
        "",
    );
    let l5 = lancar(
        banco,
        casa,
        conta_do_banco,
        None,
        -1200,
        "2026-12-07",
        "Pão de açúcar",
    );
    Mes {
        casa,
        conta_do_banco,
        carteira,
        mercado,
        feira,
        salario,
        l1,
        l2,
        l3,
        l4,
        l5,
        t1,
        t2,
    }
}

/// Os identificadores dos movimentos que passam no filtro, na ordem em que a lista os traz.
fn ids(banco: &Banco, espaco: Id, filtro: &Filtro) -> Vec<Id> {
    banco
        .movimentos(espaco, filtro)
        .expect("movimentos")
        .iter()
        .map(Movimento::id)
        .collect()
}

fn com_texto(texto: &str) -> Filtro {
    Filtro {
        texto: Some(texto.to_string()),
        ..Default::default()
    }
}

fn depois(data: &str, id: Id, limite: u32) -> Filtro {
    Filtro {
        depois_de: Some((dia(data), id)),
        limite,
        ..Default::default()
    }
}

#[test]
fn sem_filtro_vem_tudo_do_mais_recente_para_o_mais_antigo() {
    let mut b = bancada();
    let m = mes(&mut b.banco);
    let tudo = b
        .banco
        .movimentos(m.casa, &Filtro::default())
        .expect("movimentos");
    let lista: Vec<Id> = tudo.iter().map(Movimento::id).collect();
    assert_eq!(lista, [m.l5, m.t2, m.l4, m.t1, m.l3, m.l2, m.l1]);
    let datas: Vec<Data> = tudo.iter().map(Movimento::data).collect();
    assert_eq!(
        datas,
        [
            dia("2026-12-07"),
            dia("2026-12-06"),
            dia("2026-12-05"),
            dia("2026-12-03"),
            dia("2026-12-03"),
            dia("2026-12-03"),
            dia("2026-12-01"),
        ]
    );
    // cada um vem inteiro, no tipo dele
    assert!(matches!(&tudo[0], Movimento::Lancamento(l) if l.descricao == "Pão de açúcar"));
    assert!(matches!(&tudo[1], Movimento::Transferencia(t)
        if t.origem == m.carteira && t.destino == m.conta_do_banco));
    assert!(matches!(&tudo[3], Movimento::Transferencia(t) if t.descricao == "Saque"));
    assert!(matches!(&tudo[6], Movimento::Lancamento(l) if l.categoria == Some(m.salario)));
}

#[test]
fn as_paginas_continuam_de_onde_a_anterior_parou() {
    let mut b = bancada();
    let m = mes(&mut b.banco);
    let tres = Filtro {
        limite: 3,
        ..Default::default()
    };
    assert_eq!(ids(&b.banco, m.casa, &tres), [m.l5, m.t2, m.l4]);
    assert_eq!(
        ids(&b.banco, m.casa, &depois("2026-12-05", m.l4, 3)),
        [m.t1, m.l3, m.l2]
    );
    assert_eq!(
        ids(&b.banco, m.casa, &depois("2026-12-03", m.l2, 3)),
        [m.l1]
    );
    assert_eq!(ids(&b.banco, m.casa, &depois("2026-12-01", m.l1, 3)), NADA);

    // a pagina pode acabar no meio de um dia: a seguinte traz o resto dele
    let quatro = Filtro {
        limite: 4,
        ..Default::default()
    };
    assert_eq!(ids(&b.banco, m.casa, &quatro), [m.l5, m.t2, m.l4, m.t1]);
    assert_eq!(
        ids(&b.banco, m.casa, &depois("2026-12-03", m.t1, 4)),
        [m.l3, m.l2, m.l1]
    );
    assert_eq!(
        ids(&b.banco, m.casa, &depois("2026-12-03", m.l3, 1)),
        [m.l2]
    );
    // a pagina seguinte respeita os outros filtros
    let da_carteira = Filtro {
        conta: Some(m.carteira),
        ..depois("2026-12-05", m.l4, 10)
    };
    assert_eq!(ids(&b.banco, m.casa, &da_carteira), [m.t1, m.l3]);
}

#[test]
fn a_pagina_seguinte_traz_o_dia_anterior_lancado_por_ultimo() {
    let mut b = bancada();
    let m = mes(&mut b.banco);
    // lancado depois de todos, num dia antes de todos: o identificador e' o maior e o dia e' o menor
    let atrasado = lancar(
        &mut b.banco,
        m.casa,
        m.carteira,
        None,
        -500,
        "2026-11-20",
        "esquecido",
    );
    assert_eq!(
        ids(&b.banco, m.casa, &depois("2026-12-01", m.l1, 3)),
        [atrasado]
    );
}

#[test]
fn o_periodo_inclui_os_dois_dias() {
    let mut b = bancada();
    let m = mes(&mut b.banco);
    let periodo = |de: Option<&str>, ate: Option<&str>| Filtro {
        de: de.map(dia),
        ate: ate.map(dia),
        ..Default::default()
    };
    assert_eq!(
        ids(
            &b.banco,
            m.casa,
            &periodo(Some("2026-12-03"), Some("2026-12-05"))
        ),
        [m.l4, m.t1, m.l3, m.l2]
    );
    assert_eq!(
        ids(
            &b.banco,
            m.casa,
            &periodo(Some("2026-12-03"), Some("2026-12-03"))
        ),
        [m.t1, m.l3, m.l2]
    );
    assert_eq!(
        ids(&b.banco, m.casa, &periodo(Some("2026-12-06"), None)),
        [m.l5, m.t2]
    );
    assert_eq!(
        ids(&b.banco, m.casa, &periodo(None, Some("2026-12-02"))),
        [m.l1]
    );
    assert_eq!(
        ids(
            &b.banco,
            m.casa,
            &periodo(Some("2026-12-08"), Some("2026-12-31"))
        ),
        NADA
    );
}

#[test]
fn filtro_de_conta_de_categoria_e_de_sentido() {
    let mut b = bancada();
    let m = mes(&mut b.banco);
    let filtro = |conta: Option<Id>, categoria: Option<Id>, sentido: Option<Sentido>| Filtro {
        conta,
        categoria,
        sentido,
        ..Default::default()
    };
    // a conta pega a transferencia nas duas pontas
    assert_eq!(
        ids(&b.banco, m.casa, &filtro(Some(m.carteira), None, None)),
        [m.t2, m.l4, m.t1, m.l3]
    );
    assert_eq!(
        ids(
            &b.banco,
            m.casa,
            &filtro(Some(m.conta_do_banco), None, None)
        ),
        [m.l5, m.t2, m.t1, m.l2, m.l1]
    );
    // a categoria traz as filhas e deixa as transferencias de fora
    assert_eq!(
        ids(&b.banco, m.casa, &filtro(None, Some(m.mercado), None)),
        [m.l3, m.l2]
    );
    assert_eq!(
        ids(&b.banco, m.casa, &filtro(None, Some(m.feira), None)),
        [m.l3]
    );
    assert_eq!(
        ids(&b.banco, m.casa, &filtro(None, Some(m.salario), None)),
        [m.l1]
    );
    assert_eq!(
        ids(
            &b.banco,
            m.casa,
            &filtro(Some(m.conta_do_banco), Some(m.mercado), None)
        ),
        [m.l2]
    );
    assert_eq!(
        ids(
            &b.banco,
            m.casa,
            &filtro(None, None, Some(Sentido::Entrada))
        ),
        [m.l1]
    );
    assert_eq!(
        ids(&b.banco, m.casa, &filtro(None, None, Some(Sentido::Saida))),
        [m.l5, m.l4, m.l3, m.l2]
    );
    assert_eq!(
        ids(
            &b.banco,
            m.casa,
            &filtro(None, None, Some(Sentido::Transferencia))
        ),
        [m.t2, m.t1]
    );
    assert_eq!(
        ids(
            &b.banco,
            m.casa,
            &filtro(Some(m.carteira), None, Some(Sentido::Saida))
        ),
        [m.l4, m.l3]
    );
    // transferencia nao tem categoria
    assert_eq!(
        ids(
            &b.banco,
            m.casa,
            &filtro(None, Some(m.mercado), Some(Sentido::Transferencia))
        ),
        NADA
    );
}

#[test]
fn a_busca_ignora_maiuscula_e_acento_e_olha_descricao_categoria_e_conta() {
    let mut b = bancada();
    let m = mes(&mut b.banco);
    let busca = |texto: &str| ids(&b.banco, m.casa, &com_texto(texto));
    assert_eq!(busca("acucar"), [m.l5]);
    assert_eq!(busca("PÃO"), [m.l5]);
    assert_eq!(busca("Açúcar"), [m.l5]);
    assert_eq!(busca("sabado"), [m.l3]);
    assert_eq!(busca("mes"), [m.l2]);
    // pelo nome da categoria (a descricao do L2 nao fala em mercado) e pelo da categoria de que ela e' parte (a
    // Feira do L3 e' parte de Mercado)
    assert_eq!(busca("mercado"), [m.l3, m.l2]);
    assert_eq!(busca("feira"), [m.l3]);
    assert_eq!(busca("salario"), [m.l1]);
    assert_eq!(busca("lazer"), [m.l4]);
    // pelo nome da conta, com a transferencia nas duas pontas
    assert_eq!(busca("carteira"), [m.t2, m.l4, m.t1, m.l3]);
    assert_eq!(busca("banco"), [m.l5, m.t2, m.t1, m.l2, m.l1]);
    assert_eq!(busca("saque"), [m.t1]);
    // um pedaco da palavra basta
    assert_eq!(busca("cine"), [m.l4]);
    assert_eq!(busca("xyz"), NADA);
    // sem palavra nenhuma a busca nao filtra
    assert_eq!(busca("").len(), 7);
    assert_eq!(busca("   ").len(), 7);
}

#[test]
fn com_varias_palavras_todas_tem_de_aparecer() {
    let mut b = bancada();
    let m = mes(&mut b.banco);
    let busca = |texto: &str| ids(&b.banco, m.casa, &com_texto(texto));
    // cada palavra pode estar num lugar: descricao, categoria ou conta
    assert_eq!(busca("carteira cinema"), [m.l4]);
    assert_eq!(busca("sabado  FEIRA"), [m.l3]);
    assert_eq!(busca("banco mercado"), [m.l2]);
    assert_eq!(busca("carteira banco"), [m.t2, m.t1]);
    assert_eq!(busca("cinema banco"), NADA);
    // "de" aparece em tres descricoes
    assert_eq!(busca("de"), [m.l5, m.l3, m.l1]);
    assert_eq!(busca("de dezembro"), [m.l1]);
    // todas contam, por mais que sejam: a setima que nao existe em lugar nenhum nao acha nada
    assert_eq!(busca("de de de de de de zzzz"), NADA);
    assert_eq!(busca("d e s a b f g zzzz"), NADA);
    assert_eq!(busca("d de sab sabado fei feira car carteira"), [m.l3]);
    // o texto colado por engano na busca nao derruba nem demora: nada tem tantas palavras diferentes
    let colado: String = (0..5000).map(|n| format!("p{n}x ")).collect();
    assert_eq!(busca(&colado), NADA);
    // muitas palavras diferentes, ainda dentro do que caberia: a consulta aguenta
    let muitas: String = (b'a'..=b'z')
        .flat_map(|x| (b'a'..=b'n').map(move |y| format!("{}{} ", char::from(x), char::from(y))))
        .collect();
    assert_eq!(busca(&muitas), NADA);
    // a busca junta com os outros filtros
    let do_banco = Filtro {
        conta: Some(m.conta_do_banco),
        ..com_texto("de")
    };
    assert_eq!(ids(&b.banco, m.casa, &do_banco), [m.l5, m.l1]);
}

#[test]
fn excluido_e_outro_espaco_nao_aparecem() {
    let mut b = bancada();
    let m = mes(&mut b.banco);
    let outra_casa = espaco(&mut b.banco, "Praia").id;
    let conta_da_praia = conta(&mut b.banco, outra_casa, "Banco").id;
    let da_praia = lancar(
        &mut b.banco,
        outra_casa,
        conta_da_praia,
        None,
        -5000,
        "2026-12-04",
        "Cinema",
    );
    assert_eq!(ids(&b.banco, m.casa, &Filtro::default()).len(), 7);
    assert_eq!(ids(&b.banco, m.casa, &com_texto("cinema")), [m.l4]);
    assert_eq!(ids(&b.banco, outra_casa, &Filtro::default()), [da_praia]);

    let _: Lancamento = b.banco.excluir(m.l4).expect("excluir");
    let _: Transferencia = b.banco.excluir(m.t1).expect("excluir");
    assert_eq!(
        ids(&b.banco, m.casa, &Filtro::default()),
        [m.l5, m.t2, m.l3, m.l2, m.l1]
    );
    assert_eq!(ids(&b.banco, m.casa, &com_texto("cinema")), NADA);
    assert_eq!(ids(&b.banco, m.casa, &com_texto("saque")), NADA);
    let _: Lancamento = b.banco.restaurar(m.l4).expect("restaurar");
    assert_eq!(ids(&b.banco, m.casa, &com_texto("cinema")), [m.l4]);
}

#[test]
fn a_pagina_tem_teto() {
    let mut b = bancada();
    let casa = espaco(&mut b.banco, "Casa").id;
    let carteira = conta(&mut b.banco, casa, "Carteira").id;
    let poupanca = conta(&mut b.banco, casa, "Poupança").id;
    for i in 0..300 {
        lancar(
            &mut b.banco,
            casa,
            carteira,
            None,
            -100 - i,
            "2026-12-10",
            "",
        );
    }
    for i in 0..203 {
        transferir(
            &mut b.banco,
            casa,
            carteira,
            poupanca,
            100 + i,
            "2026-12-11",
            "",
        );
    }
    assert_eq!(PAGINA_MAXIMA, 500);
    let com_limite = |limite: u32| {
        let filtro = Filtro {
            limite,
            ..Default::default()
        };
        b.banco.movimentos(casa, &filtro).expect("movimentos")
    };
    assert_eq!(com_limite(0).len(), 500);
    assert_eq!(com_limite(501).len(), 500);
    assert_eq!(com_limite(u32::MAX).len(), 500);
    assert_eq!(com_limite(500).len(), 500);
    assert_eq!(com_limite(499).len(), 499);
    assert_eq!(com_limite(1).len(), 1);
    // as 203 transferencias sao do dia mais recente: vem antes dos lancamentos, e o corte cai nos lancamentos
    let pagina = com_limite(0);
    assert!(pagina[..203]
        .iter()
        .all(|m| matches!(m, Movimento::Transferencia(_))));
    assert!(pagina[203..]
        .iter()
        .all(|m| matches!(m, Movimento::Lancamento(_))));
    // dentro do dia, do ultimo criado para o primeiro
    assert!(pagina
        .windows(2)
        .all(|par| (par[0].data(), par[0].id()) > (par[1].data(), par[1].id())));
    // a segunda pagina traz os tres que faltaram
    let ultimo = pagina.last().expect("ultimo");
    let resto = b
        .banco
        .movimentos(
            casa,
            &Filtro {
                depois_de: Some((ultimo.data(), ultimo.id())),
                ..Default::default()
            },
        )
        .expect("movimentos");
    assert_eq!(resto.len(), 3);
}
