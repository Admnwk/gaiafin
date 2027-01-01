// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Criar, alterar, excluir e restaurar registros: o que e' gravado e o que e' recusado.

mod comum;

use comum::{
    bancada, c, campos_da_categoria, campos_da_conta, campos_da_transferencia,
    campos_do_lancamento, categoria, conta, dia, espaco, id_que_nao_existe, lancamento,
    transferencia,
};
use fin_core::tipos::{
    CamposCategoria, CamposConta, CamposEspaco, CamposLancamento, CamposTransferencia, Categoria,
    Conta, Dinheiro, Espaco, Invalido, Lancamento, Natureza, TipoConta, TipoEspaco, Transferencia,
};
use fin_core::Erro;

// ---------------------------------------------------------------- criar e ler

#[test]
fn cria_e_le_de_volta_cada_registro() {
    let mut b = bancada();
    let banco = &mut b.banco;

    let casa = banco
        .criar_espaco(CamposEspaco {
            nome: Some("  Casa  ".to_string()),
            tipo: Some(TipoEspaco::Casa),
            excluido: None,
        })
        .expect("criar espaco");
    assert_eq!(casa.nome, "Casa");
    assert_eq!(casa.tipo, TipoEspaco::Casa);
    assert!(!casa.excluido);
    assert!(casa.criado_em.ms() > 0);
    assert_eq!(casa.criado_em, casa.alterado_em);
    assert_eq!(banco.obter::<Espaco>(casa.id), Ok(casa.clone()));

    let corrente: Conta = banco
        .criar(
            casa.id,
            CamposConta {
                saldo_inicial: Some(c(150_000)),
                ..campos_da_conta(" Conta do banco ")
            },
        )
        .expect("criar conta");
    assert_eq!(corrente.espaco, casa.id);
    assert_eq!(corrente.nome, "Conta do banco");
    assert_eq!(corrente.tipo, TipoConta::Corrente);
    assert_eq!(corrente.saldo_inicial, c(150_000));
    assert!(!corrente.arquivada && !corrente.excluido);
    assert_eq!(banco.obter::<Conta>(corrente.id), Ok(corrente.clone()));

    let mercado = categoria(banco, casa.id, "Mercado", None);
    let feira = categoria(banco, casa.id, "Feira", Some(mercado.id));
    assert_eq!(mercado.pai, None);
    assert_eq!(feira.pai, Some(mercado.id));
    assert_eq!(feira.natureza, Natureza::Despesa);
    assert_eq!(banco.obter::<Categoria>(feira.id), Ok(feira.clone()));

    let compra: Lancamento = banco
        .criar(
            casa.id,
            CamposLancamento {
                categoria: Some(Some(feira.id)),
                descricao: Some("  feira de sabado ".to_string()),
                ..campos_do_lancamento(corrente.id, -8490, "2024-02-29")
            },
        )
        .expect("criar lancamento");
    assert_eq!(compra.espaco, casa.id);
    assert_eq!(compra.conta, corrente.id);
    assert_eq!(compra.categoria, Some(feira.id));
    assert_eq!(compra.valor, c(-8490));
    assert_eq!(compra.data, dia("2024-02-29"));
    assert_eq!(compra.descricao, "feira de sabado");
    assert_eq!(banco.obter::<Lancamento>(compra.id), Ok(compra.clone()));

    let carteira = conta(banco, casa.id, "Carteira");
    let saque = transferencia(
        banco,
        casa.id,
        corrente.id,
        carteira.id,
        20_000,
        "2026-12-14",
    );
    assert_eq!(
        (saque.origem, saque.destino, saque.valor),
        (corrente.id, carteira.id, c(20_000))
    );
    assert_eq!(banco.obter::<Transferencia>(saque.id), Ok(saque.clone()));

    // os identificadores saem em ordem de criacao
    assert!(casa.id < corrente.id && corrente.id < mercado.id && compra.id < saque.id);

    // fecha, abre de novo: esta' tudo la'
    let b = b.reabrir();
    assert_eq!(b.banco.obter::<Espaco>(casa.id), Ok(casa));
    assert_eq!(b.banco.obter::<Lancamento>(compra.id), Ok(compra));
    assert_eq!(b.banco.obter::<Transferencia>(saque.id), Ok(saque));
}

#[test]
fn criar_pede_os_campos_obrigatorios_e_textos_que_podem_ser_gravados() {
    let mut b = bancada();
    let banco = &mut b.banco;
    assert_eq!(
        banco.criar_espaco(CamposEspaco::default()),
        Err(Erro::Invalido(Invalido::Incompleto))
    );
    assert_eq!(
        banco.criar_espaco(CamposEspaco {
            nome: Some("   ".to_string()),
            tipo: Some(TipoEspaco::Pessoal),
            excluido: None
        }),
        Err(Erro::Invalido(Invalido::Incompleto))
    );
    let casa = espaco(banco, "Casa");
    assert_eq!(
        banco.criar(
            casa.id,
            CamposConta {
                tipo: None,
                ..campos_da_conta("Carteira")
            }
        ),
        Err(Erro::Invalido(Invalido::Incompleto))
    );
    let carteira = conta(banco, casa.id, "Carteira");
    assert_eq!(
        banco.criar(
            casa.id,
            CamposLancamento {
                descricao: Some("linha um\nlinha dois".to_string()),
                ..campos_do_lancamento(carteira.id, -100, "2026-12-14")
            }
        ),
        Err(Erro::Invalido(Invalido::Texto))
    );
    assert_eq!(
        banco.criar(
            casa.id,
            CamposLancamento {
                data: None,
                ..campos_do_lancamento(carteira.id, -100, "2026-12-14")
            }
        ),
        Err(Erro::Invalido(Invalido::Incompleto))
    );
    // nada do que foi recusado ficou gravado
    assert_eq!(banco.espacos().expect("listar").len(), 1);
    assert_eq!(banco.contas(casa.id).expect("listar").len(), 1);
    assert!(banco
        .lancamentos(casa.id, dia("1900-01-01"), dia("2999-12-31"))
        .expect("listar")
        .is_empty());
}

#[test]
fn criar_espaco_pelo_caminho_dos_outros_registros_ignora_o_espaco_informado() {
    let mut b = bancada();
    let banco = &mut b.banco;
    let casa = espaco(banco, "Casa");
    let outro: Espaco = banco
        .criar(
            casa.id,
            CamposEspaco {
                nome: Some("Trabalho".to_string()),
                tipo: Some(TipoEspaco::Negocio),
                excluido: None,
            },
        )
        .expect("criar");
    assert_ne!(outro.id, casa.id);
    let operacoes = banco.operacoes().expect("operacoes");
    assert_eq!(operacoes[1].espaco, outro.id);
    assert_eq!(operacoes[1].alvo, outro.id);
}

// ---------------------------------------------------------------- alterar

#[test]
fn alterar_grava_so_o_que_veio() {
    let mut b = bancada();
    let banco = &mut b.banco;
    let casa = espaco(banco, "Casa");
    let carteira = conta(banco, casa.id, "Carteira");
    let poupanca = conta(banco, casa.id, "Reserva");
    let mercado = categoria(banco, casa.id, "Mercado", None);
    let compra = lancamento(banco, casa.id, carteira.id, -8490, "2026-12-14");

    let com_categoria: Lancamento = banco
        .alterar(
            compra.id,
            CamposLancamento {
                categoria: Some(Some(mercado.id)),
                descricao: Some("compra do mes".to_string()),
                ..Default::default()
            },
        )
        .expect("alterar");
    assert_eq!(
        com_categoria,
        Lancamento {
            categoria: Some(mercado.id),
            descricao: "compra do mes".to_string(),
            alterado_em: com_categoria.alterado_em,
            ..compra.clone()
        }
    );
    assert!(com_categoria.alterado_em >= compra.alterado_em);
    assert_eq!(com_categoria.criado_em, compra.criado_em);

    let movido: Lancamento = banco
        .alterar(
            compra.id,
            CamposLancamento {
                conta: Some(poupanca.id),
                categoria: Some(None),
                valor: Some(c(-9000)),
                data: Some(dia("2026-12-15")),
                ..Default::default()
            },
        )
        .expect("alterar");
    assert_eq!(movido.conta, poupanca.id);
    assert_eq!(movido.categoria, None);
    assert_eq!(movido.valor, c(-9000));
    assert_eq!(movido.data, dia("2026-12-15"));
    assert_eq!(movido.descricao, "compra do mes");
    assert_eq!(banco.obter::<Lancamento>(compra.id), Ok(movido));

    let renomeada: Conta = banco
        .alterar(
            carteira.id,
            CamposConta {
                nome: Some(" Bolso ".to_string()),
                tipo: Some(TipoConta::Dinheiro),
                saldo_inicial: Some(c(-500)),
                arquivada: Some(true),
                cor: Some(Some("verde".to_string())),
                icone: Some(Some("carteira".to_string())),
                excluido: None,
                ..Default::default()
            },
        )
        .expect("alterar");
    assert_eq!(
        (
            renomeada.nome.as_str(),
            renomeada.tipo,
            renomeada.saldo_inicial,
            renomeada.arquivada
        ),
        ("Bolso", TipoConta::Dinheiro, c(-500), true)
    );
    assert_eq!(renomeada.espaco, casa.id);
    assert_eq!(renomeada.cor.as_deref(), Some("verde"));
    assert_eq!(renomeada.icone.as_deref(), Some("carteira"));
    assert_eq!(banco.obter::<Conta>(carteira.id), Ok(renomeada.clone()));

    let renomeado: Espaco = banco
        .alterar(
            casa.id,
            CamposEspaco {
                nome: Some("Casa nova".to_string()),
                tipo: Some(TipoEspaco::Casa),
                excluido: None,
            },
        )
        .expect("alterar");
    assert_eq!(
        (renomeado.nome.as_str(), renomeado.tipo),
        ("Casa nova", TipoEspaco::Casa)
    );
}

#[test]
fn alterar_o_que_nao_existe_e_nao_encontrado() {
    let mut b = bancada();
    let banco = &mut b.banco;
    let casa = espaco(banco, "Casa");
    let carteira = conta(banco, casa.id, "Carteira");
    assert_eq!(
        banco.alterar(id_que_nao_existe(), campos_da_conta("Outra")),
        Err(Erro::NaoEncontrado)
    );
    // o identificador de uma conta nao e' o de uma categoria
    assert_eq!(
        banco.alterar(carteira.id, CamposCategoria::default()),
        Err(Erro::NaoEncontrado)
    );
    assert_eq!(
        banco.obter::<Categoria>(carteira.id),
        Err(Erro::NaoEncontrado)
    );
    assert_eq!(
        banco.excluir::<Lancamento>(carteira.id),
        Err(Erro::NaoEncontrado)
    );
    assert_eq!(
        banco.restaurar::<Espaco>(id_que_nao_existe()),
        Err(Erro::NaoEncontrado)
    );
    assert_eq!(
        banco.obter::<Conta>(id_que_nao_existe()),
        Err(Erro::NaoEncontrado)
    );
    // alteracao recusada nao muda o registro
    assert_eq!(
        banco.alterar(
            carteira.id,
            CamposConta {
                nome: Some(String::new()),
                ..Default::default()
            }
        ),
        Err(Erro::Invalido(Invalido::Incompleto))
    );
    assert_eq!(banco.obter::<Conta>(carteira.id), Ok(carteira));
}

// ---------------------------------------------------------------- excluir e restaurar

#[test]
fn excluir_marca_e_restaurar_desfaz() {
    let mut b = bancada();
    let banco = &mut b.banco;
    let casa = espaco(banco, "Casa");
    let carteira = conta(banco, casa.id, "Carteira");
    let compra = lancamento(banco, casa.id, carteira.id, -8490, "2026-12-14");
    let periodo = (dia("2026-12-01"), dia("2026-12-31"));

    let excluido: Lancamento = banco.excluir(compra.id).expect("excluir");
    assert!(excluido.excluido);
    assert_eq!(excluido.valor, compra.valor);
    assert_eq!(
        banco.obter::<Lancamento>(compra.id),
        Err(Erro::NaoEncontrado)
    );
    assert!(banco
        .lancamentos(casa.id, periodo.0, periodo.1)
        .expect("listar")
        .is_empty());
    // excluido nao se exclui de novo nem se altera
    assert_eq!(
        banco.excluir::<Lancamento>(compra.id),
        Err(Erro::NaoEncontrado)
    );
    assert_eq!(
        banco.alterar(
            compra.id,
            CamposLancamento {
                valor: Some(c(-1)),
                ..Default::default()
            }
        ),
        Err(Erro::NaoEncontrado)
    );
    assert_eq!(
        banco.alterar(
            compra.id,
            CamposLancamento {
                excluido: Some(true),
                ..Default::default()
            }
        ),
        Err(Erro::NaoEncontrado)
    );

    let de_volta: Lancamento = banco.restaurar(compra.id).expect("restaurar");
    assert_eq!(
        de_volta,
        Lancamento {
            alterado_em: de_volta.alterado_em,
            ..compra.clone()
        }
    );
    assert_eq!(
        banco
            .lancamentos(casa.id, periodo.0, periodo.1)
            .expect("listar"),
        [de_volta]
    );
    // restaurar o que esta' vivo nao muda nada
    let ainda: Lancamento = banco.restaurar(compra.id).expect("restaurar de novo");
    assert_eq!(ainda.valor, compra.valor);
    assert!(!ainda.excluido);

    // restaurar e alterar de uma vez
    banco.excluir::<Lancamento>(compra.id).expect("excluir");
    let corrigido: Lancamento = banco
        .alterar(
            compra.id,
            CamposLancamento {
                valor: Some(c(-9000)),
                excluido: Some(false),
                ..Default::default()
            },
        )
        .expect("restaurar corrigindo");
    assert!(!corrigido.excluido);
    assert_eq!(corrigido.valor, c(-9000));
}

#[test]
fn nao_exclui_o_que_outro_registro_vivo_usa() {
    let mut b = bancada();
    let banco = &mut b.banco;
    let casa = espaco(banco, "Casa");
    let carteira = conta(banco, casa.id, "Carteira");
    let reserva = conta(banco, casa.id, "Reserva");
    let terceira = conta(banco, casa.id, "Terceira");
    let mercado = categoria(banco, casa.id, "Mercado", None);
    let feira = categoria(banco, casa.id, "Feira", Some(mercado.id));
    let compra: Lancamento = banco
        .criar(
            casa.id,
            CamposLancamento {
                categoria: Some(Some(feira.id)),
                ..campos_do_lancamento(carteira.id, -100, "2026-12-14")
            },
        )
        .expect("criar");
    let guardado = transferencia(banco, casa.id, reserva.id, terceira.id, 500, "2026-12-14");

    // espaco com conta; conta com lancamento; conta de origem e conta de destino de transferencia
    assert_eq!(banco.excluir::<Espaco>(casa.id), Err(Erro::EmUso));
    assert_eq!(banco.excluir::<Conta>(carteira.id), Err(Erro::EmUso));
    assert_eq!(banco.excluir::<Conta>(reserva.id), Err(Erro::EmUso));
    assert_eq!(banco.excluir::<Conta>(terceira.id), Err(Erro::EmUso));
    // categoria com filha; categoria com lancamento
    assert_eq!(banco.excluir::<Categoria>(mercado.id), Err(Erro::EmUso));
    assert_eq!(banco.excluir::<Categoria>(feira.id), Err(Erro::EmUso));
    // a marca posta por alterar passa pela mesma conferencia
    assert_eq!(
        banco.alterar(
            carteira.id,
            CamposConta {
                excluido: Some(true),
                ..Default::default()
            }
        ),
        Err(Erro::EmUso)
    );
    assert_eq!(banco.obter::<Conta>(carteira.id), Ok(carteira.clone()));

    // tirando quem usa, a exclusao passa, de baixo para cima
    banco.excluir::<Lancamento>(compra.id).expect("lancamento");
    banco.excluir::<Conta>(carteira.id).expect("conta");
    banco.excluir::<Categoria>(feira.id).expect("filha");
    banco.excluir::<Categoria>(mercado.id).expect("mae");
    assert_eq!(banco.excluir::<Conta>(reserva.id), Err(Erro::EmUso));
    banco
        .excluir::<Transferencia>(guardado.id)
        .expect("transferencia");
    banco.excluir::<Conta>(reserva.id).expect("origem");
    assert_eq!(banco.excluir::<Espaco>(casa.id), Err(Erro::EmUso));
    banco.excluir::<Conta>(terceira.id).expect("destino");
    let sem_nada: Espaco = banco.excluir(casa.id).expect("espaco");
    assert!(sem_nada.excluido);
    assert!(banco.espacos().expect("listar").is_empty());
}

#[test]
fn restaurar_confere_se_aquilo_de_que_o_registro_depende_ainda_existe() {
    let mut b = bancada();
    let banco = &mut b.banco;
    let casa = espaco(banco, "Casa");
    let carteira = conta(banco, casa.id, "Carteira");
    let mercado = categoria(banco, casa.id, "Mercado", None);
    let feira = categoria(banco, casa.id, "Feira", Some(mercado.id));
    let compra = lancamento(banco, casa.id, carteira.id, -100, "2026-12-14");

    banco.excluir::<Lancamento>(compra.id).expect("lancamento");
    banco.excluir::<Conta>(carteira.id).expect("conta");
    // o lancamento nao volta sem a conta
    assert_eq!(
        banco.restaurar::<Lancamento>(compra.id),
        Err(Erro::Referencia)
    );
    // a filha nao volta sem a mae
    banco.excluir::<Categoria>(feira.id).expect("filha");
    banco.excluir::<Categoria>(mercado.id).expect("mae");
    assert_eq!(
        banco.restaurar::<Categoria>(feira.id),
        Err(Erro::Referencia)
    );
    // a conta nao volta sem o espaco
    banco.excluir::<Espaco>(casa.id).expect("espaco");
    assert_eq!(banco.restaurar::<Conta>(carteira.id), Err(Erro::Referencia));
    // na ordem certa volta tudo
    banco.restaurar::<Espaco>(casa.id).expect("espaco");
    banco.restaurar::<Conta>(carteira.id).expect("conta");
    banco.restaurar::<Categoria>(mercado.id).expect("mae");
    banco.restaurar::<Categoria>(feira.id).expect("filha");
    let de_volta: Lancamento = banco.restaurar(compra.id).expect("lancamento");
    assert_eq!(de_volta.conta, carteira.id);
    assert_eq!(banco.contas(casa.id).expect("listar").len(), 1);
    assert_eq!(banco.categorias(casa.id).expect("listar").len(), 2);
}

// ---------------------------------------------------------------- o que um registro exige dos outros

#[test]
fn a_conta_e_a_categoria_citadas_tem_de_estar_vivas_no_mesmo_espaco() {
    let mut b = bancada();
    let banco = &mut b.banco;
    let casa = espaco(banco, "Casa");
    let meu = espaco(banco, "Meu");
    let da_casa = conta(banco, casa.id, "Conta da casa");
    let minha = conta(banco, meu.id, "Minha conta");
    let outra_minha = conta(banco, meu.id, "Outra minha");
    let mercado_da_casa = categoria(banco, casa.id, "Mercado", None);
    let excluida = conta(banco, casa.id, "Fechada");
    banco.excluir::<Conta>(excluida.id).expect("excluir");
    let categoria_excluida = categoria(banco, casa.id, "Antiga", None);
    banco
        .excluir::<Categoria>(categoria_excluida.id)
        .expect("excluir");

    let recusado = |banco: &mut fin_core::banco::Banco, campos: CamposLancamento| {
        assert_eq!(
            banco.criar(casa.id, campos),
            Err(Erro::Referencia),
            "lancamento"
        );
    };
    // conta de outro espaco, conta que nao existe, conta excluida
    recusado(banco, campos_do_lancamento(minha.id, -100, "2026-12-14"));
    recusado(
        banco,
        campos_do_lancamento(id_que_nao_existe(), -100, "2026-12-14"),
    );
    recusado(banco, campos_do_lancamento(excluida.id, -100, "2026-12-14"));
    // um espaco no lugar da conta
    recusado(banco, campos_do_lancamento(casa.id, -100, "2026-12-14"));
    // categoria excluida, categoria que nao existe
    for categoria in [categoria_excluida.id, id_que_nao_existe()] {
        recusado(
            banco,
            CamposLancamento {
                categoria: Some(Some(categoria)),
                ..campos_do_lancamento(da_casa.id, -100, "2026-12-14")
            },
        );
    }
    // categoria de outro espaco
    assert_eq!(
        banco.criar(
            meu.id,
            CamposLancamento {
                categoria: Some(Some(mercado_da_casa.id)),
                ..campos_do_lancamento(minha.id, -100, "2026-12-14")
            }
        ),
        Err(Erro::Referencia)
    );

    // alterar para uma conta de outro espaco tambem e' recusado, e o lancamento fica como estava
    let compra = lancamento(banco, casa.id, da_casa.id, -100, "2026-12-14");
    assert_eq!(
        banco.alterar(
            compra.id,
            CamposLancamento {
                conta: Some(minha.id),
                ..Default::default()
            }
        ),
        Err(Erro::Referencia)
    );
    assert_eq!(banco.obter::<Lancamento>(compra.id), Ok(compra));

    // transferencia: as duas contas no espaco dela
    for (origem, destino) in [
        (da_casa.id, minha.id),
        (minha.id, da_casa.id),
        (da_casa.id, excluida.id),
        (excluida.id, da_casa.id),
        (da_casa.id, id_que_nao_existe()),
        (minha.id, outra_minha.id),
    ] {
        assert_eq!(
            banco.criar(
                casa.id,
                campos_da_transferencia(origem, destino, 100, "2026-12-14")
            ),
            Err(Erro::Referencia)
        );
    }
    transferencia(banco, meu.id, minha.id, outra_minha.id, 100, "2026-12-14");
}

#[test]
fn nada_se_cria_em_espaco_que_nao_existe_ou_esta_excluido() {
    let mut b = bancada();
    let banco = &mut b.banco;
    let vazio = espaco(banco, "Vazio");
    banco.excluir::<Espaco>(vazio.id).expect("excluir");
    for espaco in [vazio.id, id_que_nao_existe()] {
        assert_eq!(
            banco.criar(espaco, campos_da_conta("Carteira")),
            Err(Erro::Referencia)
        );
        assert_eq!(
            banco.criar(
                espaco,
                campos_da_categoria("Mercado", Natureza::Despesa, None)
            ),
            Err(Erro::Referencia)
        );
    }
    // com o espaco excluido depois: a conta que ficou nao recebe lancamento novo
    let casa = espaco(banco, "Casa");
    let carteira = conta(banco, casa.id, "Carteira");
    let reserva = conta(banco, casa.id, "Reserva");
    banco.excluir::<Conta>(carteira.id).expect("conta");
    banco.excluir::<Conta>(reserva.id).expect("conta");
    banco.excluir::<Espaco>(casa.id).expect("espaco");
    // as contas voltam por baixo do pano so' para provar a conferencia do espaco
    let (con, pasta) = b.cru();
    con.execute("UPDATE conta SET excluido = 0", [])
        .expect("reviver as contas");
    drop(con);
    let mut banco = fin_core::banco::Banco::abrir(
        &pasta.path().join("banco.db"),
        &fin_core::banco::Chave::de_bytes(comum::CHAVE),
    )
    .expect("reabrir");
    assert_eq!(
        banco.criar(
            casa.id,
            campos_do_lancamento(carteira.id, -100, "2026-12-14")
        ),
        Err(Erro::Referencia)
    );
    assert_eq!(
        banco.criar(
            casa.id,
            campos_da_transferencia(carteira.id, reserva.id, 100, "2026-12-14")
        ),
        Err(Erro::Referencia)
    );
}

// ---------------------------------------------------------------- categoria

#[test]
fn categoria_tem_dois_niveis_e_a_filha_segue_a_natureza_da_mae() {
    let mut b = bancada();
    let banco = &mut b.banco;
    let casa = espaco(banco, "Casa");
    let meu = espaco(banco, "Meu");
    let mercado = categoria(banco, casa.id, "Mercado", None);
    let feira = categoria(banco, casa.id, "Feira", Some(mercado.id));
    let lazer = categoria(banco, casa.id, "Lazer", None);
    let salario: Categoria = banco
        .criar(
            casa.id,
            campos_da_categoria("Salario", Natureza::Receita, None),
        )
        .expect("criar");
    let de_outro_espaco = categoria(banco, meu.id, "Mercado", None);

    // filha de filha
    assert_eq!(
        banco.criar(
            casa.id,
            campos_da_categoria("Banca", Natureza::Despesa, Some(feira.id))
        ),
        Err(Erro::CategoriaNivel)
    );
    // quem tem filhas nao vira filha
    assert_eq!(
        banco.alterar(
            mercado.id,
            CamposCategoria {
                pai: Some(Some(lazer.id)),
                ..Default::default()
            }
        ),
        Err(Erro::CategoriaNivel)
    );
    // mae de si mesma
    assert_eq!(
        banco.alterar(
            lazer.id,
            CamposCategoria {
                pai: Some(Some(lazer.id)),
                ..Default::default()
            }
        ),
        Err(Erro::CategoriaNivel)
    );
    // filha de natureza diferente da mae, criando e alterando
    assert_eq!(
        banco.criar(
            casa.id,
            campos_da_categoria("Bonus", Natureza::Receita, Some(mercado.id))
        ),
        Err(Erro::CategoriaNatureza)
    );
    assert_eq!(
        banco.alterar(
            feira.id,
            CamposCategoria {
                natureza: Some(Natureza::Receita),
                ..Default::default()
            }
        ),
        Err(Erro::CategoriaNatureza)
    );
    assert_eq!(
        banco.alterar(
            lazer.id,
            CamposCategoria {
                pai: Some(Some(salario.id)),
                ..Default::default()
            }
        ),
        Err(Erro::CategoriaNatureza)
    );
    // a mae nao muda de natureza deixando as filhas para tras
    assert_eq!(
        banco.alterar(
            mercado.id,
            CamposCategoria {
                natureza: Some(Natureza::Receita),
                ..Default::default()
            }
        ),
        Err(Erro::CategoriaNatureza)
    );
    // mae que nao existe, mae de outro espaco
    for mae in [id_que_nao_existe(), de_outro_espaco.id] {
        assert_eq!(
            banco.criar(
                casa.id,
                campos_da_categoria("Banca", Natureza::Despesa, Some(mae))
            ),
            Err(Erro::Referencia)
        );
    }
    // nada do que foi recusado mudou
    assert_eq!(banco.obter::<Categoria>(mercado.id), Ok(mercado.clone()));
    assert_eq!(banco.obter::<Categoria>(feira.id), Ok(feira.clone()));
    assert_eq!(banco.categorias(casa.id).expect("listar").len(), 4);

    // o que pode: trocar de mae, voltar ao primeiro nivel, e so' entao mudar de natureza
    let trocada: Categoria = banco
        .alterar(
            feira.id,
            CamposCategoria {
                pai: Some(Some(lazer.id)),
                ..Default::default()
            },
        )
        .expect("trocar de mae");
    assert_eq!(trocada.pai, Some(lazer.id));
    // sem filhas vivas a antiga mae muda de natureza e pode virar filha
    let virou_receita: Categoria = banco
        .alterar(
            mercado.id,
            CamposCategoria {
                natureza: Some(Natureza::Receita),
                pai: Some(Some(salario.id)),
                ..Default::default()
            },
        )
        .expect("mudar a natureza");
    assert_eq!(
        (virou_receita.natureza, virou_receita.pai),
        (Natureza::Receita, Some(salario.id))
    );
    let solta: Categoria = banco
        .alterar(
            feira.id,
            CamposCategoria {
                pai: Some(None),
                natureza: Some(Natureza::Receita),
                ..Default::default()
            },
        )
        .expect("soltar");
    assert_eq!((solta.pai, solta.natureza), (None, Natureza::Receita));
    // filha excluida nao prende a natureza da mae
    let passeio = categoria(banco, casa.id, "Passeio", Some(lazer.id));
    banco.excluir::<Categoria>(passeio.id).expect("excluir");
    banco
        .alterar(
            lazer.id,
            CamposCategoria {
                natureza: Some(Natureza::Receita),
                ..Default::default()
            },
        )
        .expect("mae sem filha viva muda de natureza");
}

// ---------------------------------------------------------------- valores

#[test]
fn valores_recusados() {
    let mut b = bancada();
    let banco = &mut b.banco;
    let casa = espaco(banco, "Casa");
    let carteira = conta(banco, casa.id, "Carteira");
    let reserva = conta(banco, casa.id, "Reserva");
    let acima = Dinheiro::LIMITE.centavos() + 1;

    assert_eq!(
        banco.criar(casa.id, campos_do_lancamento(carteira.id, 0, "2026-12-14")),
        Err(Erro::Invalido(Invalido::ValorZero))
    );
    assert_eq!(
        banco.criar(
            casa.id,
            campos_do_lancamento(carteira.id, -acima, "2026-12-14")
        ),
        Err(Erro::Invalido(Invalido::ForaDoLimite))
    );
    assert_eq!(
        banco.criar(
            casa.id,
            CamposConta {
                saldo_inicial: Some(c(acima)),
                ..campos_da_conta("Cofre")
            }
        ),
        Err(Erro::Invalido(Invalido::ForaDoLimite))
    );
    for valor in [0, -100] {
        assert_eq!(
            banco.criar(
                casa.id,
                campos_da_transferencia(carteira.id, reserva.id, valor, "2026-12-14")
            ),
            Err(Erro::Invalido(Invalido::ValorNaoPositivo))
        );
    }
    assert_eq!(
        banco.criar(
            casa.id,
            campos_da_transferencia(carteira.id, carteira.id, 100, "2026-12-14")
        ),
        Err(Erro::Invalido(Invalido::MesmaConta))
    );
    // alterando tambem
    let compra = lancamento(banco, casa.id, carteira.id, -100, "2026-12-14");
    assert_eq!(
        banco.alterar(
            compra.id,
            CamposLancamento {
                valor: Some(c(0)),
                ..Default::default()
            }
        ),
        Err(Erro::Invalido(Invalido::ValorZero))
    );
    let guardado = transferencia(banco, casa.id, carteira.id, reserva.id, 100, "2026-12-14");
    assert_eq!(
        banco.alterar(
            guardado.id,
            CamposTransferencia {
                destino: Some(carteira.id),
                ..Default::default()
            }
        ),
        Err(Erro::Invalido(Invalido::MesmaConta))
    );
    // no limite passa
    lancamento(
        banco,
        casa.id,
        carteira.id,
        Dinheiro::LIMITE.centavos(),
        "2026-12-14",
    );
}

#[test]
fn criar_ja_com_a_marca_de_exclusao_confere_como_qualquer_criacao() {
    let mut b = bancada();
    let banco = &mut b.banco;
    let casa = espaco(banco, "Casa");
    let carteira = conta(banco, casa.id, "Carteira");
    assert_eq!(
        banco.criar(
            casa.id,
            CamposLancamento {
                excluido: Some(true),
                ..campos_do_lancamento(id_que_nao_existe(), -100, "2026-12-14")
            }
        ),
        Err(Erro::Referencia)
    );
    assert_eq!(
        banco.criar(
            casa.id,
            CamposLancamento {
                excluido: Some(true),
                ..campos_do_lancamento(carteira.id, 0, "2026-12-14")
            }
        ),
        Err(Erro::Invalido(Invalido::ValorZero))
    );
    let nasce_excluido: Lancamento = banco
        .criar(
            casa.id,
            CamposLancamento {
                excluido: Some(true),
                ..campos_do_lancamento(carteira.id, -100, "2026-12-14")
            },
        )
        .expect("criar");
    assert!(nasce_excluido.excluido);
    assert_eq!(
        banco.obter::<Lancamento>(nasce_excluido.id),
        Err(Erro::NaoEncontrado)
    );
}

#[test]
fn cada_erro_tem_o_seu_codigo() {
    let codigos = [
        (Erro::NaoEncontrado, "registro.nao_encontrado"),
        (Erro::EmUso, "registro.em_uso"),
        (Erro::MudouDepoisDeLido, "registro.mudou"),
        (Erro::TemDuvida, "importar.tem_duvida"),
        (Erro::Referencia, "registro.referencia"),
        (Erro::CategoriaNivel, "categoria.nivel"),
        (Erro::CategoriaNatureza, "categoria.natureza"),
        (Erro::OperacaoIlegivel, "operacao.ilegivel"),
        (Erro::ForaDeOrdem, "operacao.fora_de_ordem"),
        (Erro::RelogioAdiante, "operacao.relogio_adiante"),
        (Erro::Invalido(Invalido::Dinheiro), "valor.ilegivel"),
        (Erro::Invalido(Invalido::Estouro), "valor.estouro"),
        (Erro::Invalido(Invalido::Divisor), "valor.divisor"),
        (Erro::Invalido(Invalido::Data), "data.invalida"),
        (Erro::Invalido(Invalido::Id), "id.invalido"),
        (Erro::Invalido(Invalido::Texto), "texto.invalido"),
        (Erro::Invalido(Invalido::Incompleto), "registro.incompleto"),
        (Erro::Invalido(Invalido::ValorZero), "lancamento.valor_zero"),
        (Erro::Invalido(Invalido::Teto), "teto.valor"),
        (Erro::Invalido(Invalido::Meta), "meta.campos"),
        (
            Erro::Invalido(Invalido::ValorNaoPositivo),
            "transferencia.valor",
        ),
        (
            Erro::Invalido(Invalido::ForaDoLimite),
            "valor.fora_do_limite",
        ),
        (
            Erro::Invalido(Invalido::MesmaConta),
            "transferencia.mesma_conta",
        ),
    ];
    for (erro, codigo) in &codigos {
        assert_eq!(erro.codigo(), *codigo);
        assert!(!erro.to_string().is_empty());
    }
    // nenhum codigo repetido
    let mut vistos: Vec<&str> = codigos.iter().map(|(_, c)| *c).collect();
    vistos.sort_unstable();
    vistos.dedup();
    assert_eq!(vistos.len(), codigos.len());
    // o erro de valor mostra o texto do proprio valor recusado
    assert_eq!(
        Erro::Invalido(Invalido::ValorZero).to_string(),
        Invalido::ValorZero.to_string()
    );
    assert_eq!(Invalido::ValorZero.codigo(), "lancamento.valor_zero");
}

// ---------------------------------------------------------------- excluir junto de outra mudanca

#[test]
fn a_marca_de_exclusao_junto_de_outro_campo_nao_dispensa_a_conferencia() {
    let mut b = bancada();
    let banco = &mut b.banco;
    let casa = espaco(banco, "Casa");
    let carteira = conta(banco, casa.id, "Carteira");
    let meu = espaco(banco, "Meu");
    let de_outro_espaco = conta(banco, meu.id, "Minha conta");
    let compra = lancamento(banco, casa.id, carteira.id, -8490, "2026-12-14");
    let operacoes = banco.operacoes().expect("operacoes").len();

    assert_eq!(
        banco.alterar(
            compra.id,
            CamposLancamento {
                valor: Some(c(0)),
                excluido: Some(true),
                ..Default::default()
            }
        ),
        Err(Erro::Invalido(Invalido::ValorZero))
    );
    assert_eq!(
        banco.alterar(
            compra.id,
            CamposLancamento {
                conta: Some(de_outro_espaco.id),
                excluido: Some(true),
                ..Default::default()
            }
        ),
        Err(Erro::Referencia)
    );
    assert_eq!(banco.obter::<Lancamento>(compra.id), Ok(compra.clone()));
    assert_eq!(banco.operacoes().expect("operacoes").len(), operacoes);

    // com o outro campo certo, as duas coisas sao gravadas
    let excluida = banco
        .alterar(
            compra.id,
            CamposLancamento {
                descricao: Some("lancada por engano".to_string()),
                excluido: Some(true),
                ..Default::default()
            },
        )
        .expect("alterar e excluir");
    assert!(excluida.excluido);
    assert_eq!(excluida.descricao, "lancada por engano");
    assert_eq!(
        banco.obter::<Lancamento>(compra.id),
        Err(Erro::NaoEncontrado)
    );
    let de_volta = banco.restaurar::<Lancamento>(compra.id).expect("restaurar");
    assert_eq!(de_volta.descricao, "lancada por engano");
    assert_eq!(de_volta.valor, c(-8490));
}

#[test]
fn o_que_ficou_sem_aquilo_de_que_depende_ainda_pode_ser_excluido() {
    let mut b = bancada();
    let banco = &mut b.banco;
    // um espaco so' com categorias pode ser excluido; as categorias dele ficam
    let vazio = espaco(banco, "Vazio");
    let lazer = categoria(banco, vazio.id, "Lazer", None);
    banco.excluir::<Espaco>(vazio.id).expect("excluir o espaco");

    // alterar a categoria nao da': o espaco dela nao existe mais
    assert_eq!(
        banco.alterar(
            lazer.id,
            CamposCategoria {
                nome: Some("Passeio".to_string()),
                ..Default::default()
            }
        ),
        Err(Erro::Referencia)
    );
    // excluir da'
    let excluida = banco
        .excluir::<Categoria>(lazer.id)
        .expect("excluir a categoria");
    assert!(excluida.excluido);
    assert_eq!(excluida.nome, "Lazer");
    // e restaurar confere de novo
    assert_eq!(
        banco.restaurar::<Categoria>(lazer.id),
        Err(Erro::Referencia)
    );
}

#[test]
fn alterar_com_decide_pelo_que_esta_gravado_e_nada_muda_sem_campos_nem_com_erro() {
    let mut b = bancada();
    let casa = espaco(&mut b.banco, "Casa").id;
    let corrente = conta(&mut b.banco, casa, "Corrente").id;
    let l = lancamento(&mut b.banco, casa, corrente, -5000, "2026-12-10");
    let operacoes = b.banco.operacoes().expect("operacoes").len();
    let igual: Lancamento = b
        .banco
        .alterar_com(l.id, |atual: &Lancamento| {
            assert_eq!(atual, &l);
            Ok(None)
        })
        .expect("nada");
    assert_eq!(igual, l);
    assert_eq!(
        b.banco
            .alterar_com(l.id, |_: &Lancamento| Err(Erro::MudouDepoisDeLido)),
        Err(Erro::MudouDepoisDeLido)
    );
    assert_eq!(b.banco.operacoes().expect("operacoes").len(), operacoes);
    let dobrado: Lancamento = b
        .banco
        .alterar_com(l.id, |atual: &Lancamento| {
            Ok(Some(CamposLancamento {
                valor: Some(atual.valor.somar(atual.valor)?),
                ..Default::default()
            }))
        })
        .expect("dobrar");
    assert_eq!(dobrado.valor, c(-10_000));
    b.banco.excluir::<Lancamento>(l.id).expect("excluir");
    assert_eq!(
        b.banco.alterar_com(l.id, |_: &Lancamento| Ok(None)),
        Err(Erro::NaoEncontrado)
    );
}
