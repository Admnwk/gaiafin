// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A planilha de texto (CSV): registros com aspas e o leitor pelo molde.

use crate::leitura::{
    aviso_de_corte, ContaDoArquivo, ErroDeLeitura, Leitura, Linha, Motivo, NaoLida, TipoNoArquivo,
};
use crate::molde::{
    alguma_data, fala_em_real, indice, ler_data, moeda_da_coluna, ColunaDeValor, Molde,
};
use crate::texto::{decodificar, descricao};
use crate::valor::de_planilha;
use crate::ARQUIVO_MAXIMO;
use fin_tipos::texto::{dobrar, para_busca};
use fin_tipos::Dinheiro;

/// Um registro da planilha.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Registro {
    /// A linha do arquivo em que ele comeca, a partir de 1.
    pub(crate) linha: u32,
    /// Os campos, sem as aspas.
    pub(crate) campos: Vec<String>,
    /// O texto do registro como veio.
    pub(crate) cru: String,
}

impl Registro {
    /// Todos os campos em branco (linha vazia).
    pub(crate) fn vazio(&self) -> bool {
        self.campos.iter().all(|c| c.trim().is_empty())
    }
}

/// Os registros do texto. Campo entre aspas pode ter o separador, quebra de linha e aspas dobradas (`""`).
/// Fim de linha `\r\n`, `\n` ou `\r`.
///
/// A aspa que abre um campo e nao fecha (`"15 POL TV`) e' uma letra como as outras: lida como abertura, ela engolia as
/// linhas seguintes sem dizer nada.
pub(crate) fn registros(texto: &str, separador: char) -> Vec<Registro> {
    let mut saida = Vec::new();
    let mut campos = Vec::new();
    let mut campo = String::new();
    let mut linha = 1u32;
    let mut comeco = 1u32;
    let mut inicio_do_registro = 0usize;
    let mut pos = 0usize;
    // o fim do ultimo pedaco entre aspas: a aspa logo depois dele nao abre outro
    let mut depois_das_aspas = usize::MAX;
    while let Some(letra) = texto[pos..].chars().next() {
        if letra == '\n' || letra == '\r' {
            campos.push(std::mem::take(&mut campo));
            saida.push(Registro {
                linha: comeco,
                campos: std::mem::take(&mut campos),
                cru: sem_cr(&texto[inicio_do_registro..pos]),
            });
            pos += if texto[pos..].starts_with("\r\n") {
                2
            } else {
                1
            };
            linha += 1;
            comeco = linha;
            inicio_do_registro = pos;
            continue;
        }
        if letra == '"' && campo.is_empty() && pos != depois_das_aspas {
            if let Some(fim) = fim_das_aspas(texto, pos, separador) {
                let dentro = sem_cr(&texto[pos + 1..fim]);
                linha = linha.saturating_add(quebras(&dentro));
                campo.push_str(&dentro.replace("\"\"", "\""));
                pos = fim + 1;
                depois_das_aspas = pos;
                continue;
            }
        }
        if letra == separador {
            campos.push(std::mem::take(&mut campo));
        } else {
            campo.push(letra);
        }
        pos += letra.len_utf8();
    }
    if inicio_do_registro < texto.len() {
        campos.push(campo);
        saida.push(Registro {
            linha: comeco,
            campos,
            cru: sem_cr(&texto[inicio_do_registro..]),
        });
    }
    saida
}

/// O texto com todo fim de linha escrito `\n`.
fn sem_cr(texto: &str) -> String {
    texto.replace("\r\n", "\n").replace('\r', "\n")
}

fn quebras(texto: &str) -> u32 {
    // CALADO-OK: mais de 4 bilhoes de linhas nao cabem no arquivo aceito (20 MiB)
    u32::try_from(texto.bytes().filter(|b| *b == b'\n').count()).unwrap_or(u32::MAX)
}

/// Onde fecha a aspa aberta em `abre`; `None` se ela nao abre campo nenhum. Na mesma linha, a primeira aspa que nao e'
/// dobrada fecha. Se antes dela houver quebra de linha, ela so' fecha quando o campo acaba ali (separador, fim de linha
/// ou fim do texto) e nenhum pedaco dele e' uma data: senao e' a aspa solta de outra linha (`"15 POL` numa e `TV 20"`
/// noutra), e as linhas do meio sumiriam dentro do campo.
fn fim_das_aspas(texto: &str, abre: usize, separador: char) -> Option<usize> {
    let mut pos = abre + 1;
    loop {
        let fim = pos + texto[pos..].find('"')?;
        let depois = &texto[fim + 1..];
        if depois.starts_with('"') {
            pos = fim + 2;
            continue;
        }
        let acaba = depois.is_empty() || depois.starts_with([separador, '\n', '\r']);
        let dentro = &texto[abre..fim];
        if !dentro.contains(['\n', '\r']) {
            return Some(fim);
        }
        let engole_linha = || {
            dentro
                .split([separador, '\n', '\r'])
                .any(|parte| alguma_data(parte.trim()))
        };
        return (acaba && !engole_linha()).then_some(fim);
    }
}

/// Le a planilha pelo molde. As linhas antes do cabecalho e as em branco sao puladas; toda outra linha vira
/// lancamento ou vai para as nao lidas.
///
/// # Errors
/// [`ErroDeLeitura::Grande`] acima de [`ARQUIVO_MAXIMO`]; [`ErroDeLeitura::MoldeInvalido`] se o molde nao servir.
pub fn ler_csv(bytes: &[u8], molde: &Molde) -> Result<Leitura, ErroDeLeitura> {
    if bytes.len() > ARQUIVO_MAXIMO {
        return Err(ErroDeLeitura::Grande);
    }
    let maior = molde.conferir()?;
    let texto = decodificar(bytes);
    let mut leitura = Leitura::default();
    let mut linhas = Vec::new();
    let mut cortadas = 0u32;
    let mut moeda = None;
    let mut coluna_da_moeda = None;
    let primeira = molde.cabecalho.map_or(1, |c| c.saturating_add(2));
    for registro in registros(&texto, molde.separador) {
        if registro.linha.checked_add(1) == Some(primeira) {
            match moeda_do_valor(&registro.campos, molde.valor) {
                NoCabecalho::Real => moeda = None,
                NoCabecalho::Outra(outra) => moeda = Some(outra),
                NoCabecalho::NaoDiz => coluna_da_moeda = coluna_de_moeda(&registro.campos),
            }
        } else if registro.linha < primeira && moeda.is_none() {
            moeda = moeda_do_preambulo(&registro.campos);
        }
        if registro.linha < primeira || registro.vazio() {
            continue;
        }
        if registro.campos.len() <= maior {
            leitura.nao_lidas.push(NaoLida::nova(
                registro.linha,
                Motivo::Colunas,
                &registro.cru,
            ));
            continue;
        }
        match linha(&registro.campos, molde) {
            Ok((linha, cortada)) => {
                cortadas += u32::from(cortada);
                if moeda.is_none() {
                    moeda = coluna_da_moeda
                        .and_then(|c| registro.campos.get(c))
                        .and_then(|celula| moeda_da_celula(celula));
                }
                linhas.push(linha);
            }
            Err(motivo) => {
                leitura
                    .nao_lidas
                    .push(NaoLida::nova(registro.linha, motivo, &registro.cru))
            }
        }
    }
    leitura.contas.push(ContaDoArquivo {
        banco: None,
        conta: None,
        tipo: TipoNoArquivo::Desconhecida,
        moeda,
        saldo: None,
        linhas,
    });
    leitura.avisos.extend(aviso_de_corte(cortadas));
    Ok(leitura)
}

/// O que o cabecalho da coluna do valor diz da moeda.
enum NoCabecalho {
    Real,
    Outra(String),
    NaoDiz,
}

fn moeda_do_valor(cabecalho: &[String], valor: ColunaDeValor) -> NoCabecalho {
    let colunas = match valor {
        ColunaDeValor::Uma(c) => [Some(c), None],
        ColunaDeValor::DebitoCredito { debito, credito } => [Some(debito), Some(credito)],
    };
    let nomes: Vec<String> = colunas
        .into_iter()
        .flatten()
        .filter_map(|c| cabecalho.get(indice(c)))
        .map(|nome| dobrar(nome.trim()))
        .collect();
    if let Some(outra) = nomes.iter().find_map(|n| moeda_da_coluna(n)) {
        NoCabecalho::Outra(outra.to_string())
    } else if nomes.iter().any(|n| fala_em_real(n)) {
        NoCabecalho::Real
    } else {
        NoCabecalho::NaoDiz
    }
}

/// A coluna que diz a moeda de cada linha.
fn coluna_de_moeda(cabecalho: &[String]) -> Option<usize> {
    cabecalho.iter().position(|nome| {
        let nome = dobrar(nome.trim());
        ["moeda", "currency"].iter().any(|m| nome.starts_with(m))
    })
}

/// A moeda escrita numa celula da coluna `Moeda`; `None` se for o real (`986` e' o numero dele) ou se estiver vazia.
fn moeda_da_celula(celula: &str) -> Option<String> {
    let texto = celula.trim();
    let dobrado = dobrar(texto);
    // `10,00` e' um valor, e nao o nome de uma moeda
    let e_valor = texto.contains(|c: char| c.is_ascii_digit()) && texto.contains([',', '.']);
    if texto.is_empty() || e_valor || dobrado == "986" || fala_em_real(&dobrado) {
        return None;
    }
    Some(match moeda_da_coluna(&dobrado) {
        Some(codigo) => codigo.to_string(),
        None => texto.chars().take(12).collect(),
    })
}

/// A moeda que uma linha de antes do cabecalho diz (`Moeda: USD`, ou `Moeda` numa celula e `USD` na outra), se nao for o
/// real.
fn moeda_do_preambulo(campos: &[String]) -> Option<String> {
    let linha = campos.join(":");
    let (rotulo, moeda) = linha.split_once(':')?;
    if !["moeda", "currency"].contains(&dobrar(rotulo.trim()).as_str()) {
        return None;
    }
    moeda_da_celula(moeda.trim_matches([':', ' ']))
}

/// O campo da coluna, sem espacos nas pontas (a coluna existe: o chamador conferiu o tamanho).
fn campo(campos: &[String], coluna: u32) -> &str {
    campos[indice(coluna)].trim()
}

fn opcional(campos: &[String], coluna: Option<u32>) -> Option<String> {
    coluna
        .map(|c| campo(campos, c))
        .filter(|t| !t.is_empty())
        .map(str::to_string)
}

fn linha(campos: &[String], molde: &Molde) -> Result<(Linha, bool), Motivo> {
    let partes: Vec<&str> = molde
        .colunas_descricao
        .iter()
        .map(|&c| campo(campos, c))
        .filter(|t| !t.is_empty())
        .collect();
    let (descricao, cortada) = descricao(&partes.join(" - "));
    if e_saldo(&descricao) {
        return Err(Motivo::Saldo);
    }
    let data = ler_data(campo(campos, molde.coluna_data), molde.data).ok_or(Motivo::Data)?;
    let mut valor = match molde.valor {
        ColunaDeValor::Uma(c) => {
            de_planilha(campo(campos, c), molde.decimal).ok_or(Motivo::Valor)?
        }
        ColunaDeValor::DebitoCredito { debito, credito } => {
            let d = da_coluna(campo(campos, debito), molde)?;
            let c = da_coluna(campo(campos, credito), molde)?;
            // a coluna que a linha nao usa vem vazia ou zerada, conforme o banco
            match (d, c) {
                (None, None) => return Err(Motivo::Valor),
                (Some(d), None | Some(Dinheiro::ZERO)) => negativo(d),
                (None | Some(Dinheiro::ZERO), Some(c)) => {
                    negativo(c).oposto().map_err(|_| Motivo::Valor)?
                }
                (Some(_), Some(_)) => return Err(Motivo::Valor),
            }
        }
    };
    if molde.inverter {
        valor = valor.oposto().map_err(|_| Motivo::Valor)?;
    }
    if valor == Dinheiro::ZERO {
        return Err(Motivo::ValorZero);
    }
    let linha = Linha {
        data,
        valor,
        descricao,
        fitid: opcional(campos, molde.coluna_fitid),
        numero: opcional(campos, molde.coluna_numero),
    };
    Ok((linha, cortada))
}

/// O valor da coluna de debito ou de credito; `None` quando ela esta' vazia (ou so' com o traco de quem nao tem valor).
fn da_coluna(celula: &str, molde: &Molde) -> Result<Option<Dinheiro>, Motivo> {
    if celula.is_empty() || celula == "-" {
        return Ok(None);
    }
    de_planilha(celula, molde.decimal)
        .map(Some)
        .ok_or(Motivo::Valor)
}

/// O valor como saida, seja qual for o sinal escrito (coluna de debito com ou sem o `-`).
fn negativo(valor: Dinheiro) -> Dinheiro {
    Dinheiro::de_centavos(-valor.centavos().abs())
}

/// Linha de saldo (`SALDO ANTERIOR`, `Saldo do dia`): a descricao comeca pela palavra saldo.
fn e_saldo(descricao: &str) -> bool {
    let dobrada = para_busca(descricao);
    dobrada == "saldo" || dobrada.starts_with("saldo ")
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::molde::{Decimal, FormatoDeData};

    fn campos(texto: &str, separador: char) -> Vec<(u32, Vec<String>)> {
        registros(texto, separador)
            .into_iter()
            .map(|r| (r.linha, r.campos))
            .collect()
    }

    fn v(t: &[&str]) -> Vec<String> {
        t.iter().map(|s| (*s).to_string()).collect()
    }

    #[test]
    fn saldo_com_caractere_invisivel_continua_saldo() {
        assert!(e_saldo("SALDO"));
        assert!(e_saldo("\u{FEFF}Sal\u{200B}do do dia"));
        assert!(!e_saldo("Saldos e retalhos"));
    }

    #[test]
    fn aspas_quebras_e_fins_de_linha() {
        assert_eq!(
            campos("a;\"b;c\";\"d\"\"e\"\r\n\"x\ny\";z\rfim", ';'),
            vec![
                (1, v(&["a", "b;c", "d\"e"])),
                (2, v(&["x\ny", "z"])),
                (4, v(&["fim"]))
            ]
        );
        assert_eq!(
            campos("a,b\n\n", ','),
            vec![(1, v(&["a", "b"])), (2, v(&[""]))]
        );
        assert_eq!(campos("a,\"b\"c,", ','), vec![(1, v(&["a", "bc", ""]))]);
        assert_eq!(campos("x\"y\",z", ','), vec![(1, v(&["x\"y\"", "z"]))]);
        assert_eq!(campos("", ','), vec![]);
        assert_eq!(campos(";", ';'), vec![(1, v(&["", ""]))]);
        let r = registros("a;\"b\"\"\"\r\nc", ';');
        assert_eq!(r[0].cru, "a;\"b\"\"\"");
        assert_eq!(r[1].linha, 2);
    }

    #[test]
    fn aspa_que_nao_fecha_nao_engole_as_linhas_seguintes() {
        assert_eq!(
            campos("1;\"15 POL TV\n2;B\n3;C", ';'),
            vec![
                (1, v(&["1", "\"15 POL TV"])),
                (2, v(&["2", "B"])),
                (3, v(&["3", "C"]))
            ]
        );
        // duas aspas soltas em linhas diferentes nao formam um campo
        assert_eq!(
            campos("1;\"15 POL\r\n2;B\r\n3;\"20 POL\r\n4;D", ';'),
            vec![
                (1, v(&["1", "\"15 POL"])),
                (2, v(&["2", "B"])),
                (3, v(&["3", "\"20 POL"])),
                (4, v(&["4", "D"]))
            ]
        );
        // nem quando a segunda termina o campo da linha dela
        assert_eq!(
            campos(
                "01/12/2026;\"15 POL TV;10\n02/12/2026;B;20\n03/12/2026;TV 20\";30",
                ';'
            ),
            vec![
                (1, v(&["01/12/2026", "\"15 POL TV", "10"])),
                (2, v(&["02/12/2026", "B", "20"])),
                (3, v(&["03/12/2026", "TV 20\"", "30"]))
            ]
        );
        // o separador dentro do campo de varias linhas nao o parte
        assert_eq!(
            campos("01/12/2026,-5.00,\"Loja\nRua X, 10\"\n", ','),
            vec![(1, v(&["01/12/2026", "-5.00", "Loja\nRua X, 10"]))]
        );
        // o campo de varias linhas de verdade fecha antes do separador, do fim de linha ou do fim do texto
        assert_eq!(
            campos("\"x\r\n\"\"y\"\"\";z\n\"k\nw\"", ';'),
            vec![(1, v(&["x\n\"y\"", "z"])), (3, v(&["k\nw"]))]
        );
        assert_eq!(campos("\"", ';'), vec![(1, v(&["\""]))]);
        assert_eq!(campos("\"\";a", ';'), vec![(1, v(&["", "a"]))]);
        assert_eq!(campos("\"\"\"\";a", ';'), vec![(1, v(&["\"", "a"]))]);
    }

    #[test]
    fn debito_e_credito_com_a_coluna_nao_usada_zerada() {
        let molde = Molde {
            valor: ColunaDeValor::DebitoCredito {
                debito: 2,
                credito: 3,
            },
            colunas_descricao: vec![1],
            coluna_fitid: None,
            inverter: false,
            ..molde()
        };
        let texto = "01/12/2026;A;10,00;0,00\n02/12/2026;B;0,00;20,00\n03/12/2026;C;-;30,00\n\
04/12/2026;D;-40,00;\n05/12/2026;E;0,00;0,00\n06/12/2026;F;;\n07/12/2026;G;1,00;2,00\n\
08/12/2026;H;x;2,00\n09/12/2026;I;0,00;\n10/12/2026;J;;0,00\n";
        let leitura = ler_csv(texto.as_bytes(), &molde).expect("le");
        let valores: Vec<i64> = leitura.contas[0]
            .linhas
            .iter()
            .map(|l| l.valor.centavos())
            .collect();
        assert_eq!(valores, vec![-1000, 2000, 3000, -4000]);
        let motivos: Vec<_> = leitura
            .nao_lidas
            .iter()
            .map(|n| (n.onde, n.motivo))
            .collect();
        assert_eq!(
            motivos,
            vec![
                (5, Motivo::ValorZero),
                (6, Motivo::Valor),
                (7, Motivo::Valor),
                (8, Motivo::Valor),
                (9, Motivo::ValorZero),
                (10, Motivo::ValorZero)
            ]
        );
    }

    fn molde() -> Molde {
        Molde {
            separador: ';',
            decimal: Decimal::Virgula,
            data: FormatoDeData::DiaMesAno,
            cabecalho: None,
            coluna_data: 0,
            colunas_descricao: vec![1, 2],
            valor: ColunaDeValor::Uma(3),
            coluna_numero: None,
            coluna_fitid: Some(4),
            inverter: true,
        }
    }

    #[test]
    fn inverter_juntar_descricao_e_fitid() {
        let texto = "01/12/2026;LOJA;;10,00;ID1\n02/12/2026;A;B;-5,00;\n03/12/2026;C;;0,00;\n04/12/2026;C\n";
        let leitura = ler_csv(texto.as_bytes(), &molde()).expect("le");
        let linhas = &leitura.contas[0].linhas;
        assert_eq!(linhas.len(), 2);
        assert_eq!(linhas[0].valor, Dinheiro::de_centavos(-1000));
        assert_eq!(linhas[0].descricao, "LOJA");
        assert_eq!(linhas[0].fitid.as_deref(), Some("ID1"));
        assert_eq!(linhas[1].valor, Dinheiro::de_centavos(500));
        assert_eq!(linhas[1].descricao, "A - B");
        assert_eq!(linhas[1].fitid, None);
        let motivos: Vec<_> = leitura
            .nao_lidas
            .iter()
            .map(|n| (n.onde, n.motivo))
            .collect();
        assert_eq!(motivos, vec![(3, Motivo::ValorZero), (4, Motivo::Colunas)]);
        assert_eq!(leitura.nao_lidas[1].texto, "04/12/2026;C");
    }

    #[test]
    fn descricao_longa_avisa() {
        let longa = "x".repeat(300);
        let texto = format!(
            "01/12/2026;{longa};;1,00;\n02/12/2026;{longa};;2,00;\n03/12/2026;curta;;3,00;\n"
        );
        let leitura = ler_csv(texto.as_bytes(), &molde()).expect("le");
        assert_eq!(leitura.avisos, vec![crate::Aviso::DescricaoCortada(2)]);
        assert_eq!(leitura.contas[0].linhas[0].descricao.len(), 200);
    }

    #[test]
    fn molde_que_nao_serve() {
        let mut m = molde();
        m.colunas_descricao.clear();
        assert_eq!(ler_csv(b"", &m), Err(ErroDeLeitura::MoldeInvalido));
        let mut m = molde();
        m.separador = '"';
        assert_eq!(ler_csv(b"", &m), Err(ErroDeLeitura::MoldeInvalido));
        let mut m = molde();
        m.coluna_fitid = Some(0);
        assert_eq!(ler_csv(b"", &m), Err(ErroDeLeitura::MoldeInvalido));
        let mut grande = vec![b' '; ARQUIVO_MAXIMO + 1];
        assert_eq!(ler_csv(&grande, &molde()), Err(ErroDeLeitura::Grande));
        grande.truncate(ARQUIVO_MAXIMO);
        assert!(ler_csv(&grande, &molde()).is_ok());
    }

    #[test]
    fn saldo_pela_primeira_palavra() {
        assert!(e_saldo("SALDO"));
        assert!(e_saldo("Saldo do dia"));
        assert!(!e_saldo("SALDOS"));
        assert!(!e_saldo("PAG SALDO DEVEDOR"));
    }
}
