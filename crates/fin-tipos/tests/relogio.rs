// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! O relogio das operacoes: nunca anda para tras nem repete, com o relogio do aparelho certo ou errado.

use fin_tipos::{Instante, Relogio};

#[test]
fn guarda_os_milissegundos_e_o_contador_num_numero_so() {
    assert_eq!(Relogio::novo(1, 0).inteiro(), 65_536);
    assert_eq!(Relogio::novo(1, 5).inteiro(), 65_541);
    assert_eq!(Relogio::novo(0, 65_535).inteiro(), 65_535);
    let r = Relogio::novo(1_645_557_742_000, 513);
    assert_eq!(r.milissegundos(), 1_645_557_742_000);
    assert_eq!(r.contador(), 513);
    assert_eq!(r.instante(), Instante::de_ms(1_645_557_742_000));
    assert_eq!(r.instante().ms(), 1_645_557_742_000);
    assert_eq!(Relogio::de_inteiro(r.inteiro()), r);
    assert_eq!(Relogio::default().inteiro(), 0);
    assert_eq!(Relogio::de_inteiro(65_541).milissegundos(), 1);
    assert_eq!(Relogio::de_inteiro(65_541).contador(), 5);
}

#[test]
fn milissegundo_fora_do_que_cabe_fica_na_borda() {
    assert_eq!(Relogio::MS_MAXIMO, 140_737_488_355_327);
    assert_eq!(Relogio::novo(-1, 3), Relogio::novo(0, 3));
    assert_eq!(Relogio::novo(i64::MIN, 0), Relogio::novo(0, 0));
    assert_eq!(
        Relogio::novo(i64::MAX, 9),
        Relogio::novo(Relogio::MS_MAXIMO, 9)
    );
    assert_eq!(
        Relogio::novo(Relogio::MS_MAXIMO, 0).milissegundos(),
        Relogio::MS_MAXIMO
    );
    assert_eq!(
        Relogio::novo(Relogio::MS_MAXIMO + 1, 0).milissegundos(),
        Relogio::MS_MAXIMO
    );
    assert!(Relogio::novo(Relogio::MS_MAXIMO, 65_535).inteiro() > 0);
}

#[test]
fn o_proximo_segue_o_relogio_do_aparelho_quando_ele_esta_adiante() {
    let r = Relogio::novo(1000, 7);
    assert_eq!(r.proximo(1001), Relogio::novo(1001, 0));
    assert_eq!(r.proximo(5000), Relogio::novo(5000, 0));
}

#[test]
fn o_proximo_conta_quando_o_relogio_do_aparelho_parou_ou_atrasou() {
    let r = Relogio::novo(1000, 7);
    // o mesmo milissegundo
    assert_eq!(r.proximo(1000), Relogio::novo(1000, 8));
    // o aparelho atrasou
    assert_eq!(r.proximo(10), Relogio::novo(1000, 8));
    assert_eq!(r.proximo(-5), Relogio::novo(1000, 8));
    // o mesmo milissegundo com o contador em zero nao e' "adiante"
    assert_eq!(Relogio::novo(1000, 0).proximo(1000), Relogio::novo(1000, 1));
    assert_eq!(Relogio::default().proximo(0), Relogio::novo(0, 1));
    // o contador cheio passa para o milissegundo seguinte: cheio sao os 12 bits do identificador
    assert_eq!(Relogio::CONTADOR_MAXIMO, 4095);
    assert_eq!(
        Relogio::novo(1000, 4094).proximo(1000),
        Relogio::novo(1000, 4095)
    );
    assert_eq!(
        Relogio::novo(1000, 4095).proximo(1000),
        Relogio::novo(1001, 0)
    );
    // guardado antes da regra, com o contador acima dos 12 bits: tambem passa para o milissegundo seguinte
    assert_eq!(
        Relogio::novo(1000, 65_535).proximo(1000),
        Relogio::novo(1001, 0)
    );
    assert_eq!(
        Relogio::novo(1000, 5000).proximo(1000),
        Relogio::novo(1001, 0)
    );
}

#[test]
fn nunca_repete_nem_anda_para_tras() {
    let relogios_do_aparelho = [5, 5, 5, 3, 9, 9, 1, 0, -4, 9, 10, 10, 2, 11];
    let mut atual = Relogio::default();
    for agora in relogios_do_aparelho {
        let seguinte = atual.proximo(agora);
        assert!(
            seguinte > atual,
            "{agora}: {seguinte:?} depois de {atual:?}"
        );
        assert!(seguinte.milissegundos() >= atual.milissegundos());
        atual = seguinte;
    }
    assert_eq!(atual, Relogio::novo(11, 0));
    // dez mil operacoes no mesmo milissegundo: o contador de 12 bits da' a volta e a ordem se mantem
    let mut atual = Relogio::novo(7, 0);
    for _ in 0..10_000 {
        let seguinte = atual.proximo(7);
        assert!(seguinte > atual);
        assert!(seguinte.contador() <= Relogio::CONTADOR_MAXIMO);
        atual = seguinte;
    }
    // 10000 = 2 x 4096 + 1808
    assert_eq!(atual, Relogio::novo(9, 1808));
}

#[test]
fn no_fim_do_numero_fica_parado_sem_quebrar() {
    let fim = Relogio::de_inteiro(i64::MAX);
    assert_eq!(fim.proximo(0), fim);
    assert_eq!(fim.proximo(i64::MAX), fim);
    // no ultimo milissegundo com o contador cheio: segue contando, nunca volta
    let ultimo = Relogio::novo(Relogio::MS_MAXIMO, Relogio::CONTADOR_MAXIMO);
    assert!(ultimo.proximo(i64::MAX) > ultimo);
}

#[test]
fn a_ordem_olha_primeiro_o_milissegundo() {
    assert!(Relogio::novo(1, 65_535) < Relogio::novo(2, 0));
    assert!(Relogio::novo(2, 0) < Relogio::novo(2, 1));
    assert!(Instante::de_ms(1) < Instante::de_ms(2));
    assert_eq!(Instante::default().ms(), 0);
}

#[test]
fn na_operacao_gravada_e_o_numero() {
    let r = Relogio::novo(1, 5);
    assert_eq!(serde_json::to_string(&r).expect("gravar"), "65541");
    assert_eq!(serde_json::from_str::<Relogio>("65541").expect("ler"), r);
}
