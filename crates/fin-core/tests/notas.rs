// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! As notas lidas pelo QR Code: a nota de novo e' reconhecida; a loja lembra a descricao e a categoria do ultimo
//! lancamento vivo dela. Chaves e CNPJ FICTICIOS.

mod comum;

use comum::{bancada, categoria, conta, espaco, id_que_nao_existe, lancamento};
use fin_core::tipos::{CamposLancamento, Invalido, Lancamento};
use fin_core::{Erro, Loja, NotaConhecida};

const CNPJ: &str = "11222333000181";
const OUTRO_CNPJ: &str = "99888777000166";

fn chave(n: u8) -> String {
    format!("3526121122233300018165001000000123100000{n:04}")
}

#[test]
fn nota_nova_nao_e_conhecida() {
    let b = bancada();
    let mut banco = b.banco;
    let casa = espaco(&mut banco, "Casa");
    assert_eq!(
        banco.nota_conhecida(casa.id, &chave(1), CNPJ),
        Ok(NotaConhecida::default())
    );
}

#[test]
fn a_mesma_nota_e_reconhecida_e_a_loja_ensina_o_nome() {
    let b = bancada();
    let mut banco = b.banco;
    let casa = espaco(&mut banco, "Casa");
    let carteira = conta(&mut banco, casa.id, "Carteira");
    let mercado = categoria(&mut banco, casa.id, "Mercado", None);
    let primeiro = lancamento(&mut banco, casa.id, carteira.id, -4290, "2026-12-14");
    banco
        .lembrar_nota(casa.id, &chave(1), CNPJ, primeiro.id)
        .expect("lembrar");
    // a mesma nota: o lancamento; a loja: a descricao como esta' agora
    let conhecida = banco.nota_conhecida(casa.id, &chave(1), CNPJ).unwrap();
    assert_eq!(conhecida.lancamento.map(|l| l.id), Some(primeiro.id));
    // quem usa renomeia e escolhe a categoria: a loja aprende
    let renomeado: Lancamento = banco
        .alterar(
            primeiro.id,
            CamposLancamento {
                descricao: Some("Padaria do bairro".into()),
                categoria: Some(Some(mercado.id)),
                ..Default::default()
            },
        )
        .expect("alterar");
    assert_eq!(renomeado.descricao, "Padaria do bairro");
    let outra_nota = banco.nota_conhecida(casa.id, &chave(2), CNPJ).unwrap();
    assert_eq!(outra_nota.lancamento, None);
    assert_eq!(
        outra_nota.loja,
        Some(Loja {
            descricao: "Padaria do bairro".into(),
            categoria: Some(mercado.id),
        })
    );
    // outra loja nao herda
    assert_eq!(
        banco.nota_conhecida(casa.id, &chave(3), OUTRO_CNPJ),
        Ok(NotaConhecida::default())
    );
}

#[test]
fn a_loja_e_a_do_ultimo_lancamento_vivo() {
    let b = bancada();
    let mut banco = b.banco;
    let casa = espaco(&mut banco, "Casa");
    let carteira = conta(&mut banco, casa.id, "Carteira");
    let velho: Lancamento = banco
        .criar(
            casa.id,
            CamposLancamento {
                descricao: Some("Nome velho".into()),
                ..comum::campos_do_lancamento(carteira.id, -100, "2026-12-01")
            },
        )
        .unwrap();
    banco
        .lembrar_nota(casa.id, &chave(1), CNPJ, velho.id)
        .unwrap();
    let novo: Lancamento = banco
        .criar(
            casa.id,
            CamposLancamento {
                descricao: Some("Nome novo".into()),
                ..comum::campos_do_lancamento(carteira.id, -200, "2026-12-02")
            },
        )
        .unwrap();
    banco
        .lembrar_nota(casa.id, &chave(2), CNPJ, novo.id)
        .unwrap();
    let loja = |banco: &fin_core::banco::Banco| {
        banco
            .nota_conhecida(casa.id, &chave(9), CNPJ)
            .unwrap()
            .loja
            .map(|l| l.descricao)
    };
    assert_eq!(loja(&banco).as_deref(), Some("Nome novo"));
    // o ultimo excluido: a loja volta para o anterior, e a nota dele deixa de contar como lancada
    banco.excluir::<Lancamento>(novo.id).unwrap();
    assert_eq!(loja(&banco).as_deref(), Some("Nome velho"));
    assert_eq!(
        banco
            .nota_conhecida(casa.id, &chave(2), CNPJ)
            .unwrap()
            .lancamento,
        None
    );
    // lancada de novo: a nota aponta para o lancamento novo
    let de_novo = lancamento(&mut banco, casa.id, carteira.id, -200, "2026-12-02");
    banco
        .lembrar_nota(casa.id, &chave(2), CNPJ, de_novo.id)
        .unwrap();
    assert_eq!(
        banco
            .nota_conhecida(casa.id, &chave(2), CNPJ)
            .unwrap()
            .lancamento
            .map(|l| l.id),
        Some(de_novo.id)
    );
}

#[test]
fn cada_espaco_com_as_suas_notas() {
    let b = bancada();
    let mut banco = b.banco;
    let casa = espaco(&mut banco, "Casa");
    let loja = espaco(&mut banco, "Loja");
    let carteira = conta(&mut banco, casa.id, "Carteira");
    let l = lancamento(&mut banco, casa.id, carteira.id, -100, "2026-12-01");
    banco.lembrar_nota(casa.id, &chave(1), CNPJ, l.id).unwrap();
    assert_eq!(
        banco.nota_conhecida(loja.id, &chave(1), CNPJ),
        Ok(NotaConhecida::default())
    );
    // o lancamento de um espaco nao se lembra em outro
    assert_eq!(
        banco.lembrar_nota(loja.id, &chave(2), CNPJ, l.id),
        Err(Erro::Referencia)
    );
}

#[test]
fn recusas() {
    let b = bancada();
    let mut banco = b.banco;
    let casa = espaco(&mut banco, "Casa");
    let carteira = conta(&mut banco, casa.id, "Carteira");
    let l = lancamento(&mut banco, casa.id, carteira.id, -100, "2026-12-01");
    let texto = Err(Erro::Invalido(Invalido::Texto));
    for (k, cnpj) in [
        (&chave(1)[..43], CNPJ),
        (&format!("{}0", chave(1))[..], CNPJ),
        (&chave(1).replace('3', "a")[..], CNPJ),
        (&chave(1)[..], "1122233300018"),
        (&chave(1)[..], "11.222.333/0001"),
    ] {
        assert_eq!(banco.nota_conhecida(casa.id, k, cnpj).map(|_| ()), texto);
        assert_eq!(banco.lembrar_nota(casa.id, k, cnpj, l.id), texto);
    }
    // CNPJ alfanumerico passa
    assert!(banco
        .nota_conhecida(casa.id, &chave(1), "12ABC34501DE35")
        .is_ok());
    assert_eq!(
        banco.lembrar_nota(casa.id, &chave(1), CNPJ, id_que_nao_existe()),
        Err(Erro::Referencia)
    );
    banco.excluir::<Lancamento>(l.id).unwrap();
    assert_eq!(
        banco.lembrar_nota(casa.id, &chave(1), CNPJ, l.id),
        Err(Erro::Referencia)
    );
}

#[test]
fn lembrar_muda_a_marca_do_backup() {
    let b = bancada();
    let mut banco = b.banco;
    let casa = espaco(&mut banco, "Casa");
    let carteira = conta(&mut banco, casa.id, "Carteira");
    let l = lancamento(&mut banco, casa.id, carteira.id, -100, "2026-12-01");
    let antes = banco.marca().unwrap();
    banco.lembrar_nota(casa.id, &chave(1), CNPJ, l.id).unwrap();
    assert_ne!(banco.marca().unwrap(), antes);
}
