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
        Err(Erro::Invalido(Invalido::Texto))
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
