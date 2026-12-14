// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A ponte chamada como o aplicativo chama: entra texto, sai o resultado ou o codigo do erro.

use fin_ffi::api::autoteste;

#[test]
fn autoteste_pela_ponte_passa() {
    let pasta = tempfile::tempdir().expect("pasta temporaria");
    let r = autoteste(pasta.path().to_string_lossy().to_string()).expect("autoteste");
    assert!(r.passou, "{r:?}");
    assert_eq!(r.linha, "gravado e lido pelo núcleo");
    assert!(!r.cifra.trim().is_empty());
    assert!(r.arquivo_ilegivel && r.outra_chave_recusada);
}

#[test]
fn pasta_que_nao_existe_devolve_so_o_codigo() {
    let pasta = tempfile::tempdir().expect("pasta temporaria");
    let fora = pasta.path().join("nao-existe").join("mais-um-nivel");
    let falha = autoteste(fora.to_string_lossy().to_string()).expect_err("tem de falhar");
    assert!(
        falha.codigo == "banco.falha" || falha.codigo == "arquivo.falha",
        "{falha:?}"
    );
    assert!(!falha.codigo.contains("nao-existe"));
}
