// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! As contas fixas: previstas, confirmar, pular, a competencia que nao duplica e as sugestoes do historico.

mod comum;

use comum::{bancada, c, campos_do_lancamento, cartao, categoria, conta, dia, espaco, lancamento};
use fin_core::banco::Banco;
use fin_core::tipos::{
    CamposLancamento, CamposRecorrencia, Categoria, Competencia, Conta, Frequencia, Id, Lancamento,
    Mes, Pulo, Recorrencia,
};
use fin_core::{Erro, Sugestao};

fn mes(texto: &str) -> Competencia {
    Competencia::Mes(Mes::de_iso(texto).expect("mes"))
}

fn fixa(
    banco: &mut Banco,
    espaco: Id,
    conta: Id,
    descricao: &str,
    centavos: i64,
    (frequencia, dia_do_mes, inicio): (Frequencia, Option<u8>, &str),
) -> Recorrencia {
    banco
        .criar(
            espaco,
            CamposRecorrencia {
                conta: Some(conta),
                valor: Some(c(centavos)),
                descricao: Some(descricao.to_string()),
                frequencia: Some(frequencia),
                dia: Some(dia_do_mes),
                inicio: Some(dia(inicio)),
                ..Default::default()
            },
        )
        .expect("criar conta fixa")
}

/// (data, descricao, atrasada) das previstas.
fn previstas(
    banco: &Banco,
    espaco: Id,
    de: &str,
    ate: &str,
    hoje: &str,
) -> Vec<(String, String, bool)> {
    banco
        .previstas(espaco, dia(de), dia(ate), dia(hoje))
        .expect("previstas")
        .into_iter()
        .map(|p| (p.data.to_string(), p.recorrencia.descricao, p.atrasada))
        .collect()
}

struct Casa {
    b: comum::Bancada,
    casa: Id,
    corrente: Conta,
    aluguel: Recorrencia,
    salario: Recorrencia,
    feira: Recorrencia,
}

fn casa() -> Casa {
    let mut b = bancada();
    let casa = espaco(&mut b.banco, "Casa").id;
    let corrente = conta(&mut b.banco, casa, "Corrente");
    let aluguel = fixa(
        &mut b.banco,
        casa,
        corrente.id,
        "Aluguel",
        -150_000,
        (Frequencia::Mensal, Some(5), "2026-11-05"),
    );
    let salario = fixa(
        &mut b.banco,
        casa,
        corrente.id,
        "Salario",
        500_000,
        (Frequencia::Mensal, Some(31), "2026-10-31"),
    );
    let feira = fixa(
        &mut b.banco,
        casa,
        corrente.id,
        "Feira",
        -8000,
        (Frequencia::Semanal, None, "2026-12-28"),
    );
    Casa {
        b,
        casa,
        corrente,
        aluguel,
        salario,
        feira,
    }
}

#[test]
fn previstas_por_data_com_as_atrasadas_marcadas() {
    let k = casa();
    let p = |d: &str, s: &str, a: bool| (d.to_string(), s.to_string(), a);
    assert_eq!(
        previstas(&k.b.banco, k.casa, "2026-12-01", "2027-01-31", "2026-12-14"),
        [
            p("2026-12-05", "Aluguel", true),
            p("2026-12-28", "Feira", false),
            p("2026-12-31", "Salario", false),
            p("2027-01-04", "Feira", false),
            p("2027-01-05", "Aluguel", false),
            p("2027-01-11", "Feira", false),
            p("2027-01-18", "Feira", false),
            p("2027-01-25", "Feira", false),
            p("2027-01-31", "Salario", false),
        ]
    );
    let todas =
        k.b.banco
            .previstas(
                k.casa,
                dia("2026-12-01"),
                dia("2026-12-31"),
                dia("2026-12-14"),
            )
            .expect("previstas");
    assert_eq!(todas[0].competencia, mes("2026-12"));
    assert_eq!(todas[0].recorrencia, k.aluguel);
    assert_eq!(todas[1].competencia, Competencia::Dia(dia("2026-12-28")));
    assert_eq!(
        k.b.banco.recorrencias(k.casa),
        Ok(vec![k.aluguel.clone(), k.salario.clone(), k.feira.clone()])
    );
    // a borda: no proprio dia ainda nao esta atrasada; no dia seguinte, esta
    assert_eq!(
        previstas(&k.b.banco, k.casa, "2026-12-01", "2026-12-10", "2026-12-05"),
        [p("2026-12-05", "Aluguel", false)]
    );
    assert_eq!(
        previstas(&k.b.banco, k.casa, "2026-12-01", "2026-12-10", "2026-12-06"),
        [p("2026-12-05", "Aluguel", true)]
    );
}

#[test]
fn confirmar_no_cartao_respeita_a_fatura_escolhida() {
    let mut b = bancada();
    let casa = espaco(&mut b.banco, "Casa");
    let visa = cartao(&mut b.banco, casa.id, 28, 5, None);
    let streaming = fixa(
        &mut b.banco,
        casa.id,
        visa.id,
        "Streaming",
        -3990,
        (Frequencia::Mensal, Some(10), "2026-12-10"),
    );
    // sem escolha: a fatura sai da data (dia 10 com fechamento 28 = fatura do mes seguinte)
    let dezembro = b
        .banco
        .confirmar(streaming.id, mes("2026-12"), CamposLancamento::default())
        .expect("dezembro");
    assert_eq!(dezembro.fatura, Mes::de_iso("2027-01").ok());
    // com escolha: a fatura escolhida vale, mesmo diferente da que a data daria
    let janeiro = b
        .banco
        .confirmar(
            streaming.id,
            mes("2027-01"),
            CamposLancamento {
                fatura: Some(Some(Mes::de_iso("2027-03").expect("mes"))),
                ..Default::default()
            },
        )
        .expect("janeiro");
    assert_eq!(janeiro.fatura, Mes::de_iso("2027-03").ok());
}

#[test]
fn confirmar_vira_lancamento_e_a_competencia_nao_duplica() {
    let mut k = casa();
    let pago =
        k.b.banco
            .confirmar(
                k.aluguel.id,
                mes("2026-12"),
                CamposLancamento {
                    valor: Some(valor_ajustado()),
                    ..Default::default()
                },
            )
            .expect("confirmar");
    assert_eq!(
        (pago.conta, pago.valor, pago.data, pago.descricao.as_str()),
        (
            k.corrente.id,
            valor_ajustado(),
            dia("2026-12-05"),
            "Aluguel"
        )
    );
    assert_eq!(
        (pago.recorrencia, pago.competencia),
        (Some(k.aluguel.id), Some(mes("2026-12")))
    );
    assert_eq!(saldo_da_corrente(&k), Ok(valor_ajustado()));
    assert_eq!(
        previstas(&k.b.banco, k.casa, "2026-12-01", "2026-12-10", "2026-12-14"),
        Vec::<(String, String, bool)>::new()
    );
    // a mesma competencia de novo: recusada, confirmando ou pulando
    assert_eq!(
        k.b.banco
            .confirmar(k.aluguel.id, mes("2026-12"), CamposLancamento::default()),
        Err(Erro::JaResolvida)
    );
    assert_eq!(
        k.b.banco.pular(k.aluguel.id, mes("2026-12")).map(|_| ()),
        Err(Erro::JaResolvida)
    );
    // pela criacao direta tambem
    assert_eq!(
        k.b.banco.criar::<CamposLancamento>(
            k.casa,
            CamposLancamento {
                recorrencia: Some(k.aluguel.id),
                competencia: Some(mes("2026-12")),
                ..campos_do_lancamento(k.corrente.id, -1, "2026-12-05")
            },
        ),
        Err(Erro::JaResolvida)
    );
    // excluir o lancamento devolve a prevista; restaurar com outra confirmacao viva e' recusado
    k.b.banco.excluir::<Lancamento>(pago.id).expect("excluir");
    assert_eq!(
        previstas(&k.b.banco, k.casa, "2026-12-01", "2026-12-10", "2026-12-14").len(),
        1
    );
    let de_novo =
        k.b.banco
            .confirmar(k.aluguel.id, mes("2026-12"), CamposLancamento::default())
            .expect("confirmar de novo");
    assert_eq!(de_novo.valor, c(-150_000));
    assert_eq!(
        k.b.banco.restaurar::<Lancamento>(pago.id).map(|_| ()),
        Err(Erro::JaResolvida)
    );
    // o mes seguinte e a virada do ano sao outras competencias
    for competencia in ["2027-01", "2027-02"] {
        k.b.banco
            .confirmar(k.aluguel.id, mes(competencia), CamposLancamento::default())
            .expect(competencia);
    }
}

fn valor_ajustado() -> fin_core::tipos::Dinheiro {
    c(-151_000)
}

fn saldo_da_corrente(k: &Casa) -> Result<fin_core::tipos::Dinheiro, Erro> {
    k.b.banco.saldo(k.corrente.id, None)
}

#[test]
fn confirmar_usa_a_fixa_e_troca_o_que_vier() {
    let mut k = casa();
    let poupanca = conta(&mut k.b.banco, k.casa, "Poupanca");
    let moradia = categoria(&mut k.b.banco, k.casa, "Moradia", None);
    let pago =
        k.b.banco
            .confirmar(
                k.salario.id,
                mes("2026-11"),
                CamposLancamento {
                    conta: Some(poupanca.id),
                    categoria: Some(Some(moradia.id)),
                    data: Some(dia("2026-12-01")),
                    descricao: Some("Salario de novembro".to_string()),
                    ..Default::default()
                },
            )
            .expect("confirmar");
    assert_eq!(
        (
            pago.conta,
            pago.categoria,
            pago.data,
            pago.descricao.as_str(),
            pago.valor
        ),
        (
            poupanca.id,
            Some(moradia.id),
            dia("2026-12-01"),
            "Salario de novembro",
            c(500_000)
        )
    );
    // novembro tem 30 dias: a ocorrencia do dia 31 caiu no 30
    let sem_ajuste =
        k.b.banco
            .confirmar(k.salario.id, mes("2027-02"), CamposLancamento::default())
            .expect("fevereiro");
    assert_eq!(sem_ajuste.data, dia("2027-02-28"));
    let feira =
        k.b.banco
            .confirmar(
                k.feira.id,
                Competencia::Dia(dia("2027-01-04")),
                CamposLancamento::default(),
            )
            .expect("feira");
    assert_eq!(feira.data, dia("2027-01-04"));
}

#[test]
fn competencia_que_a_fixa_nao_tem_e_recusada() {
    let mut k = casa();
    for (fixa, competencia) in [
        (k.aluguel.id, mes("2026-10")),
        (k.aluguel.id, Competencia::Ano(2026)),
        (k.aluguel.id, Competencia::Dia(dia("2026-12-05"))),
        (k.feira.id, Competencia::Dia(dia("2026-12-29"))),
        (k.feira.id, mes("2027-01")),
    ] {
        assert_eq!(
            k.b.banco
                .confirmar(fixa, competencia, CamposLancamento::default())
                .map(|_| ()),
            Err(Erro::Competencia),
            "{competencia}"
        );
        assert_eq!(
            k.b.banco.pular(fixa, competencia).map(|_| ()),
            Err(Erro::Competencia),
            "{competencia}"
        );
    }
    assert_eq!(
        k.b.banco
            .confirmar(
                comum::id_que_nao_existe(),
                mes("2026-12"),
                CamposLancamento::default()
            )
            .map(|_| ()),
        Err(Erro::NaoEncontrado)
    );
}

#[test]
fn pular_tira_das_previstas_e_desfaz() {
    let mut k = casa();
    let pulo =
        k.b.banco
            .pular(k.salario.id, mes("2026-12"))
            .expect("pular");
    assert_eq!(
        (pulo.recorrencia, pulo.competencia, pulo.espaco),
        (k.salario.id, mes("2026-12"), k.casa)
    );
    let datas = |k: &Casa| {
        previstas(&k.b.banco, k.casa, "2026-12-29", "2026-12-31", "2026-12-14")
            .into_iter()
            .map(|p| p.1)
            .collect::<Vec<_>>()
    };
    assert_eq!(datas(&k), Vec::<String>::new());
    assert_eq!(
        k.b.banco.pular(k.salario.id, mes("2026-12")).map(|_| ()),
        Err(Erro::JaResolvida)
    );
    assert_eq!(
        k.b.banco
            .confirmar(k.salario.id, mes("2026-12"), CamposLancamento::default())
            .map(|_| ()),
        Err(Erro::JaResolvida)
    );
    k.b.banco.excluir::<Pulo>(pulo.id).expect("desfazer");
    assert_eq!(datas(&k), ["Salario"]);
    k.b.banco
        .confirmar(k.salario.id, mes("2026-12"), CamposLancamento::default())
        .expect("confirmar");
    assert_eq!(
        k.b.banco.restaurar::<Pulo>(pulo.id).map(|_| ()),
        Err(Erro::JaResolvida)
    );
}

#[test]
fn excluir_a_fixa_tira_as_previstas_e_deixa_o_que_foi_confirmado() {
    let mut k = casa();
    let pago =
        k.b.banco
            .confirmar(k.aluguel.id, mes("2026-12"), CamposLancamento::default())
            .expect("confirmar");
    // a conta e a categoria de uma fixa viva nao podem ser excluidas
    let moradia = categoria(&mut k.b.banco, k.casa, "Moradia", None);
    let luz = fixa(
        &mut k.b.banco,
        k.casa,
        k.corrente.id,
        "Luz",
        -100,
        (Frequencia::Mensal, None, "2026-12-01"),
    );
    k.b.banco
        .alterar(
            luz.id,
            CamposRecorrencia {
                categoria: Some(Some(moradia.id)),
                ..Default::default()
            },
        )
        .expect("categoria");
    assert_eq!(
        k.b.banco.excluir::<Categoria>(moradia.id).map(|_| ()),
        Err(Erro::EmUso)
    );
    k.b.banco
        .excluir::<Recorrencia>(luz.id)
        .expect("excluir luz");
    k.b.banco
        .excluir::<Categoria>(moradia.id)
        .expect("agora sai");

    k.b.banco
        .excluir::<Recorrencia>(k.aluguel.id)
        .expect("excluir");
    assert!(
        previstas(&k.b.banco, k.casa, "2026-12-01", "2027-12-31", "2026-12-14")
            .iter()
            .all(|p| p.1 != "Aluguel")
    );
    assert_eq!(k.b.banco.obter::<Lancamento>(pago.id), Ok(pago.clone()));
    assert_eq!(
        k.b.banco
            .confirmar(k.aluguel.id, mes("2027-01"), CamposLancamento::default())
            .map(|_| ()),
        Err(Erro::NaoEncontrado)
    );
    assert_eq!(
        k.b.banco.pular(k.aluguel.id, mes("2027-01")).map(|_| ()),
        Err(Erro::NaoEncontrado)
    );
    // o lancamento confirmado continua editavel, mesmo com a fixa excluida
    let editado: Lancamento =
        k.b.banco
            .alterar(
                pago.id,
                CamposLancamento {
                    descricao: Some("Aluguel de dezembro".to_string()),
                    ..Default::default()
                },
            )
            .expect("editar");
    assert_eq!(editado.competencia, Some(mes("2026-12")));
}

#[test]
fn mudar_a_regra_nao_trava_o_que_ja_foi_confirmado() {
    let mut k = casa();
    let pago =
        k.b.banco
            .confirmar(k.aluguel.id, mes("2026-12"), CamposLancamento::default())
            .expect("confirmar");
    k.b.banco
        .alterar(
            k.aluguel.id,
            CamposRecorrencia {
                frequencia: Some(Frequencia::Anual),
                ..Default::default()
            },
        )
        .expect("virar anual");
    let editado: Lancamento =
        k.b.banco
            .alterar(
                pago.id,
                CamposLancamento {
                    valor: Some(c(-1)),
                    ..Default::default()
                },
            )
            .expect("editar");
    assert_eq!(editado.valor, c(-1));
}

#[test]
fn fixa_conta_que_nao_existe_ou_e_de_outro_espaco_e_recusada() {
    let mut k = casa();
    let outra = espaco(&mut k.b.banco, "Outra").id;
    let de_fora = conta(&mut k.b.banco, outra, "De fora");
    for conta in [de_fora.id, comum::id_que_nao_existe()] {
        assert_eq!(
            k.b.banco
                .criar::<CamposRecorrencia>(
                    k.casa,
                    CamposRecorrencia {
                        conta: Some(conta),
                        valor: Some(c(-1)),
                        frequencia: Some(Frequencia::Mensal),
                        inicio: Some(dia("2026-12-01")),
                        ..Default::default()
                    },
                )
                .map(|_| ()),
            Err(Erro::Referencia)
        );
    }
    assert_eq!(
        k.b.banco.excluir::<Conta>(k.corrente.id).map(|_| ()),
        Err(Erro::EmUso)
    );
    // lancamento que cita fixa de outro espaco ou que nao existe
    let fora = fixa(
        &mut k.b.banco,
        outra,
        de_fora.id,
        "Fora",
        -1,
        (Frequencia::Mensal, None, "2026-12-01"),
    );
    for recorrencia in [fora.id, comum::id_que_nao_existe()] {
        assert_eq!(
            k.b.banco
                .criar::<CamposLancamento>(
                    k.casa,
                    CamposLancamento {
                        recorrencia: Some(recorrencia),
                        competencia: Some(mes("2026-12")),
                        ..campos_do_lancamento(k.corrente.id, -1, "2026-12-01")
                    },
                )
                .map(|_| ()),
            Err(Erro::Referencia)
        );
    }
}

#[test]
fn dois_aparelhos_confirmando_a_mesma_competencia_nao_duplicam() {
    let mut a = casa();
    let mut b = bancada();
    b.banco
        .receber(&a.b.banco.operacoes().expect("operacoes"))
        .expect("copiar");
    a.b.banco
        .confirmar(a.aluguel.id, mes("2026-12"), CamposLancamento::default())
        .expect("confirmar em a");
    b.banco
        .confirmar(a.aluguel.id, mes("2026-12"), CamposLancamento::default())
        .expect("confirmar em b");
    let antes =
        a.b.banco
            .lancamentos(a.casa, dia("2026-01-01"), dia("2027-12-31"))
            .expect("antes");
    assert!(a
        .b
        .banco
        .receber(&b.banco.operacoes().expect("operacoes de b"))
        .is_err());
    assert_eq!(
        a.b.banco
            .lancamentos(a.casa, dia("2026-01-01"), dia("2027-12-31")),
        Ok(antes)
    );
}

#[test]
fn fixa_anual_e_virada_de_ano() {
    let mut k = casa();
    let ipva = fixa(
        &mut k.b.banco,
        k.casa,
        k.corrente.id,
        "IPVA",
        -200_000,
        (Frequencia::Anual, Some(20), "2026-01-20"),
    );
    let p = previstas(&k.b.banco, k.casa, "2026-12-15", "2028-12-31", "2026-12-14");
    let do_ipva: Vec<String> = p
        .into_iter()
        .filter(|x| x.1 == "IPVA")
        .map(|x| x.0)
        .collect();
    assert_eq!(do_ipva, ["2027-01-20", "2028-01-20"]);
    k.b.banco
        .confirmar(ipva.id, Competencia::Ano(2027), CamposLancamento::default())
        .expect("2027");
    assert_eq!(
        k.b.banco
            .confirmar(ipva.id, Competencia::Ano(2027), CamposLancamento::default())
            .map(|_| ()),
        Err(Erro::JaResolvida)
    );
    k.b.banco
        .confirmar(ipva.id, Competencia::Ano(2028), CamposLancamento::default())
        .expect("2028");
}

#[test]
fn sugestoes_saem_do_que_se_repete() {
    let mut b = bancada();
    let casa = espaco(&mut b.banco, "Casa").id;
    let corrente = conta(&mut b.banco, casa, "Corrente");
    let visa = cartao(&mut b.banco, casa, 28, 5, None);
    let lancar = |b: &mut Banco, conta: Id, descricao: &str, centavos: i64, data: &str| {
        b.criar::<CamposLancamento>(
            casa,
            CamposLancamento {
                descricao: Some(descricao.to_string()),
                ..campos_do_lancamento(conta, centavos, data)
            },
        )
        .expect("lancar")
    };
    for (data, centavos) in [
        ("2026-09-09", -5590),
        ("2026-10-10", -5590),
        ("2026-11-11", -5590),
        ("2026-12-10", -5590),
    ] {
        lancar(&mut b.banco, visa.id, "Netflix", centavos, data);
    }
    for data in ["2026-09-05", "2026-10-25", "2026-11-05"] {
        lancar(&mut b.banco, corrente.id, "Academia", -9990, data);
    }
    for (data, centavos) in [
        ("2026-10-15", -18_000),
        ("2026-11-14", -20_500),
        ("2026-12-12", -19_000),
    ] {
        lancar(&mut b.banco, corrente.id, "Luz", centavos, data);
    }
    for (data, centavos) in [
        ("2026-10-03", -30_000),
        ("2026-11-03", -9000),
        ("2026-12-03", -45_000),
    ] {
        lancar(&mut b.banco, corrente.id, "Mercado", centavos, data);
    }
    for data in ["2026-09-30", "2026-10-31", "2026-11-30"] {
        lancar(&mut b.banco, corrente.id, "Salario", 500_000, data);
    }
    for data in ["2026-11-20", "2026-12-20"] {
        lancar(&mut b.banco, corrente.id, "Freela", 100_000, data);
    }
    for (data, centavos) in [
        ("2026-10-01", -1000),
        ("2026-11-01", 1000),
        ("2026-12-01", -1000),
    ] {
        lancar(&mut b.banco, corrente.id, "Pix Joao", centavos, data);
    }
    for (data, descricao) in [
        ("2026-10-08", "Condomínio"),
        ("2026-11-08", "condominio"),
        ("2026-12-08", "CONDOMINIO"),
    ] {
        lancar(&mut b.banco, corrente.id, descricao, -80_000, data);
    }
    // fora da janela de 4 meses: agosto nao conta
    for data in ["2026-08-15", "2026-09-15"] {
        lancar(&mut b.banco, corrente.id, "Seguro", -7000, data);
    }
    lancar(&mut b.banco, corrente.id, "Seguro", -7000, "2026-10-15");
    // na mesma conta, sem descricao, e parcela: nao contam
    for data in ["2026-09-07", "2026-10-07", "2026-11-07"] {
        lancamento(&mut b.banco, casa, corrente.id, -500, data);
    }
    b.parcelar_para_teste(casa, visa.id);

    let resumo = |b: &Banco| -> Vec<(String, i64, u8, u8)> {
        b.sugestoes(casa, dia("2026-12-14"))
            .expect("sugestoes")
            .into_iter()
            .map(|s| (s.descricao, s.valor.centavos(), s.dia, s.meses))
            .collect()
    };
    let s = |d: &str, v: i64, dia: u8, m: u8| (d.to_string(), v, dia, m);
    assert_eq!(
        resumo(&b.banco),
        [
            s("Salario", 500_000, 30, 3),
            s("CONDOMINIO", -80_000, 8, 3),
            s("Luz", -19_000, 12, 3),
            s("Netflix", -5590, 10, 4),
        ]
    );
    let todas = b
        .banco
        .sugestoes(casa, dia("2026-12-14"))
        .expect("sugestoes");
    assert_eq!(todas[3].conta, visa.id);
    assert!(
        todas.iter().all(|s| s.ultima.dia() == s.dia
            && s.ultima <= dia("2026-12-14")
            && s.ultima >= dia("2026-11-01")),
        "{todas:?}"
    );
    assert_eq!(todas[0].categoria, None);
    // virou fixa (com outra caixa na descricao): some
    fixa(
        &mut b.banco,
        casa,
        visa.id,
        "NETFLIX",
        -5590,
        (Frequencia::Mensal, Some(10), "2026-12-10"),
    );
    assert_eq!(resumo(&b.banco).len(), 3);
    assert_eq!(
        (
            Sugestao::JANELA_MESES,
            Sugestao::MESES_MINIMOS,
            Sugestao::FOLGA_DIAS,
            Sugestao::FOLGA_VALOR_PCT
        ),
        (4, 3, 5, 15)
    );
}

/// Atalho para a compra parcelada do teste de sugestoes.
trait ParcelarParaTeste {
    fn parcelar_para_teste(&mut self, espaco: Id, conta: Id);
}

impl ParcelarParaTeste for comum::Bancada {
    fn parcelar_para_teste(&mut self, espaco: Id, conta: Id) {
        self.banco
            .parcelar(
                espaco,
                CamposLancamento {
                    descricao: Some("Sofa".to_string()),
                    ..campos_do_lancamento(conta, -30_000, "2026-10-02")
                },
                3,
            )
            .expect("parcelar");
    }
}

#[test]
fn sugestao_no_limite_das_folgas() {
    let mut b = bancada();
    let casa = espaco(&mut b.banco, "Casa").id;
    let corrente = conta(&mut b.banco, casa, "Corrente");
    let lancar = |b: &mut Banco, descricao: &str, centavos: i64, data: &str| {
        b.criar::<CamposLancamento>(
            casa,
            CamposLancamento {
                descricao: Some(descricao.to_string()),
                ..campos_do_lancamento(corrente.id, centavos, data)
            },
        )
        .expect("lancar")
    };
    // 5 dias de folga entra; 6 nao
    for (data, d) in [
        ("2026-10-01", "A"),
        ("2026-11-06", "A"),
        ("2026-12-03", "A"),
    ] {
        lancar(&mut b.banco, d, -1000, data);
    }
    for (data, d) in [
        ("2026-10-01", "B"),
        ("2026-11-07", "B"),
        ("2026-12-03", "B"),
    ] {
        lancar(&mut b.banco, d, -1000, data);
    }
    // em volta do mes: 28, 30 e 2 estao a 5 dias e entram; 27, 30 e 2 estao a 6 e nao
    for (data, d) in [
        ("2026-10-28", "G"),
        ("2026-11-30", "G"),
        ("2026-12-02", "G"),
    ] {
        lancar(&mut b.banco, d, -1000, data);
    }
    for (data, d) in [
        ("2026-10-27", "H"),
        ("2026-11-30", "H"),
        ("2026-12-02", "H"),
    ] {
        lancar(&mut b.banco, d, -1000, data);
    }
    // 15% da mediana entra; mais que isso nao (mediana 10000: 8500 e 11500 entram, 11501 nao)
    for (data, v) in [
        ("2026-10-05", -8500),
        ("2026-11-05", -10_000),
        ("2026-12-05", -11_500),
    ] {
        lancar(&mut b.banco, "C", v, data);
    }
    for (data, v) in [
        ("2026-10-05", -8500),
        ("2026-11-05", -10_000),
        ("2026-12-05", -11_501),
    ] {
        lancar(&mut b.banco, "D", v, data);
    }
    // quatro meses: a mediana e' o menor dos dois do meio (com o maior, 11,60 entraria)
    for (data, v) in [
        ("2026-09-05", -1000),
        ("2026-10-05", -1000),
        ("2026-11-05", -1160),
        ("2026-12-05", -1160),
    ] {
        lancar(&mut b.banco, "E", v, data);
    }
    // dois no mesmo mes: vale o ultimo
    for (data, v) in [
        ("2026-10-05", -1000),
        ("2026-11-05", -1000),
        ("2026-12-01", -9999),
        ("2026-12-05", -1000),
    ] {
        lancar(&mut b.banco, "F", v, data);
    }
    let nomes: Vec<String> = b
        .banco
        .sugestoes(casa, dia("2026-12-14"))
        .expect("sugestoes")
        .into_iter()
        .map(|s| s.descricao)
        .collect();
    assert_eq!(nomes, ["C", "A", "F", "G"]);
}

#[test]
fn lancamento_confirmado_nao_vira_sugestao() {
    let mut k = casa();
    for competencia in ["2026-11", "2026-12", "2027-01"] {
        k.b.banco
            .confirmar(k.aluguel.id, mes(competencia), CamposLancamento::default())
            .expect(competencia);
    }
    k.b.banco
        .excluir::<Recorrencia>(k.aluguel.id)
        .expect("excluir a fixa");
    assert_eq!(k.b.banco.sugestoes(k.casa, dia("2027-01-14")), Ok(vec![]));
}

#[test]
fn a_fixa_com_fim_volta_do_banco_com_o_fim() {
    let mut b = bancada();
    let casa = espaco(&mut b.banco, "Casa").id;
    let corrente = conta(&mut b.banco, casa, "Corrente");
    let curso = b
        .banco
        .criar(
            casa,
            CamposRecorrencia {
                conta: Some(corrente.id),
                valor: Some(c(-30_000)),
                frequencia: Some(Frequencia::Mensal),
                inicio: Some(dia("2026-12-10")),
                fim: Some(Some(dia("2027-03-10"))),
                ..Default::default()
            },
        )
        .expect("criar fixa com fim");
    let lida: Recorrencia = b.banco.obter(curso.id).expect("ler");
    assert_eq!(lida.fim, Some(dia("2027-03-10")));
    assert_eq!(lida, curso);
}

#[test]
fn atrasada_de_meses_atras_continua_prevista() {
    let k = casa();
    // aluguel desde 05/11 sem nenhuma confirmacao: em 14/02 sao quatro meses devidos, nao so' o de janeiro
    let datas: Vec<String> =
        previstas(&k.b.banco, k.casa, "1900-01-01", "2027-02-14", "2027-02-14")
            .into_iter()
            .filter(|(_, s, a)| s == "Aluguel" && *a)
            .map(|(d, _, _)| d)
            .collect();
    assert_eq!(
        datas,
        ["2026-11-05", "2026-12-05", "2027-01-05", "2027-02-05"]
    );
}

#[test]
fn o_que_caiu_antes_do_cadastro_nao_e_devido() {
    fn dez_de_dezembro() -> i64 {
        // 2026-12-10 15:00 UTC
        1_796_914_800_000
    }
    let mut b = bancada();
    b.banco = b.banco.com_relogio(dez_de_dezembro);
    let casa = espaco(&mut b.banco, "Casa").id;
    let corrente = conta(&mut b.banco, casa, "Corrente");
    fixa(
        &mut b.banco,
        casa,
        corrente.id,
        "Aluguel",
        -150_000,
        (Frequencia::Mensal, Some(9), "2020-01-09"),
    );
    // cadastrado em 10/12 com inicio em 2020: so' a partir da vespera do cadastro (folga do fuso)
    let p = previstas(&b.banco, casa, "1900-01-01", "2027-01-31", "2026-12-14");
    let datas: Vec<&str> = p.iter().map(|(d, _, _)| d.as_str()).collect();
    assert_eq!(datas, ["2026-12-09", "2027-01-09"]);
}

/// As datas das atrasadas do aluguel da casa em `hoje`.
fn aluguel_atrasado(k: &Casa, hoje: &str) -> Vec<String> {
    previstas(&k.b.banco, k.casa, "1900-01-01", hoje, hoje)
        .into_iter()
        .filter(|(_, s, a)| s == "Aluguel" && *a)
        .map(|(d, _, _)| d)
        .collect()
}

#[test]
fn resolver_a_mais_nova_nao_tira_as_atrasadas_de_antes() {
    let mut k = casa();
    // janeiro lancado: novembro e dezembro, nunca lancados, continuam na agenda, com fevereiro
    k.b.banco
        .confirmar(k.aluguel.id, mes("2027-01"), Default::default())
        .expect("janeiro");
    assert_eq!(
        aluguel_atrasado(&k, "2027-02-14"),
        ["2026-11-05", "2026-12-05", "2027-02-05"]
    );
    // cada uma sai quando e' lancada ou pulada, e so' ela
    k.b.banco
        .pular(k.aluguel.id, mes("2027-02"))
        .expect("fevereiro");
    k.b.banco
        .pular(k.aluguel.id, mes("2026-11"))
        .expect("novembro");
    assert_eq!(aluguel_atrasado(&k, "2027-02-14"), ["2026-12-05"]);
}

#[test]
fn a_resolvida_adiantada_nao_encerra_as_atrasadas() {
    let mut k = casa();
    // janeiro lancado antes de vencer (05/01): novembro e dezembro continuam devidos em 02/01
    k.b.banco
        .confirmar(k.aluguel.id, mes("2027-01"), Default::default())
        .expect("janeiro");
    assert_eq!(
        aluguel_atrasado(&k, "2027-01-02"),
        ["2026-11-05", "2026-12-05"]
    );
}

#[test]
fn semanal_com_mais_de_mil_semanas_nao_perde_as_ultimas() {
    let mut b = bancada();
    let casa = espaco(&mut b.banco, "Casa").id;
    let corrente = conta(&mut b.banco, casa, "Corrente");
    // cadastrada no relogio de teste (01/01/2026); 21 anos de segundas-feiras = mais de mil ocorrencias
    fixa(
        &mut b.banco,
        casa,
        corrente.id,
        "Diarista",
        -15_000,
        (Frequencia::Semanal, None, "2026-01-05"),
    );
    let p = previstas(&b.banco, casa, "1900-01-01", "2046-12-31", "2026-01-02");
    assert!(p.len() > fin_core::tipos::Regra::OCORRENCIAS_MAXIMAS);
    assert_eq!(p.first().map(|(d, _, _)| d.as_str()), Some("2026-01-05"));
    // a ultima segunda-feira de 2046
    assert_eq!(p.last().map(|(d, _, _)| d.as_str()), Some("2046-12-31"));
}

#[test]
fn lote_cheio_que_acaba_no_ultimo_dia_aceito_nao_falha() {
    let mut b = bancada();
    let casa = espaco(&mut b.banco, "Casa").id;
    let corrente = conta(&mut b.banco, casa, "Corrente");
    // a milesima ocorrencia cai em 31/12/2999, o ultimo dia que a data aceita
    fixa(
        &mut b.banco,
        casa,
        corrente.id,
        "Diarista",
        -15_000,
        (Frequencia::Semanal, None, "2980-11-07"),
    );
    let p = previstas(&b.banco, casa, "1900-01-01", "2999-12-31", "2026-01-02");
    assert_eq!(p.len(), fin_core::tipos::Regra::OCORRENCIAS_MAXIMAS);
    assert_eq!(p.last().map(|(d, _, _)| d.as_str()), Some("2999-12-31"));
}

/// O aparelho que esteve com a data adiantada: o relogio das operacoes fica no futuro para sempre, e a conta fixa
/// cadastrada depois, com a data certa, sumia da agenda.
#[test]
fn o_relogio_que_esteve_adiantado_nao_some_com_a_conta_fixa_nova() {
    // 2026-12-10 15:00 UTC
    const CERTO: i64 = 1_796_914_800_000;
    fn certo() -> i64 {
        CERTO
    }
    fn quatro_anos_adiante() -> i64 {
        CERTO + 4 * 365 * 86_400_000
    }
    let mut b = bancada();
    b.banco = b.banco.com_relogio(certo);
    let casa = espaco(&mut b.banco, "Casa").id;
    let corrente = conta(&mut b.banco, casa, "Corrente");
    let aluguel = |banco: &mut Banco| {
        fixa(
            banco,
            casa,
            corrente.id,
            "Aluguel",
            -150_000,
            (Frequencia::Mensal, Some(9), "2020-01-09"),
        )
    };
    let datas = |banco: &Banco| -> Vec<String> {
        previstas(banco, casa, "1900-01-01", "2027-01-31", "2026-12-14")
            .into_iter()
            .map(|(d, _, _)| d)
            .collect()
    };

    // cadastrada com a data errada: nao se sabe quando foi, e ela vale desde o inicio
    b.banco = b.banco.com_relogio(quatro_anos_adiante);
    let errada = aluguel(&mut b.banco);
    assert_eq!(
        datas(&b.banco).first().map(String::as_str),
        Some("2020-01-09")
    );
    b.banco.excluir::<Recorrencia>(errada.id).expect("excluir");

    // com a data de volta, a nova conta do dia em que foi mesmo cadastrada
    b.banco = b.banco.com_relogio(certo);
    let nova = aluguel(&mut b.banco);
    assert!(
        nova.criado_em.ms() > CERTO,
        "o relogio das operacoes nao volta"
    );
    assert_eq!(datas(&b.banco), ["2026-12-09", "2027-01-09"]);
}

/// O dia do ultimo teste de mudanca de regra: 2026-12-30 12:00 UTC.
fn fim_de_dezembro() -> i64 {
    1_798_632_000_000
}

/// As datas das previstas de 2026 ate' janeiro de 2027, vistas em 30/12/2026.
fn ate_janeiro(banco: &Banco, espaco: Id) -> Vec<String> {
    previstas(banco, espaco, "1900-01-01", "2027-01-31", "2026-12-30")
        .into_iter()
        .map(|(d, _, _)| d)
        .collect()
}

/// O nome, a repeticao de antes (com o dia do vencimento) e o intervalo dela, a mudanca e as datas que ficam previstas.
type CasoDeRepeticao = (
    &'static str,
    (Frequencia, Option<u8>),
    u8,
    CamposRecorrencia,
    &'static [&'static str],
);

#[test]
fn mudar_a_repeticao_nao_inventa_atrasadas() {
    let casos: [CasoDeRepeticao; 4] = [
        // toda segunda-feira, a partir de agora: as 52 do ano ja' vivido nao sao divida
        (
            "mensal vira semanal",
            (Frequencia::Mensal, Some(5)),
            1,
            CamposRecorrencia {
                frequencia: Some(Frequencia::Semanal),
                dia: Some(None),
                ..Default::default()
            },
            &["2027-01-04", "2027-01-11", "2027-01-18", "2027-01-25"],
        ),
        // os meses que o intervalo pulava nao ficam devendo
        (
            "de dois em dois meses vira todo mes",
            (Frequencia::Mensal, Some(5)),
            2,
            CamposRecorrencia {
                intervalo: Some(1),
                ..Default::default()
            },
            &["2027-01-05"],
        ),
        // o dia da semana mudou: outra sequencia de dias
        (
            "a semanal muda de dia",
            (Frequencia::Semanal, None),
            1,
            CamposRecorrencia {
                inicio: Some(dia("2026-01-08")),
                ..Default::default()
            },
            &[
                "2026-12-31",
                "2027-01-07",
                "2027-01-14",
                "2027-01-21",
                "2027-01-28",
            ],
        ),
        (
            "mensal vira anual",
            (Frequencia::Mensal, Some(5)),
            1,
            CamposRecorrencia {
                frequencia: Some(Frequencia::Anual),
                ..Default::default()
            },
            &["2027-01-05"],
        ),
    ];
    for (nome, (frequencia, dia_do_mes), intervalo, mudanca, esperadas) in casos {
        let mut b = bancada();
        let casa = espaco(&mut b.banco, "Casa").id;
        let corrente = conta(&mut b.banco, casa, "Corrente").id;
        let conta_fixa = fixa(
            &mut b.banco,
            casa,
            corrente,
            "Diarista",
            -15_000,
            (frequencia, dia_do_mes, "2026-01-05"),
        );
        b.banco
            .alterar::<CamposRecorrencia>(
                conta_fixa.id,
                CamposRecorrencia {
                    intervalo: Some(intervalo),
                    ..Default::default()
                },
            )
            .expect("intervalo");
        for p in b
            .banco
            .previstas(
                casa,
                dia("1900-01-01"),
                dia("2026-12-30"),
                dia("2026-12-30"),
            )
            .expect("previstas")
        {
            b.banco
                .confirmar(conta_fixa.id, p.competencia, CamposLancamento::default())
                .expect("em dia");
        }
        b.banco = b.banco.com_relogio(fim_de_dezembro);
        b.banco
            .alterar::<CamposRecorrencia>(conta_fixa.id, mudanca)
            .expect("mudar a repeticao");
        assert_eq!(ate_janeiro(&b.banco, casa), esperadas, "{nome}");
        // o outro aparelho, que so' recebe as operacoes, ve a mesma agenda
        let mut outro = bancada();
        let operacoes = b.banco.operacoes().expect("operacoes");
        outro.banco = outro.banco.com_relogio(fim_de_dezembro);
        outro.banco.receber(&operacoes).expect("receber");
        assert_eq!(ate_janeiro(&outro.banco, casa), esperadas, "{nome}: outro");
    }
}

#[test]
fn mudar_o_que_nao_e_a_sequencia_mantem_as_atrasadas() {
    // o dia do vencimento, o valor, o fim, e o inicio que cai na mesma sequencia: a atrasada continua devida
    let mudancas = [
        CamposRecorrencia {
            dia: Some(Some(10)),
            ..Default::default()
        },
        CamposRecorrencia {
            valor: Some(c(-20_000)),
            ..Default::default()
        },
        CamposRecorrencia {
            inicio: Some(dia("2026-03-05")),
            frequencia: Some(Frequencia::Mensal),
            intervalo: Some(1),
            ..Default::default()
        },
    ];
    for mudanca in mudancas {
        let mut b = bancada();
        let casa = espaco(&mut b.banco, "Casa").id;
        let corrente = conta(&mut b.banco, casa, "Corrente").id;
        let conta_fixa = fixa(
            &mut b.banco,
            casa,
            corrente,
            "Aluguel",
            -15_000,
            (Frequencia::Mensal, Some(5), "2026-01-05"),
        );
        b.banco = b.banco.com_relogio(fim_de_dezembro);
        b.banco
            .alterar::<CamposRecorrencia>(conta_fixa.id, mudanca.clone())
            .expect("mudar");
        let datas = ate_janeiro(&b.banco, casa);
        assert!(datas.len() >= 11, "{mudanca:?}: {datas:?}");
    }
}

/// O corte do cadastro e' por dia, e o que se deve e' por mes: trocar o dia do vencimento nao faz a primeira atrasada
/// sumir nem inventa a do mes que ja' estava pago no cadastro.
#[test]
fn trocar_o_dia_do_vencimento_nao_tira_nem_inventa_a_do_mes_do_cadastro() {
    /// 2026-10-10 12:00 UTC.
    fn cadastro() -> i64 {
        fim_de_dezembro() - 81 * 86_400_000
    }
    // (o dia de antes, os dias que ele passa a ser, um depois do outro, e as datas que ficam)
    let casos: [(u8, &[u8], &[&str]); 5] = [
        (
            15,
            &[5],
            &["2026-10-05", "2026-11-05", "2026-12-05", "2027-01-05"],
        ),
        (
            15,
            &[5, 1, 20],
            &["2026-10-20", "2026-11-20", "2026-12-20", "2027-01-20"],
        ),
        (5, &[15], &["2026-11-15", "2026-12-15", "2027-01-15"]),
        (5, &[15, 5], &["2026-11-05", "2026-12-05", "2027-01-05"]),
        (5, &[31], &["2026-11-30", "2026-12-31", "2027-01-31"]),
    ];
    for (antes, dias, esperadas) in casos {
        let mut b = bancada();
        b.banco = b.banco.com_relogio(cadastro);
        let casa = espaco(&mut b.banco, "Casa").id;
        let corrente = conta(&mut b.banco, casa, "Corrente").id;
        let aluguel = fixa(
            &mut b.banco,
            casa,
            corrente,
            "Aluguel",
            -150_000,
            (Frequencia::Mensal, Some(antes), "2026-01-01"),
        );
        b.banco = b.banco.com_relogio(fim_de_dezembro);
        for dia in dias {
            b.banco
                .alterar::<CamposRecorrencia>(
                    aluguel.id,
                    CamposRecorrencia {
                        dia: Some(Some(*dia)),
                        ..Default::default()
                    },
                )
                .expect("trocar o dia");
        }
        assert_eq!(ate_janeiro(&b.banco, casa), esperadas, "{antes} {dias:?}");
    }
}

/// O dia de antes e o novo, a hora da troca, o hoje de quem usa e as datas que ficam ate' janeiro.
type TrocaDeDia = (u8, u8, fn() -> i64, &'static str, &'static [&'static str]);

#[test]
fn trocar_o_dia_logo_depois_do_cadastro_nao_perde_a_do_mes_nem_traz_o_historico() {
    /// 2026-12-10 12:00 UTC.
    fn cadastro() -> i64 {
        fim_de_dezembro() - 20 * 86_400_000
    }
    /// 2026-12-20 as 22h de Brasilia: em UTC ja' e' dia 21.
    fn de_noite() -> i64 {
        fim_de_dezembro() - 10 * 86_400_000 + 13 * 3_600_000
    }
    let casos: [TrocaDeDia; 5] = [
        // a deste mes ainda ia vencer: com o dia novo ela ja' venceu, e continua devida
        (15, 5, cadastro, "2026-12-10", &["2026-12-05", "2027-01-05"]),
        // a deste mes ja' estava paga: com o dia novo ela ainda vai vencer, e aparece para confirmar ou pular
        (5, 20, cadastro, "2026-12-10", &["2026-12-20", "2027-01-20"]),
        // o dia novo e' o hoje de quem usa, que em UTC ja' e' ontem: nada de antes do cadastro volta
        (5, 20, de_noite, "2026-12-20", &["2026-12-20", "2027-01-20"]),
        (5, 18, de_noite, "2026-12-20", &["2027-01-18"]),
        // de ontem: sem saber o fuso, na duvida aparece, e se pula
        (5, 9, cadastro, "2026-12-10", &["2026-12-09", "2027-01-09"]),
    ];
    for (antes, novo, hora, hoje, esperadas) in casos {
        let mut b = bancada();
        b.banco = b.banco.com_relogio(cadastro);
        let casa = espaco(&mut b.banco, "Casa").id;
        let corrente = conta(&mut b.banco, casa, "Corrente").id;
        let aluguel = fixa(
            &mut b.banco,
            casa,
            corrente,
            "Aluguel",
            -150_000,
            (Frequencia::Mensal, Some(antes), "2020-01-01"),
        );
        b.banco = b.banco.com_relogio(hora);
        b.banco
            .alterar::<CamposRecorrencia>(
                aluguel.id,
                CamposRecorrencia {
                    dia: Some(Some(novo)),
                    ..Default::default()
                },
            )
            .expect("trocar o dia");
        let datas: Vec<String> = previstas(&b.banco, casa, "1900-01-01", "2027-01-31", hoje)
            .into_iter()
            .map(|(d, _, _)| d)
            .collect();
        assert_eq!(datas, esperadas, "{antes} -> {novo}, hoje {hoje}");
    }
}
