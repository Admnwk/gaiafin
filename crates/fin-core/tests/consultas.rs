// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! As leituras: listas, saldo, totais, posicao e habitos. Os valores esperados foram somados a mao.

mod comum;

use comum::{
    bancada, c, campos_da_categoria, campos_da_conta, campos_do_lancamento, categoria, conta, dia,
    espaco, id_que_nao_existe, lancamento, transferencia,
};
use fin_core::banco::Banco;
use fin_core::tipos::{
    CamposCategoria, CamposConta, CamposLancamento, Categoria, Conta, Dinheiro, Espaco, Id,
    Invalido, Lancamento, Natureza, Transferencia,
};
use fin_core::{Erro, Habitos, Posicao, Totais};

/// O mes de dezembro de uma casa.
///
/// Conta do banco, saldo inicial 1.000,00:
///   05/12 +2.500,00   10/12 -84,90   12/12 saem 300,00 para a carteira   13/12 voltam 50,00   14/12 -15,10
/// Carteira, saldo inicial zero:
///   12/12 entram 300,00   13/12 saem 50,00
struct Dezembro {
    casa: Id,
    banco_conta: Id,
    carteira: Id,
    salario: Lancamento,
    mercado: Lancamento,
    padaria: Lancamento,
    saque: Transferencia,
    troco: Transferencia,
}

fn dezembro(banco: &mut Banco) -> Dezembro {
    let casa = espaco(banco, "Casa").id;
    let banco_conta: Conta = banco
        .criar(
            casa,
            CamposConta {
                saldo_inicial: Some(c(100_000)),
                ..campos_da_conta("Conta do banco")
            },
        )
        .expect("conta");
    let carteira = conta(banco, casa, "Carteira").id;
    let banco_conta = banco_conta.id;
    let mercado = lancamento(banco, casa, banco_conta, -8490, "2026-12-10");
    let salario = lancamento(banco, casa, banco_conta, 250_000, "2026-12-05");
    let saque = transferencia(banco, casa, banco_conta, carteira, 30_000, "2026-12-12");
    let padaria = lancamento(banco, casa, banco_conta, -1510, "2026-12-14");
    let troco = transferencia(banco, casa, carteira, banco_conta, 5000, "2026-12-13");
    Dezembro {
        casa,
        banco_conta,
        carteira,
        salario,
        mercado,
        padaria,
        saque,
        troco,
    }
}

// ---------------------------------------------------------------- saldo

#[test]
fn saldo_soma_o_inicial_os_lancamentos_e_as_transferencias() {
    let mut b = bancada();
    let d = dezembro(&mut b.banco);
    let banco = &mut b.banco;
    // 1.000,00 + 2.500,00 - 84,90 - 300,00 + 50,00 - 15,10 = 3.150,00
    assert_eq!(banco.saldo(d.banco_conta, None), Ok(c(315_000)));
    // 0 + 300,00 - 50,00 = 250,00
    assert_eq!(banco.saldo(d.carteira, None), Ok(c(25_000)));
}

#[test]
fn saldo_ate_um_dia_conta_o_proprio_dia() {
    let mut b = bancada();
    let d = dezembro(&mut b.banco);
    let banco = &b.banco;
    let ate = |conta: Id, data: &str| banco.saldo(conta, Some(dia(data)));
    for (data, esperado) in [
        ("2026-12-04", 100_000),
        ("2026-12-05", 350_000),
        ("2026-12-09", 350_000),
        ("2026-12-10", 341_510),
        ("2026-12-11", 341_510),
        ("2026-12-12", 311_510),
        ("2026-12-13", 316_510),
        ("2026-12-14", 315_000),
        ("2027-01-01", 315_000),
    ] {
        assert_eq!(ate(d.banco_conta, data), Ok(c(esperado)), "{data}");
    }
    for (data, esperado) in [
        ("2026-12-11", 0),
        ("2026-12-12", 30_000),
        ("2026-12-13", 25_000),
    ] {
        assert_eq!(ate(d.carteira, data), Ok(c(esperado)), "{data}");
    }
}

#[test]
fn excluido_nao_entra_no_saldo_e_restaurado_volta() {
    let mut b = bancada();
    let d = dezembro(&mut b.banco);
    let banco = &mut b.banco;

    banco.excluir::<Lancamento>(d.mercado.id).expect("excluir");
    assert_eq!(banco.saldo(d.banco_conta, None), Ok(c(323_490)));
    banco
        .restaurar::<Lancamento>(d.mercado.id)
        .expect("restaurar");
    assert_eq!(banco.saldo(d.banco_conta, None), Ok(c(315_000)));

    // sem o saque: a conta do banco fica com os 300,00 e a carteira fica devendo os 50,00
    banco.excluir::<Transferencia>(d.saque.id).expect("excluir");
    assert_eq!(banco.saldo(d.banco_conta, None), Ok(c(345_000)));
    assert_eq!(banco.saldo(d.carteira, None), Ok(c(-5000)));
    // sem o troco tambem: a carteira volta a zero
    banco.excluir::<Transferencia>(d.troco.id).expect("excluir");
    assert_eq!(banco.saldo(d.banco_conta, None), Ok(c(340_000)));
    assert_eq!(banco.saldo(d.carteira, None), Ok(c(0)));
}

#[test]
fn saldo_de_conta_nova_e_de_conta_que_nao_existe() {
    let mut b = bancada();
    let banco = &mut b.banco;
    let casa = espaco(banco, "Casa").id;
    let devendo: Conta = banco
        .criar(
            casa,
            CamposConta {
                saldo_inicial: Some(c(-12_345)),
                ..campos_da_conta("Cheque especial")
            },
        )
        .expect("conta");
    assert_eq!(banco.saldo(devendo.id, None), Ok(c(-12_345)));
    assert_eq!(
        banco.saldo(devendo.id, Some(dia("1900-01-01"))),
        Ok(c(-12_345))
    );
    assert_eq!(
        banco.saldo(id_que_nao_existe(), None),
        Err(Erro::NaoEncontrado)
    );
    banco.excluir::<Conta>(devendo.id).expect("excluir");
    assert_eq!(banco.saldo(devendo.id, None), Err(Erro::NaoEncontrado));
}

// ---------------------------------------------------------------- totais

#[test]
fn totais_do_periodo_sem_contar_transferencia() {
    let mut b = bancada();
    let d = dezembro(&mut b.banco);
    let banco = &mut b.banco;
    let totais = |banco: &Banco, de: &str, ate: &str| banco.totais(d.casa, dia(de), dia(ate));

    // o mes: entra o salario; saem 84,90 + 15,10
    let mes = totais(banco, "2026-12-01", "2026-12-31").expect("totais");
    assert_eq!(
        mes,
        Totais {
            entradas: c(250_000),
            saidas: c(-10_000)
        }
    );
    assert_eq!(mes.resultado(), Ok(c(240_000)));

    // as duas datas entram
    for (de, ate, entradas, saidas) in [
        ("2026-12-05", "2026-12-10", 250_000, -8490),
        ("2026-12-06", "2026-12-10", 0, -8490),
        ("2026-12-05", "2026-12-09", 250_000, 0),
        ("2026-12-10", "2026-12-10", 0, -8490),
        ("2026-12-11", "2026-12-13", 0, 0),
        ("2026-12-11", "2026-12-14", 0, -1510),
        ("2027-01-01", "2027-01-31", 0, 0),
        // periodo ao contrario e' vazio
        ("2026-12-31", "2026-12-01", 0, 0),
    ] {
        assert_eq!(
            totais(banco, de, ate),
            Ok(Totais {
                entradas: c(entradas),
                saidas: c(saidas)
            }),
            "{de} a {ate}"
        );
    }

    // excluido nao entra
    banco.excluir::<Lancamento>(d.salario.id).expect("excluir");
    assert_eq!(
        totais(banco, "2026-12-01", "2026-12-31"),
        Ok(Totais {
            entradas: c(0),
            saidas: c(-10_000)
        })
    );
}

#[test]
fn cada_espaco_tem_os_seus_totais_e_as_suas_listas() {
    let mut b = bancada();
    let d = dezembro(&mut b.banco);
    let banco = &mut b.banco;
    let meu = espaco(banco, "Meu").id;
    let minha = conta(banco, meu, "Minha conta").id;
    let outra = conta(banco, meu, "Outra").id;
    let meu_gasto = lancamento(banco, meu, minha, -700, "2026-12-10");
    let minha_transferencia = transferencia(banco, meu, minha, outra, 100, "2026-12-10");
    let minha_categoria = categoria(banco, meu, "Lazer", None);
    let (de, ate) = (dia("2026-12-01"), dia("2026-12-31"));

    assert_eq!(
        banco.totais(meu, de, ate),
        Ok(Totais {
            entradas: c(0),
            saidas: c(-700)
        })
    );
    assert_eq!(
        banco.totais(d.casa, de, ate).expect("totais").saidas,
        c(-10_000)
    );
    assert_eq!(
        banco.totais(id_que_nao_existe(), de, ate),
        Ok(Totais {
            entradas: c(0),
            saidas: c(0)
        })
    );
    assert_eq!(banco.lancamentos(meu, de, ate), Ok(vec![meu_gasto]));
    assert_eq!(
        banco.transferencias(meu, de, ate),
        Ok(vec![minha_transferencia])
    );
    assert_eq!(banco.categorias(meu), Ok(vec![minha_categoria]));
    assert_eq!(banco.categorias(d.casa), Ok(vec![]));
    let contas: Vec<Id> = banco
        .contas(meu)
        .expect("contas")
        .iter()
        .map(|c| c.id)
        .collect();
    assert_eq!(contas, [minha, outra]);
    assert_eq!(banco.lancamentos(d.casa, de, ate).expect("listar").len(), 3);
    assert_eq!(
        banco.transferencias(d.casa, de, ate).expect("listar").len(),
        2
    );
}

#[test]
fn o_resultado_confere_o_estouro() {
    let cheio = Totais {
        entradas: c(i64::MAX),
        saidas: c(1),
    };
    assert_eq!(cheio.resultado(), Err(Invalido::Estouro));
    let normal = Totais {
        entradas: c(1000),
        saidas: c(-1500),
    };
    assert_eq!(normal.resultado(), Ok(c(-500)));
    assert_eq!(
        Totais {
            entradas: Dinheiro::ZERO,
            saidas: Dinheiro::ZERO
        }
        .resultado(),
        Ok(Dinheiro::ZERO)
    );
}

// ---------------------------------------------------------------- listas

#[test]
fn lancamentos_do_dia_mais_recente_para_o_mais_antigo() {
    let mut b = bancada();
    let d = dezembro(&mut b.banco);
    let banco = &mut b.banco;
    // mais um no dia 10, criado depois do mercado: no mesmo dia, o ultimo criado vem primeiro
    let farmacia = lancamento(banco, d.casa, d.banco_conta, -3000, "2026-12-10");

    let lista = |banco: &Banco, de: &str, ate: &str| -> Vec<Id> {
        banco
            .lancamentos(d.casa, dia(de), dia(ate))
            .expect("listar")
            .iter()
            .map(|l| l.id)
            .collect()
    };
    assert_eq!(
        lista(banco, "2026-12-01", "2026-12-31"),
        [d.padaria.id, farmacia.id, d.mercado.id, d.salario.id]
    );
    // as duas datas entram
    assert_eq!(
        lista(banco, "2026-12-05", "2026-12-10"),
        [farmacia.id, d.mercado.id, d.salario.id]
    );
    assert_eq!(
        lista(banco, "2026-12-06", "2026-12-13"),
        [farmacia.id, d.mercado.id]
    );
    assert_eq!(lista(banco, "2026-12-05", "2026-12-05"), [d.salario.id]);
    assert!(lista(banco, "2026-12-06", "2026-12-09").is_empty());
    assert!(lista(banco, "2026-12-31", "2026-12-01").is_empty());

    banco.excluir::<Lancamento>(farmacia.id).expect("excluir");
    assert_eq!(lista(banco, "2026-12-10", "2026-12-10"), [d.mercado.id]);
    // a lista traz o registro inteiro
    assert_eq!(
        banco.lancamentos(d.casa, dia("2026-12-14"), dia("2026-12-14")),
        Ok(vec![d.padaria.clone()])
    );
}

#[test]
fn transferencias_do_dia_mais_recente_para_o_mais_antigo() {
    let mut b = bancada();
    let d = dezembro(&mut b.banco);
    let banco = &mut b.banco;
    let outra = transferencia(banco, d.casa, d.banco_conta, d.carteira, 100, "2026-12-13");
    let lista = |banco: &Banco, de: &str, ate: &str| -> Vec<Id> {
        banco
            .transferencias(d.casa, dia(de), dia(ate))
            .expect("listar")
            .iter()
            .map(|t| t.id)
            .collect()
    };
    assert_eq!(
        lista(banco, "2026-12-01", "2026-12-31"),
        [outra.id, d.troco.id, d.saque.id]
    );
    assert_eq!(lista(banco, "2026-12-12", "2026-12-12"), [d.saque.id]);
    assert_eq!(
        lista(banco, "2026-12-13", "2026-12-13"),
        [outra.id, d.troco.id]
    );
    assert!(lista(banco, "2026-12-14", "2026-12-31").is_empty());
    banco.excluir::<Transferencia>(outra.id).expect("excluir");
    assert_eq!(
        banco.transferencias(d.casa, dia("2026-12-13"), dia("2026-12-13")),
        Ok(vec![d.troco.clone()])
    );
}

#[test]
fn espacos_contas_e_categorias_em_ordem_de_criacao_sem_os_excluidos() {
    let mut b = bancada();
    let banco = &mut b.banco;
    assert_eq!(banco.espacos(), Ok(vec![]));
    let casa = espaco(banco, "Casa");
    let meu = espaco(banco, "Meu");
    let sobra = espaco(banco, "Sobra");
    assert_eq!(
        banco.espacos(),
        Ok(vec![casa.clone(), meu.clone(), sobra.clone()])
    );
    banco.excluir::<Espaco>(meu.id).expect("excluir");
    assert_eq!(banco.espacos(), Ok(vec![casa.clone(), sobra]));

    let primeira = conta(banco, casa.id, "Zebra");
    let segunda = conta(banco, casa.id, "Abelha");
    // a arquivada segue na lista: quem esconde e' a tela
    let arquivada: Conta = banco
        .alterar(
            segunda.id,
            CamposConta {
                arquivada: Some(true),
                ..Default::default()
            },
        )
        .expect("arquivar");
    let terceira = conta(banco, casa.id, "Meio");
    assert_eq!(
        banco.contas(casa.id),
        Ok(vec![primeira.clone(), arquivada, terceira.clone()])
    );
    banco.excluir::<Conta>(primeira.id).expect("excluir");
    assert_eq!(
        banco
            .contas(casa.id)
            .expect("listar")
            .iter()
            .map(|c| c.nome.as_str())
            .collect::<Vec<_>>(),
        ["Abelha", "Meio"]
    );
    assert_eq!(banco.contas(id_que_nao_existe()), Ok(vec![]));

    let mercado = categoria(banco, casa.id, "Mercado", None);
    let feira = categoria(banco, casa.id, "Feira", Some(mercado.id));
    let lazer = categoria(banco, casa.id, "Lazer", None);
    assert_eq!(
        banco.categorias(casa.id),
        Ok(vec![mercado.clone(), feira.clone(), lazer.clone()])
    );
    banco.excluir::<Categoria>(feira.id).expect("excluir");
    assert_eq!(banco.categorias(casa.id), Ok(vec![mercado, lazer]));
}

// ---------------------------------------------------------------- posicao

#[test]
fn a_posicao_traz_o_saldo_de_cada_conta_e_a_soma() {
    let mut b = bancada();
    let d = dezembro(&mut b.banco);
    let banco = &mut b.banco;
    let posicao = banco.posicao(d.casa, None).expect("posicao");
    let saldos: Vec<(Id, Dinheiro)> = posicao.contas.iter().map(|(c, s)| (c.id, *s)).collect();
    // os mesmos saldos conferidos conta a conta: 3.150,00 e 250,00
    assert_eq!(
        saldos,
        [(d.banco_conta, c(315_000)), (d.carteira, c(25_000))]
    );
    assert_eq!(posicao.total, c(340_000));
    assert_eq!(posicao.contas[0].0.nome, "Conta do banco");

    // ate' o dia 12 (o saque entra): 3.115,10 + 300,00
    let no_dia_12 = banco
        .posicao(d.casa, Some(dia("2026-12-12")))
        .expect("posicao");
    assert_eq!(
        no_dia_12.contas.iter().map(|(_, s)| *s).collect::<Vec<_>>(),
        [c(311_510), c(30_000)]
    );
    assert_eq!(no_dia_12.total, c(341_510));

    // conta arquivada continua na posicao: o dinheiro dela existe
    let _: Conta = banco
        .alterar(
            d.carteira,
            CamposConta {
                arquivada: Some(true),
                ..Default::default()
            },
        )
        .expect("arquivar");
    assert_eq!(
        banco.posicao(d.casa, None).expect("posicao").total,
        c(340_000)
    );

    // conta que deve diminui a soma; conta excluida sai dela
    let cartao: Conta = banco
        .criar(
            d.casa,
            CamposConta {
                saldo_inicial: Some(c(-40_000)),
                ..campos_da_conta("Cartão")
            },
        )
        .expect("cartao");
    let com_cartao = banco.posicao(d.casa, None).expect("posicao");
    assert_eq!(com_cartao.contas.len(), 3);
    assert_eq!(com_cartao.total, c(300_000));
    banco.excluir::<Conta>(cartao.id).expect("excluir");
    let sem_cartao = banco.posicao(d.casa, None).expect("posicao");
    assert_eq!(sem_cartao.contas.len(), 2);
    assert_eq!(sem_cartao.total, c(340_000));
}

#[test]
fn a_posicao_de_espaco_vazio_e_zero_e_a_soma_confere_o_estouro() {
    let mut b = bancada();
    let banco = &mut b.banco;
    let casa = espaco(banco, "Casa").id;
    assert_eq!(
        banco.posicao(casa, None),
        Ok(Posicao {
            contas: vec![],
            total: Dinheiro::ZERO
        })
    );
    assert_eq!(
        banco.posicao(id_que_nao_existe(), None),
        Ok(Posicao {
            contas: vec![],
            total: Dinheiro::ZERO
        })
    );
    // dez milhoes de contas no limite nao cabem num teste; a soma conferida e' a mesma de `Dinheiro::soma`
    for nome in ["Um", "Dois"] {
        let _: Conta = banco
            .criar(
                casa,
                CamposConta {
                    saldo_inicial: Some(Dinheiro::LIMITE),
                    ..campos_da_conta(nome)
                },
            )
            .expect("conta");
    }
    assert_eq!(
        banco.posicao(casa, None).expect("posicao").total,
        c(1_999_999_999_998)
    );
}

// ---------------------------------------------------------------- habitos

/// Lanca na conta, com a categoria, e devolve o identificador.
fn lancar(banco: &mut Banco, espaco: Id, conta: Id, categoria: Option<Id>, centavos: i64) -> Id {
    let criado: Lancamento = banco
        .criar(
            espaco,
            CamposLancamento {
                categoria: Some(categoria),
                ..campos_do_lancamento(conta, centavos, "2026-12-10")
            },
        )
        .expect("lancamento");
    criado.id
}

#[test]
fn os_habitos_saem_dos_ultimos_lancamentos() {
    let mut b = bancada();
    let banco = &mut b.banco;
    let casa = espaco(banco, "Casa").id;
    assert_eq!(
        banco.habitos(casa),
        Ok(Habitos {
            conta: None,
            despesas: vec![],
            receitas: vec![]
        })
    );

    let carteira = conta(banco, casa, "Carteira").id;
    let conta_do_banco = conta(banco, casa, "Banco").id;
    let mercado = categoria(banco, casa, "Mercado", None).id;
    let lazer = categoria(banco, casa, "Lazer", None).id;
    let antiga = categoria(banco, casa, "Antiga", None).id;
    let salario: Categoria = banco
        .criar(
            casa,
            campos_da_categoria("Salário", Natureza::Receita, None),
        )
        .expect("categoria");
    let salario = salario.id;

    lancar(banco, casa, carteira, Some(mercado), -1000);
    lancar(banco, casa, carteira, Some(lazer), -1000);
    lancar(banco, casa, carteira, Some(mercado), -1000);
    lancar(banco, casa, conta_do_banco, Some(salario), 100_000);
    lancar(banco, casa, carteira, Some(lazer), -1000);
    for _ in 0..3 {
        lancar(banco, casa, carteira, Some(antiga), -1000);
    }
    let sem_categoria = lancar(banco, casa, conta_do_banco, None, -500);

    // a conta e' a do ultimo lancamento criado; a categoria mais usada vem primeiro
    assert_eq!(
        banco.habitos(casa),
        Ok(Habitos {
            conta: Some(conta_do_banco),
            despesas: vec![antiga, lazer, mercado],
            receitas: vec![salario]
        })
    );

    // categoria arquivada sai das sugestoes; no empate (duas vezes cada), a usada por ultimo vem antes
    let _: Categoria = banco
        .alterar(
            antiga,
            CamposCategoria {
                arquivada: Some(true),
                ..Default::default()
            },
        )
        .expect("arquivar");
    assert_eq!(
        banco.habitos(casa).expect("habitos").despesas,
        [lazer, mercado]
    );
    lancar(banco, casa, carteira, Some(mercado), -1000);
    assert_eq!(
        banco.habitos(casa).expect("habitos").despesas,
        [mercado, lazer]
    );
    assert_eq!(banco.habitos(casa).expect("habitos").conta, Some(carteira));

    // conta arquivada nao e' sugerida: vale a do lancamento anterior em conta em uso
    let _: Conta = banco
        .alterar(
            carteira,
            CamposConta {
                arquivada: Some(true),
                ..Default::default()
            },
        )
        .expect("arquivar");
    assert_eq!(
        banco.habitos(casa).expect("habitos").conta,
        Some(conta_do_banco)
    );
    // lancamento excluido nao conta
    banco.excluir::<Lancamento>(sem_categoria).expect("excluir");
    let _: Conta = banco
        .alterar(
            carteira,
            CamposConta {
                arquivada: Some(false),
                ..Default::default()
            },
        )
        .expect("voltar");
    assert_eq!(banco.habitos(casa).expect("habitos").conta, Some(carteira));

    // os habitos sao de cada espaco
    let praia = espaco(banco, "Praia").id;
    assert_eq!(
        banco.habitos(praia),
        Ok(Habitos {
            conta: None,
            despesas: vec![],
            receitas: vec![]
        })
    );
}

#[test]
fn os_habitos_olham_uma_janela_e_trazem_ate_oito_categorias() {
    let mut b = bancada();
    let banco = &mut b.banco;
    let casa = espaco(banco, "Casa").id;
    let carteira = conta(banco, casa, "Carteira").id;
    assert_eq!((Habitos::JANELA, Habitos::CATEGORIAS), (60, 8));
    // uma categoria muito usada no passado e dez usadas depois, cada uma seis vezes: a antiga ficou fora da
    // janela dos sessenta ultimos
    let passado = categoria(banco, casa, "Passado", None).id;
    for _ in 0..20 {
        lancar(banco, casa, carteira, Some(passado), -100);
    }
    let mut recentes = Vec::new();
    for i in 0..10 {
        let nova = categoria(banco, casa, &format!("Categoria {i}"), None).id;
        for _ in 0..6 {
            lancar(banco, casa, carteira, Some(nova), -100);
        }
        recentes.push(nova);
    }
    let despesas = banco.habitos(casa).expect("habitos").despesas;
    assert_eq!(despesas.len(), 8);
    assert!(!despesas.contains(&passado));
    // todas com seis usos: a usada por ultimo vem primeiro
    let esperadas: Vec<Id> = recentes.iter().rev().take(8).copied().collect();
    assert_eq!(despesas, esperadas);
    // lancamento de entrada nao entra na conta das despesas, nem o contrario
    assert!(banco.habitos(casa).expect("habitos").receitas.is_empty());
}
