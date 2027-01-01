// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Os registros e as mudancas: o que criar pede, o que alterar mantem, o que cada registro recusa e como a
//! operacao fica gravada.

use fin_tipos::texto::{
    descricao, dobrar, nome, para_busca, simbolo, DESCRICAO_MAXIMA, NOME_MAXIMO, SIMBOLO_MAXIMO,
};
use fin_tipos::{
    Campos, CamposCategoria, CamposConta, CamposEspaco, CamposLancamento, CamposMoldePlanilha,
    CamposObjetivo, CamposPulo, CamposRecorrencia, CamposRegraDeCategoria, CamposTeto,
    CamposTransferencia, Categoria, Ciclo, Competencia, Conta, Data, Dinheiro, Espaco, Frequencia,
    Id, Instante, Invalido, Lancamento, Mes, Mudanca, Natureza, Objetivo, Operacao, Pulo,
    Recorrencia, Registro, Regra, Relogio, Teto, TipoConta, TipoEspaco, Transferencia,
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
    assert_eq!(nome(""), Err(Invalido::Incompleto));
    assert_eq!(nome("   "), Err(Invalido::Incompleto));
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
            dia_fechamento: None,
            dia_vencimento: None,
            limite: None,
            conta_pagamento: None,
            ref_banco: None,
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
            fatura: None,
            grupo: None,
            parcela: None,
            parcelas: None,
            recorrencia: None,
            competencia: None,
            fitid: None,
            chave: None,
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
            fitid_origem: None,
            chave_origem: None,
            fitid_destino: None,
            chave_destino: None,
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
        ..Default::default()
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
        Err(Invalido::Incompleto)
    );
    assert_eq!(
        CamposConta {
            nome: vazio(),
            ..Default::default()
        }
        .normalizar(),
        Err(Invalido::Incompleto)
    );
    assert_eq!(
        CamposCategoria {
            nome: vazio(),
            ..Default::default()
        }
        .normalizar(),
        Err(Invalido::Incompleto)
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
fn o_caractere_invisivel_colado_nao_e_gravado_nem_atrapalha_a_busca() {
    let colado = "\u{FEFF}Pa\u{200B}da\u{AD}ria\u{202E} \u{2066}Sol\u{2069}\u{200F}";
    assert_eq!(nome(colado), Ok("Padaria Sol".into()));
    assert_eq!(descricao(colado), Ok("Padaria Sol".into()));
    assert_eq!(para_busca(colado), "padaria sol");
    // o dobrado e' gravado (chave da linha, molde): a regra dele nao muda
    assert_eq!(dobrar("Pag\u{200B}to"), "pag\u{200B}to");
    // so' invisivel e' vazio, e o espaco que estava protegido por ele tambem sai da ponta
    assert_eq!(nome("\u{200B}\u{2060}"), Err(Invalido::Incompleto));
    assert_eq!(descricao("\u{200B} Sol \u{200B}"), Ok("Sol".into()));
    // o limite conta o que fica
    let cheio = format!("{}\u{200B}", "x".repeat(NOME_MAXIMO));
    assert_eq!(nome(&cheio), Ok("x".repeat(NOME_MAXIMO)));
    // o que junta as partes de um emoji fica
    let familia = "\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}";
    assert_eq!(nome(familia), Ok(familia.into()));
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
fn dobrar_tira_o_acento_que_vem_separado_da_letra() {
    // teclado ou texto colado que escreve a letra e o acento em dois caracteres (forma decomposta)
    assert_eq!(dobrar("A\u{301}c\u{327}u\u{301}car"), "acucar");
    assert_eq!(dobrar("pa\u{303}o"), dobrar("pão"));
    assert_eq!(dobrar("e\u{302}\u{301}"), "e");
    // o til e o acento soltos, fora de uma letra, ficam: so' a marca que se junta a letra sai
    assert_eq!(dobrar("~ ´ ^"), "~ ´ ^");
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
        (Invalido::Ciclo, "cartao.ciclo"),
        (Invalido::Recorrencia, "recorrencia.regra"),
        (Invalido::Cartao, "cartao.campos"),
        (Invalido::Parcela, "lancamento.parcela"),
        (Invalido::Competencia, "lancamento.competencia"),
        (Invalido::Identidade, "lancamento.identidade"),
    ];
    for (recusa, codigo) in codigos {
        assert_eq!(recusa.codigo(), codigo);
        assert!(!recusa.to_string().is_empty());
    }
}

// ---------------------------------------------------------------- cartao, parcelas e contas fixas

fn cartao() -> Conta {
    CamposConta {
        nome: Some("Cartao".to_string()),
        tipo: Some(TipoConta::Cartao),
        dia_fechamento: Some(Some(28)),
        dia_vencimento: Some(Some(5)),
        limite: Some(Some(c(500_000))),
        conta_pagamento: Some(Some(id(9))),
        ..Default::default()
    }
    .sobre(None, id(2), id(1), ANTES)
    .expect("cartao")
}

#[test]
fn cartao_tem_ciclo_limite_e_conta_que_paga() {
    let conta = cartao();
    assert_eq!(conta.conferir(), Ok(()));
    assert_eq!(conta.ciclo(), Some(Ciclo::novo(28, 5).expect("ciclo")));
    assert_eq!(
        (
            conta.dia_fechamento,
            conta.dia_vencimento,
            conta.limite,
            conta.conta_pagamento
        ),
        (Some(28), Some(5), Some(c(500_000)), Some(id(9)))
    );

    // alterar sem os campos mantem; `Some(None)` apaga
    let mesma = CamposConta {
        nome: Some("Outro".to_string()),
        ..Default::default()
    }
    .sobre(Some(&conta), id(7), id(7), DEPOIS)
    .expect("alterar");
    assert_eq!(mesma.ciclo(), conta.ciclo());
    assert_eq!(mesma.limite, conta.limite);
    assert_eq!(mesma.conta_pagamento, conta.conta_pagamento);
    let sem = CamposConta {
        dia_fechamento: Some(None),
        dia_vencimento: Some(None),
        limite: Some(None),
        conta_pagamento: Some(None),
        ..Default::default()
    }
    .sobre(Some(&conta), id(7), id(7), DEPOIS)
    .expect("apagar");
    assert_eq!(
        (
            sem.dia_fechamento,
            sem.dia_vencimento,
            sem.limite,
            sem.conta_pagamento
        ),
        (None, None, None, None)
    );
    assert_eq!(sem.ciclo(), None);
    assert_eq!(sem.conferir(), Ok(()));

    // so' um dos dias nao forma ciclo
    let so_um = Conta {
        dia_vencimento: None,
        ..conta.clone()
    };
    assert_eq!(so_um.conferir(), Err(Invalido::Ciclo));
    assert_eq!(so_um.ciclo(), None);
    let iguais = Conta {
        dia_vencimento: Some(28),
        ..conta.clone()
    };
    assert_eq!(iguais.conferir(), Err(Invalido::Ciclo));
    assert_eq!(iguais.ciclo(), None);
    assert_eq!(
        Conta {
            dia_fechamento: Some(32),
            ..conta.clone()
        }
        .conferir(),
        Err(Invalido::Ciclo)
    );
}

#[test]
fn campo_de_cartao_so_em_cartao() {
    let conta = cartao();
    let corrente = Conta {
        tipo: TipoConta::Corrente,
        dia_fechamento: None,
        dia_vencimento: None,
        limite: None,
        conta_pagamento: None,
        ..conta.clone()
    };
    assert_eq!(corrente.conferir(), Ok(()));
    assert_eq!(
        Conta {
            tipo: TipoConta::Corrente,
            ..conta.clone()
        }
        .ciclo(),
        None
    );
    for ruim in [
        Conta {
            dia_fechamento: Some(28),
            dia_vencimento: Some(5),
            ..corrente.clone()
        },
        Conta {
            dia_fechamento: Some(28),
            ..corrente.clone()
        },
    ] {
        assert_eq!(ruim.conferir(), Err(Invalido::Ciclo), "{ruim:?}");
    }
    for ruim in [
        Conta {
            limite: Some(c(100)),
            ..corrente.clone()
        },
        Conta {
            conta_pagamento: Some(id(9)),
            ..corrente.clone()
        },
        Conta {
            limite: Some(Dinheiro::ZERO),
            ..conta.clone()
        },
        Conta {
            limite: Some(c(-1)),
            ..conta.clone()
        },
        Conta {
            conta_pagamento: Some(conta.id),
            ..conta.clone()
        },
    ] {
        assert_eq!(ruim.conferir(), Err(Invalido::Cartao), "{ruim:?}");
    }
    assert_eq!(
        Conta {
            limite: Some(c(100_000_000_000_000)),
            ..conta.clone()
        }
        .conferir(),
        Err(Invalido::ForaDoLimite)
    );
    assert_eq!(
        Conta {
            limite: Some(c(1)),
            ..conta
        }
        .conferir(),
        Ok(())
    );
}

#[test]
fn parcela_grupo_e_competencia_vem_juntos() {
    let base = campos_do_lancamento()
        .sobre(None, id(5), id(1), ANTES)
        .expect("lancamento");
    assert_eq!(base.conferir(), Ok(()));
    let parcela = |grupo: Option<Id>, parcela: Option<u16>, parcelas: Option<u16>| Lancamento {
        grupo,
        parcela,
        parcelas,
        ..base.clone()
    };
    for (p, n) in [(1, 2), (2, 2), (1, 120), (120, 120), (37, 60)] {
        assert_eq!(
            parcela(Some(id(5)), Some(p), Some(n)).conferir(),
            Ok(()),
            "{p}/{n}"
        );
    }
    for (g, p, n) in [
        (None, Some(1), Some(2)),
        (Some(id(5)), None, Some(2)),
        (Some(id(5)), Some(1), None),
        (Some(id(5)), None, None),
        (None, Some(1), None),
        (None, None, Some(2)),
        (Some(id(5)), Some(0), Some(2)),
        (Some(id(5)), Some(3), Some(2)),
        (Some(id(5)), Some(1), Some(1)),
        (Some(id(5)), Some(1), Some(121)),
    ] {
        assert_eq!(
            parcela(g, p, n).conferir(),
            Err(Invalido::Parcela),
            "{g:?} {p:?} {n:?}"
        );
    }
    let competencia = Competencia::Mes(Mes::novo(2026, 12).expect("mes"));
    let fixa = |recorrencia: Option<Id>, competencia: Option<Competencia>| Lancamento {
        recorrencia,
        competencia,
        ..base.clone()
    };
    assert_eq!(fixa(Some(id(6)), Some(competencia)).conferir(), Ok(()));
    assert_eq!(
        fixa(Some(id(6)), None).conferir(),
        Err(Invalido::Competencia)
    );
    assert_eq!(
        fixa(None, Some(competencia)).conferir(),
        Err(Invalido::Competencia)
    );
    // o valor continua sendo conferido antes
    assert_eq!(
        Lancamento {
            valor: Dinheiro::ZERO,
            ..parcela(Some(id(5)), Some(1), Some(2))
        }
        .conferir(),
        Err(Invalido::ValorZero)
    );
}

#[test]
fn lancamento_guarda_fatura_parcela_e_competencia() {
    let mes = Mes::novo(2027, 1).expect("mes");
    let competencia = Competencia::Mes(mes);
    let campos = CamposLancamento {
        fatura: Some(Some(mes)),
        grupo: Some(id(5)),
        parcela: Some(1),
        parcelas: Some(3),
        recorrencia: Some(id(6)),
        competencia: Some(competencia),
        ..campos_do_lancamento()
    };
    let criado = campos.sobre(None, id(5), id(1), ANTES).expect("criar");
    assert_eq!(
        (
            criado.fatura,
            criado.grupo,
            criado.parcela,
            criado.parcelas,
            criado.recorrencia,
            criado.competencia
        ),
        (
            Some(mes),
            Some(id(5)),
            Some(1),
            Some(3),
            Some(id(6)),
            Some(competencia)
        )
    );
    // alterar a descricao mantem tudo
    let mantido = CamposLancamento {
        descricao: Some("outra".to_string()),
        ..Default::default()
    }
    .sobre(Some(&criado), id(8), id(8), DEPOIS)
    .expect("alterar");
    assert_eq!(
        Lancamento {
            descricao: criado.descricao.clone(),
            alterado_em: ANTES,
            ..mantido
        },
        criado
    );
    // a fatura pode ser trocada e tirada
    let outra = Mes::novo(2027, 2).expect("mes");
    let trocada = CamposLancamento {
        fatura: Some(Some(outra)),
        ..Default::default()
    }
    .sobre(Some(&criado), id(8), id(8), DEPOIS)
    .expect("trocar");
    assert_eq!(trocada.fatura, Some(outra));
    let tirada = CamposLancamento {
        fatura: Some(None),
        ..Default::default()
    }
    .sobre(Some(&criado), id(8), id(8), DEPOIS)
    .expect("tirar");
    assert_eq!(tirada.fatura, None);
    // na operacao vai so' o que veio, com a fatura e a competencia em texto
    let json = serde_json::to_value(Mudanca::Lancamento(campos.clone())).expect("json");
    assert_eq!(json["campos"]["fatura"], "2027-01");
    assert_eq!(json["campos"]["competencia"], "2027-01");
    assert_eq!(json["campos"]["parcela"], 1);
    let volta: Mudanca = serde_json::from_value(json).expect("volta");
    assert_eq!(volta, Mudanca::Lancamento(campos));
    let vazia: CamposLancamento =
        serde_json::from_str(r#"{"fatura": null}"#).expect("fatura vazia");
    assert_eq!(vazia.fatura, Some(None));
}

fn campos_da_recorrencia() -> CamposRecorrencia {
    CamposRecorrencia {
        conta: Some(id(2)),
        valor: Some(c(-150_000)),
        frequencia: Some(Frequencia::Mensal),
        inicio: Some(dia("2026-12-05")),
        ..Default::default()
    }
}

#[test]
fn recorrencia_cria_com_intervalo_1_e_altera_so_o_que_veio() {
    let criada = campos_da_recorrencia()
        .sobre(None, id(6), id(1), ANTES)
        .expect("criar");
    assert!(!criada.excluido());
    assert!(CamposRecorrencia::so_a_marca(true)
        .sobre(Some(&criada), id(9), id(9), DEPOIS)
        .expect("excluir")
        .excluido());
    assert_eq!(
        criada,
        Recorrencia {
            id: id(6),
            espaco: id(1),
            conta: id(2),
            categoria: None,
            valor: c(-150_000),
            descricao: String::new(),
            frequencia: Frequencia::Mensal,
            intervalo: 1,
            dia: None,
            inicio: dia("2026-12-05"),
            fim: None,
            cadastro: None,
            criado_em: ANTES,
            alterado_em: ANTES,
            excluido: false,
        }
    );
    assert_eq!(
        (criada.id(), criada.espaco(), criada.excluido()),
        (id(6), id(1), false)
    );
    assert_eq!(criada.conferir(), Ok(()));
    assert_eq!(
        criada.regra(),
        Regra {
            frequencia: Frequencia::Mensal,
            intervalo: 1,
            dia: None,
            inicio: dia("2026-12-05"),
            fim: None,
        }
    );
    for incompleto in [
        CamposRecorrencia {
            conta: None,
            ..campos_da_recorrencia()
        },
        CamposRecorrencia {
            valor: None,
            ..campos_da_recorrencia()
        },
        CamposRecorrencia {
            frequencia: None,
            ..campos_da_recorrencia()
        },
        CamposRecorrencia {
            inicio: None,
            ..campos_da_recorrencia()
        },
    ] {
        assert_eq!(
            incompleto.sobre(None, id(6), id(1), ANTES),
            Err(Invalido::Incompleto)
        );
    }

    let mudanca = CamposRecorrencia {
        categoria: Some(Some(id(3))),
        descricao: Some("Aluguel".to_string()),
        intervalo: Some(2),
        dia: Some(Some(10)),
        fim: Some(Some(dia("2027-12-31"))),
        ..Default::default()
    };
    let alterada = mudanca
        .sobre(Some(&criada), id(9), id(9), DEPOIS)
        .expect("alterar");
    assert_eq!(
        alterada,
        Recorrencia {
            categoria: Some(id(3)),
            descricao: "Aluguel".to_string(),
            intervalo: 2,
            dia: Some(10),
            fim: Some(dia("2027-12-31")),
            alterado_em: DEPOIS,
            ..criada.clone()
        }
    );
    let de_volta = CamposRecorrencia {
        categoria: Some(None),
        dia: Some(None),
        fim: Some(None),
        valor: Some(c(2000)),
        frequencia: Some(Frequencia::Anual),
        inicio: Some(dia("2027-01-01")),
        conta: Some(id(4)),
        ..Default::default()
    }
    .sobre(Some(&alterada), id(9), id(9), DEPOIS)
    .expect("voltar");
    assert_eq!(
        (
            de_volta.categoria,
            de_volta.dia,
            de_volta.fim,
            de_volta.intervalo
        ),
        (None, None, None, 2)
    );
    assert_eq!(
        (
            de_volta.valor,
            de_volta.frequencia,
            de_volta.inicio,
            de_volta.conta
        ),
        (c(2000), Frequencia::Anual, dia("2027-01-01"), id(4))
    );
    assert_eq!(de_volta.descricao, "Aluguel");
}

#[test]
fn recorrencia_recusa_valor_e_regra_ruins() {
    let criada = campos_da_recorrencia()
        .sobre(None, id(6), id(1), ANTES)
        .expect("criar");
    assert_eq!(
        Recorrencia {
            valor: Dinheiro::ZERO,
            ..criada.clone()
        }
        .conferir(),
        Err(Invalido::ValorZero)
    );
    assert_eq!(
        Recorrencia {
            valor: c(100_000_000_000_000),
            ..criada.clone()
        }
        .conferir(),
        Err(Invalido::ForaDoLimite)
    );
    assert_eq!(
        Recorrencia {
            intervalo: 0,
            ..criada.clone()
        }
        .conferir(),
        Err(Invalido::Recorrencia)
    );
    assert_eq!(
        Recorrencia {
            fim: Some(dia("2026-12-04")),
            ..criada
        }
        .conferir(),
        Err(Invalido::Recorrencia)
    );
    assert_eq!(
        CamposRecorrencia {
            descricao: Some("  aluguel  ".to_string()),
            ..Default::default()
        }
        .normalizar()
        .map(|c| c.descricao),
        Ok(Some("aluguel".to_string()))
    );
    assert_eq!(
        CamposRecorrencia {
            descricao: Some("a\u{7}".to_string()),
            ..Default::default()
        }
        .normalizar(),
        Err(Invalido::Texto)
    );
}

#[test]
fn pulo_guarda_a_competencia() {
    let competencia = Competencia::Mes(Mes::novo(2027, 1).expect("mes"));
    let campos = CamposPulo {
        recorrencia: Some(id(6)),
        competencia: Some(competencia),
        ..Default::default()
    };
    let pulo = campos.sobre(None, id(7), id(1), ANTES).expect("criar");
    assert_eq!(
        pulo,
        Pulo {
            id: id(7),
            espaco: id(1),
            recorrencia: id(6),
            competencia,
            criado_em: ANTES,
            alterado_em: ANTES,
            excluido: false,
        }
    );
    assert_eq!(
        (pulo.id(), pulo.espaco(), pulo.excluido(), pulo.conferir()),
        (id(7), id(1), false, Ok(()))
    );
    assert_eq!(campos.clone().normalizar(), Ok(campos.clone()));
    for incompleto in [
        CamposPulo {
            recorrencia: None,
            ..campos.clone()
        },
        CamposPulo {
            competencia: None,
            ..campos.clone()
        },
    ] {
        assert_eq!(
            incompleto.sobre(None, id(7), id(1), ANTES),
            Err(Invalido::Incompleto)
        );
    }
    let desfeito = CamposPulo::so_a_marca(true)
        .sobre(Some(&pulo), id(9), id(9), DEPOIS)
        .expect("excluir");
    assert_eq!(
        desfeito,
        Pulo {
            excluido: true,
            alterado_em: DEPOIS,
            ..pulo.clone()
        }
    );
    assert!(desfeito.excluido());
}

#[test]
fn marca_e_mudanca_da_conta_fixa_e_do_pulo() {
    assert_eq!(
        CamposRecorrencia::so_a_marca(true),
        CamposRecorrencia {
            excluido: Some(true),
            ..Default::default()
        }
    );
    assert_eq!(
        CamposPulo::so_a_marca(false),
        CamposPulo {
            excluido: Some(false),
            ..Default::default()
        }
    );
    assert_eq!(CamposRecorrencia::so_a_marca(true).marca(), Some(true));
    assert_eq!(CamposPulo::so_a_marca(false).marca(), Some(false));
    assert_eq!(campos_da_recorrencia().marca(), None);
    assert_eq!(CamposPulo::default().marca(), None);
    let json = serde_json::to_value(campos_da_recorrencia().mudanca()).expect("json");
    assert_eq!(json["entidade"], "recorrencia");
    assert_eq!(json["campos"]["frequencia"], "mensal");
    assert_eq!(json["campos"]["inicio"], "2026-12-05");
    assert_eq!(
        serde_json::from_value::<Mudanca>(json).expect("volta"),
        Mudanca::Recorrencia(campos_da_recorrencia())
    );
    let pulo = CamposPulo {
        recorrencia: Some(id(6)),
        competencia: Some(Competencia::Ano(2027)),
        ..Default::default()
    };
    let json = serde_json::to_value(pulo.clone().mudanca()).expect("json");
    assert_eq!(json["entidade"], "pulo");
    assert_eq!(json["campos"]["competencia"], "2027");
    assert_eq!(
        serde_json::from_value::<Mudanca>(json).expect("volta"),
        Mudanca::Pulo(pulo)
    );
}

// ---------------------------------------------------------------- teto e meta

fn mes(texto: &str) -> Mes {
    Mes::de_iso(texto).expect("mes")
}

#[test]
fn teto_cria_altera_tira_e_marca() {
    let campos = CamposTeto {
        categoria: Some(Some(id(3))),
        valor: Some(Some(c(50_000))),
        desde: Some(mes("2026-12")),
        ..Default::default()
    };
    let teto = campos.sobre(None, id(7), id(1), ANTES).expect("criar");
    assert_eq!(
        teto,
        Teto {
            id: id(7),
            espaco: id(1),
            categoria: Some(id(3)),
            valor: Some(c(50_000)),
            desde: mes("2026-12"),
            criado_em: ANTES,
            alterado_em: ANTES,
            excluido: false,
        }
    );
    assert_eq!(
        (teto.id(), teto.espaco(), teto.excluido(), teto.conferir()),
        (id(7), id(1), false, Ok(()))
    );
    assert_eq!(campos.clone().normalizar(), Ok(campos.clone()));
    // sem `desde` nao cria; sem categoria e sem valor e' o global sem teto
    assert_eq!(
        CamposTeto {
            desde: None,
            ..campos.clone()
        }
        .sobre(None, id(7), id(1), ANTES),
        Err(Invalido::Incompleto)
    );
    let so_desde = CamposTeto {
        desde: Some(mes("2027-01")),
        ..Default::default()
    }
    .sobre(None, id(8), id(1), ANTES)
    .expect("so' desde");
    assert_eq!((so_desde.categoria, so_desde.valor), (None, None));
    assert_eq!(so_desde.conferir(), Ok(()));

    // alterar so' o valor mantem o resto; tirar o valor deixa sem teto
    let mais = CamposTeto {
        valor: Some(Some(c(60_000))),
        ..Default::default()
    }
    .sobre(Some(&teto), id(9), id(9), DEPOIS)
    .expect("alterar");
    assert_eq!(
        mais,
        Teto {
            valor: Some(c(60_000)),
            alterado_em: DEPOIS,
            ..teto.clone()
        }
    );
    let tirado = CamposTeto {
        valor: Some(None),
        ..Default::default()
    }
    .sobre(Some(&teto), id(9), id(9), DEPOIS)
    .expect("tirar");
    assert_eq!(tirado.valor, None);

    // valor zero, negativo ou fora do limite e' recusado
    for ruim in [0, -1] {
        assert_eq!(
            Teto {
                valor: Some(c(ruim)),
                ..teto.clone()
            }
            .conferir(),
            Err(Invalido::Teto),
            "{ruim}"
        );
    }
    assert_eq!(
        Teto {
            valor: Some(c(1)),
            ..teto.clone()
        }
        .conferir(),
        Ok(())
    );
    assert_eq!(
        Teto {
            valor: Some(c(i64::MAX)),
            ..teto.clone()
        }
        .conferir(),
        Err(Invalido::ForaDoLimite)
    );

    let excluido = CamposTeto::so_a_marca(true)
        .sobre(Some(&teto), id(9), id(9), DEPOIS)
        .expect("excluir");
    assert!(excluido.excluido());
    assert_eq!(
        CamposTeto::so_a_marca(true),
        CamposTeto {
            excluido: Some(true),
            ..Default::default()
        }
    );
    assert_eq!(CamposTeto::so_a_marca(false).marca(), Some(false));
    assert_eq!(CamposTeto::so_a_marca(true).marca(), Some(true));
    assert_eq!(campos.marca(), None);
    let json = serde_json::to_value(campos.clone().mudanca()).expect("json");
    assert_eq!(json["entidade"], "teto");
    assert_eq!(json["campos"]["desde"], "2026-12");
    assert_eq!(json["campos"]["valor"], 50_000);
    let de_volta: Mudanca = serde_json::from_value(json).expect("ler");
    assert_eq!(de_volta, Mudanca::Teto(campos));
    // `null` tira o valor e a categoria; ausente nao mexe
    let tirar: CamposTeto =
        serde_json::from_str(r#"{"valor": null, "categoria": null}"#).expect("ler");
    assert_eq!((tirar.valor, tirar.categoria), (Some(None), Some(None)));
    assert_eq!(
        serde_json::from_str::<CamposTeto>("{}").expect("ler"),
        CamposTeto::default()
    );
}

fn campos_da_meta() -> CamposObjetivo {
    CamposObjetivo {
        nome: Some("  Viagem  ".to_string()),
        alvo: Some(c(600_000)),
        inicio: Some(mes("2026-07")),
        prazo: Some(mes("2027-06")),
        conta: Some(id(4)),
        cor: Some(Some("azul".to_string())),
        icone: Some(None),
        ..Default::default()
    }
}

#[test]
fn meta_cria_confere_altera_e_marca() {
    let campos = campos_da_meta().normalizar().expect("normalizar");
    assert_eq!(campos.nome.as_deref(), Some("Viagem"));
    let meta = campos.sobre(None, id(7), id(1), ANTES).expect("criar");
    assert_eq!(
        meta,
        Objetivo {
            id: id(7),
            espaco: id(1),
            nome: "Viagem".to_string(),
            alvo: c(600_000),
            inicio: mes("2026-07"),
            prazo: mes("2027-06"),
            conta: id(4),
            cor: Some("azul".to_string()),
            icone: None,
            criado_em: ANTES,
            alterado_em: ANTES,
            excluido: false,
        }
    );
    assert_eq!(
        (meta.id(), meta.espaco(), meta.excluido(), meta.conferir()),
        (id(7), id(1), false, Ok(()))
    );
    for incompleto in [
        CamposObjetivo {
            nome: None,
            ..campos.clone()
        },
        CamposObjetivo {
            alvo: None,
            ..campos.clone()
        },
        CamposObjetivo {
            inicio: None,
            ..campos.clone()
        },
        CamposObjetivo {
            prazo: None,
            ..campos.clone()
        },
        CamposObjetivo {
            conta: None,
            ..campos.clone()
        },
    ] {
        assert_eq!(
            incompleto.sobre(None, id(7), id(1), ANTES),
            Err(Invalido::Incompleto)
        );
    }
    // nome vazio, simbolo invalido
    assert_eq!(
        CamposObjetivo {
            nome: Some("   ".to_string()),
            ..campos.clone()
        }
        .normalizar(),
        Err(Invalido::Incompleto)
    );
    assert!(CamposObjetivo {
        icone: Some(Some("com espaco".to_string())),
        ..campos.clone()
    }
    .normalizar()
    .is_err());

    // alvo zero ou negativo, prazo antes do inicio: recusados; prazo no mesmo mes do inicio vale
    for (alvo, inicio, prazo, esperado) in [
        (0, "2026-07", "2027-06", Err(Invalido::Meta)),
        (-1, "2026-07", "2027-06", Err(Invalido::Meta)),
        (1, "2026-07", "2026-06", Err(Invalido::Meta)),
        (1, "2026-07", "2026-07", Ok(())),
        (1, "2026-07", "2026-08", Ok(())),
        (i64::MAX, "2026-07", "2026-08", Err(Invalido::ForaDoLimite)),
    ] {
        let m = Objetivo {
            alvo: c(alvo),
            inicio: mes(inicio),
            prazo: mes(prazo),
            ..meta.clone()
        };
        assert_eq!(m.conferir(), esperado, "{alvo} {inicio} {prazo}");
    }

    let outra_conta = CamposObjetivo {
        conta: Some(id(5)),
        cor: Some(None),
        ..Default::default()
    }
    .sobre(Some(&meta), id(9), id(9), DEPOIS)
    .expect("alterar");
    assert_eq!(
        outra_conta,
        Objetivo {
            conta: id(5),
            cor: None,
            alterado_em: DEPOIS,
            ..meta.clone()
        }
    );
    let excluida = CamposObjetivo::so_a_marca(true)
        .sobre(Some(&meta), id(9), id(9), DEPOIS)
        .expect("excluir");
    assert!(excluida.excluido());
    assert_eq!(
        CamposObjetivo::so_a_marca(false),
        CamposObjetivo {
            excluido: Some(false),
            ..Default::default()
        }
    );
    assert_eq!(CamposObjetivo::so_a_marca(true).marca(), Some(true));
    assert_eq!(CamposObjetivo::so_a_marca(false).marca(), Some(false));
    assert_eq!(campos.marca(), None);
    let json = serde_json::to_value(campos.clone().mudanca()).expect("json");
    assert_eq!(json["entidade"], "objetivo");
    assert_eq!(json["campos"]["prazo"], "2027-06");
    let de_volta: Mudanca = serde_json::from_value(json).expect("ler");
    assert_eq!(de_volta, Mudanca::Objetivo(campos));
}

#[test]
fn codigos_do_teto_e_da_meta() {
    assert_eq!(Invalido::Teto.codigo(), "teto.valor");
    assert_eq!(Invalido::Meta.codigo(), "meta.campos");
}

// ---------------------------------------------------------------- importacao de extrato

#[test]
fn lancamento_guarda_a_identidade_do_extrato_e_nao_a_perde() {
    let campos = CamposLancamento {
        fitid: Some("F1".to_string()),
        chave: Some("2026-12-14|-8490|mercado".to_string()),
        ..campos_do_lancamento()
    }
    .normalizar()
    .expect("normalizar");
    let criado = campos.sobre(None, id(5), id(1), ANTES).expect("criar");
    assert_eq!(criado.fitid.as_deref(), Some("F1"));
    assert_eq!(criado.chave.as_deref(), Some("2026-12-14|-8490|mercado"));
    assert_eq!(criado.conferir(), Ok(()));
    // alterar outra coisa nao apaga a identidade
    let alterado = CamposLancamento {
        descricao: Some("Mercado do bairro".to_string()),
        ..Default::default()
    }
    .sobre(Some(&criado), id(9), id(9), DEPOIS)
    .expect("alterar");
    assert_eq!(alterado.fitid.as_deref(), Some("F1"));
    assert_eq!(alterado.chave.as_deref(), Some("2026-12-14|-8490|mercado"));
    // casar: o digitado ganha a identidade
    let sem = campos_do_lancamento()
        .sobre(None, id(6), id(1), ANTES)
        .expect("criar");
    let casado = CamposLancamento {
        chave: Some("x".to_string()),
        ..Default::default()
    }
    .sobre(Some(&sem), id(6), id(1), DEPOIS)
    .expect("casar");
    assert_eq!((casado.fitid, casado.chave.as_deref()), (None, Some("x")));
}

#[test]
fn identidade_do_banco_sem_chave_e_recusada() {
    let sem_chave = CamposLancamento {
        fitid: Some("F1".to_string()),
        ..campos_do_lancamento()
    }
    .sobre(None, id(5), id(1), ANTES)
    .expect("criar");
    assert_eq!(sem_chave.conferir(), Err(Invalido::Identidade));
}

#[test]
fn identidade_vazia_longa_ou_com_controle_e_recusada_e_a_comprida_no_limite_passa() {
    let no_limite = "x".repeat(fin_tipos::texto::IDENTIDADE_MAXIMA);
    for (texto, aceita) in [
        (String::new(), false),
        ("F\n1".to_string(), false),
        (format!("{no_limite}x"), false),
        (no_limite.clone(), true),
        (" F 1 ".to_string(), true),
    ] {
        let pelo_fitid = CamposLancamento {
            fitid: Some(texto.clone()),
            ..Default::default()
        }
        .normalizar();
        let pela_chave = CamposLancamento {
            chave: Some(texto.clone()),
            ..Default::default()
        }
        .normalizar();
        if aceita {
            // a identidade e' comparada letra a letra: nada e' aparado
            assert_eq!(pelo_fitid.expect("fitid").fitid, Some(texto.clone()));
            assert_eq!(pela_chave.expect("chave").chave, Some(texto));
        } else {
            assert_eq!(pelo_fitid, Err(Invalido::Texto), "{texto:?}");
            assert_eq!(pela_chave, Err(Invalido::Texto), "{texto:?}");
        }
    }
}

#[test]
fn conta_lembra_e_esquece_o_numero_do_banco() {
    let criada = CamposConta {
        ref_banco: Some(Some("  12345-6 ".to_string())),
        ..campos_da_conta()
    }
    .normalizar()
    .expect("normalizar")
    .sobre(None, id(2), id(1), ANTES)
    .expect("criar");
    assert_eq!(criada.ref_banco.as_deref(), Some("12345-6"));
    let mantida = CamposConta {
        nome: Some("Outra".to_string()),
        ..Default::default()
    }
    .sobre(Some(&criada), id(2), id(1), DEPOIS)
    .expect("alterar");
    assert_eq!(mantida.ref_banco.as_deref(), Some("12345-6"));
    let esquecida = CamposConta {
        ref_banco: Some(None),
        ..Default::default()
    }
    .sobre(Some(&mantida), id(2), id(1), DEPOIS)
    .expect("esquecer");
    assert_eq!(esquecida.ref_banco, None);
    assert_eq!(
        CamposConta {
            ref_banco: Some(Some("   ".to_string())),
            ..Default::default()
        }
        .normalizar(),
        Err(Invalido::Incompleto)
    );
}

#[test]
fn regra_de_categoria_grava_o_texto_dobrado_e_recusa_o_curto() {
    let campos = CamposRegraDeCategoria {
        contem: Some("  Padaria São João ".to_string()),
        categoria: Some(id(3)),
        ..Default::default()
    }
    .normalizar()
    .expect("normalizar");
    assert_eq!(campos.contem.as_deref(), Some("padaria sao joao"));
    let regra = campos.sobre(None, id(7), id(1), ANTES).expect("criar");
    assert_eq!(
        (regra.id, regra.espaco, regra.categoria, regra.excluido),
        (id(7), id(1), id(3), false)
    );
    assert_eq!(regra.conferir(), Ok(()));
    assert_eq!(
        (regra.id(), regra.espaco(), regra.excluido()),
        (id(7), id(1), false)
    );
    let excluida = CamposRegraDeCategoria::so_a_marca(true)
        .sobre(Some(&regra), id(9), id(9), DEPOIS)
        .expect("excluir");
    assert!(excluida.excluido());
    let curta = CamposRegraDeCategoria {
        contem: Some(" ã ".to_string()),
        ..Default::default()
    };
    assert_eq!(curta.normalizar(), Err(Invalido::Texto));
    let duas = CamposRegraDeCategoria {
        contem: Some("99".to_string()),
        ..Default::default()
    };
    assert_eq!(
        duas.normalizar().expect("duas").contem.as_deref(),
        Some("99")
    );
    let longa = CamposRegraDeCategoria {
        contem: Some("a".repeat(NOME_MAXIMO + 1)),
        ..Default::default()
    };
    assert_eq!(longa.normalizar(), Err(Invalido::Texto));
    assert_eq!(
        CamposRegraDeCategoria::default().sobre(None, id(7), id(1), ANTES),
        Err(Invalido::Incompleto)
    );
    // alterar a categoria mantem o texto e a criacao
    let trocada = CamposRegraDeCategoria {
        categoria: Some(id(4)),
        ..Default::default()
    }
    .sobre(Some(&regra), id(9), id(9), DEPOIS)
    .expect("alterar");
    assert_eq!(
        (
            trocada.id,
            trocada.contem.as_str(),
            trocada.categoria,
            trocada.criado_em,
            trocada.alterado_em
        ),
        (id(7), "padaria sao joao", id(4), ANTES, DEPOIS)
    );
}

#[test]
fn molde_de_planilha_guarda_assinatura_e_molde_como_vieram() {
    let campos = CamposMoldePlanilha {
        assinatura: Some("data|historico|valor".to_string()),
        molde: Some("{\"separador\":\"\t\"}".to_string()),
        ..Default::default()
    }
    .normalizar()
    .expect("tabulacao passa");
    let molde = campos.sobre(None, id(8), id(1), ANTES).expect("criar");
    assert_eq!(molde.assinatura, "data|historico|valor");
    assert_eq!(molde.conferir(), Ok(()));
    assert_eq!(
        (molde.id(), molde.espaco(), molde.excluido()),
        (id(8), id(1), false)
    );
    let excluido = CamposMoldePlanilha::so_a_marca(true)
        .sobre(Some(&molde), id(9), id(9), DEPOIS)
        .expect("excluir");
    assert!(excluido.excluido());
    assert_eq!(excluido.molde, molde.molde);
    for ruim in [
        String::new(),
        "a\nb".to_string(),
        "x".repeat(fin_tipos::MoldePlanilha::TEXTO_MAXIMO + 1),
    ] {
        assert_eq!(
            CamposMoldePlanilha {
                molde: Some(ruim.clone()),
                ..Default::default()
            }
            .normalizar(),
            Err(Invalido::Texto)
        );
        assert_eq!(
            CamposMoldePlanilha {
                assinatura: Some(ruim),
                ..Default::default()
            }
            .normalizar(),
            Err(Invalido::Texto)
        );
    }
    let no_limite = "x".repeat(fin_tipos::MoldePlanilha::TEXTO_MAXIMO);
    assert!(CamposMoldePlanilha {
        molde: Some(no_limite),
        ..Default::default()
    }
    .normalizar()
    .is_ok());
}

#[test]
fn regra_e_molde_marcam_e_viram_operacao() {
    assert_eq!(CamposRegraDeCategoria::so_a_marca(true).marca(), Some(true));
    assert_eq!(CamposMoldePlanilha::so_a_marca(false).marca(), Some(false));
    assert_eq!(CamposRegraDeCategoria::default().marca(), None);
    assert_eq!(CamposMoldePlanilha::default().marca(), None);
    let regra = CamposRegraDeCategoria {
        contem: Some("cafe".to_string()),
        categoria: Some(id(3)),
        excluido: None,
    };
    let operacao = Operacao {
        aparelho: id(1),
        seq: 1,
        relogio: Relogio::novo(1, 0),
        espaco: id(1),
        alvo: id(7),
        mudanca: regra.clone().mudanca(),
    };
    let json = serde_json::to_string(&operacao).expect("gravar");
    assert!(
        json.contains("\"entidade\":\"regra_de_categoria\""),
        "{json}"
    );
    assert_eq!(
        serde_json::from_str::<Operacao>(&json).expect("ler"),
        operacao
    );
    let molde = CamposMoldePlanilha {
        assinatura: Some("a|b".to_string()),
        molde: Some("{}".to_string()),
        excluido: Some(false),
    };
    let json = serde_json::to_string(&molde.clone().mudanca()).expect("gravar");
    assert!(json.contains("\"entidade\":\"molde_planilha\""), "{json}");
    assert_eq!(
        serde_json::from_str::<Mudanca>(&json).expect("ler"),
        Mudanca::MoldePlanilha(molde)
    );
}

#[test]
fn transferencia_guarda_a_identidade_de_cada_lado_e_recusa_banco_sem_chave() {
    let criada = CamposTransferencia {
        fitid_origem: Some("F1".to_string()),
        chave_origem: Some("2026-12-14|-50000|pagamento fatura".to_string()),
        ..campos_da_transferencia()
    }
    .normalizar()
    .expect("normalizar")
    .sobre(None, id(8), id(1), ANTES)
    .expect("criar");
    assert_eq!(criada.conferir(), Ok(()));
    assert_eq!(
        (
            criada.fitid_destino.as_deref(),
            criada.chave_destino.as_deref()
        ),
        (None, None)
    );
    // casar o outro lado nao apaga o primeiro; alterar outra coisa nao apaga nenhum
    let casada = CamposTransferencia {
        chave_destino: Some("2026-12-15|50000|pagamento recebido".to_string()),
        ..Default::default()
    }
    .sobre(Some(&criada), id(9), id(9), DEPOIS)
    .expect("casar");
    let alterada = CamposTransferencia {
        descricao: Some("fatura".to_string()),
        ..Default::default()
    }
    .sobre(Some(&casada), id(9), id(9), DEPOIS)
    .expect("alterar");
    assert_eq!(
        (
            alterada.fitid_origem.as_deref(),
            alterada.chave_origem.as_deref(),
            alterada.fitid_destino.as_deref(),
            alterada.chave_destino.as_deref(),
        ),
        (
            Some("F1"),
            Some("2026-12-14|-50000|pagamento fatura"),
            None,
            Some("2026-12-15|50000|pagamento recebido"),
        )
    );
    for sem_chave in [
        CamposTransferencia {
            fitid_origem: Some("F1".to_string()),
            ..campos_da_transferencia()
        },
        CamposTransferencia {
            fitid_destino: Some("F1".to_string()),
            ..campos_da_transferencia()
        },
    ] {
        let t = sem_chave.sobre(None, id(8), id(1), ANTES).expect("criar");
        assert_eq!(t.conferir(), Err(Invalido::Identidade));
    }
    for vazia in [
        CamposTransferencia {
            chave_origem: Some(String::new()),
            ..Default::default()
        },
        CamposTransferencia {
            fitid_destino: Some("F\n1".to_string()),
            ..Default::default()
        },
    ] {
        assert!(vazia.normalizar().is_err());
    }
}

/// O cadastro e' o dia de verdade em que a conta fixa nasceu: entra na criacao e vai na mudanca. Depois, so' muda quando a
/// mudanca o traz (o nucleo o renova quando a repeticao muda).
#[test]
fn o_cadastro_da_recorrencia_e_o_de_quando_ela_nasceu() {
    let nasceu = campos_da_recorrencia().ao_nascer(ANTES);
    let criada = nasceu.sobre(None, id(6), id(1), DEPOIS).expect("criar");
    assert_eq!((criada.cadastro, criada.criado_em), (Some(ANTES), DEPOIS));
    let json = serde_json::to_value(nasceu.mudanca()).expect("json");
    assert_eq!(json["campos"]["cadastro"], ANTES.ms());
    let mudar = |campos: CamposRecorrencia| {
        campos
            .sobre(Some(&criada), id(6), id(1), DEPOIS)
            .expect("alterar")
            .cadastro
    };
    assert_eq!(mudar(campos_da_recorrencia()), Some(ANTES));
    assert_eq!(
        mudar(campos_da_recorrencia().ao_nascer(DEPOIS)),
        Some(DEPOIS)
    );
}
