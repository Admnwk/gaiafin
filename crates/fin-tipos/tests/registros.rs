// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Os registros e as mudancas: o que criar pede, o que alterar mantem, o que cada registro recusa e como a
//! operacao fica gravada.

use fin_tipos::texto::{
    descricao, dobrar, nome, simbolo, DESCRICAO_MAXIMA, NOME_MAXIMO, SIMBOLO_MAXIMO,
};
use fin_tipos::{
    Campos, CamposCategoria, CamposConta, CamposEspaco, CamposLancamento, CamposTransferencia,
    Categoria, Conta, Data, Dinheiro, Espaco, Id, Instante, Invalido, Lancamento, Mudanca,
    Natureza, Operacao, Registro, Relogio, TipoConta, TipoEspaco, Transferencia,
};

fn id(n: u8) -> Id {
    Id::v7(u64::from(n), [n; 10])
}

fn dia(texto: &str) -> Data {
    Data::de_iso(texto).expect("data")
}

fn c(centavos: i64) -> Dinheiro {
    Dinheiro::de_centavos(centavos)
}

const ANTES: Instante = Instante::de_ms(1000);
const DEPOIS: Instante = Instante::de_ms(2000);

// ---------------------------------------------------------------- opcoes e textos

#[test]
fn o_texto_gravado_de_cada_opcao() {
    let espacos: Vec<&str> = TipoEspaco::TODAS.iter().map(|o| o.texto()).collect();
    assert_eq!(espacos, ["pessoal", "casa", "negocio"]);
    let contas: Vec<&str> = TipoConta::TODAS.iter().map(|o| o.texto()).collect();
    assert_eq!(
        contas,
        ["corrente", "poupanca", "dinheiro", "cartao", "investimento"]
    );
    let naturezas: Vec<&str> = Natureza::TODAS.iter().map(|o| o.texto()).collect();
    assert_eq!(naturezas, ["despesa", "receita"]);

    for opcao in TipoConta::TODAS {
        assert_eq!(TipoConta::de_texto(opcao.texto()), Some(*opcao));
        // na operacao gravada vai o mesmo texto do banco
        assert_eq!(
            serde_json::to_string(opcao).expect("gravar"),
            format!("\"{}\"", opcao.texto())
        );
    }
    assert_eq!(TipoEspaco::de_texto("casa"), Some(TipoEspaco::Casa));
    assert_eq!(Natureza::de_texto("receita"), Some(Natureza::Receita));
    assert_eq!(TipoConta::de_texto("Corrente"), None);
    assert_eq!(TipoConta::de_texto(""), None);
    assert_eq!(Natureza::de_texto("casa"), None);
    assert!(serde_json::from_str::<Natureza>("\"outra\"").is_err());
}

#[test]
fn nome_sem_espaco_nas_pontas_e_nunca_vazio() {
    assert_eq!(nome("  Conta do banco  "), Ok("Conta do banco".to_string()));
    assert_eq!(nome(""), Err(Invalido::Texto));
    assert_eq!(nome("   "), Err(Invalido::Texto));
    assert_eq!(nome("a\tb"), Err(Invalido::Texto));
    assert_eq!(nome("a\nb"), Err(Invalido::Texto));
    assert_eq!(nome("a\u{7}b"), Err(Invalido::Texto));
    // o limite conta caracteres, nao bytes
    assert_eq!(NOME_MAXIMO, 60);
    let no_limite = "ç".repeat(60);
    assert_eq!(nome(&no_limite), Ok(no_limite.clone()));
    assert_eq!(nome(&"ç".repeat(61)), Err(Invalido::Texto));
    assert_eq!(nome(&format!("  {no_limite}  ")), Ok(no_limite));
}

#[test]
fn descricao_pode_ser_vazia_e_nao_tem_quebra_de_linha() {
    assert_eq!(descricao(""), Ok(String::new()));
    assert_eq!(descricao("   "), Ok(String::new()));
    assert_eq!(
        descricao(" mercado da esquina "),
        Ok("mercado da esquina".to_string())
    );
    assert_eq!(descricao("linha um\nlinha dois"), Err(Invalido::Texto));
    assert_eq!(DESCRICAO_MAXIMA, 200);
    assert_eq!(descricao(&"é".repeat(200)), Ok("é".repeat(200)));
    assert_eq!(descricao(&"é".repeat(201)), Err(Invalido::Texto));
}

// ---------------------------------------------------------------- espaco

#[test]
fn espaco_cria_altera_e_marca() {
    let campos = CamposEspaco {
        nome: Some("Casa".to_string()),
        tipo: Some(TipoEspaco::Casa),
        excluido: None,
    };
    let criado = campos.sobre(None, id(1), id(9), ANTES).expect("criar");
    assert_eq!(
        criado,
        Espaco {
            id: id(1),
            nome: "Casa".to_string(),
            tipo: TipoEspaco::Casa,
            criado_em: ANTES,
            alterado_em: ANTES,
            excluido: false,
        }
    );
    // o espaco de um espaco e' ele mesmo
    assert_eq!(
        (criado.id(), criado.espaco(), criado.excluido()),
        (id(1), id(1), false)
    );
    assert_eq!(criado.conferir(), Ok(()));

    for incompleto in [
        CamposEspaco {
            nome: None,
            ..campos.clone()
        },
        CamposEspaco {
            tipo: None,
            ..campos.clone()
        },
        CamposEspaco::default(),
    ] {
        assert_eq!(
            incompleto.sobre(None, id(1), id(1), ANTES),
            Err(Invalido::Incompleto)
        );
    }

    let so_o_nome = CamposEspaco {
        nome: Some("Casa da praia".to_string()),
        ..Default::default()
    };
    let alterado = so_o_nome
        .sobre(Some(&criado), id(7), id(8), DEPOIS)
        .expect("alterar");
    assert_eq!(
        alterado,
        Espaco {
            nome: "Casa da praia".to_string(),
            alterado_em: DEPOIS,
            ..criado.clone()
        }
    );

    let marcado = CamposEspaco::so_a_marca(true)
        .sobre(Some(&alterado), id(1), id(1), DEPOIS)
        .expect("marcar");
    assert!(marcado.excluido() && marcado.nome == "Casa da praia");
    let desmarcado = CamposEspaco::so_a_marca(false)
        .sobre(Some(&marcado), id(1), id(1), DEPOIS)
        .expect("desmarcar");
    assert!(!desmarcado.excluido());
    // mudanca sem a marca mantem a marca que havia
    assert!(
        so_o_nome
            .sobre(Some(&marcado), id(1), id(1), DEPOIS)
            .expect("alterar")
            .excluido
    );
}

// ---------------------------------------------------------------- conta

fn campos_da_conta() -> CamposConta {
    CamposConta {
        nome: Some("Carteira".to_string()),
        tipo: Some(TipoConta::Dinheiro),
        ..Default::default()
    }
}

#[test]
fn conta_cria_com_saldo_zero_e_altera_so_o_que_veio() {
    let criada = campos_da_conta()
        .sobre(None, id(2), id(1), ANTES)
        .expect("criar");
    assert_eq!(
        criada,
        Conta {
            id: id(2),
            espaco: id(1),
            nome: "Carteira".to_string(),
            tipo: TipoConta::Dinheiro,
            saldo_inicial: Dinheiro::ZERO,
            arquivada: false,
            cor: None,
            icone: None,
            criado_em: ANTES,
            alterado_em: ANTES,
            excluido: false,
        }
    );
    assert_eq!(
        (criada.id(), criada.espaco(), criada.excluido()),
        (id(2), id(1), false)
    );
    for incompleto in [
        CamposConta {
            nome: None,
            ..campos_da_conta()
        },
        CamposConta {
            tipo: None,
            ..campos_da_conta()
        },
    ] {
        assert_eq!(
            incompleto.sobre(None, id(2), id(1), ANTES),
            Err(Invalido::Incompleto)
        );
    }

    let com_saldo = CamposConta {
        saldo_inicial: Some(c(150_000)),
        arquivada: Some(true),
        ..campos_da_conta()
    };
    let criada_com_saldo = com_saldo.sobre(None, id(2), id(1), ANTES).expect("criar");
    assert_eq!(criada_com_saldo.saldo_inicial, c(150_000));
    assert!(criada_com_saldo.arquivada);

    // alterar: o identificador, o espaco e a criacao sao os do registro, nao os informados
    let mudanca = CamposConta {
        tipo: Some(TipoConta::Corrente),
        ..Default::default()
    };
    let alterada = mudanca
        .sobre(Some(&criada_com_saldo), id(7), id(8), DEPOIS)
        .expect("alterar");
    assert_eq!(
        alterada,
        Conta {
            tipo: TipoConta::Corrente,
            alterado_em: DEPOIS,
            ..criada_com_saldo.clone()
        }
    );
    let desarquivar = CamposConta {
        arquivada: Some(false),
        saldo_inicial: Some(c(-5)),
        ..Default::default()
    };
    let desarquivada = desarquivar
        .sobre(Some(&alterada), id(2), id(1), DEPOIS)
        .expect("alterar");
    assert!(!desarquivada.arquivada);
    assert_eq!(desarquivada.saldo_inicial, c(-5));
    assert!(CamposConta::so_a_marca(true)
        .sobre(Some(&criada), id(2), id(1), DEPOIS)
        .expect("marcar")
        .excluido());
    assert!(!CamposConta::default()
        .sobre(Some(&criada), id(2), id(1), DEPOIS)
        .expect("nada")
        .excluido());
}

#[test]
fn conta_confere_o_limite_do_saldo_inicial() {
    let conta = |saldo: Dinheiro| {
        CamposConta {
            saldo_inicial: Some(saldo),
            ..campos_da_conta()
        }
        .sobre(None, id(2), id(1), ANTES)
        .expect("criar")
    };
    assert_eq!(conta(Dinheiro::LIMITE).conferir(), Ok(()));
    assert_eq!(conta(c(-999_999_999_999)).conferir(), Ok(()));
    assert_eq!(
        conta(c(1_000_000_000_000)).conferir(),
        Err(Invalido::ForaDoLimite)
    );
    assert_eq!(
        conta(c(-1_000_000_000_000)).conferir(),
        Err(Invalido::ForaDoLimite)
    );
}

// ---------------------------------------------------------------- categoria

#[test]
fn categoria_cria_no_primeiro_nivel_e_troca_de_mae() {
    let campos = CamposCategoria {
        nome: Some("Mercado".to_string()),
        natureza: Some(Natureza::Despesa),
        ..Default::default()
    };
    let criada = campos.sobre(None, id(3), id(1), ANTES).expect("criar");
    assert_eq!(
        criada,
        Categoria {
            id: id(3),
            espaco: id(1),
            nome: "Mercado".to_string(),
            natureza: Natureza::Despesa,
            pai: None,
            arquivada: false,
            cor: None,
            icone: None,
            criado_em: ANTES,
            alterado_em: ANTES,
            excluido: false,
        }
    );
    assert_eq!(
        (criada.id(), criada.espaco(), criada.excluido()),
        (id(3), id(1), false)
    );
    assert_eq!(criada.conferir(), Ok(()));
    for incompleto in [
        CamposCategoria {
            nome: None,
            ..campos.clone()
        },
        CamposCategoria {
            natureza: None,
            ..campos.clone()
        },
    ] {
        assert_eq!(
            incompleto.sobre(None, id(3), id(1), ANTES),
            Err(Invalido::Incompleto)
        );
    }

    let filha = CamposCategoria {
        pai: Some(Some(id(4))),
        arquivada: Some(true),
        ..Default::default()
    }
    .sobre(Some(&criada), id(7), id(8), DEPOIS)
    .expect("alterar");
    assert_eq!(
        filha,
        Categoria {
            pai: Some(id(4)),
            arquivada: true,
            alterado_em: DEPOIS,
            ..criada.clone()
        }
    );
    // sem o campo, a mae fica; com o campo vazio, a categoria volta ao primeiro nivel
    let renomeada = CamposCategoria {
        nome: Some("Feira".to_string()),
        ..Default::default()
    }
    .sobre(Some(&filha), id(3), id(1), DEPOIS)
    .expect("alterar");
    assert_eq!(renomeada.pai, Some(id(4)));
    assert!(renomeada.arquivada);
    let solta = CamposCategoria {
        pai: Some(None),
        natureza: Some(Natureza::Receita),
        ..Default::default()
    }
    .sobre(Some(&filha), id(3), id(1), DEPOIS)
    .expect("alterar");
    assert_eq!(solta.pai, None);
    assert_eq!(solta.natureza, Natureza::Receita);
    assert!(CamposCategoria::so_a_marca(true)
        .sobre(Some(&criada), id(3), id(1), DEPOIS)
        .expect("marcar")
        .excluido());
    // criar ja' como filha
    let nasce_filha = CamposCategoria {
        pai: Some(Some(id(4))),
        ..campos
    }
    .sobre(None, id(5), id(1), ANTES)
    .expect("criar");
    assert_eq!(nasce_filha.pai, Some(id(4)));
}

// ---------------------------------------------------------------- lancamento

fn campos_do_lancamento() -> CamposLancamento {
    CamposLancamento {
        conta: Some(id(2)),
        valor: Some(c(-8490)),
        data: Some(dia("2026-12-14")),
        ..Default::default()
    }
}

#[test]
fn lancamento_cria_sem_categoria_e_altera_so_o_que_veio() {
    let criado = campos_do_lancamento()
        .sobre(None, id(5), id(1), ANTES)
        .expect("criar");
    assert_eq!(
        criado,
        Lancamento {
            id: id(5),
            espaco: id(1),
            conta: id(2),
            categoria: None,
            valor: c(-8490),
            data: dia("2026-12-14"),
            descricao: String::new(),
            criado_em: ANTES,
            alterado_em: ANTES,
            excluido: false,
        }
    );
    assert_eq!(
        (criado.id(), criado.espaco(), criado.excluido()),
        (id(5), id(1), false)
    );
    for incompleto in [
        CamposLancamento {
            conta: None,
            ..campos_do_lancamento()
        },
        CamposLancamento {
            valor: None,
            ..campos_do_lancamento()
        },
        CamposLancamento {
            data: None,
            ..campos_do_lancamento()
        },
    ] {
        assert_eq!(
            incompleto.sobre(None, id(5), id(1), ANTES),
            Err(Invalido::Incompleto)
        );
    }

    let completo = CamposLancamento {
        categoria: Some(Some(id(3))),
        descricao: Some("mercado".to_string()),
        ..campos_do_lancamento()
    }
    .sobre(None, id(5), id(1), ANTES)
    .expect("criar");
    assert_eq!(completo.categoria, Some(id(3)));
    assert_eq!(completo.descricao, "mercado");

    let mudanca = CamposLancamento {
        conta: Some(id(6)),
        valor: Some(c(-9000)),
        data: Some(dia("2026-12-15")),
        ..Default::default()
    };
    let alterado = mudanca
        .sobre(Some(&completo), id(7), id(8), DEPOIS)
        .expect("alterar");
    assert_eq!(
        alterado,
        Lancamento {
            conta: id(6),
            valor: c(-9000),
            data: dia("2026-12-15"),
            alterado_em: DEPOIS,
            ..completo.clone()
        }
    );
    // esvaziar a categoria e a descricao
    let limpo = CamposLancamento {
        categoria: Some(None),
        descricao: Some(String::new()),
        ..Default::default()
    }
    .sobre(Some(&completo), id(5), id(1), DEPOIS)
    .expect("alterar");
    assert_eq!(limpo.categoria, None);
    assert_eq!(limpo.descricao, "");
    assert_eq!(limpo.valor, c(-8490));
    let marcado = CamposLancamento::so_a_marca(true)
        .sobre(Some(&completo), id(5), id(1), DEPOIS)
        .expect("marcar");
    assert!(marcado.excluido());
    assert_eq!(marcado.categoria, Some(id(3)));
    assert!(!CamposLancamento::so_a_marca(false)
        .sobre(Some(&marcado), id(5), id(1), DEPOIS)
        .expect("desmarcar")
        .excluido());
}

#[test]
fn lancamento_recusa_valor_zero_e_fora_do_limite() {
    let com = |valor: i64| {
        CamposLancamento {
            valor: Some(c(valor)),
            ..campos_do_lancamento()
        }
        .sobre(None, id(5), id(1), ANTES)
        .expect("criar")
        .conferir()
    };
    assert_eq!(com(0), Err(Invalido::ValorZero));
    assert_eq!(com(1), Ok(()));
    assert_eq!(com(-1), Ok(()));
    assert_eq!(com(999_999_999_999), Ok(()));
    assert_eq!(com(-999_999_999_999), Ok(()));
    assert_eq!(com(1_000_000_000_000), Err(Invalido::ForaDoLimite));
    assert_eq!(com(-1_000_000_000_000), Err(Invalido::ForaDoLimite));
}

// ---------------------------------------------------------------- transferencia

fn campos_da_transferencia() -> CamposTransferencia {
    CamposTransferencia {
        origem: Some(id(2)),
        destino: Some(id(6)),
        valor: Some(c(50_000)),
        data: Some(dia("2026-12-14")),
        ..Default::default()
    }
}

#[test]
fn transferencia_cria_e_altera_so_o_que_veio() {
    let criada = campos_da_transferencia()
        .sobre(None, id(8), id(1), ANTES)
        .expect("criar");
    assert_eq!(
        criada,
        Transferencia {
            id: id(8),
            espaco: id(1),
            origem: id(2),
            destino: id(6),
            valor: c(50_000),
            data: dia("2026-12-14"),
            descricao: String::new(),
            criado_em: ANTES,
            alterado_em: ANTES,
            excluido: false,
        }
    );
    assert_eq!(
        (criada.id(), criada.espaco(), criada.excluido()),
        (id(8), id(1), false)
    );
    for incompleto in [
        CamposTransferencia {
            origem: None,
            ..campos_da_transferencia()
        },
        CamposTransferencia {
            destino: None,
            ..campos_da_transferencia()
        },
        CamposTransferencia {
            valor: None,
            ..campos_da_transferencia()
        },
        CamposTransferencia {
            data: None,
            ..campos_da_transferencia()
        },
    ] {
        assert_eq!(
            incompleto.sobre(None, id(8), id(1), ANTES),
            Err(Invalido::Incompleto)
        );
    }
    let mudanca = CamposTransferencia {
        origem: Some(id(6)),
        destino: Some(id(2)),
        valor: Some(c(1)),
        data: Some(dia("2027-01-01")),
        descricao: Some("reserva".to_string()),
        excluido: None,
    };
    let alterada = mudanca
        .sobre(Some(&criada), id(7), id(9), DEPOIS)
        .expect("alterar");
    assert_eq!(
        alterada,
        Transferencia {
            origem: id(6),
            destino: id(2),
            valor: c(1),
            data: dia("2027-01-01"),
            descricao: "reserva".to_string(),
            alterado_em: DEPOIS,
            ..criada.clone()
        }
    );
    let mantida = CamposTransferencia::default()
        .sobre(Some(&alterada), id(8), id(1), DEPOIS)
        .expect("nada");
    assert_eq!(mantida, alterada);
    assert!(CamposTransferencia::so_a_marca(true)
        .sobre(Some(&criada), id(8), id(1), DEPOIS)
        .expect("marcar")
        .excluido());
}

#[test]
fn transferencia_recusa_valor_nao_positivo_mesma_conta_e_fora_do_limite() {
    let conferir = |campos: CamposTransferencia| {
        campos
            .sobre(None, id(8), id(1), ANTES)
            .expect("criar")
            .conferir()
    };
    let com = |valor: i64| {
        conferir(CamposTransferencia {
            valor: Some(c(valor)),
            ..campos_da_transferencia()
        })
    };
    assert_eq!(com(1), Ok(()));
    assert_eq!(com(0), Err(Invalido::ValorNaoPositivo));
    assert_eq!(com(-1), Err(Invalido::ValorNaoPositivo));
    assert_eq!(com(999_999_999_999), Ok(()));
    assert_eq!(com(1_000_000_000_000), Err(Invalido::ForaDoLimite));
    assert_eq!(
        conferir(CamposTransferencia {
            destino: Some(id(2)),
            ..campos_da_transferencia()
        }),
        Err(Invalido::MesmaConta)
    );
}

// ---------------------------------------------------------------- normalizar, marca e mudanca

#[test]
fn normalizar_apara_os_textos_e_recusa_os_ruins() {
    let espaco = CamposEspaco {
        nome: Some("  Casa ".to_string()),
        ..Default::default()
    };
    assert_eq!(
        espaco.normalizar().expect("normalizar").nome.as_deref(),
        Some("Casa")
    );
    let conta = CamposConta {
        nome: Some(" Carteira  ".to_string()),
        ..Default::default()
    };
    assert_eq!(
        conta.normalizar().expect("normalizar").nome.as_deref(),
        Some("Carteira")
    );
    let categoria = CamposCategoria {
        nome: Some(" Mercado ".to_string()),
        ..Default::default()
    };
    assert_eq!(
        categoria.normalizar().expect("normalizar").nome.as_deref(),
        Some("Mercado")
    );
    let lancamento = CamposLancamento {
        descricao: Some("  feira ".to_string()),
        ..Default::default()
    };
    assert_eq!(
        lancamento
            .normalizar()
            .expect("normalizar")
            .descricao
            .as_deref(),
        Some("feira")
    );
    let transferencia = CamposTransferencia {
        descricao: Some(" reserva ".to_string()),
        ..Default::default()
    };
    assert_eq!(
        transferencia
            .normalizar()
            .expect("normalizar")
            .descricao
            .as_deref(),
        Some("reserva")
    );

    let vazio = || Some("   ".to_string());
    let com_quebra = || Some("a\nb".to_string());
    assert_eq!(
        CamposEspaco {
            nome: vazio(),
            ..Default::default()
        }
        .normalizar(),
        Err(Invalido::Texto)
    );
    assert_eq!(
        CamposConta {
            nome: vazio(),
            ..Default::default()
        }
        .normalizar(),
        Err(Invalido::Texto)
    );
    assert_eq!(
        CamposCategoria {
            nome: vazio(),
            ..Default::default()
        }
        .normalizar(),
        Err(Invalido::Texto)
    );
    assert_eq!(
        CamposLancamento {
            descricao: com_quebra(),
            ..Default::default()
        }
        .normalizar(),
        Err(Invalido::Texto)
    );
    assert_eq!(
        CamposTransferencia {
            descricao: com_quebra(),
            ..Default::default()
        }
        .normalizar(),
        Err(Invalido::Texto)
    );
    // descricao vazia pode; campo ausente segue ausente
    assert_eq!(
        CamposLancamento {
            descricao: vazio(),
            ..Default::default()
        }
        .normalizar()
        .expect("normalizar")
        .descricao
        .as_deref(),
        Some("")
    );
    assert_eq!(
        campos_do_lancamento().normalizar(),
        Ok(campos_do_lancamento())
    );
    assert_eq!(
        CamposEspaco::default().normalizar(),
        Ok(CamposEspaco::default())
    );
}

#[test]
fn a_marca_e_a_mudanca_de_cada_registro() {
    assert_eq!(
        CamposEspaco::so_a_marca(true),
        CamposEspaco {
            excluido: Some(true),
            ..Default::default()
        }
    );
    assert_eq!(
        CamposConta::so_a_marca(false),
        CamposConta {
            excluido: Some(false),
            ..Default::default()
        }
    );
    assert_eq!(
        CamposCategoria::so_a_marca(true),
        CamposCategoria {
            excluido: Some(true),
            ..Default::default()
        }
    );
    assert_eq!(
        CamposLancamento::so_a_marca(false),
        CamposLancamento {
            excluido: Some(false),
            ..Default::default()
        }
    );
    assert_eq!(
        CamposTransferencia::so_a_marca(true),
        CamposTransferencia {
            excluido: Some(true),
            ..Default::default()
        }
    );

    assert_eq!(CamposEspaco::so_a_marca(true).marca(), Some(true));
    assert_eq!(CamposConta::so_a_marca(false).marca(), Some(false));
    assert_eq!(CamposCategoria::so_a_marca(true).marca(), Some(true));
    assert_eq!(CamposLancamento::so_a_marca(false).marca(), Some(false));
    assert_eq!(CamposTransferencia::so_a_marca(true).marca(), Some(true));
    assert_eq!(CamposEspaco::default().marca(), None);
    assert_eq!(campos_da_conta().marca(), None);
    assert_eq!(CamposCategoria::default().marca(), None);
    assert_eq!(campos_do_lancamento().marca(), None);
    assert_eq!(campos_da_transferencia().marca(), None);

    assert_eq!(
        CamposEspaco::default().mudanca(),
        Mudanca::Espaco(CamposEspaco::default())
    );
    assert_eq!(
        campos_da_conta().mudanca(),
        Mudanca::Conta(campos_da_conta())
    );
    assert_eq!(
        CamposCategoria::default().mudanca(),
        Mudanca::Categoria(CamposCategoria::default())
    );
    assert_eq!(
        campos_do_lancamento().mudanca(),
        Mudanca::Lancamento(campos_do_lancamento())
    );
    assert_eq!(
        campos_da_transferencia().mudanca(),
        Mudanca::Transferencia(campos_da_transferencia())
    );
}

// ---------------------------------------------------------------- a operacao gravada

#[test]
fn a_operacao_gravada_tem_formato_fixo() {
    let rfc = Id::de_texto("017f22e2-79b0-7cc3-98c4-dc0c0c07398f").expect("id");
    let operacao = Operacao {
        aparelho: rfc,
        seq: 3,
        relogio: Relogio::novo(1, 5),
        espaco: id(1),
        alvo: id(5),
        mudanca: campos_do_lancamento().mudanca(),
    };
    let json = serde_json::to_string(&operacao).expect("gravar");
    let um = id(1);
    let dois = id(2);
    let cinco = id(5);
    assert_eq!(
        json,
        format!(
            "{{\"aparelho\":\"017f22e2-79b0-7cc3-98c4-dc0c0c07398f\",\"seq\":3,\"relogio\":65541,\
             \"espaco\":\"{um}\",\"alvo\":\"{cinco}\",\"entidade\":\"lancamento\",\
             \"campos\":{{\"conta\":\"{dois}\",\"valor\":-8490,\"data\":\"2026-12-14\"}}}}"
        )
    );
    assert_eq!(
        serde_json::from_str::<Operacao>(&json).expect("ler"),
        operacao
    );
}

#[test]
fn so_o_campo_que_mudou_e_gravado_e_o_vazio_e_diferente_do_ausente() {
    let gravar = |m: &Mudanca| serde_json::to_string(m).expect("gravar");
    let ler = |t: &str| serde_json::from_str::<Mudanca>(t).expect("ler");

    let sem_categoria = CamposLancamento {
        categoria: Some(None),
        ..Default::default()
    }
    .mudanca();
    assert_eq!(
        gravar(&sem_categoria),
        "{\"entidade\":\"lancamento\",\"campos\":{\"categoria\":null}}"
    );
    assert_eq!(ler(&gravar(&sem_categoria)), sem_categoria);
    let nada = CamposLancamento::default().mudanca();
    assert_eq!(gravar(&nada), "{\"entidade\":\"lancamento\",\"campos\":{}}");
    assert_eq!(ler(&gravar(&nada)), nada);
    assert_ne!(sem_categoria, nada);

    let sem_mae = CamposCategoria {
        pai: Some(None),
        ..Default::default()
    }
    .mudanca();
    assert_eq!(
        gravar(&sem_mae),
        "{\"entidade\":\"categoria\",\"campos\":{\"pai\":null}}"
    );
    assert_eq!(ler(&gravar(&sem_mae)), sem_mae);
    let com_mae = CamposCategoria {
        pai: Some(Some(id(4))),
        ..Default::default()
    }
    .mudanca();
    assert_eq!(ler(&gravar(&com_mae)), com_mae);

    let marca = CamposConta::so_a_marca(true).mudanca();
    assert_eq!(
        gravar(&marca),
        "{\"entidade\":\"conta\",\"campos\":{\"excluido\":true}}"
    );
    let espaco = CamposEspaco {
        nome: Some("Casa".to_string()),
        tipo: Some(TipoEspaco::Casa),
        excluido: None,
    }
    .mudanca();
    assert_eq!(
        gravar(&espaco),
        "{\"entidade\":\"espaco\",\"campos\":{\"nome\":\"Casa\",\"tipo\":\"casa\"}}"
    );
    let conta = CamposConta {
        saldo_inicial: Some(c(150_000)),
        arquivada: Some(false),
        ..campos_da_conta()
    }
    .mudanca();
    assert_eq!(
        gravar(&conta),
        "{\"entidade\":\"conta\",\"campos\":{\"nome\":\"Carteira\",\"tipo\":\"dinheiro\",\"saldo_inicial\":150000,\"arquivada\":false}}"
    );
    let transferencia = campos_da_transferencia().mudanca();
    assert_eq!(ler(&gravar(&transferencia)), transferencia);
    assert!(gravar(&transferencia)
        .starts_with("{\"entidade\":\"transferencia\",\"campos\":{\"origem\":\""));
}

#[test]
fn campo_que_o_programa_nao_conhece_e_ignorado_e_valor_ruim_e_recusado() {
    let lida = serde_json::from_str::<Mudanca>(
        "{\"entidade\":\"conta\",\"campos\":{\"nome\":\"Carteira\",\"campo_de_versao_mais_nova\":1}}",
    )
    .expect("ler");
    assert_eq!(
        lida,
        CamposConta {
            nome: Some("Carteira".to_string()),
            ..Default::default()
        }
        .mudanca()
    );
    for ruim in [
        "{\"entidade\":\"outra\",\"campos\":{}}",
        "{\"entidade\":\"lancamento\",\"campos\":{\"data\":\"2026-02-30\"}}",
        "{\"entidade\":\"lancamento\",\"campos\":{\"conta\":\"nao e' identificador\"}}",
        "{\"entidade\":\"lancamento\",\"campos\":{\"valor\":\"84,90\"}}",
        "{\"entidade\":\"conta\",\"campos\":{\"tipo\":\"cofre\"}}",
    ] {
        assert!(serde_json::from_str::<Mudanca>(ruim).is_err(), "{ruim}");
    }
}

// ---------------------------------------------------------------- simbolo, cor e icone

#[test]
fn simbolo_so_tem_minuscula_sem_acento_digito_e_sublinhado() {
    assert_eq!(simbolo("verde"), Ok("verde".to_string()));
    assert_eq!(simbolo("cor_2"), Ok("cor_2".to_string()));
    assert_eq!(simbolo("a"), Ok("a".to_string()));
    assert_eq!(SIMBOLO_MAXIMO, 24);
    assert_eq!(simbolo(&"a".repeat(24)), Ok("a".repeat(24)));
    assert_eq!(simbolo(&"a".repeat(25)), Err(Invalido::Texto));
    for ruim in ["", "Verde", "azul claro", "aço", "a-b", " a", "a\n", "a.b"] {
        assert_eq!(simbolo(ruim), Err(Invalido::Texto), "{ruim:?}");
    }
}

#[test]
fn dobrar_tira_a_maiuscula_e_o_acento_e_deixa_o_resto() {
    assert_eq!(dobrar("Açúcar"), "acucar");
    assert_eq!(dobrar("PÃO DE QUEIJO"), "pao de queijo");
    assert_eq!(
        dobrar("àáâãäå èéêë ìíîï òóôõö ùúûü ç ñ"),
        "aaaaaa eeee iiii ooooo uuuu c n"
    );
    assert_eq!(
        dobrar("ÀÁÂÃÄÅ ÈÉÊË ÌÍÎÏ ÒÓÔÕÖ ÙÚÛÜ Ç Ñ"),
        "aaaaaa eeee iiii ooooo uuuu c n"
    );
    // digito, pontuacao e espaco ficam como estao: quem dobra nao apara
    assert_eq!(dobrar("  Uber 99, R$ 23,50! "), "  uber 99, r$ 23,50! ");
    assert_eq!(dobrar(""), "");
}

#[test]
fn cor_e_icone_entram_ficam_e_saem() {
    let com_cor = CamposConta {
        cor: Some(Some("verde".to_string())),
        icone: Some(Some("carteira".to_string())),
        ..campos_da_conta()
    };
    let criada = com_cor.sobre(None, id(2), id(1), ANTES).expect("criar");
    assert_eq!(
        (criada.cor.as_deref(), criada.icone.as_deref()),
        (Some("verde"), Some("carteira"))
    );
    // mudanca que nao fala de cor nem de icone deixa os dois como estavam
    let renomeada = CamposConta {
        nome: Some("Bolso".to_string()),
        ..Default::default()
    }
    .sobre(Some(&criada), id(2), id(1), DEPOIS)
    .expect("alterar");
    assert_eq!(
        (renomeada.cor.as_deref(), renomeada.icone.as_deref()),
        (Some("verde"), Some("carteira"))
    );
    // o campo vazio tira so' o que ele cita
    let sem_cor = CamposConta {
        cor: Some(None),
        ..Default::default()
    }
    .sobre(Some(&renomeada), id(2), id(1), DEPOIS)
    .expect("alterar");
    assert_eq!(
        (sem_cor.cor.as_deref(), sem_cor.icone.as_deref()),
        (None, Some("carteira"))
    );
    let outro_icone = CamposConta {
        icone: Some(Some("banco".to_string())),
        ..Default::default()
    }
    .sobre(Some(&sem_cor), id(2), id(1), DEPOIS)
    .expect("alterar");
    assert_eq!(
        (outro_icone.cor.as_deref(), outro_icone.icone.as_deref()),
        (None, Some("banco"))
    );

    let categoria = CamposCategoria {
        nome: Some("Mercado".to_string()),
        natureza: Some(Natureza::Despesa),
        cor: Some(Some("laranja".to_string())),
        icone: Some(Some("cesta".to_string())),
        ..Default::default()
    }
    .sobre(None, id(3), id(1), ANTES)
    .expect("criar");
    assert_eq!(
        (categoria.cor.as_deref(), categoria.icone.as_deref()),
        (Some("laranja"), Some("cesta"))
    );
    let limpa = CamposCategoria {
        cor: Some(None),
        icone: Some(None),
        ..Default::default()
    }
    .sobre(Some(&categoria), id(3), id(1), DEPOIS)
    .expect("alterar");
    assert_eq!((limpa.cor, limpa.icone), (None, None));
    let mantida = CamposCategoria::default()
        .sobre(Some(&categoria), id(3), id(1), DEPOIS)
        .expect("nada");
    assert_eq!(
        (mantida.cor.as_deref(), mantida.icone.as_deref()),
        (Some("laranja"), Some("cesta"))
    );
}

#[test]
fn cor_e_icone_sao_conferidos_e_gravados_na_operacao() {
    for ruim in [
        CamposConta {
            cor: Some(Some("Verde".to_string())),
            ..Default::default()
        },
        CamposConta {
            icone: Some(Some(String::new())),
            ..Default::default()
        },
    ] {
        assert_eq!(ruim.normalizar(), Err(Invalido::Texto));
    }
    for ruim in [
        CamposCategoria {
            cor: Some(Some("azul claro".to_string())),
            ..Default::default()
        },
        CamposCategoria {
            icone: Some(Some("a".repeat(25))),
            ..Default::default()
        },
    ] {
        assert_eq!(ruim.normalizar(), Err(Invalido::Texto));
    }
    // tirar a cor nao e' texto ruim
    let tirar = CamposConta {
        cor: Some(None),
        icone: Some(Some("banco".to_string())),
        ..Default::default()
    };
    assert_eq!(tirar.clone().normalizar(), Ok(tirar.clone()));
    let gravada = serde_json::to_string(&tirar.clone().mudanca()).expect("gravar");
    assert_eq!(
        gravada,
        "{\"entidade\":\"conta\",\"campos\":{\"cor\":null,\"icone\":\"banco\"}}"
    );
    assert_eq!(
        serde_json::from_str::<Mudanca>(&gravada).expect("ler"),
        tirar.mudanca()
    );
    let da_categoria = CamposCategoria {
        cor: Some(Some("laranja".to_string())),
        icone: Some(None),
        ..Default::default()
    };
    let gravada = serde_json::to_string(&da_categoria.clone().mudanca()).expect("gravar");
    assert_eq!(
        gravada,
        "{\"entidade\":\"categoria\",\"campos\":{\"cor\":\"laranja\",\"icone\":null}}"
    );
    assert_eq!(
        serde_json::from_str::<Mudanca>(&gravada).expect("ler"),
        da_categoria.mudanca()
    );
}

#[test]
fn cada_recusa_tem_o_seu_codigo() {
    let codigos = [
        (Invalido::Dinheiro, "valor.ilegivel"),
        (Invalido::Estouro, "valor.estouro"),
        (Invalido::Divisor, "valor.divisor"),
        (Invalido::Data, "data.invalida"),
        (Invalido::Id, "id.invalido"),
        (Invalido::Texto, "texto.invalido"),
        (Invalido::Incompleto, "registro.incompleto"),
        (Invalido::ValorZero, "lancamento.valor_zero"),
        (Invalido::ValorNaoPositivo, "transferencia.valor"),
        (Invalido::ForaDoLimite, "valor.fora_do_limite"),
        (Invalido::MesmaConta, "transferencia.mesma_conta"),
    ];
    for (recusa, codigo) in codigos {
        assert_eq!(recusa.codigo(), codigo);
        assert!(!recusa.to_string().is_empty());
    }
}
