// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A planilha de texto (CSV): registros com aspas e o leitor pelo molde.

use crate::leitura::{
    aviso_de_corte, ContaDoArquivo, ErroDeLeitura, Leitura, Linha, Motivo, NaoLida, TipoNoArquivo,
};
use crate::molde::{indice, ler_data, ColunaDeValor, Molde};
use crate::texto::{decodificar, descricao};
use crate::valor::de_planilha;
use crate::ARQUIVO_MAXIMO;
use fin_tipos::texto::para_busca;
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
pub(crate) fn registros(texto: &str, separador: char) -> Vec<Registro> {
    let mut saida = Vec::new();
    let mut campos = Vec::new();
    let mut campo = String::new();
    let mut cru = String::new();
    let mut linha = 1u32;
    let mut comeco = 1u32;
    let mut aspas = false;
    let mut letras = texto.chars().peekable();
    while let Some(letra) = letras.next() {
        let fim_de_linha = letra == '\n' || letra == '\r';
        if fim_de_linha && letra == '\r' && letras.peek() == Some(&'\n') {
            letras.next();
        }
        if aspas {
            if letra == '"' {
                if letras.peek() == Some(&'"') {
                    letras.next();
                    campo.push('"');
                    cru.push_str("\"\"");
                    continue;
                }
                aspas = false;
            } else if fim_de_linha {
                linha += 1;
                campo.push('\n');
            } else {
                campo.push(letra);
            }
            cru.push(if fim_de_linha { '\n' } else { letra });
            continue;
        }
        if fim_de_linha {
            campos.push(std::mem::take(&mut campo));
            saida.push(Registro {
                linha: comeco,
                campos: std::mem::take(&mut campos),
                cru: std::mem::take(&mut cru),
            });
            linha += 1;
            comeco = linha;
            continue;
        }
        cru.push(letra);
        if letra == separador {
            campos.push(std::mem::take(&mut campo));
        } else if letra == '"' && campo.is_empty() {
            aspas = true;
        } else {
            campo.push(letra);
        }
    }
    if !cru.is_empty() || !campos.is_empty() {
        campos.push(campo);
        saida.push(Registro {
            linha: comeco,
            campos,
            cru,
        });
    }
    saida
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
    let primeira = molde.cabecalho.map_or(1, |c| c.saturating_add(2));
    for registro in registros(&texto, molde.separador) {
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
        saldo: None,
        linhas,
    });
    leitura.avisos.extend(aviso_de_corte(cortadas));
    Ok(leitura)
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
            let (d, c) = (campo(campos, debito), campo(campos, credito));
            match (d.is_empty(), c.is_empty()) {
                (false, true) => negativo(de_planilha(d, molde.decimal).ok_or(Motivo::Valor)?),
                (true, false) => negativo(de_planilha(c, molde.decimal).ok_or(Motivo::Valor)?)
                    .oposto()
                    .map_err(|_| Motivo::Valor)?,
                _ => return Err(Motivo::Valor),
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
