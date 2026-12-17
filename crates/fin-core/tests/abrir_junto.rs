// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Varios bancos novos abertos ao mesmo tempo, logo que o programa comeca: a primeira abertura do processo prepara
//! a cifra, e as outras chegam enquanto isso acontece.

use fin_core::banco::{Banco, Chave};
use std::sync::{Arc, Barrier};

/// Quantas aberturas largam juntas: `GAIAFIN_ABRIR_JUNTO`, ou 4 (o CI usa 32: com 8 a falha ja aparecia 1 vez em 300).
fn quantos() -> usize {
    std::env::var("GAIAFIN_ABRIR_JUNTO")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(4)
}

#[test]
fn bancos_novos_abertos_ao_mesmo_tempo_todos_abrem() {
    let n = quantos();
    let largada = Arc::new(Barrier::new(n));
    let linhas: Vec<_> = (0..n)
        .map(|i| {
            let largada = Arc::clone(&largada);
            std::thread::spawn(move || {
                let pasta = tempfile::tempdir().expect("pasta temporaria");
                let caminho = pasta.path().join("banco.db");
                largada.wait();
                Banco::abrir(
                    &caminho,
                    &Chave::de_bytes([u8::try_from(i % 251).unwrap_or(0); 32]),
                )
                .map(drop)
                .map_err(|e| format!("{e:?}"))
            })
        })
        .collect();
    let falhas: Vec<String> = linhas
        .into_iter()
        .filter_map(|l| l.join().expect("linha").err())
        .collect();
    assert!(
        falhas.is_empty(),
        "{} de {n} falharam: {falhas:?}",
        falhas.len()
    );
}
