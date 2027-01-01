// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! O aviso do aplicativo do banco vira item da caixa: so' de aplicativo ligado, uma vez so', sem identidade de
//! extrato; o extrato que chega depois casa com o confirmado ou toma o lugar do pendente. Avisos FICTICIOS.

mod comum;

use comum::{bancada, c, conta, dia, espaco, id_que_nao_existe, lancamento};
use fin_core::tipos::{CamposLancamento, Id, Instante, Invalido, Lancamento};
use fin_core::{Aviso, Erro, Formato, ResumoDosAvisos};
use fin_importa::Linha;

const PACOTE: &str = "com.exemplo.banco";

fn aviso(chave: &str, data: &str, texto: &str) -> Aviso {
    Aviso {
        pacote: PACOTE.to_string(),
        chave: chave.to_string(),
        quando: Instante::de_ms(1_797_000_000_000),
        data: dia(data),
        titulo: "Compra aprovada".to_string(),
        texto: texto.to_string(),
    }
}

fn resumo(novos: u32, repetidos: u32, sem_fonte: u32, nao_lidos: u32) -> ResumoDosAvisos {
    ResumoDosAvisos {
        novos,
        repetidos,
        sem_fonte,
        nao_lidos,
    }
}

fn linha(data: &str, centavos: i64, descricao: &str, fitid: &str) -> Linha {
    Linha {
        data: dia(data),
        valor: c(centavos),
        descricao: descricao.to_string(),
        fitid: Some(fitid.to_string()),
        numero: None,
    }
}

fn importar(
    banco: &mut fin_core::banco::Banco,
    espaco: Id,
    conta: Id,
    arquivo: &[u8],
    linhas: &[Linha],
) -> fin_core::Importacao {
    banco
        .importar(espaco, conta, Formato::Ofx, arquivo, linhas, &[])
        .expect("importar")
}

#[test]
fn so_aplicativo_ligado_vira_item_uma_vez_so() {
    let mut b = bancada();
    let casa = espaco(&mut b.banco, "Casa");
    let corrente = conta(&mut b.banco, casa.id, "Corrente");
    let padaria = aviso("k1", "2026-12-10", "Compra de R$ 12,90 em PADARIA EXEMPLO");

    // sem fonte: nada entra
    assert_eq!(
        b.banco.receber_avisos(std::slice::from_ref(&padaria)),
        Ok(resumo(0, 0, 1, 0))
    );
    // desligada: nada entra, a conta fica guardada
    b.banco
        .guardar_fonte(PACOTE, corrente.id, "Banco Exemplo", false)
        .expect("guardar");
    assert_eq!(
        b.banco.receber_avisos(std::slice::from_ref(&padaria)),
        Ok(resumo(0, 0, 1, 0))
    );
    assert_eq!(b.banco.itens_na_caixa(casa.id), Ok(0));

    let ligada = b
        .banco
        .guardar_fonte(PACOTE, corrente.id, "Banco Exemplo", true)
        .expect("ligar");
    assert_eq!(
        (ligada.conta, ligada.espaco, ligada.ligada),
        (corrente.id, casa.id, true)
    );
    let propaganda = Aviso {
        titulo: "Oferta".into(),
        ..aviso("k2", "2026-12-10", "Empréstimo de até R$ 5.000,00")
    };
    let grande = aviso(
        "k3",
        "2026-12-10",
        &"x".repeat(fin_core::TEXTO_DO_AVISO_MAXIMO + 1),
    );
    assert_eq!(
        b.banco
            .receber_avisos(&[padaria.clone(), propaganda, grande, padaria.clone()]),
        Ok(resumo(1, 1, 0, 2))
    );
    // o mesmo aviso em outro lote: repetido
    assert_eq!(
        b.banco.receber_avisos(std::slice::from_ref(&padaria)),
        Ok(resumo(0, 1, 0, 0))
    );
    let itens = b.banco.caixa(casa.id).expect("caixa");
    assert_eq!(itens.len(), 1);
    let item = &itens[0];
    assert_eq!(
        (item.conta, item.valor, item.data, item.descricao.as_str()),
        (corrente.id, c(-1290), dia("2026-12-10"), "PADARIA EXEMPLO")
    );
    assert!(item.captura.is_some() && item.importacao.is_none());
}

#[test]
fn dois_cafes_iguais_no_mesmo_dia_sao_dois_itens() {
    let mut b = bancada();
    let casa = espaco(&mut b.banco, "Casa");
    let corrente = conta(&mut b.banco, casa.id, "Corrente");
    b.banco
        .guardar_fonte(PACOTE, corrente.id, "Banco Exemplo", true)
        .expect("ligar");
    let texto = "Compra de R$ 6,00 em CAFE EXEMPLO";
    assert_eq!(
        b.banco.receber_avisos(&[
            aviso("k1", "2026-12-10", texto),
            aviso("k2", "2026-12-10", texto)
        ]),
        Ok(resumo(2, 0, 0, 0))
    );
    assert_eq!(b.banco.itens_na_caixa(casa.id), Ok(2));
}

#[test]
fn confirmado_nasce_sem_identidade_e_o_extrato_casa_com_ele() {
    let mut b = bancada();
    let casa = espaco(&mut b.banco, "Casa");
    let corrente = conta(&mut b.banco, casa.id, "Corrente");
    b.banco
        .guardar_fonte(PACOTE, corrente.id, "Banco Exemplo", true)
        .expect("ligar");
    b.banco
        .receber_avisos(&[aviso(
            "k1",
            "2026-12-10",
            "Compra de R$ 45,00 em MERCADO EXEMPLO",
        )])
        .expect("receber");
    let item = b.banco.caixa(casa.id).expect("caixa").remove(0);
    let confirmado: Lancamento = b
        .banco
        .confirmar_item(item.id, CamposLancamento::default())
        .expect("confirmar");
    assert_eq!(
        (confirmado.fitid.as_deref(), confirmado.chave.as_deref()),
        (None, None)
    );

    // o extrato do mesmo gasto, dois dias depois: oferece "ja' lancado?" e casa; fica um lancamento so'
    let feita = importar(
        &mut b.banco,
        casa.id,
        corrente.id,
        b"<OFX>1</OFX>",
        &[linha("2026-12-12", -4500, "MERCADO EXEMPLO SA", "F1")],
    );
    assert_eq!((feita.novas, feita.substituidas), (1, 0));
    let do_extrato = b.banco.caixa(casa.id).expect("caixa").remove(0);
    assert_eq!(do_extrato.candidatos, vec![confirmado.id]);
    let casado = b
        .banco
        .casar_item(do_extrato.id, confirmado.id)
        .expect("casar");
    assert_eq!(casado.fitid.as_deref(), Some("F1"));
    assert_eq!(b.banco.itens_na_caixa(casa.id), Ok(0));
}

#[test]
fn aviso_casado_com_digitado_deixa_o_digitado_como_esta() {
    let mut b = bancada();
    let casa = espaco(&mut b.banco, "Casa");
    let corrente = conta(&mut b.banco, casa.id, "Corrente");
    let digitado = lancamento(&mut b.banco, casa.id, corrente.id, -2000, "2026-12-09");
    b.banco
        .guardar_fonte(PACOTE, corrente.id, "Banco Exemplo", true)
        .expect("ligar");
    b.banco
        .receber_avisos(&[aviso(
            "k1",
            "2026-12-10",
            "Compra de R$ 20,00 em LOJA EXEMPLO",
        )])
        .expect("receber");
    let item = b.banco.caixa(casa.id).expect("caixa").remove(0);
    assert_eq!(item.candidatos, vec![digitado.id]);
    let casado = b.banco.casar_item(item.id, digitado.id).expect("casar");
    assert_eq!(casado, digitado);
    assert_eq!(b.banco.itens_na_caixa(casa.id), Ok(0));
}

#[test]
fn extrato_toma_o_lugar_do_aviso_pendente_do_mesmo_gasto() {
    let mut b = bancada();
    let casa = espaco(&mut b.banco, "Casa");
    let corrente = conta(&mut b.banco, casa.id, "Corrente");
    let outra = conta(&mut b.banco, casa.id, "Outra");
    b.banco
        .guardar_fonte(PACOTE, corrente.id, "Banco Exemplo", true)
        .expect("ligar");
    let cafe = "Compra de R$ 6,00 em CAFE EXEMPLO";
    b.banco
        .receber_avisos(&[
            aviso("k1", "2026-12-10", cafe),
            aviso("k2", "2026-12-10", cafe),
            aviso("k3", "2026-12-01", "Compra de R$ 30,00 em LOJA LONGE"),
            aviso("k4", "2026-12-10", "Compra de R$ 99,00 em OUTRO VALOR"),
        ])
        .expect("receber");
    // outra conta com o mesmo valor: nao mexe nos avisos da corrente
    let na_outra = importar(
        &mut b.banco,
        casa.id,
        outra.id,
        b"<OFX>outra</OFX>",
        &[linha("2026-12-10", -600, "CAFE", "O1")],
    );
    assert_eq!(na_outra.substituidas, 0);
    // dois cafes no extrato: os dois avisos saem; o de 30 a 9 dias e o de outro valor ficam
    let feita = importar(
        &mut b.banco,
        casa.id,
        corrente.id,
        b"<OFX>corrente</OFX>",
        &[
            linha("2026-12-11", -600, "CAFE EXEMPLO", "C1"),
            linha("2026-12-11", -600, "CAFE EXEMPLO", "C2"),
            linha("2026-12-10", -3000, "LOJA LONGE", "C3"),
        ],
    );
    assert_eq!((feita.novas, feita.substituidas), (3, 2));
    let mut pendentes: Vec<(Id, i64, bool)> = b
        .banco
        .caixa(casa.id)
        .expect("caixa")
        .into_iter()
        .map(|i| (i.conta, i.valor.centavos(), i.captura.is_some()))
        .collect();
    pendentes.sort_by_key(|p| (p.1, p.2));
    assert_eq!(
        pendentes,
        vec![
            (corrente.id, -9900, true),
            (corrente.id, -3000, false),
            (corrente.id, -3000, true),
            (corrente.id, -600, false),
            (corrente.id, -600, false),
            (outra.id, -600, false),
        ]
    );
    // o resumo guardado tambem diz
    let guardada = b
        .banco
        .importacoes_do_arquivo(casa.id, b"<OFX>corrente</OFX>")
        .expect("importacoes");
    assert_eq!(guardada[0].substituidas, 2);
}

#[test]
fn fonte_recusa_pacote_estranho_e_conta_que_nao_existe_e_troca_a_conta() {
    let mut b = bancada();
    let casa = espaco(&mut b.banco, "Casa");
    let corrente = conta(&mut b.banco, casa.id, "Corrente");
    let cartao = conta(&mut b.banco, casa.id, "Cartao");
    for ruim in [
        "",
        "com exemplo",
        "com/exemplo",
        &"a".repeat(fin_core::PACOTE_MAXIMO + 1),
    ] {
        assert_eq!(
            b.banco.guardar_fonte(ruim, corrente.id, "Banco", true),
            Err(Erro::Invalido(Invalido::Texto)),
            "{ruim}"
        );
    }
    assert_eq!(
        b.banco.guardar_fonte(PACOTE, corrente.id, " ", true),
        Err(Erro::Invalido(Invalido::Incompleto))
    );
    assert_eq!(
        b.banco
            .guardar_fonte(PACOTE, id_que_nao_existe(), "Banco", true),
        Err(Erro::Referencia)
    );
    let antes = b.banco.marca().expect("marca");
    b.banco
        .guardar_fonte(PACOTE, corrente.id, "Banco", true)
        .expect("guardar");
    let depois = b.banco.marca().expect("marca");
    assert_ne!(antes, depois);
    b.banco
        .guardar_fonte(PACOTE, cartao.id, "Banco", true)
        .expect("trocar");
    assert_ne!(b.banco.marca().expect("marca"), depois);
    let fontes = b.banco.fontes_de_captura().expect("fontes");
    assert_eq!(fontes.len(), 1);
    assert_eq!(fontes[0].conta, cartao.id);
    // o aviso cai na conta nova, e muda a marca
    let antes = b.banco.marca().expect("marca");
    b.banco
        .receber_avisos(&[aviso("k1", "2026-12-10", "Compra de R$ 1,00 em LOJA")])
        .expect("receber");
    assert_ne!(b.banco.marca().expect("marca"), antes);
    assert_eq!(b.banco.caixa(casa.id).expect("caixa")[0].conta, cartao.id);
}

#[test]
fn conta_excluida_depois_de_ligar_nao_recebe() {
    let mut b = bancada();
    let casa = espaco(&mut b.banco, "Casa");
    let corrente = conta(&mut b.banco, casa.id, "Corrente");
    b.banco
        .guardar_fonte(PACOTE, corrente.id, "Banco", true)
        .expect("ligar");
    b.banco
        .excluir::<fin_core::tipos::Conta>(corrente.id)
        .expect("excluir");
    assert_eq!(
        b.banco
            .receber_avisos(&[aviso("k1", "2026-12-10", "Compra de R$ 1,00 em LOJA")]),
        Ok(resumo(0, 0, 1, 0))
    );
}

#[test]
fn mesmo_texto_e_mesma_chave_em_outro_momento_e_outra_compra() {
    // Muitos aplicativos usam a mesma chave para todo aviso: o momento separa duas compras iguais; o mesmo aviso
    // reposto em ate' um minuto e' o mesmo.
    let mut b = bancada();
    let casa = espaco(&mut b.banco, "Casa");
    let corrente = conta(&mut b.banco, casa.id, "Corrente");
    b.banco
        .guardar_fonte(PACOTE, corrente.id, "Banco Exemplo", true)
        .expect("ligar");
    let cafe = aviso(
        "sempre-a-mesma",
        "2026-12-10",
        "Compra de R$ 6,00 em CAFE EXEMPLO",
    );
    let em = |ms: i64| Aviso {
        quando: Instante::de_ms(1_797_000_000_000 + ms),
        ..cafe.clone()
    };
    assert_eq!(
        b.banco.receber_avisos(&[em(0), em(30_000), em(300_000)]),
        Ok(resumo(2, 1, 0, 0))
    );
    // o mesmo de novo em outro lote: repetido
    assert_eq!(
        b.banco.receber_avisos(&[em(300_000)]),
        Ok(resumo(0, 1, 0, 0))
    );
    assert_eq!(b.banco.itens_na_caixa(casa.id), Ok(2));
}

#[test]
fn debug_do_aviso_mostra_so_o_pacote_e_o_dia() {
    let mut a = aviso(
        "chave-secreta",
        "2026-12-10",
        "Pix recebido de FULANO DE TAL R$ 9,99",
    );
    a.titulo = "Titulo com nome".to_string();
    let visto = format!("{a:?}");
    assert!(visto.contains(PACOTE), "{visto}");
    assert!(visto.contains("2026"), "{visto}");
    for escondido in ["FULANO", "9,99", "chave-secreta", "Titulo com nome"] {
        assert!(!visto.contains(escondido), "{escondido} em {visto}");
    }
}

#[test]
fn ligar_na_conta_excluida_e_recusado() {
    let mut b = bancada();
    let casa = espaco(&mut b.banco, "Casa");
    let corrente = conta(&mut b.banco, casa.id, "Corrente");
    b.banco
        .excluir::<fin_core::tipos::Conta>(corrente.id)
        .expect("excluir");
    assert_eq!(
        b.banco.guardar_fonte(PACOTE, corrente.id, "Banco", true),
        Err(Erro::Referencia)
    );
    assert!(b.banco.fontes_de_captura().expect("fontes").is_empty());
}

#[test]
fn titulo_ou_texto_acima_do_maximo_nao_e_lido_e_no_maximo_e() {
    let mut b = bancada();
    let casa = espaco(&mut b.banco, "Casa");
    let corrente = conta(&mut b.banco, casa.id, "Corrente");
    b.banco
        .guardar_fonte(PACOTE, corrente.id, "Banco", true)
        .expect("ligar");
    let maximo = fin_core::TEXTO_DO_AVISO_MAXIMO;
    let compra = "Compra de R$ 1,00 em LOJA. ";
    // a compra vem no comeco: o leitor so' olha os primeiros `fin_importa::notificacao::AVISO_MAXIMO` bytes
    let texto_de = |tamanho: usize| format!("{compra}{}", "a".repeat(tamanho - compra.len()));
    let mut titulo_no_maximo = aviso("k1", "2026-12-10", compra);
    titulo_no_maximo.titulo = texto_de(maximo);
    let mut titulo_grande = aviso("k2", "2026-12-10", compra);
    titulo_grande.titulo = texto_de(maximo + 1);
    let texto_no_maximo = aviso("k3", "2026-12-10", &texto_de(maximo));
    let texto_grande = aviso("k4", "2026-12-10", &texto_de(maximo + 1));
    // um de cada vez: o resumo diz qual entrou e qual nao foi lido
    for (a, esperado) in [
        (titulo_no_maximo, resumo(1, 0, 0, 0)),
        (titulo_grande, resumo(0, 0, 0, 1)),
        (texto_no_maximo, resumo(1, 0, 0, 0)),
        (texto_grande, resumo(0, 0, 0, 1)),
    ] {
        let chave = a.chave.clone();
        assert_eq!(b.banco.receber_avisos(&[a]), Ok(esperado), "{chave}");
    }
}

#[test]
fn aviso_sem_loja_nem_titulo_ganha_a_descricao_padrao() {
    let mut b = bancada();
    let casa = espaco(&mut b.banco, "Casa");
    let corrente = conta(&mut b.banco, casa.id, "Corrente");
    b.banco
        .guardar_fonte(PACOTE, corrente.id, "Banco", true)
        .expect("ligar");
    let mut a = aviso("k1", "2026-12-10", "Compra aprovada R$ 1,00");
    a.titulo = String::new();
    assert_eq!(b.banco.receber_avisos(&[a]), Ok(resumo(1, 0, 0, 0)));
    assert_eq!(
        b.banco.caixa(casa.id).expect("caixa")[0].descricao,
        "Aviso do banco"
    );
}

const PADARIA: &str = "Compra de R$ 12,90 em PADARIA EXEMPLO";

/// Um aviso de R$ 12,90 em cada chave, do mesmo aplicativo, cada um num momento.
fn comprar(b: &mut comum::Bancada, pacote: &str, chaves: &[(&str, &str)]) {
    let avisos: Vec<Aviso> = chaves
        .iter()
        .map(|(chave, data)| Aviso {
            pacote: pacote.to_string(),
            ..aviso(chave, data, PADARIA)
        })
        .collect();
    let esperado = u32::try_from(chaves.len()).expect("poucos");
    assert_eq!(
        b.banco.receber_avisos(&avisos),
        Ok(resumo(esperado, 0, 0, 0))
    );
}

fn com_aplicativo() -> (comum::Bancada, Id, Id) {
    let mut b = bancada();
    let casa = espaco(&mut b.banco, "Casa").id;
    let corrente = conta(&mut b.banco, casa, "Corrente").id;
    b.banco
        .guardar_fonte(PACOTE, corrente, "Banco", true)
        .expect("fonte");
    (b, casa, corrente)
}

fn itens_do_aviso(b: &comum::Bancada, casa: Id) -> Vec<fin_core::ItemDaCaixa> {
    let caixa = b.banco.caixa(casa).expect("caixa");
    caixa.into_iter().filter(|i| i.captura.is_some()).collect()
}

#[test]
fn aviso_que_chega_depois_do_extrato_pendente_pergunta_se_e_o_mesmo_gasto() {
    let (mut b, casa, corrente) = com_aplicativo();
    let compra = [linha("2026-12-10", -1290, "PADARIA", "F1")];
    importar(&mut b.banco, casa, corrente, b"x", &compra);
    let do_extrato = b.banco.caixa(casa).expect("caixa")[0].id;
    comprar(&mut b, PACOTE, &[("k", "2026-12-11")]);

    let do_aviso = itens_do_aviso(&b, casa).remove(0);
    assert_eq!(do_aviso.no_extrato, [do_extrato]);
    assert!(do_aviso.candidatos.is_empty());
    assert!(do_aviso.tem_duvida());
    // a linha do extrato nao pergunta nada: e' ela que fica
    let caixa = b.banco.caixa(casa).expect("caixa");
    assert!(caixa.iter().any(|i| i.id == do_extrato && !i.tem_duvida()));
    // o lote com a duvida nao entra, nem a parte sem duvida
    assert_eq!(
        b.banco.confirmar_itens(&[do_extrato, do_aviso.id]),
        Err(Erro::TemDuvida)
    );
    assert_eq!(b.banco.saldo(corrente, None), Ok(c(0)));

    // trocados, ou com item que nao e' par, nao juntam
    for (aviso, extrato) in [
        (do_extrato, do_aviso.id),
        (do_aviso.id, do_aviso.id),
        (do_extrato, do_extrato),
    ] {
        assert_eq!(
            b.banco.juntar_ao_extrato(aviso, extrato),
            Err(Erro::NaoCasa)
        );
    }
    assert_eq!(b.banco.juntar_ao_extrato(do_aviso.id, do_extrato), Ok(()));
    assert_eq!(
        b.banco.juntar_ao_extrato(do_aviso.id, do_extrato),
        Err(Erro::NaoEncontrado)
    );
    b.banco.confirmar_itens(&[do_extrato]).expect("confirmar");
    assert_eq!(b.banco.saldo(corrente, None), Ok(c(-1290)));
    assert_eq!(b.banco.itens_na_caixa(casa), Ok(0));
}

#[test]
fn juntar_ao_extrato_so_com_a_mesma_conta_e_o_mesmo_valor() {
    let (mut b, casa, corrente) = com_aplicativo();
    let outra = conta(&mut b.banco, casa, "Outra").id;
    let centavo = [linha("2026-12-10", -1291, "PADARIA", "F1")];
    importar(&mut b.banco, casa, corrente, b"x", &centavo);
    let igual = [linha("2026-12-10", -1290, "PADARIA", "F1")];
    importar(&mut b.banco, casa, outra, b"y", &igual);
    let do_extrato: Vec<Id> = b
        .banco
        .caixa(casa)
        .expect("caixa")
        .iter()
        .map(|i| i.id)
        .collect();
    comprar(&mut b, PACOTE, &[("k", "2026-12-10")]);
    let do_aviso = itens_do_aviso(&b, casa).remove(0);
    assert!(do_aviso.no_extrato.is_empty());
    for item in do_extrato {
        assert_eq!(
            b.banco.juntar_ao_extrato(do_aviso.id, item),
            Err(Erro::NaoCasa)
        );
    }
}

#[test]
fn aviso_que_chega_depois_do_extrato_confirmado_casa_com_o_lancamento() {
    let (mut b, casa, corrente) = com_aplicativo();
    let compra = [linha("2026-12-10", -1290, "PADARIA", "F1")];
    importar(&mut b.banco, casa, corrente, b"x", &compra);
    let item = b.banco.caixa(casa).expect("caixa")[0].id;
    let lancado = b
        .banco
        .confirmar_item(item, Default::default())
        .expect("confirmar");
    comprar(&mut b, PACOTE, &[("k", "2026-12-10")]);
    let do_aviso = itens_do_aviso(&b, casa).remove(0);
    assert_eq!(do_aviso.candidatos, [lancado.id]);
    let casado = b.banco.casar_item(do_aviso.id, lancado.id).expect("casar");
    assert_eq!(casado, lancado, "a identidade do extrato fica");
    assert_eq!(b.banco.saldo(corrente, None), Ok(c(-1290)));

    // a segunda compra do mesmo valor: a que ja' teve aviso nao e' oferecida, nem aceita
    comprar(&mut b, PACOTE, &[("k2", "2026-12-10")]);
    let segundo = itens_do_aviso(&b, casa).remove(0);
    assert!(!segundo.tem_duvida(), "{segundo:?}");
    assert_eq!(
        b.banco.casar_item(segundo.id, lancado.id),
        Err(Erro::NaoCasa)
    );
}

#[test]
fn dois_avisos_do_mesmo_valor_nao_casam_com_o_mesmo_digitado() {
    let (mut b, casa, corrente) = com_aplicativo();
    let almoco = lancamento(&mut b.banco, casa, corrente, -1290, "2026-12-10").id;
    comprar(
        &mut b,
        PACOTE,
        &[("k1", "2026-12-10"), ("k2", "2026-12-10")],
    );
    let itens = itens_do_aviso(&b, casa);
    // o digitado e' oferecido a um so'
    let com: Vec<_> = itens.iter().filter(|i| i.tem_duvida()).collect();
    assert_eq!(com.len(), 1);
    assert_eq!(com[0].candidatos, [almoco]);
    b.banco.casar_item(com[0].id, almoco).expect("o primeiro");
    let outro = itens.iter().find(|i| !i.tem_duvida()).expect("o outro").id;
    assert_eq!(b.banco.casar_item(outro, almoco), Err(Erro::NaoCasa));
    b.banco.confirmar_itens(&[outro]).expect("confirmar");
    assert_eq!(b.banco.saldo(corrente, None), Ok(c(-2580)));

    // outro aplicativo avisando a mesma compra ainda casa com ela
    b.banco
        .guardar_fonte("com.exemplo.carteira", corrente, "Carteira", true)
        .expect("fonte");
    comprar(&mut b, "com.exemplo.carteira", &[("c", "2026-12-10")]);
    let da_carteira = itens_do_aviso(&b, casa).remove(0);
    assert_eq!(da_carteira.candidatos.len(), 2);
    assert!(da_carteira.candidatos.contains(&almoco));
    assert!(b.banco.casar_item(da_carteira.id, almoco).is_ok());
}

#[test]
fn dois_avisos_do_mesmo_valor_nao_casam_com_a_mesma_transferencia() {
    let (mut b, casa, corrente) = com_aplicativo();
    let reserva = conta(&mut b.banco, casa, "Reserva").id;
    let feita = comum::transferencia(&mut b.banco, casa, corrente, reserva, 1290, "2026-12-10").id;
    comprar(&mut b, PACOTE, &[("k1", "2026-12-10")]);
    let primeiro = itens_do_aviso(&b, casa).remove(0);
    assert_eq!(primeiro.transferencias, [feita]);
    b.banco
        .casar_transferencia(primeiro.id, feita)
        .expect("casar");
    comprar(&mut b, PACOTE, &[("k2", "2026-12-10")]);
    let segundo = itens_do_aviso(&b, casa).remove(0);
    assert!(!segundo.tem_duvida(), "{segundo:?}");
    assert_eq!(
        b.banco.casar_transferencia(segundo.id, feita),
        Err(Erro::NaoCasa)
    );
}

#[test]
fn a_linha_que_ja_substituiu_um_aviso_nao_e_oferecida_ao_da_compra_seguinte() {
    let (mut b, casa, corrente) = com_aplicativo();
    comprar(&mut b, PACOTE, &[("k1", "2026-12-10")]);
    let compra = [linha("2026-12-10", -1290, "PADARIA", "F1")];
    let feita = importar(&mut b.banco, casa, corrente, b"x", &compra);
    assert_eq!(feita.substituidas, 1);
    comprar(&mut b, PACOTE, &[("k2", "2026-12-10")]);
    let segundo = itens_do_aviso(&b, casa).remove(0);
    assert!(!segundo.tem_duvida(), "{segundo:?}");
}

#[test]
fn a_linha_mandada_de_novo_em_outro_dia_nao_toma_o_lugar_do_aviso_de_outra_compra() {
    let mut b = bancada();
    let casa = espaco(&mut b.banco, "Casa").id;
    let corrente = conta(&mut b.banco, casa, "Corrente").id;
    b.banco
        .guardar_fonte(PACOTE, corrente, "Banco Exemplo", true)
        .expect("ligar");
    let padaria = |dia: &str| [linha(dia, -1000, "PADARIA", "X")];
    importar(&mut b.banco, casa, corrente, b"a", &padaria("2026-12-01"));
    let primeira = b.banco.caixa(casa).expect("caixa")[0].id;
    b.banco.confirmar_itens(&[primeira]).expect("confirmar");
    b.banco
        .receber_avisos(&[aviso("k1", "2026-12-02", "Compra de R$ 10,00 em BANCA")])
        .expect("aviso");
    let de_novo = importar(&mut b.banco, casa, corrente, b"b", &padaria("2026-12-02"));
    assert_eq!((de_novo.novas, de_novo.substituidas), (1, 0));
    // a linha pergunta, e a segunda compra continua esperando a decisao
    assert_eq!(itens_do_aviso(&b, casa).len(), 1);
}

#[test]
fn os_avisos_saem_na_ordem_do_arquivo_sempre_os_mesmos() {
    let compra = "Compra de R$ 10,00 em BANCA";
    // a linha do dia 7 vem primeiro e fica com o aviso do dia 4; a do dia 4 fica com o do dia 1
    for _ in 0..8 {
        let mut b = bancada();
        let casa = espaco(&mut b.banco, "Casa").id;
        let corrente = conta(&mut b.banco, casa, "Corrente").id;
        b.banco
            .guardar_fonte(PACOTE, corrente, "Banco Exemplo", true)
            .expect("ligar");
        b.banco
            .receber_avisos(&[
                aviso("k1", "2026-12-01", compra),
                aviso("k4", "2026-12-04", compra),
            ])
            .expect("avisos");
        let feita = importar(
            &mut b.banco,
            casa,
            corrente,
            b"a",
            &[
                linha("2026-12-07", -1000, "BANCA", "1"),
                linha("2026-12-04", -1000, "BANCA", "2"),
            ],
        );
        assert_eq!(feita.substituidas, 2);
    }
}

#[test]
fn a_linha_que_o_outro_aparelho_casou_com_o_lancamento_do_aviso_pergunta_ao_voltar() {
    let mut b = bancada();
    let casa = espaco(&mut b.banco, "Casa").id;
    let corrente = conta(&mut b.banco, casa, "Corrente").id;
    b.banco
        .guardar_fonte(PACOTE, corrente, "Banco Exemplo", true)
        .expect("ligar");
    b.banco
        .receber_avisos(&[aviso("k1", "2026-12-01", "Compra de R$ 10,00 em BANCA")])
        .expect("aviso");
    let do_aviso = b.banco.caixa(casa).expect("caixa")[0].id;
    let lancado = b
        .banco
        .confirmar_itens(&[do_aviso])
        .expect("confirmar")
        .remove(0);
    let banca = |dia: &str| [linha(dia, -1000, "BANCA", "1")];

    let mut outro = bancada();
    let daqui = b.banco.operacoes().expect("operacoes");
    outro.banco.receber(&daqui).expect("receber");
    importar(&mut outro.banco, casa, corrente, b"a", &banca("2026-12-01"));
    let do_extrato = outro.banco.caixa(casa).expect("caixa")[0].id;
    outro
        .banco
        .casar_item(do_extrato, lancado.id)
        .expect("casar");
    let de_la = outro.banco.operacoes().expect("operacoes");
    b.banco.receber(&de_la).expect("receber");

    importar(&mut b.banco, casa, corrente, b"b", &banca("2026-12-02"));
    assert_eq!(
        b.banco.caixa(casa).expect("caixa")[0].outro_valor,
        Some((dia("2026-12-01"), c(-1000)))
    );
}
