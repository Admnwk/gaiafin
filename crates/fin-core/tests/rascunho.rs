// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Lancar numa linha: o que cada linha digitada vira.

mod comum;

use comum::{
    bancada, c, campos_da_categoria, campos_do_lancamento, categoria, conta, espaco, lancamento,
};
use fin_core::banco::Banco;
use fin_core::tipos::texto::DESCRICAO_MAXIMA;
use fin_core::tipos::{
    CamposCategoria, CamposConta, CamposLancamento, Categoria, Conta, Id, Lancamento, Natureza,
};
use fin_core::{Escolhido, Rascunho, ValorEmDuvida};

/// Uma casa com tres contas e cinco categorias, sem nenhum lancamento.
struct Casa {
    id: Id,
    carteira: Id,
    conta_azul: Id,
    poupanca: Id,
    mercado: Id,
    feira: Id,
    salario: Id,
    lazer: Id,
    contas_de_casa: Id,
}

fn casa(banco: &mut Banco) -> Casa {
    let id = espaco(banco, "Casa").id;
    let carteira = conta(banco, id, "Carteira").id;
    let conta_azul = conta(banco, id, "Conta azul").id;
    let poupanca = conta(banco, id, "Poupança").id;
    let mercado = categoria(banco, id, "Mercado", None).id;
    let feira = categoria(banco, id, "Feira", Some(mercado)).id;
    let salario: Categoria = banco
        .criar(id, campos_da_categoria("Salário", Natureza::Receita, None))
        .expect("categoria");
    let lazer = categoria(banco, id, "Lazer", None).id;
    let contas_de_casa = categoria(banco, id, "Contas de casa", None).id;
    Casa {
        id,
        carteira,
        conta_azul,
        poupanca,
        mercado,
        feira,
        salario: salario.id,
        lazer,
        contas_de_casa,
    }
}

/// O rascunho esperado: centavos (zero = sem valor), conta, categoria e descricao.
fn r(centavos: i64, conta: Option<Id>, categoria: Option<Id>, descricao: &str) -> Rascunho {
    Rascunho {
        valor: (centavos != 0).then(|| c(centavos)),
        duvida: None,
        conta,
        categoria,
        descricao: descricao.to_string(),
    }
}

/// O rascunho sem conta nem categoria em que o numero pode ser o valor: os centavos dele, a linha com ele escrito como
/// dinheiro e a descricao, em que ele continua.
fn em_duvida(centavos: i64, linha: &str, descricao: &str) -> Result<Rascunho, fin_core::Erro> {
    Ok(Rascunho {
        duvida: Some(ValorEmDuvida {
            valor: c(centavos),
            linha: linha.to_string(),
        }),
        ..r(0, None, None, descricao)
    })
}

fn lancar(
    banco: &mut Banco,
    espaco: Id,
    conta: Id,
    categoria: Option<Id>,
    descricao: &str,
) -> Lancamento {
    banco
        .criar(
            espaco,
            CamposLancamento {
                categoria: Some(categoria),
                descricao: Some(descricao.to_string()),
                ..campos_do_lancamento(conta, -1000, "2026-12-10")
            },
        )
        .expect("lancamento")
}

fn arquivar_conta(banco: &mut Banco, id: Id, arquivada: bool) {
    let _: Conta = banco
        .alterar(
            id,
            CamposConta {
                arquivada: Some(arquivada),
                ..Default::default()
            },
        )
        .expect("arquivar");
}

fn arquivar_categoria(banco: &mut Banco, id: Id) {
    let _: Categoria = banco
        .alterar(
            id,
            CamposCategoria {
                arquivada: Some(true),
                ..Default::default()
            },
        )
        .expect("arquivar");
}

#[test]
fn a_linha_vira_valor_conta_categoria_e_descricao() {
    let mut b = bancada();
    let k = casa(&mut b.banco);
    let le = |linha: &str| b.banco.interpretar(k.id, linha);
    let esperado = r(-8490, Some(k.carteira), Some(k.mercado), "mercado");
    assert_eq!(le("mercado 84,90 carteira"), Ok(esperado.clone()));
    assert_eq!(
        le("  Mercado   84,90\tCARTEIRA "),
        Ok(r(-8490, Some(k.carteira), Some(k.mercado), "Mercado"))
    );
    // a ordem das palavras nao muda o que e' entendido
    assert_eq!(le("84,90 carteira mercado"), Ok(esperado.clone()));
    assert_eq!(le("carteira mercado 84,90"), Ok(esperado.clone()));
    assert_eq!(le("84,90 mercado carteira"), Ok(esperado));
    // sem nada conhecido na linha, fica so' o que foi escrito
    assert_eq!(le("padaria 7,50"), Ok(r(-750, None, None, "padaria")));
    assert_eq!(le("padaria"), Ok(r(0, None, None, "padaria")));
    assert_eq!(le("84,90"), Ok(r(-8490, None, None, "")));
    assert_eq!(le(""), Ok(r(0, None, None, "")));
    assert_eq!(le("   "), Ok(r(0, None, None, "")));
    // nada foi gravado
    assert_eq!(
        b.banco.movimentos(k.id, &fin_core::Filtro::default()),
        Ok(vec![])
    );
}

#[test]
fn o_valor_e_a_ultima_palavra_de_valor_com_preferencia_para_a_que_tem_centavos() {
    let mut b = bancada();
    let k = casa(&mut b.banco);
    let le = |linha: &str| b.banco.interpretar(k.id, linha);
    let so = |centavos: i64, descricao: &str| Ok(r(centavos, None, None, descricao));
    assert_eq!(le("uber 99 23,50"), so(-2350, "uber 99"));
    assert_eq!(le("uber 23,50 99"), so(-2350, "uber 99"));
    assert_eq!(le("23,50 uber 99"), so(-2350, "uber 99"));
    assert_eq!(le("10,00 uber 23,50"), so(-2350, "10,00 uber"));
    // dois numeros sem centavos: nao da' para saber qual e' o valor
    assert_eq!(
        le("cinema 30 2"),
        em_duvida(-200, "cinema 30 2,00", "cinema 30 2")
    );
    assert_eq!(le("cinema 30"), so(-3000, "cinema"));
    // as formas de escrever o valor
    assert_eq!(le("84.90 padaria"), so(-8490, "padaria"));
    assert_eq!(le("1.234,56 aluguel"), so(-123_456, "aluguel"));
    assert_eq!(le("1.234 aluguel"), so(-123_400, "aluguel"));
    assert_eq!(le("padaria 12,5"), so(-1250, "padaria"));
    assert_eq!(le("R$ 12,50 padaria"), so(-1250, "padaria"));
    assert_eq!(le("padaria r$ 12,50"), so(-1250, "padaria"));
    assert_eq!(le("padaria R$12,50"), so(-1250, "padaria"));
    assert_eq!(le("padaria r$12,50"), so(-1250, "padaria"));
    assert_eq!(le("R$ 12,50"), so(-1250, ""));
    // o simbolo da moeda so' sai quando esta' antes do valor
    assert_eq!(le("12,50 R$ padaria"), so(-1250, "R$ padaria"));
    assert_eq!(le("R$ padaria"), so(0, "R$ padaria"));
    // o que nao e' valor fica na descricao
    assert_eq!(le("2026-12-14 padaria"), so(0, "2026-12-14 padaria"));
    assert_eq!(le("12/12 padaria"), so(0, "12/12 padaria"));
    assert_eq!(le("12,345 padaria"), so(0, "12,345 padaria"));
    assert_eq!(le("ap101 padaria"), so(0, "ap101 padaria"));
    assert_eq!(le("r10 padaria"), so(0, "r10 padaria"));
    // zero nao e' valor de lancamento, mas a palavra sai da descricao
    assert_eq!(le("padaria 0"), so(0, "padaria"));
    assert_eq!(le("padaria 0,00"), so(0, "padaria"));
}

#[test]
fn o_valor_sai_negativo_a_nao_ser_com_mais_ou_em_categoria_de_receita() {
    let mut b = bancada();
    let k = casa(&mut b.banco);
    let le = |linha: &str| b.banco.interpretar(k.id, linha);
    assert_eq!(le("padaria 12,50"), Ok(r(-1250, None, None, "padaria")));
    assert_eq!(le("padaria -12,50"), Ok(r(-1250, None, None, "padaria")));
    assert_eq!(le("+50 reembolso"), Ok(r(5000, None, None, "reembolso")));
    assert_eq!(le("reembolso +50,00"), Ok(r(5000, None, None, "reembolso")));
    assert_eq!(
        le("salario 5000"),
        Ok(r(500_000, None, Some(k.salario), "salario"))
    );
    assert_eq!(
        le("5.000,00 Salário"),
        Ok(r(500_000, None, Some(k.salario), "Salário"))
    );
    // o menos escrito vale mais que a natureza da categoria, e o mais tambem
    assert_eq!(
        le("salario -5000"),
        Ok(r(-500_000, None, Some(k.salario), "salario"))
    );
    assert_eq!(
        le("+10 mercado"),
        Ok(r(1000, None, Some(k.mercado), "mercado"))
    );
    assert_eq!(
        le("mercado 10"),
        Ok(r(-1000, None, Some(k.mercado), "mercado"))
    );
}

#[test]
fn o_nome_e_achado_inteiro_por_uma_palavra_ou_pelo_comeco() {
    let mut b = bancada();
    let k = casa(&mut b.banco);
    let le = |linha: &str| b.banco.interpretar(k.id, linha);
    // categoria: o nome, sem ligar para maiuscula e acento; o comeco precisa de quatro letras
    assert_eq!(
        le("MERCADO 10"),
        Ok(r(-1000, None, Some(k.mercado), "MERCADO"))
    );
    assert_eq!(le("merc 10"), Ok(r(-1000, None, Some(k.mercado), "merc")));
    assert_eq!(le("mer 10"), Ok(r(-1000, None, None, "mer")));
    assert_eq!(le("10 laze"), Ok(r(-1000, None, Some(k.lazer), "laze")));
    assert_eq!(
        le("supermercado 10"),
        Ok(r(-1000, None, None, "supermercado"))
    );
    assert_eq!(le("mercadao 10"), Ok(r(-1000, None, None, "mercadao")));
    // uma palavra do nome basta, mesmo curta; a palavra de ligacao nao
    assert_eq!(
        le("casa 50"),
        Ok(r(-5000, None, Some(k.contas_de_casa), "casa"))
    );
    assert_eq!(
        le("50 contas"),
        Ok(r(-5000, None, Some(k.contas_de_casa), "contas"))
    );
    assert_eq!(
        le("presente de natal 50"),
        Ok(r(-5000, None, None, "presente de natal"))
    );
    assert_eq!(le("de 50"), Ok(r(-5000, None, None, "de")));

    // conta depois do valor: o nome, uma palavra dele ou o comeco; a palavra sai da descricao
    assert_eq!(le("10 carteira"), Ok(r(-1000, Some(k.carteira), None, "")));
    assert_eq!(le("10 azul"), Ok(r(-1000, Some(k.conta_azul), None, "")));
    assert_eq!(le("10 conta"), Ok(r(-1000, Some(k.conta_azul), None, "")));
    assert_eq!(le("10 poup"), Ok(r(-1000, Some(k.poupanca), None, "")));
    assert_eq!(le("10 POUPANCA"), Ok(r(-1000, Some(k.poupanca), None, "")));
    assert_eq!(le("10 pou"), em_duvida(-1000, "10,00 pou", "10 pou"));
    assert_eq!(
        le("padaria 10 cart"),
        Ok(r(-1000, Some(k.carteira), None, "padaria"))
    );
    // conta antes do valor: so' o nome inteiro
    assert_eq!(le("carteira 10"), Ok(r(-1000, Some(k.carteira), None, "")));
    assert_eq!(le("poupança 10"), Ok(r(-1000, Some(k.poupanca), None, "")));
    assert_eq!(le("poup 10"), Ok(r(-1000, None, None, "poup")));
    assert_eq!(le("azul 10"), Ok(r(-1000, None, None, "azul")));
    // "conta" antes do valor nao escolhe a Conta azul; como comeco de "Contas", escolhe a categoria
    assert_eq!(
        le("conta de luz 120"),
        Ok(r(-12_000, None, Some(k.contas_de_casa), "conta de luz"))
    );
    assert_eq!(
        le("azul de luz 120"),
        Ok(r(-12_000, None, None, "azul de luz"))
    );
    // sem valor na linha, toda palavra conta como antes do valor
    assert_eq!(le("azul"), Ok(r(0, None, None, "azul")));
    assert_eq!(le("carteira"), Ok(r(0, Some(k.carteira), None, "")));
    // o simbolo da moeda antes do valor nao muda onde o valor esta'
    assert_eq!(le("azul R$ 10"), Ok(r(-1000, None, None, "azul")));
    assert_eq!(le("R$ 10 azul"), Ok(r(-1000, Some(k.conta_azul), None, "")));
    assert_eq!(
        le("padaria R$ 10 azul"),
        Ok(r(-1000, Some(k.conta_azul), None, "padaria"))
    );
}

#[test]
fn entre_varias_palavras_vale_a_mais_parecida_e_depois_a_primeira() {
    let mut b = bancada();
    let k = casa(&mut b.banco);
    let le = |linha: &str| b.banco.interpretar(k.id, linha);
    // "conta" e' uma palavra da Conta azul; "poupanca" e' o nome inteiro
    assert_eq!(
        le("10 conta poupanca"),
        Ok(r(-1000, Some(k.poupanca), None, "conta"))
    );
    assert_eq!(
        le("10 poupanca conta"),
        Ok(r(-1000, Some(k.poupanca), None, "conta"))
    );
    assert_eq!(
        le("10 poup azul"),
        Ok(r(-1000, Some(k.conta_azul), None, "poup"))
    );
    // igualmente parecidas: a primeira escrita
    assert_eq!(
        le("10 carteira poupanca"),
        Ok(r(-1000, Some(k.carteira), None, "poupanca"))
    );
    assert_eq!(
        le("10 poupanca carteira"),
        Ok(r(-1000, Some(k.poupanca), None, "carteira"))
    );
    assert_eq!(
        le("feira mercado 10"),
        Ok(r(-1000, None, Some(k.feira), "feira mercado"))
    );
    assert_eq!(
        le("mercado feira 10"),
        Ok(r(-1000, None, Some(k.mercado), "mercado feira"))
    );
    assert_eq!(
        le("merc feira 10"),
        Ok(r(-1000, None, Some(k.feira), "merc feira"))
    );
    assert_eq!(
        le("feira merc 10"),
        Ok(r(-1000, None, Some(k.feira), "feira merc"))
    );
}

#[test]
fn a_palavra_que_parece_conta_e_categoria_fica_com_a_mais_parecida() {
    let mut b = bancada();
    let banco = &mut b.banco;
    let casa = espaco(banco, "Casa").id;
    let conta_viagem = conta(banco, casa, "Viagem").id;
    let categoria_viagem = categoria(banco, casa, "Viagem", None).id;
    let casa_nova = conta(banco, casa, "Casa nova").id;
    let categoria_casa = categoria(banco, casa, "Casa", None).id;
    let conta_lazer = conta(banco, casa, "Lazer").id;
    let lazer_total = categoria(banco, casa, "Lazer total", None).id;
    let le = |linha: &str| banco.interpretar(casa, linha);
    // empate: e' categoria, e a palavra fica na descricao
    assert_eq!(
        le("10 viagem"),
        Ok(r(-1000, None, Some(categoria_viagem), "viagem"))
    );
    // nome inteiro da categoria contra palavra da conta
    assert_eq!(
        le("10 casa"),
        Ok(r(-1000, None, Some(categoria_casa), "casa"))
    );
    assert_eq!(le("10 nova"), Ok(r(-1000, Some(casa_nova), None, "")));
    // nome inteiro da conta contra palavra da categoria
    assert_eq!(le("10 lazer"), Ok(r(-1000, Some(conta_lazer), None, "")));
    assert_eq!(
        le("10 total"),
        Ok(r(-1000, None, Some(lazer_total), "total"))
    );
    // antes do valor a conta so' vale pelo nome inteiro: ai a palavra e' da categoria
    assert_eq!(
        le("nova casa 10"),
        Ok(r(-1000, None, Some(categoria_casa), "nova casa"))
    );
    assert_eq!(le("lazer 10"), Ok(r(-1000, Some(conta_lazer), None, "")));
    let _ = conta_viagem;
}

#[test]
fn entre_nomes_igualmente_parecidos_vale_o_usado_por_ultimo() {
    let mut b = bancada();
    let banco = &mut b.banco;
    let casa = espaco(banco, "Casa").id;
    let azul = conta(banco, casa, "Banco Azul").id;
    let verde = conta(banco, casa, "Banco Verde").id;
    let centro = categoria(banco, casa, "Mercado do centro", None).id;
    let bairro = categoria(banco, casa, "Mercado do bairro", None).id;
    // ninguem foi usado: o mais antigo
    assert_eq!(
        banco.interpretar(casa, "10 banco"),
        Ok(r(-1000, Some(azul), None, ""))
    );
    assert_eq!(
        banco.interpretar(casa, "mercado 10"),
        Ok(r(-1000, None, Some(centro), "mercado"))
    );

    lancar(banco, casa, verde, Some(bairro), "");
    assert_eq!(
        banco.interpretar(casa, "10 banco"),
        Ok(r(-1000, Some(verde), None, ""))
    );
    assert_eq!(
        banco.interpretar(casa, "mercado 10 banco"),
        Ok(r(-1000, Some(verde), Some(bairro), "mercado"))
    );
    let no_azul = lancar(banco, casa, azul, Some(centro), "");
    assert_eq!(
        banco.interpretar(casa, "mercado 10 banco"),
        Ok(r(-1000, Some(azul), Some(centro), "mercado"))
    );
    // lancamento excluido nao conta como uso
    banco.excluir::<Lancamento>(no_azul.id).expect("excluir");
    assert_eq!(
        banco.interpretar(casa, "mercado 10 banco"),
        Ok(r(-1000, Some(verde), Some(bairro), "mercado"))
    );
    // o mais parecido ganha do mais usado
    assert_eq!(
        banco.interpretar(casa, "10 azul"),
        Ok(r(-1000, Some(azul), None, ""))
    );
}

#[test]
fn o_nome_inteiro_ganha_de_um_nome_mais_usado_que_so_tem_a_palavra() {
    let mut b = bancada();
    let banco = &mut b.banco;
    let casa = espaco(banco, "Casa").id;
    let carteira = conta(banco, casa, "Carteira").id;
    // o menos parecido vem antes na lista e ja' foi usado
    let feira_livre = categoria(banco, casa, "Feira livre", None).id;
    let livre = categoria(banco, casa, "Livre", None).id;
    // o mais parecido vem antes na lista e nunca foi usado
    let azul = categoria(banco, casa, "Azul", None).id;
    let roupa_azul = categoria(banco, casa, "Roupa azul", None).id;
    lancar(banco, casa, carteira, Some(feira_livre), "");
    lancar(banco, casa, carteira, Some(roupa_azul), "");

    assert_eq!(
        banco.interpretar(casa, "livre 10"),
        Ok(r(-1000, Some(carteira), Some(livre), "livre"))
    );
    assert_eq!(
        banco.interpretar(casa, "azul 10"),
        Ok(r(-1000, Some(carteira), Some(azul), "azul"))
    );
}

#[test]
fn sem_categoria_na_linha_vale_a_do_ultimo_lancamento_com_a_mesma_descricao() {
    let mut b = bancada();
    let k = casa(&mut b.banco);
    let banco = &mut b.banco;
    lancar(banco, k.id, k.poupanca, Some(k.lazer), "Padaria do Zé");
    // o ultimo lancamento criado e' outro: a conta dele e' o habito
    lancar(banco, k.id, k.carteira, None, "Outra coisa");

    assert_eq!(
        banco.interpretar(k.id, "padaria do ze 7,50"),
        Ok(r(-750, Some(k.poupanca), Some(k.lazer), "padaria do ze"))
    );
    assert_eq!(
        banco.interpretar(k.id, "PADARIA  DO  ZÉ"),
        Ok(r(0, Some(k.poupanca), Some(k.lazer), "PADARIA DO ZÉ"))
    );
    // a descricao tem de ser a mesma inteira
    assert_eq!(
        banco.interpretar(k.id, "padaria 7,50"),
        Ok(r(-750, Some(k.carteira), None, "padaria"))
    );
    // a conta escrita vale mais que a lembrada
    assert_eq!(
        banco.interpretar(k.id, "padaria do ze 7,50 azul"),
        Ok(r(-750, Some(k.conta_azul), Some(k.lazer), "padaria do ze"))
    );
    // a categoria escrita dispensa a lembranca: a conta e' a do habito
    assert_eq!(
        banco.interpretar(k.id, "mercado 7,50"),
        Ok(r(-750, Some(k.carteira), Some(k.mercado), "mercado"))
    );

    // um lancamento mais novo com a mesma descricao passa a valer
    let novo = lancar(banco, k.id, k.conta_azul, Some(k.feira), "padaria do zé");
    assert_eq!(
        banco.interpretar(k.id, "padaria do ze 7,50"),
        Ok(r(-750, Some(k.conta_azul), Some(k.feira), "padaria do ze"))
    );
    banco.excluir::<Lancamento>(novo.id).expect("excluir");
    assert_eq!(
        banco.interpretar(k.id, "padaria do ze 7,50"),
        Ok(r(-750, Some(k.poupanca), Some(k.lazer), "padaria do ze"))
    );

    // categoria e conta arquivadas nao sao sugeridas: sobra o habito
    arquivar_categoria(banco, k.lazer);
    assert_eq!(
        banco.interpretar(k.id, "padaria do ze 7,50"),
        Ok(r(-750, Some(k.poupanca), None, "padaria do ze"))
    );
    arquivar_conta(banco, k.poupanca, true);
    assert_eq!(
        banco.interpretar(k.id, "padaria do ze 7,50"),
        Ok(r(-750, Some(k.carteira), None, "padaria do ze"))
    );
    // lembranca sem categoria ainda lembra a conta
    assert_eq!(
        banco.interpretar(k.id, "outra coisa 3"),
        Ok(r(-300, Some(k.carteira), None, "outra coisa"))
    );
}

#[test]
fn sem_conta_na_linha_vale_a_do_ultimo_lancamento() {
    let mut b = bancada();
    let k = casa(&mut b.banco);
    let banco = &mut b.banco;
    assert_eq!(
        banco.interpretar(k.id, "padaria 5"),
        Ok(r(-500, None, None, "padaria"))
    );
    lancamento(banco, k.id, k.conta_azul, -100, "2026-12-01");
    assert_eq!(
        banco.interpretar(k.id, "padaria 5"),
        Ok(r(-500, Some(k.conta_azul), None, "padaria"))
    );
    lancamento(banco, k.id, k.poupanca, -100, "2026-11-01");
    assert_eq!(
        banco.interpretar(k.id, "padaria 5"),
        Ok(r(-500, Some(k.poupanca), None, "padaria"))
    );
    assert_eq!(
        banco.interpretar(k.id, "padaria 5 carteira"),
        Ok(r(-500, Some(k.carteira), None, "padaria"))
    );
}

#[test]
fn arquivado_excluido_e_de_outro_espaco_nao_sao_achados() {
    let mut b = bancada();
    let k = casa(&mut b.banco);
    let banco = &mut b.banco;
    let praia = espaco(banco, "Praia").id;
    let conta_da_praia = conta(banco, praia, "Quiosque").id;
    let categoria_da_praia = categoria(banco, praia, "Sorvete", None).id;
    assert_eq!(
        banco.interpretar(k.id, "sorvete 10 quiosque"),
        em_duvida(-1000, "sorvete 10,00 quiosque", "sorvete 10 quiosque")
    );
    assert_eq!(
        banco.interpretar(praia, "sorvete 10 quiosque"),
        Ok(r(
            -1000,
            Some(conta_da_praia),
            Some(categoria_da_praia),
            "sorvete"
        ))
    );
    assert_eq!(
        banco.interpretar(praia, "mercado 10 carteira"),
        em_duvida(-1000, "mercado 10,00 carteira", "mercado 10 carteira")
    );

    arquivar_conta(banco, k.carteira, true);
    arquivar_categoria(banco, k.mercado);
    assert_eq!(
        banco.interpretar(k.id, "mercado 10 carteira"),
        em_duvida(-1000, "mercado 10,00 carteira", "mercado 10 carteira")
    );
    arquivar_conta(banco, k.carteira, false);
    assert_eq!(
        banco.interpretar(k.id, "mercado 10 carteira"),
        Ok(r(-1000, Some(k.carteira), None, "mercado"))
    );
    banco.excluir::<Conta>(k.carteira).expect("excluir");
    banco.excluir::<Categoria>(k.lazer).expect("excluir");
    assert_eq!(
        banco.interpretar(k.id, "lazer 10 carteira"),
        em_duvida(-1000, "lazer 10,00 carteira", "lazer 10 carteira")
    );
}

#[test]
fn a_descricao_cabe_no_limite() {
    let mut b = bancada();
    let k = casa(&mut b.banco);
    assert_eq!(DESCRICAO_MAXIMA, 200);
    let longa = format!("{} 10", "ç".repeat(250));
    let lido = b.banco.interpretar(k.id, &longa).expect("interpretar");
    assert_eq!(lido.descricao, "ç".repeat(200));
    assert_eq!(lido.valor, Some(c(-1000)));
    let no_limite = format!("{} 10", "a".repeat(200));
    assert_eq!(
        b.banco
            .interpretar(k.id, &no_limite)
            .expect("interpretar")
            .descricao,
        "a".repeat(200)
    );
}

#[test]
fn numero_que_pode_ser_do_nome_vira_duvida_e_nao_valor() {
    let mut b = bancada();
    let k = casa(&mut b.banco);
    let le = |linha: &str| b.banco.interpretar(k.id, linha);
    for (linha, centavos, escrita) in [
        ("loja 24 horas", -2400, "loja 24,00 horas"),
        ("99 taxi", -9900, "99,00 taxi"),
        ("posto km 32", -3200, "posto km 32,00"),
        ("consulta dia 15", -1500, "consulta dia 15,00"),
        ("estacionamento VAGA 7", -700, "estacionamento VAGA 7,00"),
        ("ipva 2026", -202_600, "ipva 2026,00"),
        ("bar 10 amigos", -1000, "bar 10,00 amigos"),
    ] {
        assert_eq!(le(linha), em_duvida(centavos, escrita, linha), "{linha}");
    }
    // escrito como dinheiro, ou no lugar do valor, nao ha' duvida
    for (linha, centavos, descricao) in [
        ("loja 24,00 horas", -2400, "loja horas"),
        ("R$ 99 taxi", -9900, "taxi"),
        ("r$99 taxi", -9900, "taxi"),
        ("-24 horas", -2400, "horas"),
        ("posto km R$ 32", -3200, "posto km"),
        ("posto 32", -3200, "posto"),
        (
            "50 no aeroporto novo 2026,00",
            -202_600,
            "50 no aeroporto novo",
        ),
        ("aluguel 2019", -201_900, "aluguel"),
        ("aluguel 2040", -204_000, "aluguel"),
    ] {
        assert_eq!(le(linha), Ok(r(centavos, None, None, descricao)), "{linha}");
    }
    assert_eq!(
        le("feira 50 da carteira"),
        Ok(r(-5000, Some(k.carteira), Some(k.feira), "feira"))
    );
    // a duvida leva o sinal da categoria, a conta pelo nome inteiro sai da descricao e fica na linha
    assert_eq!(
        le("salario 13 terceiro carteira"),
        Ok(Rascunho {
            duvida: Some(ValorEmDuvida {
                valor: c(1300),
                linha: "salario 13,00 terceiro carteira".to_string(),
            }),
            ..r(0, Some(k.carteira), Some(k.salario), "salario 13 terceiro")
        })
    );
    // zero nao pergunta nada; o que nao cabe num registro (um telefone) e' texto
    assert_eq!(le("0 taxi"), Ok(r(0, None, None, "0 taxi")));
    assert_eq!(
        le("pix 11987654321"),
        Ok(r(0, None, None, "pix 11987654321"))
    );
}

#[test]
fn o_meio_escrito_com_ponto_nao_vira_quinhentos() {
    let mut b = bancada();
    let k = casa(&mut b.banco);
    assert_eq!(
        b.banco.interpretar(k.id, "cafe 0.500"),
        Ok(r(0, None, None, "cafe 0.500"))
    );
    assert_eq!(
        b.banco.interpretar(k.id, "cafe 0.50"),
        Ok(r(-50, None, None, "cafe"))
    );
}

#[test]
fn o_que_ja_foi_escolhido_fora_da_linha_nao_e_procurado_nela() {
    let mut b = bancada();
    let k = casa(&mut b.banco);
    let le = |valor: bool, conta: bool| {
        b.banco
            .interpretar_com(k.id, "feira 84,90 carteira", Escolhido { valor, conta })
    };
    let feira = Some(k.feira);
    assert_eq!(
        le(false, false),
        Ok(r(-8490, Some(k.carteira), feira, "feira"))
    );
    assert_eq!(
        le(true, false),
        Ok(r(0, Some(k.carteira), feira, "feira 84,90"))
    );
    assert_eq!(le(false, true), Ok(r(-8490, None, feira, "feira carteira")));
    assert_eq!(
        le(true, true),
        Ok(r(0, None, feira, "feira 84,90 carteira"))
    );
    assert_eq!(
        b.banco.interpretar_com(
            k.id,
            "99 taxi",
            Escolhido {
                valor: true,
                conta: false
            }
        ),
        Ok(r(0, None, None, "99 taxi"))
    );
    // com o valor trocado na tela, o numero volta para a descricao, e a conta escrita pela metade depois dele nao
    let nubank = conta(&mut b.banco, k.id, "Nubank").id;
    let com_valor = Escolhido {
        valor: true,
        conta: false,
    };
    for (linha, descricao) in [
        ("50 mercado nuba", "50 mercado"),
        ("nuba 24 horas", "nuba 24 horas"),
    ] {
        let lido = b
            .banco
            .interpretar_com(k.id, linha, com_valor)
            .expect("ler");
        assert_eq!((lido.valor, lido.descricao.as_str()), (None, descricao));
        assert_eq!(
            lido.conta == Some(nubank),
            descricao == "50 mercado",
            "{linha}"
        );
    }
}

#[test]
fn o_rotulo_pede_a_duvida_tambem_antes_de_um_nome_e_o_dinheiro_escrito_ganha_do_numero_solto() {
    let mut b = bancada();
    let k = casa(&mut b.banco);
    let le = |linha: &str| b.banco.interpretar(k.id, linha).expect("ler");
    for linha in ["km 32 carteira", "loja 24 mercado", "dia 15 feira"] {
        let lido = le(linha);
        assert_eq!(lido.valor, None, "{linha}");
        assert!(lido.duvida.is_some(), "{linha}");
    }
    for (linha, centavos) in [
        ("almoco R$ 50 loja 24", -5000),
        ("almoco R$50 loja 24", -5000),
        ("uber +30 sala 3", 3000),
        ("almoco 8,50 loja R$ 24", -850),
    ] {
        let lido = le(linha);
        assert_eq!(lido.valor, Some(c(centavos)), "{linha}");
        assert_eq!(lido.duvida, None, "{linha}");
    }
}

#[test]
fn aceita_a_duvida_a_conta_escrita_depois_do_numero_continua_valendo() {
    let mut b = bancada();
    let k = casa(&mut b.banco);
    lancar(&mut b.banco, k.id, k.carteira, None, "padaria");
    let duvida = b
        .banco
        .interpretar(k.id, "cinema 30 azul shopping")
        .expect("ler")
        .duvida
        .expect("duvida");
    assert_eq!(
        b.banco.interpretar(k.id, &duvida.linha),
        Ok(r(-3000, Some(k.conta_azul), None, "cinema shopping"))
    );
}

/// `cinema 30 com carteira`: a palavra que ligava a conta ao resto sai com ela.
#[test]
fn a_palavra_de_ligacao_antes_da_conta_sai_com_ela() {
    let mut b = bancada();
    let k = casa(&mut b.banco);
    for (linha, conta, categoria, descricao) in [
        ("cinema 30 com carteira", k.carteira, None, "cinema"),
        ("cinema 30 na carteira", k.carteira, None, "cinema"),
        ("cinema na carteira 30", k.carteira, None, "cinema"),
        ("cinema 30 com a carteira", k.carteira, None, "cinema"),
        ("com carteira 30", k.carteira, None, ""),
        // so' a que esta' colada na conta
        (
            "presente de natal 30 carteira",
            k.carteira,
            None,
            "presente de natal",
        ),
        (
            "mercado 30 com azul",
            k.conta_azul,
            Some(k.mercado),
            "mercado",
        ),
    ] {
        assert_eq!(
            b.banco.interpretar(k.id, linha),
            Ok(r(-3000, Some(conta), categoria, descricao)),
            "{linha}"
        );
    }
}

/// O nome de varias palavras escrito inteiro escolhe a conta dele, e sai inteiro da descricao: palavra por palavra,
/// `conta` servia a todas as contas e `azul` ficava no texto.
#[test]
fn o_nome_de_varias_palavras_escolhe_a_conta_certa_e_sai_inteiro() {
    let mut b = bancada();
    let k = casa(&mut b.banco);
    let verde = conta(&mut b.banco, k.id, "Conta verde").id;
    let da_casa = conta(&mut b.banco, k.id, "Cartão  da\u{a0}casa").id;
    lancar(&mut b.banco, k.id, verde, None, "padaria");
    for (linha, conta, descricao) in [
        ("cinema 30 conta azul", k.conta_azul, "cinema"),
        ("cinema 30 CONTA AZUL", k.conta_azul, "cinema"),
        ("cinema 30 na conta verde", verde, "cinema"),
        ("conta azul cinema 30", k.conta_azul, "cinema"),
        ("cinema 30 com cartao da casa", da_casa, "cinema"),
        ("conta azul 30", k.conta_azul, ""),
    ] {
        assert_eq!(
            b.banco.interpretar(k.id, linha),
            Ok(r(-3000, Some(conta), None, descricao)),
            "{linha}"
        );
    }
    // fora de ordem nao e' o nome
    assert_eq!(
        b.banco
            .interpretar(k.id, "azul conta 30")
            .map(|r| r.descricao),
        Ok("azul conta".to_string())
    );
    // a conta ja' escolhida na tela: o texto fica como foi escrito
    assert_eq!(
        b.banco
            .interpretar_com(
                k.id,
                "cinema 30 conta azul",
                Escolhido {
                    valor: false,
                    conta: true
                }
            )
            .map(|r| r.descricao),
        Ok("cinema conta azul".to_string())
    );
}
