// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! QR Code de Pix e de nota fiscal: todos os codigos sao FICTICIOS, montados aqui (chave Pix aleatoria inventada,
//! CNPJ inventado, digito da chave de acesso e CRC calculados).

use fin_importa::{ler_qr, Modelo, Qr, QrRecusado, QR_MAXIMO};

// ---------------------------------------------------------------------------------------------- montagem

fn crc16(bytes: &[u8]) -> u16 {
    let mut crc: u16 = 0xFFFF;
    for &b in bytes {
        crc ^= u16::from(b) << 8;
        for _ in 0..8 {
            crc = if crc & 0x8000 == 0 {
                crc << 1
            } else {
                (crc << 1) ^ 0x1021
            };
        }
    }
    crc
}

fn campo(id: &str, valor: &str) -> String {
    format!("{id}{:02}{valor}", valor.chars().count())
}

/// BR Code com os campos dados (na ordem), o `6304` e o CRC certo.
fn br_code(campos: &[(&str, String)]) -> String {
    let mut s: String = campos.iter().map(|(i, v)| campo(i, v)).collect();
    s.push_str("6304");
    let crc = crc16(s.as_bytes());
    format!("{s}{crc:04X}")
}

const CHAVE_ALEATORIA: &str = "00000000-0000-4000-8000-000000000001";

fn pix(valor: Option<&str>, iniciacao: &str, conta: String) -> String {
    let mut c = vec![
        ("00", "01".to_string()),
        ("01", iniciacao.to_string()),
        ("26", conta),
    ];
    c.push(("52", "0000".to_string()));
    c.push(("53", "986".to_string()));
    if let Some(v) = valor {
        c.push(("54", v.to_string()));
    }
    c.push(("58", "BR".to_string()));
    c.push(("59", "PADARIA  EXEMPLO".to_string()));
    c.push(("60", "CIDADE".to_string()));
    c.push(("62", campo("05", "***")));
    br_code(&c)
}

fn conta_com_chave() -> String {
    campo("00", "br.gov.bcb.pix") + &campo("01", CHAVE_ALEATORIA)
}

fn digito(base: &str) -> u32 {
    let soma: u32 = base
        .bytes()
        .rev()
        .zip((0u32..).map(|i| 2 + i % 8))
        .map(|(c, p)| (u32::from(c) - 48) * p)
        .sum();
    let r = soma % 11;
    if r < 2 {
        0
    } else {
        11 - r
    }
}

/// Chave de acesso ficticia com o digito certo: estado (codigo do IBGE), mes `AAMM`, emitente, modelo, serie 1,
/// numero 123, tipo de emissao.
fn chave_de(uf: &str, aamm: &str, emitente: &str, modelo: &str, emissao: char) -> String {
    let (serie, numero, codigo) = ("001", "000000123", "00000042");
    let base = format!("{uf}{aamm}{emitente}{modelo}{serie}{numero}{emissao}{codigo}");
    assert_eq!(base.len(), 43);
    format!("{base}{}", digito(&base))
}

/// SP, dezembro de 2026, CNPJ ficticio.
fn chave(modelo: &str, emissao: char) -> String {
    chave_de("35", "2612", "11222333000181", modelo, emissao)
}

const SP: &str = "https://www.nfce.fazenda.sp.gov.br/qrcode?p=";

fn hash() -> String {
    "a".repeat(40)
}

// ------------------------------------------------------------------------------------------------------ Pix

#[test]
fn pix_estatico_com_valor() {
    let Qr::Pix(p) = ler_qr(&pix(Some("12.90"), "11", conta_com_chave())).unwrap() else {
        panic!("nao leu Pix")
    };
    assert_eq!(p.valor.map(|v| v.centavos()), Some(1290));
    assert_eq!(p.recebedor, "PADARIA EXEMPLO");
    assert_eq!(p.cidade, "CIDADE");
    assert!(!p.dinamico);
    // O Debug nao mostra quem recebe.
    let d = format!("{p:?}");
    assert!(!d.contains("PADARIA") && !d.contains("CIDADE"), "{d}");
    // ... mas mostra o que nao identifica (o Debug vazio esconderia o defeito no registro)
    assert!(
        d.contains("valor") && d.contains("1290") && d.contains("dinamico"),
        "{d}"
    );
}

#[test]
fn pix_sem_valor_e_dinamico() {
    let Qr::Pix(p) = ler_qr(&pix(None, "11", conta_com_chave())).unwrap() else {
        panic!()
    };
    assert_eq!(p.valor, None);
    let url = campo("00", "BR.GOV.BCB.PIX") + &campo("25", "cobranca.exemplo.invalido/qr/v2/abc");
    let Qr::Pix(p) = ler_qr(&pix(None, "12", url)).unwrap() else {
        panic!()
    };
    assert!(p.dinamico);
    let Qr::Pix(p) = ler_qr(&format!("  {}\n", pix(Some("5"), "11", conta_com_chave()))).unwrap()
    else {
        panic!()
    };
    assert_eq!(p.valor.map(|v| v.centavos()), Some(500));
}

/// O hash da v2 com 40 posicoes hexadecimais, e o dia da contingencia com 2 digitos (mutacao E6a 21/12).
#[test]
fn hash_da_v2_e_dia_da_contingencia_na_forma() {
    let k = chave("65", '1');
    for hash in ["g".repeat(40), "a".repeat(39), "a".repeat(41)] {
        assert_eq!(
            ler_qr(&format!("{SP}{k}|2|1|1|{hash}")),
            Err(QrRecusado::NotaFormato),
            "{hash}"
        );
    }
    let k = chave("65", '9');
    // valor zero nao e' compra; um centavo e'
    assert_eq!(
        ler_qr(&format!("{SP}{k}|3|1|05|0.00|2|1|x")),
        Err(QrRecusado::NotaValor)
    );
    let Ok(Qr::Nota(n)) = ler_qr(&format!("{SP}{k}|3|1|05|0.01|2|1|x")) else {
        panic!()
    };
    assert_eq!(n.valor.map(|v| v.centavos()), Some(1));
    for dia in ["5", "005"] {
        assert_eq!(
            ler_qr(&format!("{SP}{k}|3|1|{dia}|47.30|2|1|x")),
            Err(QrRecusado::NotaValor),
            "{dia}"
        );
    }
}

/// O digito da chave nas fronteiras do modulo 11: resto 0 e 1 dao digito 0, resto 2 da' 9 (mutacao E6a 21/12).
#[test]
fn digito_da_chave_nas_fronteiras() {
    let mut vistos = [false; 3];
    for n in 0..500u32 {
        let base = format!("35261211222333000181650010000001231{n:08}");
        let soma: u32 = base
            .bytes()
            .rev()
            .zip((0u32..).map(|i| 2 + i % 8))
            .map(|(c, p)| (u32::from(c) - 48) * p)
            .sum();
        let resto = (soma % 11) as usize;
        if resto > 2 || vistos[resto] {
            continue;
        }
        vistos[resto] = true;
        let dv = digito(&base);
        assert_eq!(dv, if resto < 2 { 0 } else { 9 });
        let k = format!("{base}{dv}");
        assert!(
            matches!(ler_qr(&format!("{SP}{k}|3|1")), Ok(Qr::Nota(_))),
            "resto {resto}"
        );
        // o outro digito da fronteira e' recusado
        let errado = format!("{base}{}", if dv == 0 { 9 } else { 0 });
        assert_eq!(
            ler_qr(&format!("{SP}{errado}|3|1")),
            Err(QrRecusado::NotaChave)
        );
    }
    assert_eq!(vistos, [true; 3]);
}

/// O que diz se a cobranca e' da internet: o `01` = `12`, ou so' o endereco sem chave (mutacao E6a 21/12).
#[test]
fn pix_dinamico_pela_iniciacao_ou_pelo_endereco_sem_chave() {
    let url = || campo("00", "br.gov.bcb.pix") + &campo("25", "cobranca.exemplo.invalido/qr/1");
    let chave_e_url = || {
        campo("00", "br.gov.bcb.pix")
            + &campo("01", CHAVE_ALEATORIA)
            + &campo("25", "cobranca.exemplo.invalido/qr/1")
    };
    let dinamico = |texto: String| match ler_qr(&texto) {
        Ok(Qr::Pix(p)) => p.dinamico,
        outro => panic!("{outro:?}"),
    };
    // `12` com chave: dinamico pela iniciacao
    assert!(dinamico(pix(None, "12", conta_com_chave())));
    // `11` so' com o endereco: dinamico pelo endereco
    assert!(dinamico(pix(None, "11", url())));
    // `11` com chave e endereco: estatico
    assert!(!dinamico(pix(None, "11", chave_e_url())));
    // `11` com chave: estatico
    assert!(!dinamico(pix(None, "11", conta_com_chave())));
}

/// Dois modelos de conta com o arranjo do Pix: vale o primeiro (o segundo nao troca a chave pelo endereco).
#[test]
fn pix_vale_o_primeiro_arranjo() {
    let segundo = campo("00", "br.gov.bcb.pix") + &campo("25", "cobranca.exemplo.invalido/qr/2");
    let mut c = vec![
        ("00", "01".to_string()),
        ("01", "11".to_string()),
        ("26", conta_com_chave()),
        ("27", segundo),
    ];
    c.push(("52", "0000".to_string()));
    c.push(("53", "986".to_string()));
    c.push(("58", "BR".to_string()));
    c.push(("59", "PADARIA EXEMPLO".to_string()));
    c.push(("60", "CIDADE".to_string()));
    let Qr::Pix(p) = ler_qr(&br_code(&c)).unwrap() else {
        panic!()
    };
    assert!(!p.dinamico);
}

/// Valor do `54` com letra na parte inteira ou na decimal (mutacao E6a 21/12).
#[test]
fn pix_valor_com_letra_recusado() {
    // o sinal passaria pelo parse do inteiro: so' a conferencia dos digitos barra
    for v in ["1a.30", "12.3a", "12.a", "a", "+1.30", "1.+5"] {
        assert_eq!(
            ler_qr(&pix(Some(v), "11", conta_com_chave())),
            Err(QrRecusado::PixValor),
            "{v}"
        );
    }
}

#[test]
fn pix_crc_em_minusculo_passa_e_errado_recusa() {
    let bom = pix(Some("1.00"), "11", conta_com_chave());
    let (corpo, crc) = bom.split_at(bom.len() - 4);
    assert!(matches!(
        ler_qr(&format!("{corpo}{}", crc.to_ascii_lowercase())),
        Ok(Qr::Pix(_))
    ));
    let errado = format!("{corpo}{}", if crc == "0000" { "0001" } else { "0000" });
    assert_eq!(ler_qr(&errado), Err(QrRecusado::PixConferencia));
    // Um caractere trocado no meio: a conferencia pega.
    let trocado = bom.replacen("EXEMPLO", "EXEMPLA", 1);
    assert_eq!(ler_qr(&trocado), Err(QrRecusado::PixConferencia));
}

#[test]
fn pix_fora_do_formato() {
    // Sem o arranjo Pix.
    let outro = campo("00", "br.com.outro") + &campo("01", "x");
    assert_eq!(
        ler_qr(&pix(None, "11", outro)),
        Err(QrRecusado::PixSemArranjo)
    );
    // Arranjo sem chave nem endereco.
    assert_eq!(
        ler_qr(&pix(None, "11", campo("00", "br.gov.bcb.pix"))),
        Err(QrRecusado::PixSemArranjo)
    );
    // Valor ilegivel, zero, com virgula, com 3 casas.
    for v in ["0.00", "1,00", "1.005", "-1.00", "abc"] {
        assert_eq!(
            ler_qr(&pix(Some(v), "11", conta_com_chave())),
            Err(QrRecusado::PixValor),
            "{v}"
        );
    }
    // Moeda de fora.
    let c = vec![
        ("00", "01".to_string()),
        ("26", conta_com_chave()),
        ("53", "840".to_string()),
        ("58", "BR".to_string()),
    ];
    assert_eq!(ler_qr(&br_code(&c)), Err(QrRecusado::PixFormato));
    // Tamanho que passa do texto e sem o CRC.
    assert_eq!(ler_qr("000201"), Err(QrRecusado::PixFormato));
    // Campo cujo tamanho passa do texto, com o CRC certo.
    let mut s = "0002015999AB6304".to_string();
    s = format!("{s}{:04X}", crc16(s.as_bytes()));
    assert_eq!(ler_qr(&s), Err(QrRecusado::PixFormato));
}

// ---------------------------------------------------------------------------------------------------- nota

#[test]
fn nota_online_v2_e_v3_sem_valor() {
    let k = chave("65", '1');
    for url in [format!("{SP}{k}|2|1|1|{}", hash()), format!("{SP}{k}|3|1")] {
        let Qr::Nota(n) = ler_qr(&url).unwrap() else {
            panic!()
        };
        assert_eq!(n.chave, k);
        assert_eq!(n.uf, "SP");
        assert_eq!(n.mes.to_string(), "2026-12");
        assert_eq!(n.emitente, "11222333000181");
        assert_eq!(n.modelo, Modelo::Consumidor);
        assert_eq!((n.serie, n.numero), (1, 123));
        assert!(!n.contingencia);
        assert_eq!((n.data, n.valor), (None, None));
        let d = format!("{n:?}");
        assert!(!d.contains("11222333000181") && !d.contains(&k), "{d}");
        assert!(
            d.contains("SP") && d.contains("Consumidor") && d.contains("contingencia"),
            "{d}"
        );
    }
}

#[test]
fn nota_em_contingencia_traz_dia_e_valor_e_descarta_o_consumidor() {
    let k = chave("65", '9');
    let v2 = format!("{SP}{k}|2|1|05|47.30|{}|1|{}", "6a".repeat(28), hash());
    let v3 = format!("{SP}{k}|3|1|05|47.30|2|52998224725|QXNzaW5hdHVyYQ==");
    for url in [v2, v3] {
        let Qr::Nota(n) = ler_qr(&url).unwrap() else {
            panic!()
        };
        assert!(n.contingencia);
        assert_eq!(n.data.map(|d| d.to_string()).as_deref(), Some("2026-12-05"));
        assert_eq!(n.valor.map(|v| v.centavos()), Some(4730));
        assert!(!format!("{n:?}").contains("52998224725"));
    }
    // Dia que nao existe, valor ilegivel.
    let ruim = format!("{SP}{k}|3|1|32|47.30|2|1|x");
    assert_eq!(ler_qr(&ruim), Err(QrRecusado::NotaValor));
    let ruim = format!("{SP}{k}|3|1|05|47,30|2|1|x");
    assert_eq!(ler_qr(&ruim), Err(QrRecusado::NotaValor));
    // Contingencia sem dia e valor (forma curta) nao e' o leiaute.
    assert_eq!(
        ler_qr(&format!("{SP}{k}|3|1")),
        Err(QrRecusado::NotaFormato)
    );
}

#[test]
fn nota_v1_antiga_e_url_codificada() {
    let k = chave("65", '1');
    let v1 = format!(
        "http://www.nfce.fazenda.sp.gov.br/NFCeConsultaPublica/Paginas/ConsultaQRCode.aspx?chNFe={k}&nVersao=100&tpAmb=1&cHashQRCode={}",
        hash()
    );
    assert!(matches!(ler_qr(&v1), Ok(Qr::Nota(_))));
    let codificada = format!("{SP}{k}%7C3%7C1");
    assert!(matches!(ler_qr(&codificada), Ok(Qr::Nota(_))));
    let sem_esquema = format!("www.nfce.fazenda.sp.gov.br/qrcode?p={k}|3|1");
    assert!(matches!(ler_qr(&sem_esquema), Ok(Qr::Nota(_))));
}

#[test]
fn nota_recusada_com_motivo() {
    let k = chave("65", '1');
    // Golpe: host parecido, fora da lista.
    for host in [
        "www.nfce.fazenda.sp.gov.br.exemplo.invalido",
        "nfce-sp.exemplo.invalido",
    ] {
        assert_eq!(
            ler_qr(&format!("https://{host}/qrcode?p={k}|3|1")),
            Err(QrRecusado::NotaEndereco),
            "{host}"
        );
    }
    // Endereco qualquer, sem cara de nota: nao e' nota nem Pix.
    assert_eq!(ler_qr("https://www.w3.org/"), Err(QrRecusado::Desconhecido));
    assert_eq!(ler_qr("texto qualquer"), Err(QrRecusado::Desconhecido));
    // Digito errado.
    let mut errada = k.clone();
    let ultimo = errada.pop().unwrap();
    errada.push(if ultimo == '9' {
        '0'
    } else {
        char::from(ultimo as u8 + 1)
    });
    assert_eq!(
        ler_qr(&format!("{SP}{errada}|3|1")),
        Err(QrRecusado::NotaChave)
    );
    // Nota de outro estado no endereco de SP.
    let mg = chave_de("31", "2612", "11222333000181", "65", '1');
    assert_eq!(
        ler_qr(&format!("{SP}{mg}|3|1")),
        Err(QrRecusado::NotaEstado)
    );
    // Homologacao: o host de producao nao atende ambiente 2.
    assert_eq!(ler_qr(&format!("{SP}{k}|3|2")), Err(QrRecusado::NotaEstado));
    let hml = format!(
        "https://www.homologacao.nfce.fazenda.sp.gov.br/qrcode?p={k}|2|2|1|{}",
        hash()
    );
    assert_eq!(ler_qr(&hml), Err(QrRecusado::NotaTeste));
    // Leiaute: versao desconhecida, partes a mais, hash que nao e' hexadecimal.
    assert_eq!(
        ler_qr(&format!("{SP}{k}|4|1")),
        Err(QrRecusado::NotaFormato)
    );
    assert_eq!(
        ler_qr(&format!("{SP}{k}|3|1|x")),
        Err(QrRecusado::NotaFormato)
    );
    assert_eq!(
        ler_qr(&format!("{SP}{k}|2|1|1|xyz")),
        Err(QrRecusado::NotaFormato)
    );
    assert_eq!(
        ler_qr(&format!("{SP}{k}|3|9")),
        Err(QrRecusado::NotaFormato)
    );
    assert_eq!(
        ler_qr("https://www.nfce.fazenda.sp.gov.br/qrcode"),
        Err(QrRecusado::NotaFormato)
    );
    // Modelo que nao e' nota.
    let m57 = chave("57", '1');
    assert_eq!(
        ler_qr(&format!("{SP}{m57}|3|1")),
        Err(QrRecusado::NotaChave)
    );
}

#[test]
fn cnpj_alfanumerico_na_chave() {
    let k = chave_de("35", "2612", "12ABC34501DE35", "65", '1');
    let Qr::Nota(n) = ler_qr(&format!("{SP}{k}|3|1")).unwrap() else {
        panic!()
    };
    assert_eq!(n.emitente, "12ABC34501DE35");
    // Letra fora do emitente: forma errada.
    let k = chave_de("35", "26A2", "11222333000181", "65", '1');
    assert_eq!(ler_qr(&format!("{SP}{k}|3|1")), Err(QrRecusado::NotaChave));
}

#[test]
fn texto_grande_e_recusado_antes_de_ler() {
    assert_eq!(ler_qr(&"0".repeat(QR_MAXIMO + 1)), Err(QrRecusado::Grande));
    // no limite exato o texto e' lido (e recusado pelo que e', nao pelo tamanho)
    assert_eq!(
        ler_qr(&"0".repeat(QR_MAXIMO)),
        Err(QrRecusado::Desconhecido)
    );
    // o maior QR Code que existe (versao 40, 2953 bytes) cabe no limite
    assert_eq!(ler_qr(&"0".repeat(2953)), Err(QrRecusado::Desconhecido));
}

#[test]
fn barra_invertida_no_endereco_e_o_host_que_o_navegador_abre() {
    let k = chave("65", '1');
    let golpe = format!("https://www.w3.org\\@www.nfce.fazenda.sp.gov.br/qrcode?p={k}|3|1");
    assert_eq!(ler_qr(&golpe), Err(QrRecusado::NotaEndereco));
}
