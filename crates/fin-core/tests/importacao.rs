// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A importacao de extrato no banco: a caixa "A confirmar", confirmar, casar, descartar, as regras de categoria,
//! o molde da planilha e a conta lembrada pelo numero do banco. A conta de cada linha (repetida, instavel, "ja'
//! lancado?") e' a dos vetores do `fin-tipos`; aqui se confere que o banco a usa e guarda o que ela pede.

mod comum;

use comum::{bancada, c, cartao, categoria, conta, dia, espaco, id_que_nao_existe, lancamento};
use fin_core::tipos::{
    CamposCategoria, CamposLancamento, CamposMoldePlanilha, CamposRegraDeCategoria, Conta, Id,
    Lancamento, Mes, MoldePlanilha, Mudanca, RegraDeCategoria,
};
use fin_core::{identidade_do_arquivo, Erro, Formato};
use fin_importa::{ColunaDeValor, Decimal, FormatoDeData, Linha, Molde, Motivo, NaoLida};

const ARQUIVO: &[u8] = b"<OFX>extrato de dezembro</OFX>";

fn linha(data: &str, centavos: i64, descricao: &str, fitid: Option<&str>) -> Linha {
    Linha {
        data: dia(data),
        valor: c(centavos),
        descricao: descricao.to_string(),
        fitid: fitid.map(str::to_string),
        numero: None,
    }
}

fn extrato() -> Vec<Linha> {
    vec![
        linha("2026-12-01", -1250, "PADARIA SAO JOAO", Some("F1")),
        linha("2026-12-02", 350_000, "SALARIO", Some("F2")),
        linha("2026-12-03", -8990, "SUPERMERCADO BOM PRECO", Some("F3")),
    ]
}

fn regra(
    banco: &mut fin_core::banco::Banco,
    espaco: Id,
    contem: &str,
    categoria: Id,
) -> RegraDeCategoria {
    banco
        .criar(
            espaco,
            CamposRegraDeCategoria {
                contem: Some(contem.to_string()),
                categoria: Some(categoria),
                excluido: None,
            },
        )
        .expect("criar regra")
}

fn molde() -> Molde {
    Molde {
        separador: ';',
        decimal: Decimal::Virgula,
        data: FormatoDeData::DiaMesAno,
        cabecalho: Some(0),
        coluna_data: 0,
        colunas_descricao: vec![1],
        valor: ColunaDeValor::Uma(2),
        coluna_numero: None,
        coluna_fitid: None,
        inverter: false,
    }
}

#[test]
fn as_novas_vao_para_a_caixa_e_o_mesmo_arquivo_de_novo_so_conta_repetidas() {
    let mut b = bancada();
    let casa = espaco(&mut b.banco, "Casa");
    let banco_x = conta(&mut b.banco, casa.id, "Banco X");
    let nao_lida = NaoLida {
        onde: 4,
        motivo: Motivo::Valor,
        texto: "<STMTTRN><TRNAMT>dez reais".to_string(),
    };

    let primeira = b
        .banco
        .importar(
            casa.id,
            banco_x.id,
            Formato::Ofx,
            ARQUIVO,
            &extrato(),
            std::slice::from_ref(&nao_lida),
        )
        .expect("importar");
    assert_eq!(
        (
            primeira.lidas,
            primeira.novas,
            primeira.repetidas,
            primeira.instaveis
        ),
        (3, 3, 0, 0)
    );
    assert_eq!(primeira.formato, Formato::Ofx);
    assert_eq!(primeira.arquivo, identidade_do_arquivo(ARQUIVO));
    assert_eq!(primeira.arquivo.len(), 64);
    assert_eq!(primeira.nao_lidas, vec![nao_lida.clone()]);
    assert_eq!(b.banco.itens_na_caixa(casa.id), Ok(3));
    let caixa = b.banco.caixa(casa.id).expect("caixa");
    // do dia mais novo para o mais antigo, com o texto e o valor do banco
    let vistos: Vec<(String, i64, &str)> = caixa
        .iter()
        .map(|i| (i.data.to_string(), i.valor.centavos(), i.descricao.as_str()))
        .collect();
    assert_eq!(
        vistos,
        [
            ("2026-12-03".to_string(), -8990, "SUPERMERCADO BOM PRECO"),
            ("2026-12-02".to_string(), 350_000, "SALARIO"),
            ("2026-12-01".to_string(), -1250, "PADARIA SAO JOAO"),
        ]
    );
    assert!(caixa.iter().all(|i| i.conta == banco_x.id
        && i.importacao == Some(primeira.id)
        && i.captura.is_none()));
    // nada foi lancado: a caixa nao e' lancamento nem operacao
    assert!(b
        .banco
        .lancamentos(casa.id, dia("2026-12-01"), dia("2026-12-31"))
        .expect("lancamentos")
        .is_empty());
    let operacoes_antes = b.banco.operacoes().expect("operacoes").len();

    let segunda = b
        .banco
        .importar(casa.id, banco_x.id, Formato::Ofx, ARQUIVO, &extrato(), &[])
        .expect("importar de novo");
    assert_eq!(
        (
            segunda.lidas,
            segunda.novas,
            segunda.repetidas,
            segunda.instaveis
        ),
        (3, 0, 3, 0)
    );
    assert_eq!(b.banco.itens_na_caixa(casa.id), Ok(3));
    assert_eq!(
        b.banco.operacoes().expect("operacoes").len(),
        operacoes_antes
    );
    // o mesmo arquivo e' reconhecido, da importacao mais nova para a mais antiga
    let do_arquivo = b
        .banco
        .importacoes_do_arquivo(casa.id, ARQUIVO)
        .expect("do arquivo");
    // no mesmo milissegundo as duas sao igualmente novas: a ordem entre elas nao importa
    assert_eq!(do_arquivo.len(), 2);
    assert!(do_arquivo.contains(&primeira) && do_arquivo.contains(&segunda));
    assert!(do_arquivo[0].quando >= do_arquivo[1].quando);
    assert!(b
        .banco
        .importacoes_do_arquivo(casa.id, b"outro arquivo")
        .expect("outro")
        .is_empty());

    // fechar e abrir de novo: a caixa e o resumo continuam la'
    let b = b.reabrir();
    assert_eq!(b.banco.itens_na_caixa(casa.id), Ok(3));
    let relida = b
        .banco
        .importacoes_do_arquivo(casa.id, ARQUIVO)
        .expect("do arquivo")
        .into_iter()
        .find(|i| i.id == primeira.id)
        .expect("a primeira");
    assert_eq!(relida, primeira);
    assert_eq!(relida.nao_lidas, vec![nao_lida]);
}

#[test]
fn confirmar_lanca_com_a_identidade_e_a_categoria_da_regra_e_a_linha_nao_volta() {
    let mut b = bancada();
    let casa = espaco(&mut b.banco, "Casa");
    let banco_x = conta(&mut b.banco, casa.id, "Banco X");
    let mercado = categoria(&mut b.banco, casa.id, "Mercado", None);
    regra(&mut b.banco, casa.id, "Supermercado", mercado.id);
    b.banco
        .importar(casa.id, banco_x.id, Formato::Ofx, ARQUIVO, &extrato(), &[])
        .expect("importar");
    let caixa = b.banco.caixa(casa.id).expect("caixa");
    let compra = &caixa[0];
    assert_eq!(compra.categoria, Some(mercado.id));
    assert_eq!(caixa[1].categoria, None);

    let lancado = b
        .banco
        .confirmar_item(compra.id, CamposLancamento::default())
        .expect("confirmar");
    assert_eq!(
        (
            lancado.conta,
            lancado.valor,
            lancado.data,
            lancado.categoria
        ),
        (banco_x.id, c(-8990), dia("2026-12-03"), Some(mercado.id))
    );
    assert_eq!(lancado.descricao, "SUPERMERCADO BOM PRECO");
    assert_eq!(lancado.fitid.as_deref(), Some("F3"));
    assert_eq!(
        lancado.chave.as_deref(),
        Some("2026-12-03|-8990|supermercado bom preco")
    );
    assert_eq!(b.banco.itens_na_caixa(casa.id), Ok(2));
    // so' o lancamento entra no registro de operacoes, com a identidade
    let ultima = b
        .banco
        .operacoes()
        .expect("operacoes")
        .pop()
        .expect("ultima");
    match ultima.mudanca {
        Mudanca::Lancamento(campos) => assert_eq!(campos.fitid.as_deref(), Some("F3")),
        outra => panic!("{outra:?}"),
    }
    // confirmar de novo o mesmo item: ele ja' saiu da caixa
    assert_eq!(
        b.banco
            .confirmar_item(compra.id, CamposLancamento::default()),
        Err(Erro::NaoEncontrado)
    );
    // o proximo arquivo com a mesma linha so' conta repetida
    let outra = b
        .banco
        .importar(
            casa.id,
            banco_x.id,
            Formato::Ofx,
            b"de novo",
            &extrato(),
            &[],
        )
        .expect("importar de novo");
    assert_eq!((outra.novas, outra.repetidas), (0, 3));
}

#[test]
fn confirmar_aceita_ajuste_e_sem_categoria_mas_mantem_a_conta_do_item() {
    let mut b = bancada();
    let casa = espaco(&mut b.banco, "Casa");
    let banco_x = conta(&mut b.banco, casa.id, "Banco X");
    let outra = conta(&mut b.banco, casa.id, "Outra");
    let mercado = categoria(&mut b.banco, casa.id, "Mercado", None);
    regra(&mut b.banco, casa.id, "supermercado", mercado.id);
    b.banco
        .importar(casa.id, banco_x.id, Formato::Ofx, ARQUIVO, &extrato(), &[])
        .expect("importar");
    let compra = b.banco.caixa(casa.id).expect("caixa")[0].clone();
    let lancado = b
        .banco
        .confirmar_item(
            compra.id,
            CamposLancamento {
                conta: Some(outra.id),
                categoria: Some(None),
                descricao: Some("Compra do mes".to_string()),
                data: Some(dia("2026-12-04")),
                ..CamposLancamento::default()
            },
        )
        .expect("confirmar");
    assert_eq!(
        (
            lancado.conta,
            lancado.categoria,
            lancado.descricao.as_str(),
            lancado.data
        ),
        (banco_x.id, None, "Compra do mes", dia("2026-12-04"))
    );
    // a chave e' a da linha do banco, nao a do que foi ajustado
    assert_eq!(
        lancado.chave.as_deref(),
        Some("2026-12-03|-8990|supermercado bom preco")
    );
}

#[test]
fn descartar_tira_da_caixa_e_a_linha_nao_volta() {
    let mut b = bancada();
    let casa = espaco(&mut b.banco, "Casa");
    let banco_x = conta(&mut b.banco, casa.id, "Banco X");
    b.banco
        .importar(casa.id, banco_x.id, Formato::Ofx, ARQUIVO, &extrato(), &[])
        .expect("importar");
    let item = b.banco.caixa(casa.id).expect("caixa")[2].id;
    let operacoes_antes = b.banco.operacoes().expect("operacoes").len();
    assert_eq!(b.banco.descartar_item(item), Ok(()));
    assert_eq!(b.banco.itens_na_caixa(casa.id), Ok(2));
    assert_eq!(
        b.banco.operacoes().expect("operacoes").len(),
        operacoes_antes
    );
    assert_eq!(b.banco.descartar_item(item), Err(Erro::NaoEncontrado));
    assert_eq!(
        b.banco.descartar_item(id_que_nao_existe()),
        Err(Erro::NaoEncontrado)
    );
    let de_novo = b
        .banco
        .importar(casa.id, banco_x.id, Formato::Ofx, ARQUIVO, &extrato(), &[])
        .expect("importar de novo");
    assert_eq!((de_novo.novas, de_novo.repetidas), (0, 3));
}

#[test]
fn desfazer_o_descarte_devolve_o_item_como_estava() {
    let mut b = bancada();
    let casa = espaco(&mut b.banco, "Casa");
    let banco_x = conta(&mut b.banco, casa.id, "Banco X");
    b.banco
        .importar(casa.id, banco_x.id, Formato::Ofx, ARQUIVO, &extrato(), &[])
        .expect("importar");
    let antes = b.banco.caixa(casa.id).expect("caixa");
    let item = antes[2].id;
    // o pendente nao tem o que desfazer
    assert_eq!(b.banco.desfazer_descarte(item), Err(Erro::NaoEncontrado));
    b.banco.descartar_item(item).expect("descartar");
    let marca = b.banco.marca().expect("marca");
    assert_eq!(b.banco.desfazer_descarte(item), Ok(()));
    assert_eq!(b.banco.caixa(casa.id), Ok(antes));
    assert_ne!(
        b.banco.marca().expect("marca"),
        marca,
        "o backup leva a volta"
    );
    assert_eq!(b.banco.desfazer_descarte(item), Err(Erro::NaoEncontrado));
    // o que ja' foi lancado nao volta para a caixa
    b.banco
        .confirmar_item(item, CamposLancamento::default())
        .expect("confirmar");
    assert_eq!(b.banco.desfazer_descarte(item), Err(Erro::NaoEncontrado));
    assert_eq!(
        b.banco.desfazer_descarte(id_que_nao_existe()),
        Err(Erro::NaoEncontrado)
    );
}

#[test]
fn lancamento_importado_e_excluido_nao_volta_no_proximo_arquivo() {
    let mut b = bancada();
    let casa = espaco(&mut b.banco, "Casa");
    let banco_x = conta(&mut b.banco, casa.id, "Banco X");
    b.banco
        .importar(casa.id, banco_x.id, Formato::Ofx, ARQUIVO, &extrato(), &[])
        .expect("importar");
    let itens: Vec<Id> = b
        .banco
        .caixa(casa.id)
        .expect("caixa")
        .iter()
        .map(|i| i.id)
        .collect();
    let lancados = b.banco.confirmar_itens(&itens).expect("confirmar todos");
    assert_eq!(lancados.len(), 3);
    b.banco
        .excluir::<Lancamento>(lancados[0].id)
        .expect("excluir");
    let de_novo = b
        .banco
        .importar(casa.id, banco_x.id, Formato::Ofx, ARQUIVO, &extrato(), &[])
        .expect("importar de novo");
    assert_eq!((de_novo.novas, de_novo.repetidas), (0, 3));
    // restaurar traz o excluido de volta, com a identidade
    let restaurado: Lancamento = b.banco.restaurar(lancados[0].id).expect("restaurar");
    assert_eq!(restaurado.chave, lancados[0].chave);
}

#[test]
fn banco_que_troca_o_fitid_conta_instavel_e_nao_duplica() {
    let mut b = bancada();
    let casa = espaco(&mut b.banco, "Casa");
    let banco_x = conta(&mut b.banco, casa.id, "Banco X");
    b.banco
        .importar(casa.id, banco_x.id, Formato::Ofx, ARQUIVO, &extrato(), &[])
        .expect("importar");
    let trocado: Vec<Linha> = extrato()
        .into_iter()
        .map(|mut l| {
            l.fitid = l.fitid.map(|f| format!("{f}-novo"));
            l
        })
        .collect();
    let segunda = b
        .banco
        .importar(
            casa.id,
            banco_x.id,
            Formato::Ofx,
            b"segundo download",
            &trocado,
            &[],
        )
        .expect("importar");
    assert_eq!(
        (segunda.novas, segunda.repetidas, segunda.instaveis),
        (0, 0, 3)
    );
    assert_eq!(b.banco.itens_na_caixa(casa.id), Ok(3));
}

#[test]
fn ja_lancado_oferece_o_digitado_e_casar_da_a_ele_a_identidade() {
    let mut b = bancada();
    let casa = espaco(&mut b.banco, "Casa");
    let banco_x = conta(&mut b.banco, casa.id, "Banco X");
    let outra = conta(&mut b.banco, casa.id, "Outra");
    let padaria = lancamento(&mut b.banco, casa.id, banco_x.id, -1250, "2026-12-02");
    let longe = lancamento(&mut b.banco, casa.id, banco_x.id, -1250, "2026-11-20");
    let na_outra = lancamento(&mut b.banco, casa.id, outra.id, -1250, "2026-12-01");
    b.banco
        .importar(casa.id, banco_x.id, Formato::Ofx, ARQUIVO, &extrato(), &[])
        .expect("importar");
    let caixa = b.banco.caixa(casa.id).expect("caixa");
    let item = caixa.iter().find(|i| i.valor == c(-1250)).expect("padaria");
    assert_eq!(item.candidatos, vec![padaria.id]);
    assert!(caixa
        .iter()
        .filter(|i| i.id != item.id)
        .all(|i| i.candidatos.is_empty()));

    // casar com o que nao serve: outra conta, outro valor, excluido ou inexistente
    let salario = caixa
        .iter()
        .find(|i| i.valor == c(350_000))
        .expect("salario");
    assert_eq!(b.banco.casar_item(item.id, na_outra.id), Err(Erro::NaoCasa));
    assert_eq!(
        b.banco.casar_item(salario.id, padaria.id),
        Err(Erro::NaoCasa)
    );
    assert_eq!(
        b.banco.casar_item(item.id, id_que_nao_existe()),
        Err(Erro::NaoEncontrado)
    );

    let casado = b.banco.casar_item(item.id, padaria.id).expect("casar");
    assert_eq!(casado.id, padaria.id);
    assert_eq!(
        (casado.valor, casado.data, casado.descricao.as_str()),
        (padaria.valor, padaria.data, padaria.descricao.as_str())
    );
    assert_eq!(casado.fitid.as_deref(), Some("F1"));
    assert_eq!(
        casado.chave.as_deref(),
        Some("2026-12-01|-1250|padaria sao joao")
    );
    assert_eq!(b.banco.itens_na_caixa(casa.id), Ok(2));
    // nenhum lancamento novo: o digitado ficou
    let do_mes = b
        .banco
        .lancamentos(casa.id, dia("2026-11-01"), dia("2026-12-31"))
        .expect("lancamentos");
    assert_eq!(do_mes.len(), 3);
    // o digitado que ja' tem identidade nao casa de novo, e o item resolvido tambem nao
    assert_eq!(
        b.banco.casar_item(item.id, longe.id),
        Err(Erro::NaoEncontrado)
    );
    let excluido = lancamento(&mut b.banco, casa.id, banco_x.id, 350_000, "2026-12-02");
    b.banco.excluir::<Lancamento>(excluido.id).expect("excluir");
    assert_eq!(
        b.banco.casar_item(salario.id, excluido.id),
        Err(Erro::NaoCasa)
    );
    assert_eq!(
        b.banco.casar_item(salario.id, casado.id),
        Err(Erro::NaoCasa)
    );
    // a linha casada nao volta
    let de_novo = b
        .banco
        .importar(casa.id, banco_x.id, Formato::Ofx, ARQUIVO, &extrato(), &[])
        .expect("importar de novo");
    assert_eq!((de_novo.novas, de_novo.repetidas), (0, 3));
}

#[test]
fn candidato_que_deixou_de_servir_sai_da_lista_ao_ler() {
    let mut b = bancada();
    let casa = espaco(&mut b.banco, "Casa");
    let banco_x = conta(&mut b.banco, casa.id, "Banco X");
    let padaria = lancamento(&mut b.banco, casa.id, banco_x.id, -1250, "2026-12-02");
    b.banco
        .importar(casa.id, banco_x.id, Formato::Ofx, ARQUIVO, &extrato(), &[])
        .expect("importar");
    b.banco
        .alterar(
            padaria.id,
            CamposLancamento {
                valor: Some(c(-1300)),
                ..CamposLancamento::default()
            },
        )
        .expect("mudar o valor");
    let caixa = b.banco.caixa(casa.id).expect("caixa");
    assert!(caixa.iter().all(|i| i.candidatos.is_empty()));
}

#[test]
fn confirmar_em_lote_e_tudo_ou_nada() {
    let mut b = bancada();
    let casa = espaco(&mut b.banco, "Casa");
    let banco_x = conta(&mut b.banco, casa.id, "Banco X");
    b.banco
        .importar(casa.id, banco_x.id, Formato::Ofx, ARQUIVO, &extrato(), &[])
        .expect("importar");
    let mut itens: Vec<Id> = b
        .banco
        .caixa(casa.id)
        .expect("caixa")
        .iter()
        .map(|i| i.id)
        .collect();
    itens.push(id_que_nao_existe());
    assert_eq!(b.banco.confirmar_itens(&itens), Err(Erro::NaoEncontrado));
    assert_eq!(b.banco.itens_na_caixa(casa.id), Ok(3));
    assert!(b
        .banco
        .lancamentos(casa.id, dia("2026-12-01"), dia("2026-12-31"))
        .expect("lancamentos")
        .is_empty());
    // o mesmo item duas vezes no lote tambem nao passa
    let um = itens[0];
    assert_eq!(b.banco.confirmar_itens(&[um, um]), Err(Erro::NaoEncontrado));
    assert_eq!(b.banco.itens_na_caixa(casa.id), Ok(3));
    itens.pop();
    assert_eq!(b.banco.confirmar_itens(&itens).expect("lote").len(), 3);
    assert_eq!(b.banco.itens_na_caixa(casa.id), Ok(0));
}

#[test]
fn identidade_ja_usada_por_outro_lancamento_e_recusada_e_o_item_fica() {
    let mut b = bancada();
    let casa = espaco(&mut b.banco, "Casa");
    let banco_x = conta(&mut b.banco, casa.id, "Banco X");
    b.banco
        .importar(casa.id, banco_x.id, Formato::Ofx, ARQUIVO, &extrato(), &[])
        .expect("importar");
    let item = b.banco.caixa(casa.id).expect("caixa")[2].clone();
    // o mesmo lancamento chega de outro aparelho antes de confirmar aqui
    let chegou: Lancamento = b
        .banco
        .criar(
            casa.id,
            CamposLancamento {
                conta: Some(banco_x.id),
                valor: Some(item.valor),
                data: Some(item.data),
                fitid: Some("F1".to_string()),
                chave: Some("2026-12-01|-1250|padaria sao joao".to_string()),
                ..CamposLancamento::default()
            },
        )
        .expect("criar com a identidade");
    assert_eq!(
        b.banco.confirmar_item(item.id, CamposLancamento::default()),
        Err(Erro::JaImportada)
    );
    assert_eq!(b.banco.itens_na_caixa(casa.id), Ok(3));
    // um segundo lancamento com a mesma identidade tambem nao entra
    let mesma_chave = CamposLancamento {
        conta: Some(banco_x.id),
        valor: Some(c(-1)),
        data: Some(dia("2026-12-01")),
        chave: chegou.chave.clone(),
        ..CamposLancamento::default()
    };
    assert_eq!(
        b.banco.criar(casa.id, mesma_chave.clone()),
        Err::<Lancamento, _>(Erro::JaImportada)
    );
    // em outra conta a mesma identidade passa
    let outra = conta(&mut b.banco, casa.id, "Outra");
    let na_outra: Lancamento = b
        .banco
        .criar(
            casa.id,
            CamposLancamento {
                conta: Some(outra.id),
                ..mesma_chave
            },
        )
        .expect("outra conta");
    assert_eq!(na_outra.chave, chegou.chave);
    // excluido o primeiro, o item pode ser confirmado
    b.banco.excluir::<Lancamento>(chegou.id).expect("excluir");
    assert!(b
        .banco
        .confirmar_item(item.id, CamposLancamento::default())
        .is_ok());
    // e o excluido nao volta com a mesma identidade de um vivo
    assert_eq!(
        b.banco.restaurar::<Lancamento>(chegou.id),
        Err(Erro::JaImportada)
    );
}

#[test]
fn linha_importada_no_cartao_cai_na_fatura() {
    let mut b = bancada();
    let casa = espaco(&mut b.banco, "Casa");
    let cartao = cartao(&mut b.banco, casa.id, 5, 12, None);
    let compras = vec![
        linha("2026-12-10", -5000, "LOJA", Some("C1")),
        linha("2026-12-11", -7000, "POSTO", Some("C2")),
    ];
    b.banco
        .importar(casa.id, cartao.id, Formato::Ofx, ARQUIVO, &compras, &[])
        .expect("importar");
    let caixa = b.banco.caixa(casa.id).expect("caixa");
    let do_texto = |texto: &str| {
        caixa
            .iter()
            .find(|i| i.descricao == texto)
            .expect("item")
            .id
    };
    let (loja, posto) = (do_texto("LOJA"), do_texto("POSTO"));
    let lancado = b
        .banco
        .confirmar_item(loja, CamposLancamento::default())
        .expect("confirmar");
    assert_eq!(
        lancado.fatura.map(|f| f.to_string()).as_deref(),
        Some("2027-01")
    );
    // a fatura escolhida na confirmacao vale sobre a calculada
    let escolhida = b
        .banco
        .confirmar_item(
            posto,
            CamposLancamento {
                fatura: Some(Some(Mes::de_iso("2027-02").expect("mes"))),
                ..CamposLancamento::default()
            },
        )
        .expect("confirmar com fatura");
    assert_eq!(
        escolhida.fatura.map(|f| f.to_string()).as_deref(),
        Some("2027-02")
    );
}

#[test]
fn importar_recusa_conta_de_fora_e_linha_que_nao_pode_ser_gravada() {
    let mut b = bancada();
    let casa = espaco(&mut b.banco, "Casa");
    let outro = espaco(&mut b.banco, "Outro");
    let de_fora = conta(&mut b.banco, outro.id, "De fora");
    assert_eq!(
        b.banco
            .importar(casa.id, de_fora.id, Formato::Ofx, ARQUIVO, &extrato(), &[]),
        Err(Erro::Referencia)
    );
    let banco_x = conta(&mut b.banco, casa.id, "Banco X");
    let zero = vec![linha("2026-12-01", 0, "ZERO", None)];
    assert!(matches!(
        b.banco
            .importar(casa.id, banco_x.id, Formato::Planilha, ARQUIVO, &zero, &[]),
        Err(Erro::Invalido(_))
    ));
    let quebrada = vec![linha("2026-12-01", -1, "a\nb", None)];
    assert!(matches!(
        b.banco.importar(
            casa.id,
            banco_x.id,
            Formato::Planilha,
            ARQUIVO,
            &quebrada,
            &[]
        ),
        Err(Erro::Invalido(_))
    ));
    // nada ficou pela metade
    assert_eq!(b.banco.itens_na_caixa(casa.id), Ok(0));
    assert!(b
        .banco
        .importacoes_do_arquivo(casa.id, ARQUIVO)
        .expect("do arquivo")
        .is_empty());
    // arquivo sem linhas: so' o resumo
    let vazio = b
        .banco
        .importar(casa.id, banco_x.id, Formato::Planilha, ARQUIVO, &[], &[])
        .expect("vazio");
    assert_eq!(
        (vazio.lidas, vazio.novas, vazio.formato),
        (0, 0, Formato::Planilha)
    );
    // o formato volta igual do banco
    assert_eq!(
        b.banco
            .importacoes_do_arquivo(casa.id, ARQUIVO)
            .expect("do arquivo")
            .iter()
            .map(|i| i.formato)
            .collect::<Vec<_>>(),
        [Formato::Planilha]
    );
}

#[test]
fn a_regra_aprendida_depois_vale_para_o_que_esta_na_caixa() {
    let mut b = bancada();
    let casa = espaco(&mut b.banco, "Casa");
    let banco_x = conta(&mut b.banco, casa.id, "Banco X");
    let padaria = categoria(&mut b.banco, casa.id, "Padaria", None);
    let mercado = categoria(&mut b.banco, casa.id, "Mercado", None);
    b.banco
        .importar(casa.id, banco_x.id, Formato::Ofx, ARQUIVO, &extrato(), &[])
        .expect("importar");
    assert!(b
        .banco
        .caixa(casa.id)
        .expect("caixa")
        .iter()
        .all(|i| i.categoria.is_none()));
    let aprendida = regra(&mut b.banco, casa.id, "padaria", padaria.id);
    let curta = regra(&mut b.banco, casa.id, "preco", mercado.id);
    assert_eq!(
        b.banco.categoria_sugerida(casa.id, "Padaria São João"),
        Ok(Some(padaria.id))
    );
    let caixa = b.banco.caixa(casa.id).expect("caixa");
    assert_eq!(caixa[2].categoria, Some(padaria.id));
    assert_eq!(caixa[0].categoria, Some(mercado.id));
    assert_eq!(
        b.banco.regras(casa.id),
        Ok(vec![aprendida.clone(), curta.clone()])
    );
    // regra excluida e regra de categoria excluida nao sugerem
    b.banco
        .excluir::<RegraDeCategoria>(aprendida.id)
        .expect("excluir regra");
    assert_eq!(b.banco.categoria_sugerida(casa.id, "PADARIA"), Ok(None));
    b.banco
        .excluir::<fin_core::tipos::Categoria>(mercado.id)
        .expect("excluir categoria");
    assert_eq!(b.banco.categoria_sugerida(casa.id, "BOM PRECO"), Ok(None));
    assert_eq!(b.banco.caixa(casa.id).expect("caixa")[0].categoria, None);
}

#[test]
fn regra_pede_categoria_viva_do_mesmo_espaco() {
    let mut b = bancada();
    let casa = espaco(&mut b.banco, "Casa");
    let outro = espaco(&mut b.banco, "Outro");
    let de_fora = categoria(&mut b.banco, outro.id, "De fora", None);
    let sem: Result<RegraDeCategoria, _> = b.banco.criar(
        casa.id,
        CamposRegraDeCategoria {
            contem: Some("cafe".to_string()),
            categoria: Some(de_fora.id),
            excluido: None,
        },
    );
    assert_eq!(sem, Err(Erro::Referencia));
    let curta: Result<RegraDeCategoria, _> = b.banco.criar(
        casa.id,
        CamposRegraDeCategoria {
            contem: Some("a".to_string()),
            categoria: Some(de_fora.id),
            excluido: None,
        },
    );
    assert!(matches!(curta, Err(Erro::Invalido(_))));
    let lazer = b
        .banco
        .criar::<CamposCategoria>(
            casa.id,
            comum::campos_da_categoria("Lazer", fin_core::tipos::Natureza::Despesa, None),
        )
        .expect("categoria");
    let feita = regra(&mut b.banco, casa.id, " Cinema ", lazer.id);
    assert_eq!(feita.contem, "cinema");
}

#[test]
fn o_molde_e_lembrado_pela_assinatura_e_trocado_sem_duplicar() {
    let mut b = bancada();
    let casa = espaco(&mut b.banco, "Casa");
    let outro = espaco(&mut b.banco, "Outro");
    let assinatura = fin_importa::assinatura(&[
        "Data".to_string(),
        "Histórico".to_string(),
        "Valor".to_string(),
    ]);
    assert_eq!(b.banco.molde_da_planilha(casa.id, &assinatura), Ok(None));
    let guardado = b
        .banco
        .guardar_molde(casa.id, &assinatura, &molde())
        .expect("guardar");
    assert_eq!(guardado.assinatura, "data|historico|valor");
    assert_eq!(
        b.banco.molde_da_planilha(casa.id, &assinatura),
        Ok(Some(molde()))
    );
    assert_eq!(b.banco.molde_da_planilha(outro.id, &assinatura), Ok(None));
    let trocado = Molde {
        inverter: true,
        ..molde()
    };
    let de_novo = b
        .banco
        .guardar_molde(casa.id, &assinatura, &trocado)
        .expect("trocar");
    assert_eq!(de_novo.id, guardado.id);
    assert_eq!(
        b.banco.molde_da_planilha(casa.id, &assinatura),
        Ok(Some(trocado))
    );
    // o molde entra no registro de operacoes (vale no outro aparelho)
    let moldes = b
        .banco
        .operacoes()
        .expect("operacoes")
        .into_iter()
        .filter(|o| matches!(o.mudanca, Mudanca::MoldePlanilha(_)))
        .count();
    assert_eq!(moldes, 2);
    // molde que o leitor nao aceita, ou outro para a mesma assinatura, e' recusado
    let ruim: Result<MoldePlanilha, _> = b.banco.criar(
        casa.id,
        CamposMoldePlanilha {
            assinatura: Some("x|y".to_string()),
            molde: Some("{\"separador\":\";\"}".to_string()),
            excluido: None,
        },
    );
    assert_eq!(ruim, Err(Erro::MoldeInvalido));
    let repetido: Result<MoldePlanilha, _> = b.banco.criar(
        casa.id,
        CamposMoldePlanilha {
            assinatura: Some(assinatura.clone()),
            molde: Some(serde_json::to_string(&molde()).expect("json")),
            excluido: None,
        },
    );
    assert_eq!(repetido, Err(Erro::MoldeInvalido));
    // excluido, a assinatura fica livre
    b.banco
        .excluir::<MoldePlanilha>(guardado.id)
        .expect("excluir");
    assert_eq!(b.banco.molde_da_planilha(casa.id, &assinatura), Ok(None));
    let novo = b
        .banco
        .guardar_molde(casa.id, &assinatura, &molde())
        .expect("guardar de novo");
    assert_ne!(novo.id, guardado.id);
}

#[test]
fn a_conta_lembra_o_numero_do_banco_e_so_uma_fica_com_ele() {
    let mut b = bancada();
    let casa = espaco(&mut b.banco, "Casa");
    let primeira = conta(&mut b.banco, casa.id, "Primeira");
    let segunda = conta(&mut b.banco, casa.id, "Segunda");
    assert_eq!(b.banco.conta_do_banco(casa.id, "1234-5"), Ok(None));
    let lembrada = b
        .banco
        .lembrar_conta(primeira.id, " 1234-5 ")
        .expect("lembrar");
    assert_eq!(lembrada.ref_banco.as_deref(), Some("1234-5"));
    assert_eq!(
        b.banco
            .conta_do_banco(casa.id, "1234-5")
            .expect("achar")
            .map(|c| c.id),
        Some(primeira.id)
    );
    b.banco
        .lembrar_conta(segunda.id, "1234-5")
        .expect("mudar de conta");
    assert_eq!(
        b.banco
            .conta_do_banco(casa.id, "1234-5")
            .expect("achar")
            .map(|c| c.id),
        Some(segunda.id)
    );
    let esquecida: fin_core::tipos::Conta = b.banco.obter(primeira.id).expect("primeira");
    assert_eq!(esquecida.ref_banco, None);
    assert!(matches!(
        b.banco.lembrar_conta(primeira.id, "  "),
        Err(Erro::Invalido(_))
    ));
    assert_eq!(
        b.banco.lembrar_conta(id_que_nao_existe(), "1"),
        Err(Erro::NaoEncontrado)
    );
}

#[test]
fn regra_e_molde_viajam_para_outro_aparelho() {
    let mut origem = bancada();
    let casa = espaco(&mut origem.banco, "Casa");
    let mercado = categoria(&mut origem.banco, casa.id, "Mercado", None);
    let feita = regra(&mut origem.banco, casa.id, "mercado", mercado.id);
    origem
        .banco
        .guardar_molde(casa.id, "data|valor", &molde())
        .expect("molde");
    let mut destino = bancada();
    let operacoes = origem.banco.operacoes().expect("operacoes");
    destino.banco.receber(&operacoes).expect("receber");
    assert_eq!(destino.banco.regras(casa.id), Ok(vec![feita]));
    assert_eq!(
        destino.banco.molde_da_planilha(casa.id, "data|valor"),
        Ok(Some(molde()))
    );
}

#[test]
fn banco_que_muda_a_ordem_nao_derruba_o_arquivo_e_a_nova_ganha_chave_livre() {
    let mut b = bancada();
    let casa = espaco(&mut b.banco, "Casa");
    let banco_x = conta(&mut b.banco, casa.id, "Banco X");
    let um = vec![linha("2026-12-03", -500, "CAFE", Some("F1"))];
    b.banco
        .importar(casa.id, banco_x.id, Formato::Ofx, b"um", &um, &[])
        .expect("primeiro arquivo");
    let dois = vec![
        linha("2026-12-03", -500, "CAFE", Some("F2")),
        linha("2026-12-03", -500, "CAFE", Some("F1")),
    ];
    let segunda = b
        .banco
        .importar(casa.id, banco_x.id, Formato::Ofx, b"dois", &dois, &[])
        .expect("segundo arquivo, com a ordem trocada");
    assert_eq!((segunda.novas, segunda.repetidas), (1, 1));
    assert_eq!(b.banco.itens_na_caixa(casa.id), Ok(2));
    let itens: Vec<Id> = b
        .banco
        .caixa(casa.id)
        .expect("caixa")
        .iter()
        .map(|i| i.id)
        .collect();
    let lancados = b.banco.confirmar_itens(&itens).expect("confirmar os dois");
    let mut chaves: Vec<String> = lancados.iter().filter_map(|l| l.chave.clone()).collect();
    chaves.sort();
    assert_eq!(chaves, ["2026-12-03|-500|cafe", "2026-12-03|-500|cafe#3"]);
    // o terceiro arquivo com as duas linhas so' conta repetidas
    let terceira = b
        .banco
        .importar(casa.id, banco_x.id, Formato::Ofx, b"tres", &dois, &[])
        .expect("terceiro arquivo");
    assert_eq!((terceira.novas, terceira.repetidas), (0, 2));
}

/// Dois aparelhos com o mesmo espaco e a mesma conta (o segundo recebeu tudo do primeiro).
fn dois_aparelhos() -> (comum::Bancada, comum::Bancada, Id, Id) {
    let mut a = bancada();
    let casa = espaco(&mut a.banco, "Casa");
    let banco_x = conta(&mut a.banco, casa.id, "Banco X");
    let mut b = bancada();
    b.banco
        .receber(&a.banco.operacoes().expect("operacoes"))
        .expect("receber");
    (a, b, casa.id, banco_x.id)
}

#[test]
fn casar_a_linha_sem_fitid_que_o_outro_aparelho_ja_lancou_nao_passa() {
    let (mut a, mut b, casa, banco_x) = dois_aparelhos();
    let feira = vec![linha("2026-12-05", -1500, "FEIRA", None)];
    for banco in [&mut a.banco, &mut b.banco] {
        banco
            .importar(casa, banco_x, Formato::Planilha, ARQUIVO, &feira, &[])
            .expect("importar");
    }
    let em_b = b.banco.caixa(casa).expect("caixa de b")[0].id;
    b.banco
        .confirmar_item(em_b, CamposLancamento::default())
        .expect("confirmar em b");
    a.banco
        .receber(&b.banco.operacoes().expect("operacoes de b"))
        .expect("receber");
    // em a a linha ainda espera na caixa; casar so' traz a chave (sem fitid) e mesmo assim confere
    let item = a.banco.caixa(casa).expect("caixa de a")[0].id;
    let digitado = lancamento(&mut a.banco, casa, banco_x, -1500, "2026-12-05");
    assert_eq!(
        a.banco.casar_item(item, digitado.id),
        Err(Erro::JaImportada)
    );
}

#[test]
fn a_mesma_linha_confirmada_em_dois_aparelhos_chega_sem_travar_e_continua_editavel() {
    let (mut a, mut b, casa, banco_x) = dois_aparelhos();
    let confirmar = |banco: &mut fin_core::banco::Banco| -> Lancamento {
        banco
            .importar(casa, banco_x, Formato::Ofx, ARQUIVO, &extrato(), &[])
            .expect("importar");
        let item = banco.caixa(casa).expect("caixa")[2].id;
        banco
            .confirmar_item(item, CamposLancamento::default())
            .expect("confirmar")
    };
    let em_a = confirmar(&mut a.banco);
    let em_b = confirmar(&mut b.banco);
    assert_eq!(em_a.chave, em_b.chave);
    let novas = a
        .banco
        .receber(&b.banco.operacoes().expect("operacoes de b"))
        .expect("receber a duplicata nao trava");
    assert_eq!(novas, 1);
    let iguais: Vec<Lancamento> = a
        .banco
        .lancamentos(casa, dia("2026-12-01"), dia("2026-12-01"))
        .expect("lancamentos");
    assert_eq!(iguais.len(), 2);
    // a duplicata continua editavel; excluir uma resolve
    let editada = a
        .banco
        .alterar(
            em_b.id,
            CamposLancamento {
                descricao: Some("Padaria (veio do outro aparelho)".to_string()),
                ..CamposLancamento::default()
            },
        )
        .expect("editar a duplicata");
    assert_eq!(editada.chave, em_a.chave);
    // reenviar a mesma conta (como a tela faz) tambem nao e' mudar a conta
    a.banco
        .alterar(
            em_b.id,
            CamposLancamento {
                conta: Some(banco_x),
                descricao: Some("Padaria".to_string()),
                ..CamposLancamento::default()
            },
        )
        .expect("editar mandando a mesma conta");
    // restaurar o que ja' esta' vivo nao e' restaurar: nao confere
    a.banco
        .restaurar::<Lancamento>(em_b.id)
        .expect("restaurar a viva");
    // excluir trazendo a identidade junto tambem nao confere: a excluida nao ocupa a identidade
    a.banco
        .alterar(
            em_b.id,
            CamposLancamento {
                excluido: Some(true),
                chave: em_b.chave.clone(),
                ..CamposLancamento::default()
            },
        )
        .expect("excluir a duplicata");
    // restaurar a excluida com a outra viva nao passa
    assert_eq!(
        a.banco.restaurar::<Lancamento>(em_b.id),
        Err(Erro::JaImportada)
    );
    // levar uma para outra conta e trazer de volta com a outra viva: a volta confere
    a.banco
        .excluir::<Lancamento>(em_a.id)
        .expect("excluir a primeira");
    a.banco
        .restaurar::<Lancamento>(em_b.id)
        .expect("restaurar a segunda");
    let outra = conta(&mut a.banco, casa, "Outra");
    a.banco
        .alterar(
            em_b.id,
            CamposLancamento {
                conta: Some(outra.id),
                ..CamposLancamento::default()
            },
        )
        .expect("mudar de conta");
    a.banco
        .restaurar::<Lancamento>(em_a.id)
        .expect("restaurar a primeira");
    assert_eq!(
        a.banco.alterar(
            em_b.id,
            CamposLancamento {
                conta: Some(banco_x),
                ..CamposLancamento::default()
            },
        ),
        Err::<Lancamento, _>(Erro::JaImportada)
    );
}

#[test]
fn o_mesmo_molde_guardado_em_dois_aparelhos_chega_sem_travar_e_converge() {
    let (mut a, mut b, casa, _) = dois_aparelhos();
    let em_a = a
        .banco
        .guardar_molde(casa, "data|valor", &molde())
        .expect("molde em a");
    // o de b e' guardado depois, num milissegundo seguinte
    std::thread::sleep(std::time::Duration::from_millis(5));
    let trocado = Molde {
        inverter: true,
        ..molde()
    };
    let em_b = b
        .banco
        .guardar_molde(casa, "data|valor", &trocado)
        .expect("molde em b");
    assert_ne!(em_a.id, em_b.id);
    a.banco
        .receber(&b.banco.operacoes().expect("operacoes de b"))
        .expect("receber o molde repetido nao trava");
    // vale o alterado por ultimo
    assert_eq!(
        a.banco.molde_da_planilha(casa, "data|valor"),
        Ok(Some(trocado))
    );
    // guardar de novo deixa um so' vivo
    let final_ = a
        .banco
        .guardar_molde(casa, "data|valor", &molde())
        .expect("guardar");
    assert_eq!(final_.id, em_b.id);
    assert_eq!(
        a.banco.obter::<MoldePlanilha>(em_a.id),
        Err(Erro::NaoEncontrado)
    );
    assert_eq!(
        a.banco.molde_da_planilha(casa, "data|valor"),
        Ok(Some(molde()))
    );
}

#[test]
fn importar_e_descartar_mudam_a_marca_sem_operacao_nova() {
    // o backup automatico so' grava se a marca mudou: o extrato na caixa e o item descartado tambem vao no backup
    let mut b = bancada();
    let casa = espaco(&mut b.banco, "Casa");
    let banco_x = conta(&mut b.banco, casa.id, "Banco X");
    let antes = b.banco.marca().expect("marca");
    b.banco
        .importar(casa.id, banco_x.id, Formato::Ofx, ARQUIVO, &extrato(), &[])
        .expect("importar");
    let importado = b.banco.marca().expect("marca");
    assert_ne!(importado, antes);

    // o mesmo arquivo de novo: so' repetidas, mas a importacao fica anotada
    b.banco
        .importar(casa.id, banco_x.id, Formato::Ofx, ARQUIVO, &extrato(), &[])
        .expect("importar de novo");
    let de_novo = b.banco.marca().expect("marca");
    assert_ne!(de_novo, importado);

    let item = b.banco.caixa(casa.id).expect("caixa")[0].id;
    b.banco.descartar_item(item).expect("descartar");
    let descartado = b.banco.marca().expect("marca");
    assert_ne!(descartado, de_novo);
    assert_eq!(b.banco.marca(), Ok(descartado), "ler nao muda");
}

fn importar_ofx(b: &mut comum::Bancada, casa: Id, conta: Id, linhas: &[Linha]) -> (u32, u32, u32) {
    let feita = b
        .banco
        .importar(casa, conta, Formato::Ofx, b"arquivo", linhas, &[])
        .expect("importar");
    (feita.novas, feita.repetidas, feita.instaveis)
}

#[test]
fn o_digitado_depois_de_o_extrato_chegar_tambem_pergunta_e_o_lote_nao_duplica() {
    let mut b = bancada();
    let casa = espaco(&mut b.banco, "Casa").id;
    let corrente = conta(&mut b.banco, casa, "Corrente").id;
    let mercado = [linha("2026-12-10", -5000, "MERCADO", Some("F1"))];
    importar_ofx(&mut b, casa, corrente, &mercado);
    let item = b.banco.caixa(casa).expect("caixa").remove(0);
    assert!(!item.tem_duvida());
    let digitado = lancamento(&mut b.banco, casa, corrente, -5000, "2026-12-12").id;
    // a lista antiga ainda diz "sem duvida": o lote confere de novo e nao grava
    assert_eq!(b.banco.confirmar_itens(&[item.id]), Err(Erro::TemDuvida));
    assert_eq!(b.banco.saldo(corrente, None), Ok(c(-5000)));
    assert_eq!(
        b.banco.caixa(casa).expect("caixa")[0].candidatos,
        [digitado]
    );
    b.banco.casar_item(item.id, digitado).expect("casar");
    assert_eq!(b.banco.saldo(corrente, None), Ok(c(-5000)));
}

#[test]
fn numero_do_banco_reaproveitado_no_outro_mes_nao_some_com_a_compra() {
    let mut b = bancada();
    let casa = espaco(&mut b.banco, "Casa").id;
    let corrente = conta(&mut b.banco, casa, "Corrente").id;
    let novembro = [linha("2026-11-05", -1000, "PADARIA", Some("1"))];
    let dezembro = [linha("2026-12-05", -50_000, "GELADEIRA", Some("1"))];
    assert_eq!(importar_ofx(&mut b, casa, corrente, &novembro), (1, 0, 0));
    let da_padaria = b.banco.caixa(casa).expect("caixa")[0].id;
    b.banco.confirmar_itens(&[da_padaria]).expect("novembro");
    assert_eq!(importar_ofx(&mut b, casa, corrente, &dezembro), (1, 0, 0));
    let caixa = b.banco.caixa(casa).expect("caixa");
    assert!(!caixa[0].tem_duvida());
    let lancado = b
        .banco
        .confirmar_itens(&[caixa[0].id])
        .expect("dezembro")
        .remove(0);
    assert_eq!(lancado.fitid.as_deref(), Some("1#2"));
    // os dois arquivos de novo: nada novo
    for linhas in [&novembro, &dezembro] {
        assert_eq!(importar_ofx(&mut b, casa, corrente, linhas), (0, 1, 0));
    }
    assert_eq!(b.banco.saldo(corrente, None), Ok(c(-51_000)));
}

#[test]
fn a_linha_que_o_banco_mandou_de_novo_com_outro_valor_pede_decisao() {
    let mut b = bancada();
    let casa = espaco(&mut b.banco, "Casa").id;
    let corrente = conta(&mut b.banco, casa, "Corrente").id;
    let hotel = |centavos: i64, dia: &str, texto: &str| [linha(dia, centavos, texto, Some("H"))];
    let importar = |b: &mut comum::Bancada, l: &[Linha]| {
        assert_eq!(importar_ofx(b, casa, corrente, l), (1, 0, 0));
        let caixa = b.banco.caixa(casa).expect("caixa");
        let valor = l[0].valor;
        caixa.into_iter().find(|i| i.valor == valor).expect("item")
    };
    let reserva = importar(&mut b, &hotel(-10_000, "2026-12-10", "Hotel"));
    assert_eq!(reserva.outro_valor, None);
    b.banco.confirmar_itens(&[reserva.id]).expect("confirmar");
    let final_ = importar(&mut b, &hotel(-10_500, "2026-12-13", "HOTEL"));
    assert_eq!(
        final_.outro_valor,
        Some((comum::dia("2026-12-10"), c(-10_000)))
    );
    assert_eq!(b.banco.confirmar_itens(&[final_.id]), Err(Erro::TemDuvida));
    // o mesmo valor com outro texto em outro dia, ou o mesmo texto em outro dia, tambem pode ser ela
    let mudou_o_texto = importar(&mut b, &hotel(-10_500, "2026-12-14", "Hotel Centro"));
    assert!(mudou_o_texto.outro_valor.is_some());
    b.banco
        .descartar_item(mudou_o_texto.id)
        .expect("e' a mesma");
    // outro texto e outro valor, ou mais de 3 dias depois: e' outra compra
    let bar = importar(&mut b, &hotel(-300, "2026-12-13", "Bar"));
    assert_eq!(bar.outro_valor, None);
    let depois = importar(&mut b, &hotel(-400, "2026-12-18", "Hotel"));
    assert_eq!(depois.outro_valor, None);
    // sozinho, com a decisao de quem usa, entra
    assert!(b
        .banco
        .confirmar_item(final_.id, Default::default())
        .is_ok());
}

#[test]
fn a_mesma_compra_no_dia_seguinte_com_o_numero_repetido_aparece_e_pergunta() {
    let mut b = bancada();
    let casa = espaco(&mut b.banco, "Casa").id;
    let corrente = conta(&mut b.banco, casa, "Corrente").id;
    let cafe = |dia: &str| [linha(dia, -500, "CAFE", Some("F1"))];
    assert_eq!(
        importar_ofx(&mut b, casa, corrente, &cafe("2026-12-01")),
        (1, 0, 0)
    );
    let primeiro = b.banco.caixa(casa).expect("caixa")[0].id;
    b.banco.confirmar_itens(&[primeiro]).expect("primeiro");
    assert_eq!(
        importar_ofx(&mut b, casa, corrente, &cafe("2026-12-02")),
        (1, 0, 0)
    );
    let segundo = b.banco.caixa(casa).expect("caixa").remove(0);
    assert_eq!(
        segundo.outro_valor,
        Some((comum::dia("2026-12-01"), c(-500)))
    );
    // decidido, o mesmo arquivo nao pergunta de novo
    b.banco.descartar_item(segundo.id).expect("descartar");
    assert_eq!(
        importar_ofx(&mut b, casa, corrente, &cafe("2026-12-02")),
        (0, 1, 0)
    );
}

#[test]
fn so_a_linha_que_chegou_depois_pergunta_se_e_a_mesma() {
    let mut b = bancada();
    let casa = espaco(&mut b.banco, "Casa").id;
    let corrente = conta(&mut b.banco, casa, "Corrente").id;
    for dia in ["2026-12-01", "2026-12-02", "2026-12-03"] {
        let cafe = [linha(dia, -500, "CAFE", Some("F1"))];
        assert_eq!(importar_ofx(&mut b, casa, corrente, &cafe), (1, 0, 0));
    }
    // o dia da linha e o dia da que ela pergunta, na ordem de chegada
    let perguntas = |b: &comum::Bancada| {
        let mut caixa = b.banco.caixa(casa).expect("caixa");
        caixa.sort_by_key(|i| i.data);
        caixa
            .into_iter()
            .map(|i| (i.id, i.outro_valor.map(|(dia, _)| dia.to_string())))
            .collect::<Vec<_>>()
    };
    let todas = perguntas(&b);
    let de = |lista: &[(fin_core::tipos::Id, Option<String>)]| {
        lista.iter().map(|(_, d)| d.clone()).collect::<Vec<_>>()
    };
    assert_eq!(
        de(&todas),
        [
            None,
            Some("2026-12-01".to_string()),
            Some("2026-12-02".to_string())
        ]
    );
    // descartadas as de antes, a que sobrou nao manda descartar a unica que resta
    b.banco.descartar_item(todas[0].0).expect("primeira");
    b.banco.descartar_item(todas[1].0).expect("segunda");
    assert_eq!(de(&perguntas(&b)), [None]);
}

#[test]
fn a_linha_repetida_pergunta_pela_ja_lancada_qualquer_que_seja_a_ordem_dos_numeros() {
    let mut b = bancada();
    let casa = espaco(&mut b.banco, "Casa").id;
    let corrente = conta(&mut b.banco, casa, "Corrente").id;
    let a = linha("2026-12-01", -500, "CAFE", Some("X"));
    let livro = |dia: &str| linha(dia, -9000, "LIVRO", Some("X"));
    let entradas = [vec![a.clone()], vec![livro("2026-12-01"), a]];
    for (linhas, repetidas) in entradas.iter().zip([0, 1]) {
        let feita = importar_ofx(&mut b, casa, corrente, linhas);
        assert_eq!(feita, (1, repetidas, 0));
    }
    let do_livro = |b: &comum::Bancada| {
        let caixa = b.banco.caixa(casa).expect("caixa");
        caixa
            .into_iter()
            .find(|i| i.valor == c(-9000))
            .expect("livro")
    };
    let primeiro = do_livro(&b).id;
    b.banco
        .confirmar_item(primeiro, Default::default())
        .expect("confirmar");
    assert_eq!(
        importar_ofx(&mut b, casa, corrente, &[livro("2026-12-02")]),
        (1, 0, 0)
    );
    assert_eq!(
        do_livro(&b).outro_valor,
        Some((comum::dia("2026-12-01"), c(-9000)))
    );
}

#[test]
fn a_linha_de_um_lancamento_que_veio_pronto_de_outro_aparelho_pergunta() {
    let mut origem = bancada();
    let casa = espaco(&mut origem.banco, "Casa").id;
    let corrente = conta(&mut origem.banco, casa, "Corrente").id;
    let cafe = |dia: &str| [linha(dia, -500, "CAFE", Some("F1"))];
    importar_ofx(&mut origem, casa, corrente, &cafe("2026-12-01"));
    let item = origem.banco.caixa(casa).expect("caixa")[0].id;
    origem.banco.confirmar_itens(&[item]).expect("confirmar");
    let mut destino = bancada();
    let operacoes = origem.banco.operacoes().expect("operacoes");
    destino.banco.receber(&operacoes).expect("receber");
    let chegou = importar_ofx(&mut destino, casa, corrente, &cafe("2026-12-02"));
    assert_eq!(chegou, (1, 0, 0));
    assert_eq!(
        destino.banco.caixa(casa).expect("caixa")[0].outro_valor,
        Some((comum::dia("2026-12-01"), c(-500)))
    );
}

#[test]
fn a_linha_de_uma_transferencia_que_veio_pronta_de_outro_aparelho_pergunta_dos_dois_lados() {
    let mut origem = bancada();
    let casa = espaco(&mut origem.banco, "Casa").id;
    let corrente = conta(&mut origem.banco, casa, "Corrente").id;
    let carteira = conta(&mut origem.banco, casa, "Carteira").id;
    let saida = |dia: &str| [linha(dia, -500, "PIX", Some("T2"))];
    let entrada = |dia: &str| [linha(dia, 500, "PIX", Some("T1"))];
    importar_ofx(&mut origem, casa, corrente, &saida("2026-12-01"));
    importar_ofx(&mut origem, casa, carteira, &entrada("2026-12-01"));
    let item = |b: &comum::Bancada, conta| {
        let caixa = b.banco.caixa(casa).expect("caixa");
        caixa.into_iter().find(|i| i.conta == conta).expect("item")
    };
    let da_saida = item(&origem, corrente).id;
    origem
        .banco
        .transferir_item(da_saida, carteira, None, None)
        .expect("transferir");
    let feita = origem
        .banco
        .transferencias(casa, comum::dia("2026-12-01"), comum::dia("2026-12-01"))
        .expect("lista")
        .remove(0);
    let da_entrada = item(&origem, carteira).id;
    origem
        .banco
        .casar_transferencia(da_entrada, feita.id)
        .expect("o outro lado");
    let operacoes = origem.banco.operacoes().expect("operacoes");
    let mut destino = bancada();
    destino.banco.receber(&operacoes).expect("receber");
    for (conta, linhas, valor) in [
        (corrente, saida("2026-12-02"), -500),
        (carteira, entrada("2026-12-02"), 500),
    ] {
        assert_eq!(importar_ofx(&mut destino, casa, conta, &linhas), (1, 0, 0));
        assert_eq!(
            item(&destino, conta).outro_valor,
            Some((comum::dia("2026-12-01"), c(valor)))
        );
    }
}

#[test]
fn a_conta_com_linha_a_confirmar_nao_se_exclui() {
    let mut b = bancada();
    let casa = espaco(&mut b.banco, "Casa").id;
    let banco_x = conta(&mut b.banco, casa, "Banco X").id;
    b.banco
        .importar(casa, banco_x, Formato::Ofx, ARQUIVO, &extrato()[..1], &[])
        .expect("importar");
    // excluida, a linha ficava na caixa sem conta, e o lote inteiro era recusado por causa dela
    assert_eq!(
        b.banco.excluir::<Conta>(banco_x).map(|_| ()),
        Err(Erro::EmUso)
    );
    // decidida a linha, a conta sai (a descartada nao segura)
    let item = b.banco.caixa(casa).expect("caixa")[0].id;
    b.banco.descartar_item(item).expect("descartar");
    assert!(b.banco.excluir::<Conta>(banco_x).is_ok());
    // com a conta fora, desfazer o descarte devolveria a linha sem conta
    assert_eq!(b.banco.desfazer_descarte(item), Err(Erro::Referencia));
    b.banco.restaurar::<Conta>(banco_x).expect("restaurar");
    assert_eq!(b.banco.desfazer_descarte(item), Ok(()));
}

/// O outro aparelho nao sabe da linha que espera aqui: a exclusao dele chega e vale. A linha fica, sem conta, e so' se
/// descarta.
#[test]
fn a_linha_cuja_conta_foi_excluida_noutro_aparelho_so_se_descarta() {
    let (mut aqui, mut la) = (bancada(), bancada());
    let casa = espaco(&mut aqui.banco, "Casa").id;
    let banco_x = conta(&mut aqui.banco, casa, "Banco X").id;
    let banco_y = conta(&mut aqui.banco, casa, "Banco Y").id;
    la.banco
        .receber(&aqui.banco.operacoes().expect("operacoes"))
        .expect("receber la'");
    la.banco.excluir::<Conta>(banco_x).expect("excluir la'");
    let saida = [linha("2026-12-10", -1000, "PIX", None)];
    let entrada = [linha("2026-12-10", 1000, "PIX", None)];
    for (conta, linhas) in [(banco_x, &saida), (banco_y, &entrada)] {
        aqui.banco
            .importar(casa, conta, Formato::Ofx, ARQUIVO, linhas, &[])
            .expect("importar");
    }
    aqui.banco
        .receber(&la.banco.operacoes().expect("operacoes de la'"))
        .expect("receber aqui");

    let caixa = aqui.banco.caixa(casa).expect("caixa");
    let da_conta = |id| caixa.iter().find(|i| i.conta == id).expect("item").id;
    let (orfa, outra) = (da_conta(banco_x), da_conta(banco_y));
    // nenhuma das duas e' oferecida como o outro lado: a boa entra no lote
    assert!(caixa.iter().all(|i| i.pares.is_empty()), "{caixa:?}");
    assert_eq!(
        aqui.banco
            .confirmar_item(orfa, CamposLancamento::default())
            .map(|_| ()),
        Err(Erro::Referencia)
    );
    assert_eq!(
        aqui.banco.parear_itens(orfa, outra).map(|_| ()),
        Err(Erro::Referencia)
    );
    aqui.banco.descartar_item(orfa).expect("descartar");
    assert_eq!(aqui.banco.caixa(casa).expect("caixa").len(), 1);
}
