// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! O plano do mes lido do banco: o que entra na conta e o que fica de fora. A conta em si e' conferida pelos
//! vetores do `fin-tipos`.

mod comum;

use comum::{
    bancada, c, campos_da_categoria, campos_do_lancamento, cartao, categoria, conta, dia, espaco,
    lancamento, transferencia, Bancada,
};
use fin_core::tipos::{
    CamposLancamento, CamposObjetivo, CamposRecorrencia, CamposTeto, Conta, Frequencia, Id,
    Invalido, Mes, Natureza, Objetivo, Origem, SituacaoDaCategoria, SituacaoDaMeta, Teto,
};
use fin_core::Erro;

fn mes(texto: &str) -> Mes {
    Mes::de_iso(texto).expect("mes")
}

fn teto(
    b: &mut Bancada,
    espaco: Id,
    categoria: Option<Id>,
    valor: Option<i64>,
    desde: &str,
) -> Teto {
    b.banco
        .criar(
            espaco,
            CamposTeto {
                categoria: Some(categoria),
                valor: Some(valor.map(c)),
                desde: Some(mes(desde)),
                ..Default::default()
            },
        )
        .expect("criar teto")
}

fn fixa(
    b: &mut Bancada,
    espaco: Id,
    conta: Id,
    categoria: Option<Id>,
    centavos: i64,
    inicio: &str,
) {
    b.banco
        .criar(
            espaco,
            CamposRecorrencia {
                conta: Some(conta),
                categoria: Some(categoria),
                valor: Some(c(centavos)),
                descricao: Some("fixa".to_string()),
                frequencia: Some(Frequencia::Mensal),
                inicio: Some(dia(inicio)),
                ..Default::default()
            },
        )
        .expect("criar fixa");
}

fn com_categoria(b: &mut Bancada, espaco: Id, conta: Id, categoria: Id, centavos: i64, data: &str) {
    b.banco
        .criar(
            espaco,
            CamposLancamento {
                categoria: Some(Some(categoria)),
                ..campos_do_lancamento(conta, centavos, data)
            },
        )
        .expect("criar lancamento");
}

#[test]
fn o_gasto_do_mes_junta_filha_na_mae_fixa_por_vir_parcela_e_deixa_de_fora_transferencia() {
    let mut b = bancada();
    let casa = espaco(&mut b.banco, "Casa");
    let corrente = conta(&mut b.banco, casa.id, "Corrente");
    let mercado = categoria(&mut b.banco, casa.id, "Mercado", None);
    let feira = categoria(&mut b.banco, casa.id, "Feira", Some(mercado.id));
    let moradia = categoria(&mut b.banco, casa.id, "Moradia", None);
    let salario = b
        .banco
        .criar(
            casa.id,
            campos_da_categoria("Salario", Natureza::Receita, None),
        )
        .expect("receita");
    let visa = cartao(&mut b.banco, casa.id, 3, 10, None);

    teto(&mut b, casa.id, None, Some(400_000), "2026-01");
    teto(&mut b, casa.id, Some(mercado.id), Some(100_000), "2026-01");

    com_categoria(
        &mut b,
        casa.id,
        corrente.id,
        mercado.id,
        -40_000,
        "2026-12-02",
    );
    com_categoria(
        &mut b,
        casa.id,
        corrente.id,
        feira.id,
        -10_000,
        "2026-12-05",
    );
    // novembro nao e' deste mes
    com_categoria(
        &mut b,
        casa.id,
        corrente.id,
        mercado.id,
        -99_000,
        "2026-11-30",
    );
    com_categoria(
        &mut b,
        casa.id,
        corrente.id,
        salario.id,
        500_000,
        "2026-12-05",
    );
    // sem categoria: o negativo e' gasto, o positivo e' renda
    lancamento(&mut b.banco, casa.id, corrente.id, -5_000, "2026-12-06");
    lancamento(&mut b.banco, casa.id, corrente.id, 2_000, "2026-12-06");
    // parcela no cartao: so' a de dezembro pesa, na data dela
    b.banco
        .parcelar(
            casa.id,
            CamposLancamento {
                categoria: Some(Some(mercado.id)),
                ..campos_do_lancamento(visa.id, -90_000, "2026-11-20")
            },
            3,
        )
        .expect("parcelar");
    // pagar a fatura e' transferencia: nao pesa de novo
    transferencia(
        &mut b.banco,
        casa.id,
        corrente.id,
        visa.id,
        30_000,
        "2026-12-10",
    );
    // a fixa de moradia do dia 20 ainda vai sair; a de salario do dia 25 ainda vai entrar
    fixa(
        &mut b,
        casa.id,
        corrente.id,
        Some(moradia.id),
        -150_000,
        "2026-12-20",
    );
    fixa(&mut b, casa.id, corrente.id, None, 100_000, "2026-12-25");

    let plano = b.banco.plano(casa.id, dia("2026-12-17")).expect("plano");
    assert_eq!(plano.origem, Some(Origem::Teto));
    assert_eq!(plano.base, Some(c(400_000)));
    // renda: 5000,00 + 20,00 lancados + 1000,00 previstos
    assert_eq!(plano.renda_prevista, c(602_000));
    let mercado_no_plano = plano
        .categorias
        .iter()
        .find(|g| g.categoria == Some(mercado.id))
        .expect("mercado");
    // 400 + 100 da feira + 300 da parcela de dezembro
    assert_eq!(mercado_no_plano.gasto, c(80_000));
    assert_eq!(mercado_no_plano.situacao, SituacaoDaCategoria::Perto);
    let moradia_no_plano = plano
        .categorias
        .iter()
        .find(|g| g.categoria == Some(moradia.id))
        .expect("moradia");
    assert_eq!(moradia_no_plano.gasto, c(150_000));
    assert_eq!(moradia_no_plano.situacao, SituacaoDaCategoria::SemTeto);
    let sem = plano
        .categorias
        .iter()
        .find(|g| g.categoria.is_none())
        .expect("sem categoria");
    assert_eq!(sem.gasto, c(5_000));
    // a filha nao aparece sozinha nem a receita como gasto
    assert!(plano
        .categorias
        .iter()
        .all(|g| g.categoria != Some(feira.id)));
    assert!(plano
        .categorias
        .iter()
        .all(|g| g.categoria != Some(salario.id)));
    // 4000 - 800 - 1500 - 50 = 1650,00 em 15 dias
    assert_eq!(plano.sobra, Some(c(165_000)));
    assert_eq!(plano.dias, 15);
    assert_eq!(plano.por_dia, Some(c(11_000)));
}

#[test]
fn a_fixa_de_saida_atrasada_de_meses_atras_pesa_e_a_entrada_atrasada_nao() {
    let mut b = bancada();
    let casa = espaco(&mut b.banco, "Casa");
    let corrente = conta(&mut b.banco, casa.id, "Corrente");
    fixa(&mut b, casa.id, corrente.id, None, -20_000, "2026-10-05");
    fixa(&mut b, casa.id, corrente.id, None, 300_000, "2026-10-05");
    let plano = b.banco.plano(casa.id, dia("2026-12-17")).expect("plano");
    // saida: outubro, novembro e dezembro por resolver
    let sem = plano
        .categorias
        .iter()
        .find(|g| g.categoria.is_none())
        .expect("sem categoria");
    assert_eq!(sem.gasto, c(60_000));
    // entrada: as tres ja' atrasaram (antes de hoje) e nao contam
    assert_eq!(plano.renda_prevista, c(0));
    assert_eq!(plano.origem, None);
    assert_eq!(plano.sobra, None);
}

#[test]
fn o_teto_vale_do_mes_dele_ate_o_proximo_e_o_nulo_tira() {
    let mut b = bancada();
    let casa = espaco(&mut b.banco, "Casa");
    teto(&mut b, casa.id, None, Some(100_000), "2026-01");
    teto(&mut b, casa.id, None, Some(200_000), "2026-06");
    teto(&mut b, casa.id, None, None, "2026-09");
    let base = |b: &Bancada, hoje: &str| b.banco.plano(casa.id, dia(hoje)).expect("plano").base;
    assert_eq!(base(&b, "2025-12-31"), None);
    assert_eq!(base(&b, "2026-05-31"), Some(c(100_000)));
    assert_eq!(base(&b, "2026-06-01"), Some(c(200_000)));
    assert_eq!(base(&b, "2026-08-15"), Some(c(200_000)));
    assert_eq!(base(&b, "2026-09-01"), None);

    // no mesmo mes, vale o mudado por ultimo; excluido nao vale
    let outro = teto(&mut b, casa.id, None, Some(300_000), "2026-06");
    assert_eq!(base(&b, "2026-07-01"), Some(c(300_000)));
    b.banco.excluir::<Teto>(outro.id).expect("excluir");
    assert_eq!(base(&b, "2026-07-01"), Some(c(200_000)));
    assert_eq!(
        b.banco
            .teto_do_mes(casa.id, None, mes("2026-07"))
            .expect("teto")
            .and_then(|t| t.valor),
        Some(c(200_000))
    );
}

#[test]
fn teto_so_em_mae_de_despesa_e_positivo() {
    let mut b = bancada();
    let casa = espaco(&mut b.banco, "Casa");
    let mercado = categoria(&mut b.banco, casa.id, "Mercado", None);
    let feira = categoria(&mut b.banco, casa.id, "Feira", Some(mercado.id));
    let salario = b
        .banco
        .criar(
            casa.id,
            campos_da_categoria("Salario", Natureza::Receita, None),
        )
        .expect("receita");
    let criar = |b: &mut Bancada, categoria: Option<Id>, valor: i64| {
        b.banco.criar(
            casa.id,
            CamposTeto {
                categoria: Some(categoria),
                valor: Some(Some(c(valor))),
                desde: Some(mes("2026-12")),
                ..Default::default()
            },
        )
    };
    assert_eq!(
        criar(&mut b, Some(feira.id), 100).map(|_| ()),
        Err(Erro::CategoriaNivel)
    );
    assert_eq!(
        criar(&mut b, Some(salario.id), 100).map(|_| ()),
        Err(Erro::CategoriaNatureza)
    );
    assert_eq!(
        criar(&mut b, Some(mercado.id), 0).map(|_| ()),
        Err(Erro::Invalido(Invalido::Teto))
    );
    assert_eq!(
        criar(&mut b, Some(mercado.id), -1).map(|_| ()),
        Err(Erro::Invalido(Invalido::Teto))
    );
    assert!(criar(&mut b, Some(mercado.id), 1).is_ok());
    assert!(b.banco.tetos(casa.id).expect("tetos").len() == 1);
}

fn meta(
    b: &mut Bancada,
    espaco: Id,
    conta: Id,
    alvo: i64,
    inicio: &str,
    prazo: &str,
) -> Result<Objetivo, Erro> {
    b.banco.criar(
        espaco,
        CamposObjetivo {
            nome: Some("Viagem".to_string()),
            alvo: Some(c(alvo)),
            inicio: Some(mes(inicio)),
            prazo: Some(mes(prazo)),
            conta: Some(conta),
            ..Default::default()
        },
    )
}

#[test]
fn a_meta_guarda_na_conta_dela_e_o_aporte_que_falta_sai_do_posso_gastar() {
    let mut b = bancada();
    let casa = espaco(&mut b.banco, "Casa");
    let corrente = conta(&mut b.banco, casa.id, "Corrente");
    let reserva = conta(&mut b.banco, casa.id, "Reserva viagem");
    teto(&mut b, casa.id, None, Some(300_000), "2026-01");
    transferencia(
        &mut b.banco,
        casa.id,
        corrente.id,
        reserva.id,
        250_000,
        "2026-11-10",
    );
    transferencia(
        &mut b.banco,
        casa.id,
        corrente.id,
        reserva.id,
        30_000,
        // dia 1: ja' e' aporte do mes, nao saldo de antes dele
        "2026-12-01",
    );
    // o aporte de dia 20 ainda nao aconteceu hoje
    transferencia(
        &mut b.banco,
        casa.id,
        corrente.id,
        reserva.id,
        10_000,
        "2026-12-20",
    );
    let viagem = meta(&mut b, casa.id, reserva.id, 600_000, "2026-07", "2027-06").expect("meta");
    assert_eq!(b.banco.metas(casa.id).expect("metas"), vec![viagem.clone()]);

    let plano = b.banco.plano(casa.id, dia("2026-12-17")).expect("plano");
    let m = &plano.metas[0];
    assert_eq!(m.meta, viagem.id);
    assert_eq!(m.guardado, c(280_000));
    assert_eq!(m.sugerido, c(50_000));
    assert_eq!(m.feito, c(30_000));
    assert_eq!(m.falta, c(20_000));
    assert_eq!(m.situacao, SituacaoDaMeta::EmDia);
    // a transferencia para a reserva nao e' gasto; o que falta aportar e'
    assert_eq!(plano.sobra, Some(c(280_000)));
}

#[test]
fn meta_em_cartao_ou_em_conta_de_outra_meta_e_recusada_e_a_conta_dela_nao_se_exclui() {
    let mut b = bancada();
    let casa = espaco(&mut b.banco, "Casa");
    let reserva = conta(&mut b.banco, casa.id, "Reserva");
    let visa = cartao(&mut b.banco, casa.id, 3, 10, None);
    assert_eq!(
        meta(&mut b, casa.id, visa.id, 1000, "2026-12", "2027-01").map(|_| ()),
        Err(Erro::Referencia)
    );
    assert_eq!(
        meta(&mut b, casa.id, reserva.id, 0, "2026-12", "2027-01").map(|_| ()),
        Err(Erro::Invalido(Invalido::Meta))
    );
    assert_eq!(
        meta(&mut b, casa.id, reserva.id, 1000, "2027-02", "2027-01").map(|_| ()),
        Err(Erro::Invalido(Invalido::Meta))
    );
    let primeira = meta(&mut b, casa.id, reserva.id, 1000, "2026-12", "2027-01").expect("meta");
    assert_eq!(
        meta(&mut b, casa.id, reserva.id, 2000, "2026-12", "2027-03").map(|_| ()),
        Err(Erro::EmUso)
    );
    assert_eq!(
        b.banco.excluir::<Conta>(reserva.id).map(|_| ()),
        Err(Erro::EmUso)
    );
    // excluida a meta, a conta fica livre para outra e para ser excluida
    b.banco
        .excluir::<Objetivo>(primeira.id)
        .expect("excluir meta");
    assert!(meta(&mut b, casa.id, reserva.id, 2000, "2026-12", "2027-03").is_ok());
}

#[test]
fn teto_e_meta_vao_para_outro_aparelho_pelas_operacoes() {
    let mut origem = bancada();
    let casa = espaco(&mut origem.banco, "Casa");
    let reserva = conta(&mut origem.banco, casa.id, "Reserva");
    teto(&mut origem, casa.id, None, Some(300_000), "2026-01");
    meta(
        &mut origem,
        casa.id,
        reserva.id,
        600_000,
        "2026-07",
        "2027-06",
    )
    .expect("meta");
    let operacoes = origem.banco.operacoes().expect("operacoes");

    let mut destino = bancada();
    assert_eq!(destino.banco.receber(&operacoes), Ok(operacoes.len()));
    let hoje = dia("2026-12-17");
    assert_eq!(
        destino.banco.plano(casa.id, hoje),
        origem.banco.plano(casa.id, hoje)
    );
    assert_eq!(destino.banco.tetos(casa.id), origem.banco.tetos(casa.id));
    assert_eq!(destino.banco.metas(casa.id), origem.banco.metas(casa.id));
}

#[test]
fn confirmar_a_fixa_nao_muda_o_plano_mesmo_com_o_sinal_contrario_a_categoria() {
    let mut b = bancada();
    let casa = espaco(&mut b.banco, "Casa");
    let corrente = conta(&mut b.banco, casa.id, "Corrente");
    let mercado = categoria(&mut b.banco, casa.id, "Mercado", None);
    let salario = b
        .banco
        .criar(
            casa.id,
            campos_da_categoria("Salario", Natureza::Receita, None),
        )
        .expect("receita");
    teto(&mut b, casa.id, None, Some(100_000), "2026-01");
    // estorno previsto na despesa e desconto previsto na receita, os dois ainda por vencer no mes
    fixa(
        &mut b,
        casa.id,
        corrente.id,
        Some(mercado.id),
        5_000,
        "2026-12-20",
    );
    fixa(
        &mut b,
        casa.id,
        corrente.id,
        Some(salario.id),
        -5_000,
        "2026-12-21",
    );
    let hoje = dia("2026-12-17");
    let antes = b.banco.plano(casa.id, hoje).expect("antes");
    for p in b
        .banco
        .previstas(casa.id, dia("2026-12-01"), dia("2026-12-31"), hoje)
        .expect("previstas")
    {
        b.banco
            .confirmar(p.recorrencia.id, p.competencia, Default::default())
            .expect("confirmar");
    }
    let depois = b.banco.plano(casa.id, hoje).expect("depois");
    assert_eq!(depois.sobra, antes.sobra);
    assert_eq!(depois.renda_prevista, antes.renda_prevista);
    let gasto = |p: &fin_core::tipos::PlanoDoMes| {
        p.categorias
            .iter()
            .find(|c| c.categoria == Some(mercado.id))
            .map(|c| c.gasto)
    };
    assert_eq!(gasto(&depois), gasto(&antes));
    assert_eq!(gasto(&antes), Some(c(-5_000)));
}
