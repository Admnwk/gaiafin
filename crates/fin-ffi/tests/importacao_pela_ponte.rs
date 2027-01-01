// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A importacao chamada como o aplicativo chama: ler o arquivo, importar, resolver a caixa e as regras.

use fin_ffi::api::importacao::{
    caixa, casar_item, confirmar_item, confirmar_itens, descartar_item, importar_arquivo,
    itens_na_caixa, ler_arquivo, regras, salvar_regra, AjusteDoItem, DestinoDaConta,
    FormatoDoArquivo, MoldeDaPlanilha, MotivoDaNaoLida, OrigemDoMolde, TipoNoArquivo, ValorDeAntes,
};
use fin_ffi::api::{
    criar_espaco, criar_guarda, excluir, fechar, restaurar, salvar_categoria, salvar_conta,
    salvar_lancamento, DadosDaCategoria, DadosDaConta, DadosDoLancamento, Falha,
    NaturezaDaCategoria, TipoDeConta, TipoDeEspaco, TipoDeRegistro, TipoDeSegredo,
};
use std::sync::{Mutex, MutexGuard, PoisonError};

const PIN: &str = "28041793";
const DUAS_CONTAS: &[u8] = include_bytes!("../../fin-importa/tests/amostras/ofx_duas_contas.ofx");
const PLANILHA: &[u8] = include_bytes!("../../fin-importa/tests/amostras/csv_virgula.csv");
const DEBITO_CREDITO: &[u8] =
    include_bytes!("../../fin-importa/tests/amostras/csv_debito_credito.csv");

/// A sessao da ponte e' uma so' no programa: os testes que a usam rodam um de cada vez.
static UM_DE_CADA_VEZ: Mutex<()> = Mutex::new(());

struct Bancada {
    pasta: tempfile::TempDir,
    _vez: MutexGuard<'static, ()>,
}

impl Drop for Bancada {
    fn drop(&mut self) {
        fechar();
    }
}

/// Banco novo aberto, com um espaco; devolve o espaco.
fn bancada() -> (Bancada, String) {
    let vez = UM_DE_CADA_VEZ
        .lock()
        .unwrap_or_else(PoisonError::into_inner);
    fechar();
    let b = Bancada {
        pasta: tempfile::tempdir().expect("pasta temporaria"),
        _vez: vez,
    };
    criar_guarda(
        b.pasta.path().to_string_lossy().to_string(),
        PIN.to_string(),
        TipoDeSegredo::Pin,
    )
    .expect("criar");
    let espaco = criar_espaco("Casa".to_string(), TipoDeEspaco::Pessoal)
        .expect("espaco")
        .id;
    (b, espaco)
}

fn codigo<T: std::fmt::Debug>(resultado: Result<T, Falha>) -> String {
    resultado.expect_err("tem de falhar").codigo
}

fn conta(espaco: &str, nome: &str, tipo: TipoDeConta) -> String {
    let cartao = tipo == TipoDeConta::Cartao;
    salvar_conta(
        espaco.to_string(),
        None,
        DadosDaConta {
            nome: nome.to_string(),
            tipo,
            saldo_inicial: 0,
            arquivada: false,
            cor: None,
            icone: None,
            dia_fechamento: cartao.then_some(3),
            dia_vencimento: cartao.then_some(10),
            limite: None,
            conta_pagamento: None,
        },
    )
    .expect("conta")
    .id
}

fn destino(indice: u32, conta: &str) -> DestinoDaConta {
    DestinoDaConta {
        indice,
        conta: conta.to_string(),
        como_reais: false,
    }
}

fn sem_ajuste(categoria: Option<&str>) -> AjusteDoItem {
    AjusteDoItem {
        categoria: categoria.map(str::to_string),
        valor: None,
        data: None,
        descricao: None,
        fatura: None,
    }
}

#[test]
fn sem_sessao_nada_e_lido() {
    let vez = UM_DE_CADA_VEZ
        .lock()
        .unwrap_or_else(PoisonError::into_inner);
    fechar();
    let espaco = "00000000000000000000000000".to_string();
    assert_eq!(
        codigo(ler_arquivo(espaco.clone(), DUAS_CONTAS.to_vec(), None)),
        "sessao.fechada"
    );
    assert_eq!(codigo(caixa(espaco)), "sessao.fechada");
    drop(vez);
}

#[test]
fn ofx_de_duas_contas_vai_para_a_caixa_e_o_arquivo_repetido_so_conta() {
    let (_b, espaco) = bancada();
    let corrente = conta(&espaco, "Corrente", TipoDeConta::Corrente);
    let visa = conta(&espaco, "Visa", TipoDeConta::Cartao);
    let mercado = salvar_categoria(
        espaco.clone(),
        None,
        DadosDaCategoria {
            nome: "Mercado".to_string(),
            natureza: NaturezaDaCategoria::Despesa,
            pai: None,
            arquivada: false,
            cor: None,
            icone: None,
        },
    )
    .expect("categoria")
    .id;
    // o pagamento da fatura ja' digitado a mao, um dia antes do banco
    let digitado = salvar_lancamento(
        espaco.clone(),
        None,
        DadosDoLancamento {
            conta: visa.clone(),
            categoria: None,
            valor: 50_000,
            data: "2026-12-09".to_string(),
            descricao: "paguei a fatura".to_string(),
        },
    )
    .expect("digitado")
    .id;

    let lido = ler_arquivo(espaco.clone(), DUAS_CONTAS.to_vec(), None).expect("ler");
    assert_eq!(lido.formato, FormatoDoArquivo::Ofx);
    assert!(lido.planilha.is_none() && lido.ja_importado.is_empty());
    let resumo: Vec<_> = lido
        .contas
        .iter()
        .map(|c| {
            (
                c.numero.as_deref(),
                c.tipo,
                c.linhas,
                c.de.as_deref(),
                c.ate.as_deref(),
                c.saldo,
                c.conta_lembrada.clone(),
            )
        })
        .collect();
    assert_eq!(
        resumo,
        [
            (
                Some("111-1"),
                TipoNoArquivo::Corrente,
                2,
                Some("2026-12-08"),
                Some("2026-12-08"),
                None,
                None
            ),
            (
                Some("CARTAO-9876"),
                TipoNoArquivo::Cartao,
                2,
                Some("2026-12-09"),
                Some("2026-12-10"),
                Some(-120_050),
                None
            ),
        ]
    );
    assert_eq!(lido.contas[1].saldo_em.as_deref(), Some("2026-12-10"));

    // destino que nao existe, repetido ou nenhum: nada entra
    for ruim in [
        vec![],
        vec![destino(2, &corrente)],
        vec![destino(0, &corrente), destino(0, &visa)],
    ] {
        assert_eq!(
            codigo(importar_arquivo(
                espaco.clone(),
                DUAS_CONTAS.to_vec(),
                None,
                ruim
            )),
            "importar.destino"
        );
    }
    assert_eq!(itens_na_caixa(espaco.clone()).expect("contador"), 0);

    let feitas = importar_arquivo(
        espaco.clone(),
        DUAS_CONTAS.to_vec(),
        None,
        vec![destino(1, &visa), destino(0, &corrente)],
    )
    .expect("importar");
    let contas_e_novas: Vec<_> = feitas
        .iter()
        .map(|r| (r.conta.clone(), r.formato, r.lidas, r.novas, r.repetidas))
        .collect();
    assert_eq!(
        contas_e_novas,
        [
            (visa.clone(), FormatoDoArquivo::Ofx, 2, 2, 0),
            (corrente.clone(), FormatoDoArquivo::Ofx, 2, 2, 0),
        ]
    );
    assert_eq!(itens_na_caixa(espaco.clone()).expect("contador"), 4);

    // a 2a leitura reconhece o arquivo e as contas lembradas pelo numero do banco
    let de_novo = ler_arquivo(espaco.clone(), DUAS_CONTAS.to_vec(), None).expect("ler de novo");
    assert_eq!(de_novo.ja_importado.len(), 2);
    let lembradas: Vec<_> = de_novo
        .contas
        .iter()
        .map(|c| c.conta_lembrada.clone())
        .collect();
    assert_eq!(lembradas, [Some(corrente.clone()), Some(visa.clone())]);
    let repetido = importar_arquivo(
        espaco.clone(),
        DUAS_CONTAS.to_vec(),
        None,
        vec![destino(0, &corrente), destino(1, &visa)],
    )
    .expect("importar de novo");
    let contagem: Vec<_> = repetido.iter().map(|r| (r.novas, r.repetidas)).collect();
    assert_eq!(contagem, [(0, 2), (0, 2)]);
    assert_eq!(itens_na_caixa(espaco.clone()).expect("contador"), 4);

    // a regra aprendida ja' vale para a caixa inteira
    let regra =
        salvar_regra(espaco.clone(), None, " Café ".to_string(), mercado.clone()).expect("regra");
    assert_eq!(regra.contem, "cafe");
    let mesma = salvar_regra(
        espaco.clone(),
        Some(regra.clone()),
        "CAFE".to_string(),
        mercado.clone(),
    )
    .expect("regra igual");
    assert_eq!(mesma, regra);
    assert_eq!(
        codigo(salvar_regra(
            espaco.clone(),
            None,
            "x".to_string(),
            mercado.clone()
        )),
        "texto.invalido"
    );

    let itens = caixa(espaco.clone()).expect("caixa");
    let vistos: Vec<_> = itens
        .iter()
        .map(|i| {
            (
                i.data.as_str(),
                i.valor,
                i.descricao.as_str(),
                i.categoria.clone(),
            )
        })
        .collect();
    assert_eq!(
        vistos,
        [
            ("2026-12-10", 50_000, "PAGAMENTO FATURA", None),
            ("2026-12-09", -8990, "LOJA ONLINE", None),
            ("2026-12-08", -1000, "CAFE", Some(mercado.clone())),
            ("2026-12-08", -1000, "CAFE", Some(mercado.clone())),
        ]
    );
    let candidatos: Vec<_> = itens[0].candidatos.iter().map(|m| m.id.clone()).collect();
    assert_eq!(candidatos, [digitado.as_str()]);
    assert!(itens[1..].iter().all(|i| i.candidatos.is_empty()));

    // casar: o digitado fica como esta'
    let casado = casar_item(itens[0].id.clone(), digitado.clone()).expect("casar");
    assert_eq!(
        (casado.id.as_str(), casado.descricao.as_str()),
        (digitado.as_str(), "paguei a fatura")
    );
    assert_eq!(
        codigo(casar_item(itens[1].id.clone(), digitado.clone())),
        "importar.nao_casa"
    );
    // confirmar escolhendo "sem categoria" vence a sugestao; o ajuste troca a descricao
    let sem = confirmar_item(
        itens[2].id.clone(),
        AjusteDoItem {
            descricao: Some("cafe da esquina".to_string()),
            ..sem_ajuste(None)
        },
    )
    .expect("confirmar");
    assert_eq!(
        (
            sem.conta.as_str(),
            sem.categoria.clone(),
            sem.valor,
            sem.descricao.as_str()
        ),
        (corrente.as_str(), None, -1000, "cafe da esquina")
    );
    // em lote, cada um com a sugerida
    let lote = confirmar_itens(vec![itens[3].id.clone()]).expect("lote");
    assert_eq!(lote[0].categoria, Some(mercado.clone()));
    descartar_item(itens[1].id.clone()).expect("descartar");
    assert_eq!(
        codigo(confirmar_item(itens[1].id.clone(), sem_ajuste(None))),
        "registro.nao_encontrado"
    );
    assert_eq!(
        codigo(confirmar_itens(vec!["nada".to_string()])),
        "id.invalido"
    );
    assert_eq!(itens_na_caixa(espaco.clone()).expect("contador"), 0);

    // a regra sai e volta pelo excluir/restaurar de sempre
    excluir(TipoDeRegistro::Regra, regra.id.clone()).expect("excluir regra");
    assert!(regras(espaco.clone()).expect("regras").is_empty());
    restaurar(TipoDeRegistro::Regra, regra.id.clone()).expect("restaurar regra");
    assert_eq!(regras(espaco).expect("regras"), [regra]);
}

#[test]
fn o_ajuste_troca_valor_dia_e_fatura_e_a_regra_alterada_muda_texto_e_categoria() {
    let (_b, espaco) = bancada();
    let corrente = conta(&espaco, "Corrente", TipoDeConta::Corrente);
    let visa = conta(&espaco, "Visa", TipoDeConta::Cartao);
    let categoria = |nome: &str| {
        salvar_categoria(
            espaco.clone(),
            None,
            DadosDaCategoria {
                nome: nome.to_string(),
                natureza: NaturezaDaCategoria::Despesa,
                pai: None,
                arquivada: false,
                cor: None,
                icone: None,
            },
        )
        .expect("categoria")
        .id
    };
    let mercado = categoria("Mercado");
    let padaria = categoria("Padaria");
    importar_arquivo(
        espaco.clone(),
        DUAS_CONTAS.to_vec(),
        None,
        vec![destino(0, &corrente), destino(1, &visa)],
    )
    .expect("importar");
    let itens = caixa(espaco.clone()).expect("caixa");
    let item = |conta: &str, descricao: &str| {
        itens
            .iter()
            .find(|i| i.conta == conta && i.descricao == descricao)
            .expect("item")
            .id
            .clone()
    };

    // na corrente: valor e dia vem do ajuste, nao da linha
    let cafe = confirmar_item(
        item(&corrente, "CAFE"),
        AjusteDoItem {
            valor: Some(-1250),
            data: Some("2026-12-07".to_string()),
            ..sem_ajuste(None)
        },
    )
    .expect("confirmar cafe");
    assert_eq!(
        (cafe.valor, cafe.data.as_str(), cafe.descricao.as_str()),
        (-1250, "2026-12-07", "CAFE")
    );
    // no cartao: a fatura escolhida vence a da data da compra (09/12, depois do fechamento dia 3 = 2027-01)
    let sem_escolha = confirmar_item(item(&visa, "LOJA ONLINE"), sem_ajuste(None)).expect("loja");
    assert_eq!(sem_escolha.fatura.as_deref(), Some("2027-01"));
    let escolhida = confirmar_item(
        item(&visa, "PAGAMENTO FATURA"),
        AjusteDoItem {
            fatura: Some("2027-02".to_string()),
            ..sem_ajuste(None)
        },
    )
    .expect("pagamento");
    assert_eq!(escolhida.fatura.as_deref(), Some("2027-02"));

    // regra alterada: o texto novo e a categoria nova valem; o mesmo texto com outra categoria tambem
    let regra =
        salvar_regra(espaco.clone(), None, "cafe".to_string(), mercado.clone()).expect("regra");
    let texto_novo = salvar_regra(
        espaco.clone(),
        Some(regra.clone()),
        "Pão".to_string(),
        mercado.clone(),
    )
    .expect("texto novo");
    assert_eq!(
        (texto_novo.contem.as_str(), texto_novo.categoria.as_str()),
        ("pao", mercado.as_str())
    );
    let outra_categoria = salvar_regra(
        espaco.clone(),
        Some(texto_novo.clone()),
        "PAO".to_string(),
        padaria.clone(),
    )
    .expect("outra categoria");
    assert_eq!(
        (
            outra_categoria.contem.as_str(),
            outra_categoria.categoria.as_str()
        ),
        ("pao", padaria.as_str())
    );
    assert_eq!(regras(espaco).expect("regras"), [outra_categoria]);
}

#[test]
fn planilha_usa_o_palpite_lembra_o_molde_e_aceita_o_escolhido() {
    let (_b, espaco) = bancada();
    let corrente = conta(&espaco, "Corrente", TipoDeConta::Corrente);

    let lido = ler_arquivo(espaco.clone(), PLANILHA.to_vec(), None).expect("ler");
    assert_eq!(lido.formato, FormatoDoArquivo::Planilha);
    let planilha = lido.planilha.clone().expect("planilha");
    assert_eq!(planilha.origem, OrigemDoMolde::Palpite);
    assert_eq!(planilha.campos[0], "Data");
    assert_eq!(
        (
            planilha.molde.separador.as_str(),
            planilha.molde.decimal_virgula,
            planilha.molde.coluna_valor,
            planilha.molde.coluna_debito
        ),
        (";", true, Some(3), None)
    );
    assert_eq!(lido.contas.len(), 1);
    assert_eq!(
        (lido.contas[0].numero.clone(), lido.contas[0].linhas),
        (None, 6)
    );
    assert_eq!(lido.nao_lidas.len(), 4);
    assert!(lido
        .nao_lidas
        .iter()
        .any(|n| n.motivo == MotivoDaNaoLida::Saldo));

    let feita = importar_arquivo(
        espaco.clone(),
        PLANILHA.to_vec(),
        None,
        vec![destino(0, &corrente)],
    )
    .expect("importar");
    assert_eq!((feita[0].novas, feita[0].nao_lidas.len()), (6, 4));
    // a planilha nao tem numero de conta: nada fica lembrado; o molde fica
    let de_novo = ler_arquivo(espaco.clone(), PLANILHA.to_vec(), None).expect("ler de novo");
    assert_eq!(de_novo.contas[0].conta_lembrada, None);
    assert_eq!(
        de_novo.planilha.as_ref().map(|p| p.origem),
        Some(OrigemDoMolde::Lembrado)
    );

    // o molde escolhido vence o lembrado e passa a ser o lembrado
    let invertido = MoldeDaPlanilha {
        inverter: true,
        ..planilha.molde.clone()
    };
    let escolhido =
        ler_arquivo(espaco.clone(), PLANILHA.to_vec(), Some(invertido.clone())).expect("escolhido");
    assert_eq!(
        escolhido.planilha.as_ref().map(|p| p.origem),
        Some(OrigemDoMolde::Escolhido)
    );
    importar_arquivo(
        espaco.clone(),
        PLANILHA.to_vec(),
        Some(invertido.clone()),
        vec![destino(0, &corrente)],
    )
    .expect("importar invertido");
    let lembrado = ler_arquivo(espaco.clone(), PLANILHA.to_vec(), None).expect("lembrado");
    assert_eq!(lembrado.planilha.map(|p| p.molde), Some(invertido.clone()));

    // molde que nao serve e arquivo que nao e' extrato
    for ruim in [
        MoldeDaPlanilha {
            separador: ";;".to_string(),
            ..invertido.clone()
        },
        MoldeDaPlanilha {
            separador: String::new(),
            ..invertido.clone()
        },
        MoldeDaPlanilha {
            coluna_debito: Some(4),
            ..invertido.clone()
        },
        MoldeDaPlanilha {
            coluna_valor: None,
            ..invertido.clone()
        },
        MoldeDaPlanilha {
            colunas_descricao: vec![],
            ..invertido.clone()
        },
    ] {
        assert_eq!(
            codigo(ler_arquivo(espaco.clone(), PLANILHA.to_vec(), Some(ruim))),
            "importar.molde"
        );
    }
    assert_eq!(
        codigo(ler_arquivo(espaco.clone(), b"ola, mundo".to_vec(), None)),
        "importar.nao_e_extrato"
    );
    // no limite ainda le (e nao e' extrato); um byte a mais e' grande
    assert_eq!(
        codigo(ler_arquivo(
            espaco.clone(),
            vec![b'x'; fin_importa::ARQUIVO_MAXIMO],
            None
        )),
        "importar.nao_e_extrato"
    );
    assert_eq!(
        codigo(ler_arquivo(
            espaco,
            vec![b'x'; fin_importa::ARQUIVO_MAXIMO + 1],
            None
        )),
        "importar.grande"
    );
}

#[test]
fn molde_de_debito_e_credito_com_data_ano_primeiro_vai_e_volta_pela_ponte() {
    let (_b, espaco) = bancada();
    let palpite = ler_arquivo(espaco.clone(), DEBITO_CREDITO.to_vec(), None)
        .expect("ler")
        .planilha
        .expect("planilha");
    let m = &palpite.molde;
    assert_eq!(
        (
            m.separador.as_str(),
            m.decimal_virgula,
            m.data_ano_primeiro,
            m.coluna_valor,
            m.coluna_debito,
            m.coluna_credito
        ),
        (",", false, true, None, Some(2), Some(3))
    );
    // o mesmo molde mandado de volta le as mesmas linhas
    let escolhido = ler_arquivo(espaco, DEBITO_CREDITO.to_vec(), Some(palpite.molde.clone()))
        .expect("escolhido");
    assert_eq!(
        escolhido.planilha.map(|p| (p.origem, p.molde)),
        Some((OrigemDoMolde::Escolhido, palpite.molde))
    );
    assert_eq!(escolhido.contas[0].linhas, 4);
}

/// Um extrato de uma compra so', na moeda.
fn extrato(moeda: &str, fitid: &str, dia: &str, valor: &str) -> Vec<u8> {
    format!(
        "OFXHEADER:100\nDATA:OFXSGML\nVERSION:102\nCHARSET:1252\n\n<OFX><BANKMSGSRSV1><STMTTRNRS><STMTRS>\
         <CURDEF>{moeda}<BANKACCTFROM><BANKID>001<ACCTID>12345<ACCTTYPE>CHECKING</BANKACCTFROM><BANKTRANLIST>\
         <STMTTRN><TRNTYPE>DEBIT<DTPOSTED>{dia}<TRNAMT>{valor}<FITID>{fitid}<MEMO>HOTEL</STMTTRN>\
         </BANKTRANLIST></STMTRS></STMTTRNRS></BANKMSGSRSV1></OFX>"
    )
    .into_bytes()
}

#[test]
fn conta_em_outra_moeda_so_entra_com_a_decisao_de_quem_usa() {
    let (_b, espaco) = bancada();
    let corrente = conta(&espaco, "Corrente", TipoDeConta::Corrente);
    let dolar = extrato("USD", "U1", "20261210", "-100.00");
    let lido = ler_arquivo(espaco.clone(), dolar.clone(), None).expect("ler");
    assert_eq!(lido.contas[0].moeda.as_deref(), Some("USD"));
    let como = |como_reais: bool| {
        importar_arquivo(
            espaco.clone(),
            dolar.clone(),
            None,
            vec![DestinoDaConta {
                como_reais,
                ..destino(0, &corrente)
            }],
        )
    };
    assert_eq!(codigo(como(false)), "importar.moeda");
    assert_eq!(itens_na_caixa(espaco.clone()), Ok(0));
    assert_eq!(como(true).expect("importar")[0].novas, 1);
    assert_eq!(caixa(espaco.clone()).expect("caixa")[0].valor, -10_000);
    let real = extrato("BRL", "R1", "20261211", "-1.00");
    let lido = ler_arquivo(espaco, real, None).expect("ler");
    assert_eq!(lido.contas[0].moeda, None);
}

#[test]
fn a_linha_mandada_de_novo_com_outro_valor_diz_o_valor_de_antes() {
    let (_b, espaco) = bancada();
    let corrente = conta(&espaco, "Corrente", TipoDeConta::Corrente);
    let importar = |dia: &str, valor: &str| {
        importar_arquivo(
            espaco.clone(),
            extrato("BRL", "H", dia, valor),
            None,
            vec![destino(0, &corrente)],
        )
        .expect("importar");
    };
    importar("20261210", "-100.00");
    let reserva = caixa(espaco.clone()).expect("caixa").remove(0);
    assert_eq!(reserva.outro_valor, None);
    confirmar_itens(vec![reserva.id]).expect("confirmar");
    importar("20261213", "-105.00");
    let final_ = caixa(espaco).expect("caixa").remove(0);
    assert_eq!(
        final_.outro_valor,
        Some(ValorDeAntes {
            data: "2026-12-10".to_string(),
            valor: -10_000
        })
    );
    assert_eq!(
        codigo(confirmar_itens(vec![final_.id.clone()])),
        "importar.tem_duvida"
    );
    assert!(confirmar_item(final_.id, sem_ajuste(None)).is_ok());
}

/// O arquivo de varias contas entra inteiro ou nao entra: se a segunda conta falha, a primeira nao fica.
#[test]
fn arquivo_de_varias_contas_entra_inteiro_ou_nao_entra() {
    let (_b, espaco) = bancada();
    let corrente = conta(&espaco, "Corrente", TipoDeConta::Corrente);
    let visa = conta(&espaco, "Visa", TipoDeConta::Cartao);
    excluir(TipoDeRegistro::Conta, visa.clone()).expect("excluir");
    let importar = || {
        importar_arquivo(
            espaco.clone(),
            DUAS_CONTAS.to_vec(),
            None,
            vec![destino(0, &corrente), destino(1, &visa)],
        )
    };
    assert_eq!(codigo(importar()), "registro.referencia");
    assert!(caixa(espaco.clone()).expect("caixa").is_empty());
    let lido = ler_arquivo(espaco.clone(), DUAS_CONTAS.to_vec(), None).expect("ler");
    assert!(lido.ja_importado.is_empty(), "nada foi importado");
    assert_eq!(
        lido.contas[0].conta_lembrada, None,
        "nem a conta se lembra do que nao entrou"
    );
    restaurar(TipoDeRegistro::Conta, visa.clone()).expect("restaurar");
    let feitas = importar().expect("importar");
    assert_eq!(feitas.iter().map(|r| r.novas).collect::<Vec<_>>(), [2, 2]);
}
