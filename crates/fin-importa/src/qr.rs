// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! O texto de um QR Code lido pela camera ou de uma imagem -> o que ele diz: um Pix (BR Code) ou uma nota fiscal.
//!
//! Aqui so' se le. O aplicativo nao tem internet: o que o QR nao traz escrito nao existe para ele.
//!
//! * **Pix:** TLV do EMV (`id` de 2 digitos, tamanho de 2, valor), CRC16-CCITT (polinomio 0x1021, inicio 0xFFFF)
//!   sobre o texto ate' o `6304` inclusive. Entrega o nome e a cidade de quem recebe e o valor, quando o QR traz
//!   (`54`); o Pix com valor so' na cobranca da internet (dinamico) chega sem valor. A chave Pix de quem recebe
//!   (que pode ser CPF, telefone ou e-mail) e' conferida e NUNCA entregue.
//! * **Nota fiscal:** o endereco de consulta com `p=chave|versao|ambiente|...`. Na emissao normal o QR traz so' a
//!   chave de acesso (estado, mes, emitente, numero): o valor e o dia so' vem na emissao em contingencia. O
//!   documento do consumidor, que a versao 3 em contingencia traz, e' descartado. Host fora da lista das
//!   Secretarias da Fazenda, chave com digito errado, estado da chave diferente do endereco e nota de teste
//!   (homologacao) sao recusados com o motivo.

use crate::qr_enderecos::ENDERECOS;
use fin_tipos::{Data, Dinheiro, Mes};
use std::fmt;
use thiserror::Error;

/// O maior texto de QR aceito (o QR Code versao 40 guarda menos que isso).
pub const QR_MAXIMO: usize = 8 * 1024;

/// O que o QR diz.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Qr {
    /// Um Pix a pagar.
    Pix(Pix),
    /// Uma nota fiscal.
    Nota(Nota),
}

/// Um Pix lido do BR Code.
#[derive(Clone, PartialEq, Eq)]
pub struct Pix {
    /// O nome de quem recebe (campo `59`), como o QR traz.
    pub recebedor: String,
    /// A cidade de quem recebe (campo `60`).
    pub cidade: String,
    /// O valor, quando o QR traz (campo `54`).
    pub valor: Option<Dinheiro>,
    /// Cobranca da internet (`01` = `12`, ou endereco no lugar da chave): o valor pode estar so' la'.
    pub dinamico: bool,
}

/// Nome e cidade de quem recebe sao dado de terceiro: o `Debug` nao mostra.
impl fmt::Debug for Pix {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Pix")
            .field("valor", &self.valor)
            .field("dinamico", &self.dinamico)
            .finish_non_exhaustive()
    }
}

/// O modelo da nota.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Modelo {
    /// Nota fiscal ao consumidor (modelo 65), a do caixa da loja.
    Consumidor,
    /// Nota fiscal (modelo 55).
    Nota,
}

/// Uma nota fiscal lida do QR.
#[derive(Clone, PartialEq, Eq)]
pub struct Nota {
    /// A chave de acesso, 44 posicoes: a mesma nota lida de novo tem a mesma chave.
    pub chave: String,
    /// A sigla do estado.
    pub uf: &'static str,
    /// O mes da emissao.
    pub mes: Mes,
    /// O CNPJ do emitente (14 posicoes; o de produtor pessoa fisica vem com o CPF completado por zeros).
    pub emitente: String,
    /// O modelo.
    pub modelo: Modelo,
    /// A serie.
    pub serie: u16,
    /// O numero.
    pub numero: u32,
    /// Emitida em contingencia (sem a Secretaria no ar): so' entao o QR traz dia e valor.
    pub contingencia: bool,
    /// O dia da emissao, quando o QR traz.
    pub data: Option<Data>,
    /// O valor total da nota, quando o QR traz.
    pub valor: Option<Dinheiro>,
}

/// A chave e o emitente identificam uma compra: o `Debug` mostra so' o que nao identifica.
impl fmt::Debug for Nota {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Nota")
            .field("uf", &self.uf)
            .field("mes", &self.mes)
            .field("modelo", &self.modelo)
            .field("contingencia", &self.contingencia)
            .field("data", &self.data)
            .field("valor", &self.valor)
            .finish_non_exhaustive()
    }
}

/// Por que o QR nao foi lido. O texto do QR nunca entra no erro.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum QrRecusado {
    /// Texto acima de [`QR_MAXIMO`].
    #[error("o codigo e' grande demais para um QR de pagamento ou de nota")]
    Grande,
    /// Nao e' Pix nem endereco de nota.
    #[error("o codigo nao e' um Pix nem uma nota fiscal")]
    Desconhecido,
    /// O CRC do BR Code nao confere: QR danificado ou alterado.
    #[error("o codigo Pix esta' danificado (a conferencia nao bate)")]
    PixConferencia,
    /// Campo fora do formato do BR Code.
    #[error("o codigo Pix esta' fora do formato")]
    PixFormato,
    /// BR Code de outro arranjo, ou Pix sem chave e sem endereco de cobranca.
    #[error("o codigo nao e' de um Pix")]
    PixSemArranjo,
    /// Valor ilegivel, zero ou acima do limite.
    #[error("o valor do Pix nao pode ser lido")]
    PixValor,
    /// O endereco nao e' de Secretaria da Fazenda conhecida.
    #[error("o endereco do QR nao e' de uma Secretaria da Fazenda: pode ser golpe")]
    NotaEndereco,
    /// O parametro `p` fora do formato.
    #[error("o QR da nota esta' fora do formato")]
    NotaFormato,
    /// Chave de acesso com digito ou forma errada.
    #[error("a chave de acesso da nota nao confere")]
    NotaChave,
    /// O estado, o modelo ou o ambiente da chave nao e' o do endereco.
    #[error("a nota nao e' do estado do endereco de consulta: pode ser golpe")]
    NotaEstado,
    /// Nota de teste (homologacao): nao vale como compra.
    #[error("e' uma nota de teste, sem valor")]
    NotaTeste,
    /// Valor ou dia ilegivel na nota em contingencia.
    #[error("o valor ou o dia da nota nao pode ser lido")]
    NotaValor,
}

/// Le o texto de um QR Code.
///
/// # Errors
/// [`QrRecusado`] com o motivo; o texto do QR nao entra no erro.
pub fn ler_qr(texto: &str) -> Result<Qr, QrRecusado> {
    if texto.len() > QR_MAXIMO {
        return Err(QrRecusado::Grande);
    }
    let texto = texto.trim_start_matches('\u{feff}').trim();
    if texto.starts_with("000201") {
        return ler_pix(texto).map(Qr::Pix);
    }
    if let Some((host, consulta)) = endereco(texto) {
        return ler_nota(&host, consulta).map(Qr::Nota);
    }
    Err(QrRecusado::Desconhecido)
}

// ------------------------------------------------------------------------------------------------------- Pix

const ARRANJO_PIX: &str = "br.gov.bcb.pix";

/// CRC16-CCITT (0x1021, inicio 0xFFFF, sem reflexao), em hexadecimal maiusculo de 4.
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

/// A sequencia TLV: `id` de 2 digitos, tamanho de 2 digitos (1 a 99, contado em caracteres) e o valor.
fn tlv(texto: &str) -> Result<Vec<(u8, &str)>, QrRecusado> {
    let mut campos = Vec::new();
    let mut resto = texto;
    while !resto.is_empty() {
        let cabeca = resto.get(..4).ok_or(QrRecusado::PixFormato)?;
        if !cabeca.bytes().all(|b| b.is_ascii_digit()) {
            return Err(QrRecusado::PixFormato);
        }
        let id: u8 = cabeca[..2].parse().map_err(|_| QrRecusado::PixFormato)?;
        let tamanho: usize = cabeca[2..].parse().map_err(|_| QrRecusado::PixFormato)?;
        if tamanho == 0 {
            return Err(QrRecusado::PixFormato);
        }
        let corpo = &resto[4..];
        let fim = corpo
            .char_indices()
            .nth(tamanho)
            .map_or_else(
                || (corpo.chars().count() == tamanho).then_some(corpo.len()),
                |(i, _)| Some(i),
            )
            .ok_or(QrRecusado::PixFormato)?;
        campos.push((id, &corpo[..fim]));
        resto = &corpo[fim..];
    }
    Ok(campos)
}

fn ler_pix(texto: &str) -> Result<Pix, QrRecusado> {
    // O CRC e' o ultimo campo: `6304` + 4 hexadecimais.
    let corte = texto
        .len()
        .checked_sub(4)
        .filter(|&i| texto.is_char_boundary(i))
        .ok_or(QrRecusado::PixFormato)?;
    let (corpo, lido) = texto.split_at(corte);
    if !corpo.ends_with("6304") || !lido.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(QrRecusado::PixFormato);
    }
    let lido = u16::from_str_radix(lido, 16).map_err(|_| QrRecusado::PixFormato)?;
    if crc16(corpo.as_bytes()) != lido {
        return Err(QrRecusado::PixConferencia);
    }
    let mut formato = false;
    let mut moeda = false;
    let mut pais = false;
    let mut arranjo = false;
    let mut com_chave = false;
    let mut com_endereco = false;
    let mut dinamico = false;
    let mut valor = None;
    let mut recebedor = String::new();
    let mut cidade = String::new();
    for (id, conteudo) in tlv(texto)? {
        match id {
            0 => formato = conteudo == "01",
            1 => dinamico |= conteudo == "12",
            26..=51 if !arranjo => {
                let sub = tlv(conteudo)?;
                if sub
                    .iter()
                    .any(|(s, v)| *s == 0 && v.eq_ignore_ascii_case(ARRANJO_PIX))
                {
                    arranjo = true;
                    com_chave = sub.iter().any(|(s, v)| *s == 1 && !v.trim().is_empty());
                    com_endereco = sub.iter().any(|(s, v)| *s == 25 && !v.trim().is_empty());
                }
            }
            53 => moeda = conteudo == "986",
            54 => valor = Some(valor_com_ponto(conteudo).ok_or(QrRecusado::PixValor)?),
            58 => pais = conteudo == "BR",
            59 => recebedor = juntar_espacos(conteudo),
            60 => cidade = juntar_espacos(conteudo),
            _ => {}
        }
    }
    if !formato || !moeda || !pais {
        return Err(QrRecusado::PixFormato);
    }
    if !arranjo || !(com_chave || com_endereco) {
        return Err(QrRecusado::PixSemArranjo);
    }
    if valor.is_some_and(|v: Dinheiro| v.centavos() <= 0) {
        return Err(QrRecusado::PixValor);
    }
    Ok(Pix {
        recebedor,
        cidade,
        valor,
        dinamico: dinamico || (com_endereco && !com_chave),
    })
}

/// Valor com ponto decimal e ate' 2 casas, sem sinal e sem milhar (`54` do BR Code, `vNF` do QR da nota).
fn valor_com_ponto(texto: &str) -> Option<Dinheiro> {
    let (inteiro, decimal) = texto.split_once('.').unwrap_or((texto, ""));
    let digitos = |t: &str| t.bytes().all(|b| b.is_ascii_digit());
    if inteiro.is_empty() || decimal.len() > 2 || !digitos(inteiro) || !digitos(decimal) {
        return None;
    }
    let reais: i64 = inteiro.parse().ok()?;
    let centavos: i64 = format!("{decimal:0<2}").parse().ok()?;
    let valor = Dinheiro::de_centavos(reais.checked_mul(100)?.checked_add(centavos)?);
    valor.dentro_do_limite().then_some(valor)
}

fn juntar_espacos(texto: &str) -> String {
    texto.split_whitespace().collect::<Vec<_>>().join(" ")
}

// ------------------------------------------------------------------------------------------------------ nota

/// `http(s)://host[:porta]/caminho?consulta` -> (host em minusculas, consulta). Sem esquema, so' se o host for um
/// da lista.
fn endereco(texto: &str) -> Option<(String, &str)> {
    let sem_esquema = depois_do_prefixo(texto, "https://")
        .or_else(|| depois_do_prefixo(texto, "http://"))
        .unwrap_or(texto);
    // O navegador le `\` como `/` no endereco http(s): `golpe\@host-da-lista/` abre `golpe`.
    let fim_host = sem_esquema
        .find(['/', '\\', '?', '#'])
        .unwrap_or(sem_esquema.len());
    let autoridade = &sem_esquema[..fim_host];
    let com_porta = autoridade.rsplit_once('@').map_or(autoridade, |(_, h)| h);
    let host = match com_porta.split_once(':') {
        Some((h, _)) => h,
        None => com_porta,
    }
    .to_ascii_lowercase();
    if host.is_empty() {
        return None;
    }
    if sem_esquema.len() == texto.len() && !ENDERECOS.iter().any(|e| e.0 == host) {
        return None;
    }
    let depois = &sem_esquema[fim_host..];
    let sem_fragmento = depois.split_once('#').map_or(depois, |(antes, _)| antes);
    // Endereco sem `?`: nenhum parametro (a nota cai em "fora do formato").
    let consulta = sem_fragmento.split_once('?').map_or("", |(_, q)| q);
    Some((host, consulta))
}

/// O texto depois do prefixo, sem diferenca de caixa (`HTTPS://` e' `https://`).
fn depois_do_prefixo<'a>(texto: &'a str, prefixo: &str) -> Option<&'a str> {
    texto
        .get(..prefixo.len())
        .filter(|inicio| inicio.eq_ignore_ascii_case(prefixo))
        .map(|_| &texto[prefixo.len()..])
}

/// O valor de um parametro da consulta, pelo nome sem caixa, com `%XX` decodificado (so' ASCII).
fn parametro(consulta: &str, nome: &str) -> Option<String> {
    consulta.split('&').find_map(|par| {
        let (k, v) = par.split_once('=')?;
        k.eq_ignore_ascii_case(nome).then(|| decodificar_url(v))
    })
}

fn decodificar_url(texto: &str) -> String {
    let b = texto.as_bytes();
    let mut saida = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        let hex = |c: u8| (c as char).to_digit(16);
        match (
            b[i],
            b.get(i + 1).copied().and_then(hex),
            b.get(i + 2).copied().and_then(hex),
        ) {
            (b'%', Some(a), Some(c)) if a < 8 => {
                // `a < 8`: so' ASCII; o resto fica como veio.
                saida.push(u8::try_from(a * 16 + c).unwrap_or(b'?'));
                i += 3;
            }
            (c, _, _) => {
                saida.push(c);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&saida).into_owned()
}

/// A sigla do estado pelo codigo do IBGE.
fn uf(codigo: &str) -> Option<&'static str> {
    Some(match codigo {
        "11" => "RO",
        "12" => "AC",
        "13" => "AM",
        "14" => "RR",
        "15" => "PA",
        "16" => "AP",
        "17" => "TO",
        "21" => "MA",
        "22" => "PI",
        "23" => "CE",
        "24" => "RN",
        "25" => "PB",
        "26" => "PE",
        "27" => "AL",
        "28" => "SE",
        "29" => "BA",
        "31" => "MG",
        "32" => "ES",
        "33" => "RJ",
        "35" => "SP",
        "41" => "PR",
        "42" => "SC",
        "43" => "RS",
        "50" => "MS",
        "51" => "MT",
        "52" => "GO",
        "53" => "DF",
        _ => return None,
    })
}

/// A chave de acesso confere: 44 posicoes, digitos fora do emitente (o CNPJ alfanumerico tem letra nas 12
/// primeiras do emitente), digito verificador modulo 11 com o peso da letra = codigo ASCII - 48.
fn chave_confere(chave: &str) -> bool {
    let b = chave.as_bytes();
    if b.len() != 44 {
        return false;
    }
    let forma = b.iter().enumerate().all(|(i, c)| {
        if (6..18).contains(&i) {
            c.is_ascii_digit() || c.is_ascii_uppercase()
        } else {
            c.is_ascii_digit()
        }
    });
    if !forma {
        return false;
    }
    let soma: u32 = b[..43]
        .iter()
        .rev()
        .zip((0u32..).map(|i| 2 + i % 8))
        .map(|(c, peso)| (u32::from(*c) - 48) * peso)
        .sum();
    let resto = soma % 11;
    let dv = if resto < 2 { 0 } else { 11 - resto };
    u32::from(b[43] - b'0') == dv
}

fn ler_nota(host: &str, consulta: &str) -> Result<Nota, QrRecusado> {
    let alvos: Vec<&(&str, &str, u8, u8)> = ENDERECOS.iter().filter(|e| e.0 == host).collect();
    if alvos.is_empty() {
        // Endereco qualquer (cardapio, site): so' e' golpe de nota se tiver a cara de uma.
        let cara_de_nota = parametro(consulta, "p").is_some_and(|p| p.contains('|'))
            || parametro(consulta, "chNFe").is_some();
        return Err(if cara_de_nota {
            QrRecusado::NotaEndereco
        } else {
            QrRecusado::Desconhecido
        });
    }
    // (chave, ambiente, dia, valor)
    let (chave, ambiente, dia, valor) = if let Some(p) = parametro(consulta, "p") {
        let partes: Vec<&str> = p.split('|').map(str::trim).collect();
        let Some(&versao) = partes.get(1) else {
            return Err(QrRecusado::NotaFormato);
        };
        let em_contingencia = match (versao, partes.len()) {
            ("2", 5) | ("3", 3) => false,
            ("2" | "3", 8) => true,
            _ => return Err(QrRecusado::NotaFormato),
        };
        if versao == "2" {
            // `...|idCSC|hash`: id numerico e hash SHA-1 em hexadecimal.
            let n = partes.len();
            let hash_ok =
                partes[n - 1].len() == 40 && partes[n - 1].bytes().all(|b| b.is_ascii_hexdigit());
            if !hash_ok || !partes[n - 2].bytes().all(|b| b.is_ascii_digit()) {
                return Err(QrRecusado::NotaFormato);
            }
        }
        let (dia, valor) = if em_contingencia {
            (Some(partes[3].to_string()), Some(partes[4].to_string()))
        } else {
            (None, None)
        };
        (
            partes[0].to_ascii_uppercase(),
            partes[2].to_string(),
            dia,
            valor,
        )
    } else if let Some(chave) = parametro(consulta, "chNFe") {
        // Versao 1 (antiga): `?chNFe=...&nVersao=100&tpAmb=...&...&cHashQRCode=...`.
        let ambiente = parametro(consulta, "tpAmb").ok_or(QrRecusado::NotaFormato)?;
        if parametro(consulta, "cHashQRCode").is_none() {
            return Err(QrRecusado::NotaFormato);
        }
        (
            chave.trim().to_ascii_uppercase(),
            ambiente.trim().to_string(),
            None,
            None,
        )
    } else {
        return Err(QrRecusado::NotaFormato);
    };
    if !chave_confere(&chave) {
        return Err(QrRecusado::NotaChave);
    }
    let sigla = uf(&chave[..2]).ok_or(QrRecusado::NotaChave)?;
    let modelo = match &chave[20..22] {
        "65" => Modelo::Consumidor,
        "55" => Modelo::Nota,
        _ => return Err(QrRecusado::NotaChave),
    };
    let ambiente: u8 = match ambiente.as_str() {
        "1" => 1,
        "2" => 2,
        _ => return Err(QrRecusado::NotaFormato),
    };
    let numero_modelo = if modelo == Modelo::Consumidor { 65 } else { 55 };
    if !alvos
        .iter()
        .any(|e| e.1 == sigla && e.2 == numero_modelo && e.3 == ambiente)
    {
        return Err(QrRecusado::NotaEstado);
    }
    if ambiente == 2 {
        return Err(QrRecusado::NotaTeste);
    }
    let ano: u16 = 2000
        + chave[2..4]
            .parse::<u16>()
            .map_err(|_| QrRecusado::NotaChave)?;
    let mes_numero: u8 = chave[4..6].parse().map_err(|_| QrRecusado::NotaChave)?;
    let mes = Mes::novo(ano, mes_numero).map_err(|_| QrRecusado::NotaChave)?;
    let contingencia = &chave[34..35] == "9";
    if dia.is_some() != contingencia {
        // Contingencia sem dia e valor (ou o contrario) nao e' o leiaute.
        return Err(QrRecusado::NotaFormato);
    }
    let data = match dia {
        Some(d) => {
            let d: u8 = (d.len() == 2 && d.bytes().all(|b| b.is_ascii_digit()))
                .then(|| d.parse().ok())
                .flatten()
                .ok_or(QrRecusado::NotaValor)?;
            Some(Data::nova(ano, mes_numero, d).map_err(|_| QrRecusado::NotaValor)?)
        }
        None => None,
    };
    let valor = match valor {
        Some(v) => Some(
            valor_com_ponto(&v)
                .filter(|v| v.centavos() > 0)
                .ok_or(QrRecusado::NotaValor)?,
        ),
        None => None,
    };
    Ok(Nota {
        uf: sigla,
        mes,
        emitente: chave[6..20].to_string(),
        modelo,
        serie: chave[22..25].parse().map_err(|_| QrRecusado::NotaChave)?,
        numero: chave[25..34].parse().map_err(|_| QrRecusado::NotaChave)?,
        contingencia,
        data,
        valor,
        chave,
    })
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn crc_do_vetor_conhecido() {
        // CRC-16/CCITT-FALSE de "123456789" = 0x29B1 (vetor de conferencia do algoritmo).
        assert_eq!(crc16(b"123456789"), 0x29B1);
    }

    #[test]
    fn tlv_conta_caracteres() {
        let c = tlv("0003abç5902xy").unwrap();
        assert_eq!(c, vec![(0, "abç"), (59, "xy")]);
        assert!(tlv("0005abc").is_err());
        assert!(tlv("00").is_err());
        assert!(tlv("0000").is_err());
        assert!(tlv("a001x").is_err());
    }

    #[test]
    fn digito_da_chave() {
        let base = "3526121122233300018165001000000123100000001";
        let dv = (0..10)
            .find(|d| chave_confere(&format!("{base}{d}")))
            .expect("algum digito confere");
        assert!(!chave_confere(&format!("{base}{}", (dv + 1) % 10)));
        assert!(!chave_confere(base));
    }

    /// Todo endereco da lista le a nota do proprio estado e modelo: a tabela do IBGE aqui e' escrita a parte, e a de
    /// producao tem de dar a mesma sigla (mutacao E6a 21/12: braco tirado da tabela, modelo trocado).
    #[test]
    fn todo_endereco_le_a_nota_do_seu_estado() {
        const IBGE: [(&str, &str); 27] = [
            ("RO", "11"),
            ("AC", "12"),
            ("AM", "13"),
            ("RR", "14"),
            ("PA", "15"),
            ("AP", "16"),
            ("TO", "17"),
            ("MA", "21"),
            ("PI", "22"),
            ("CE", "23"),
            ("RN", "24"),
            ("PB", "25"),
            ("PE", "26"),
            ("AL", "27"),
            ("SE", "28"),
            ("BA", "29"),
            ("MG", "31"),
            ("ES", "32"),
            ("RJ", "33"),
            ("SP", "35"),
            ("PR", "41"),
            ("SC", "42"),
            ("RS", "43"),
            ("MS", "50"),
            ("MT", "51"),
            ("GO", "52"),
            ("DF", "53"),
        ];
        let mut estados = std::collections::BTreeSet::new();
        for &(host, sigla, modelo, ambiente) in ENDERECOS {
            let codigo = IBGE
                .iter()
                .find(|(s, _)| *s == sigla)
                .expect("sigla da lista")
                .1;
            // estado, AAMM, CNPJ, modelo, serie, numero, emissao normal, codigo: 43 posicoes
            let base = format!("{codigo}261211222333000181{modelo}001000000123100000042");
            assert_eq!(base.len(), 43);
            let base = base.as_str();
            let dv = (0..10)
                .find(|d| chave_confere(&format!("{base}{d}")))
                .expect("digito");
            let url = format!("https://{host}/qrcode?p={base}{dv}|3|{ambiente}");
            let lido = ler_qr(&url);
            if ambiente == 2 {
                assert_eq!(lido, Err(QrRecusado::NotaTeste), "{host} {sigla} {modelo}");
                continue;
            }
            let Ok(Qr::Nota(n)) = lido else {
                panic!("{host} {sigla} {modelo}: {lido:?}")
            };
            assert_eq!(n.uf, sigla);
            assert_eq!(
                n.modelo,
                if modelo == 65 {
                    Modelo::Consumidor
                } else {
                    Modelo::Nota
                }
            );
            estados.insert(sigla);
        }
        assert_eq!(estados.len(), 27, "todo estado tem endereco de producao");
    }

    #[test]
    fn url_sem_esquema_so_da_lista() {
        assert!(endereco("www.nfce.fazenda.sp.gov.br/qrcode?p=1").is_some());
        assert!(endereco("exemplo.invalido/qrcode?p=1").is_none());
        let (h, q) = endereco("HTTPS://WWW.NFCE.Fazenda.SP.gov.br:443/x?p=a%7Cb#f").unwrap();
        assert_eq!(h, "www.nfce.fazenda.sp.gov.br");
        assert_eq!(parametro(q, "P").as_deref(), Some("a|b"));
    }
}
