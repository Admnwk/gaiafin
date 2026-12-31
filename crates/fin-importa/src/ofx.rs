// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! O extrato OFX: 1.x (SGML, que nao fecha as folhas) e 2.x (XML). Uma ou mais contas por arquivo: a conta
//! corrente (`STMTRS`) e o cartao (`CCSTMTRS`) vem cada uma com as suas linhas, para nenhuma entrar na outra.
//!
//! Defeitos de banco real que esta leitura aguenta:
//! * `<STMTTRN>` sem o `</STMTTRN>`: a transacao acaba na seguinte ou no fim da lista, e o aviso conta quantas;
//! * folha vazia no XML (`<MEMO></MEMO>`) nao esconde a outra (`NAME`);
//! * entidades (`&amp;`, `&#231;`) decodificadas;
//! * data com hora e fuso (`20261201100000[-3:BRT]`): vale o dia escrito;
//! * extrato em outra moeda (`CURDEF`): a conta diz qual, para ninguem somar dolar como real; a transacao com moeda
//!   propria (`CURRENCY`) diferente da conta vai para as nao lidas;
//! * valor com virgula decimal; valor ilegivel, zero ou data que nao existe vao para as nao lidas.

use crate::leitura::{
    aviso_de_corte, Aviso, ContaDoArquivo, ErroDeLeitura, Leitura, Linha, Motivo, NaoLida, Saldo,
    TipoNoArquivo,
};
use crate::texto::{decodificar, descricao};
use crate::valor::de_ofx;
use crate::ARQUIVO_MAXIMO;
use fin_tipos::texto::dobrar;
use fin_tipos::{Data, Dinheiro};

/// O tamanho maximo do codigo de moeda guardado (o do padrao tem 3 letras).
const MOEDA_MAXIMA: usize = 8;

/// O maior trecho, do `&` ao `;`, que pode ser uma entidade.
const ENTIDADE_MAXIMA: usize = 32;

/// O conteudo e' OFX (pelo conteudo, nao pela extensao do arquivo).
#[must_use]
pub fn e_ofx(bytes: &[u8]) -> bool {
    e_ofx_texto(&decodificar(bytes).to_ascii_uppercase())
}

fn e_ofx_texto(alto: &str) -> bool {
    alto.trim_start().starts_with("OFXHEADER:") || alto.contains("<?OFX") || alto.contains("<OFX>")
}

/// Le o extrato OFX.
///
/// # Errors
/// [`ErroDeLeitura::Grande`] acima de [`ARQUIVO_MAXIMO`]; [`ErroDeLeitura::NaoEOfx`] se o conteudo nao for OFX.
pub fn ler_ofx(bytes: &[u8]) -> Result<Leitura, ErroDeLeitura> {
    if bytes.len() > ARQUIVO_MAXIMO {
        return Err(ErroDeLeitura::Grande);
    }
    let texto = decodificar(bytes);
    // Maiusculas so' no ASCII: cada byte fica no mesmo lugar, entao a posicao achada aqui vale no texto.
    let alto = texto.to_ascii_uppercase();
    if !e_ofx_texto(&alto) {
        return Err(ErroDeLeitura::NaoEOfx);
    }
    let doc = Doc {
        texto: &texto,
        alto: &alto,
    };
    let mut leitura = Leitura::default();
    let mut ordem = 0u32;
    let mut sem_fechamento = 0u32;
    let mut cortadas = 0u32;
    let mut saldos_ilegiveis = 0u32;
    for (inicio, fim, cartao) in contas(&doc) {
        let (mut conta, ilegivel) = cabeca_da_conta(&doc, inicio, fim, cartao);
        saldos_ilegiveis += u32::from(ilegivel);
        for (de, ate, fechada) in transacoes(&doc, inicio, fim) {
            ordem += 1;
            sem_fechamento += u32::from(!fechada);
            match transacao(&doc, de, ate, conta.moeda.as_deref()) {
                Ok((linha, cortada)) => {
                    cortadas += u32::from(cortada);
                    conta.linhas.push(linha);
                }
                Err(motivo) => {
                    leitura
                        .nao_lidas
                        .push(NaoLida::nova(ordem, motivo, &texto[de..ate]))
                }
            }
        }
        leitura.contas.push(conta);
    }
    if sem_fechamento > 0 {
        leitura.avisos.push(Aviso::SemFechamento(sem_fechamento));
    }
    if saldos_ilegiveis > 0 {
        leitura.avisos.push(Aviso::SaldoIlegivel(saldos_ilegiveis));
    }
    leitura.avisos.extend(aviso_de_corte(cortadas));
    Ok(leitura)
}

struct Doc<'a> {
    texto: &'a str,
    alto: &'a str,
}

impl Doc<'_> {
    /// A posicao de `agulha` (em maiusculas) entre `de` e `ate`.
    fn achar(&self, agulha: &str, de: usize, ate: usize) -> Option<usize> {
        self.alto[de..ate].find(agulha).map(|i| de + i)
    }

    /// O trecho entre `<TAG>` e `</TAG>` (ou o fim da faixa, se o banco nao fechou), dentro da faixa.
    fn bloco(&self, tag: &str, de: usize, ate: usize) -> Option<(usize, usize)> {
        let abre = format!("<{tag}>");
        let comeco = self.achar(&abre, de, ate)? + abre.len();
        let fim = self.achar(&format!("</{tag}>"), comeco, ate).unwrap_or(ate);
        Some((comeco, fim))
    }

    /// O valor da folha `<TAG>valor` ate' o proximo `<` ou fim de linha: a primeira ocorrencia NAO vazia na
    /// faixa (o SGML nao fecha a folha, o XML fecha; serve aos dois), com as entidades decodificadas.
    fn folha(&self, tag: &str, de: usize, ate: usize) -> Option<String> {
        let abre = format!("<{tag}>");
        let mut cursor = de;
        while let Some(pos) = self.achar(&abre, cursor, ate) {
            let comeco = pos + abre.len();
            let fim = self.texto[comeco..ate]
                .find(['<', '\r', '\n'])
                .map_or(ate, |i| comeco + i);
            let valor = entidades(self.texto[comeco..fim].trim());
            if !valor.is_empty() {
                return Some(valor);
            }
            cursor = fim;
        }
        None
    }
}

/// As faixas das contas do arquivo: (inicio, fim, e' cartao). Arquivo sem `STMTRS`/`CCSTMTRS` mas com
/// transacoes vira uma conta so', sem tipo.
fn contas(doc: &Doc<'_>) -> Vec<(usize, usize, bool)> {
    let tamanho = doc.alto.len();
    let mut aberturas: Vec<(usize, bool)> = Vec::new();
    for (agulha, cartao) in [("<STMTRS>", false), ("<CCSTMTRS>", true)] {
        let mut cursor = 0;
        while let Some(pos) = doc.achar(agulha, cursor, tamanho) {
            aberturas.push((pos, cartao));
            cursor = pos + agulha.len();
        }
    }
    aberturas.sort_unstable();
    if aberturas.is_empty() {
        return if doc.achar("<STMTTRN>", 0, tamanho).is_some() {
            vec![(0, tamanho, false)]
        } else {
            Vec::new()
        };
    }
    let mut faixas = Vec::with_capacity(aberturas.len());
    for (i, &(inicio, cartao)) in aberturas.iter().enumerate() {
        let proxima = aberturas.get(i + 1).map_or(tamanho, |&(p, _)| p);
        let fecha = if cartao { "</CCSTMTRS>" } else { "</STMTRS>" };
        let fim = doc.achar(fecha, inicio, proxima).unwrap_or(proxima);
        faixas.push((inicio, fim, cartao));
    }
    faixas
}

/// A conta sem as linhas, e se ela traz o saldo que nao deu para ler.
fn cabeca_da_conta(
    doc: &Doc<'_>,
    inicio: usize,
    fim: usize,
    cartao: bool,
) -> (ContaDoArquivo, bool) {
    let (tag, tipo_padrao) = if cartao {
        ("CCACCTFROM", TipoNoArquivo::Cartao)
    } else {
        ("BANKACCTFROM", TipoNoArquivo::Desconhecida)
    };
    let (banco, conta, tipo) = match doc.bloco(tag, inicio, fim) {
        Some((de, ate)) => {
            let tipo = if cartao {
                tipo_padrao
            } else {
                match doc.folha("ACCTTYPE", de, ate).as_deref() {
                    Some("CHECKING") => TipoNoArquivo::Corrente,
                    Some("SAVINGS") => TipoNoArquivo::Poupanca,
                    Some(_) => TipoNoArquivo::Outra,
                    None => tipo_padrao,
                }
            };
            (
                doc.folha("BANKID", de, ate),
                doc.folha("ACCTID", de, ate),
                tipo,
            )
        }
        None => (None, None, tipo_padrao),
    };
    // a moeda da conta vem antes da lista; depois dela so' ha' a de cada transacao
    let lista = doc.achar("<STMTTRN>", inicio, fim).unwrap_or(fim);
    let moeda = doc
        .folha("CURDEF", inicio, lista)
        .and_then(|m| outra_moeda(&m));
    let bloco_do_saldo = doc.bloco("LEDGERBAL", inicio, fim);
    let saldo = bloco_do_saldo.and_then(|(de, ate)| {
        Some(Saldo {
            valor: de_ofx(&doc.folha("BALAMT", de, ate)?)?,
            data: data_ofx(&doc.folha("DTASOF", de, ate)?)?,
        })
    });
    let saldo_ilegivel = bloco_do_saldo.is_some() && saldo.is_none();
    let conta = ContaDoArquivo {
        banco,
        conta,
        tipo,
        moeda,
        saldo,
        linhas: Vec::new(),
    };
    (conta, saldo_ilegivel)
}

/// A proxima `agulha` a partir de uma posicao que so' anda para a frente: a que ja' foi achada adiante (ou a que nao ha'
/// mais) nao se procura de novo, e a leitura inteira passa pelo arquivo uma vez so'.
struct Proxima {
    agulha: &'static str,
    /// O resultado da ultima procura; nada antes da primeira.
    ultima: Option<Option<usize>>,
}

impl Proxima {
    const fn nova(agulha: &'static str) -> Self {
        Self {
            agulha,
            ultima: None,
        }
    }

    /// `ate` e' o mesmo em todas as chamadas.
    fn desde(&mut self, doc: &Doc<'_>, de: usize, ate: usize) -> Option<usize> {
        match self.ultima {
            Some(None) => None,
            Some(Some(posicao)) if posicao >= de => Some(posicao),
            _ => *self.ultima.insert(doc.achar(self.agulha, de, ate)),
        }
    }
}

/// As faixas das transacoes da conta: (inicio, fim, fechada). A transacao acaba no seu `</STMTTRN>`; sem ele,
/// na proxima `<STMTTRN>`, no `</BANKTRANLIST>` ou no fim da conta, o que vier primeiro.
fn transacoes(doc: &Doc<'_>, inicio: usize, fim: usize) -> Vec<(usize, usize, bool)> {
    const ABRE: &str = "<STMTTRN>";
    let mut faixas = Vec::new();
    let mut cursor = inicio;
    let mut abre = Proxima::nova(ABRE);
    let mut fecha_a_transacao = Proxima::nova("</STMTTRN>");
    let mut fecha_a_lista = Proxima::nova("</BANKTRANLIST>");
    while let Some(pos) = abre.desde(doc, cursor, fim) {
        let de = pos + ABRE.len();
        let fecha = fecha_a_transacao.desde(doc, de, fim);
        let limite = [abre.desde(doc, de, fim), fecha_a_lista.desde(doc, de, fim)]
            .into_iter()
            .flatten()
            .fold(fim, usize::min);
        match fecha {
            Some(f) if f <= limite => faixas.push((de, f, true)),
            _ => faixas.push((de, limite, false)),
        }
        cursor = de;
    }
    faixas
}

/// O codigo da moeda, se nao for o real (o banco escreve `BRL`, `R$` ou o numero dele, 986).
fn outra_moeda(texto: &str) -> Option<String> {
    let codigo = texto.trim().to_uppercase();
    let real = ["BRL", "R$", "986", "REAL", "REAIS"].contains(&codigo.as_str());
    (!real).then(|| codigo.chars().take(MOEDA_MAXIMA).collect())
}

/// Le uma transacao. `da_conta` e' a moeda da conta, quando nao e' o real.
fn transacao(
    doc: &Doc<'_>,
    de: usize,
    ate: usize,
    da_conta: Option<&str>,
) -> Result<(Linha, bool), Motivo> {
    let data = doc
        .folha("DTPOSTED", de, ate)
        .as_deref()
        .and_then(data_ofx)
        .ok_or(Motivo::Data)?;
    let valor = doc
        .folha("TRNAMT", de, ate)
        .as_deref()
        .and_then(de_ofx)
        .ok_or(Motivo::Valor)?;
    if valor == Dinheiro::ZERO {
        return Err(Motivo::ValorZero);
    }
    // `CURRENCY` diz a moeda do proprio valor (`ORIGCURRENCY` e' so' a da compra: o valor ja' vem convertido)
    if let Some((de, ate)) = doc.bloco("CURRENCY", de, ate) {
        if let Some(moeda) = doc.folha("CURSYM", de, ate) {
            if outra_moeda(&moeda).as_deref() != da_conta {
                return Err(Motivo::Moeda);
            }
        }
    }
    let texto = juntar(
        doc.folha("NAME", de, ate),
        doc.folha("MEMO", de, ate),
        doc.folha("TRNTYPE", de, ate),
    );
    let (descricao, cortada) = descricao(&texto);
    let linha = Linha {
        data,
        valor,
        descricao,
        fitid: doc.folha("FITID", de, ate),
        numero: doc
            .folha("CHECKNUM", de, ate)
            .or_else(|| doc.folha("REFNUM", de, ate)),
    };
    Ok((linha, cortada))
}

/// O texto da transacao: `NAME` e `MEMO` (um so' quando um contem o outro); sem os dois, o `TRNTYPE`.
fn juntar(nome: Option<String>, memo: Option<String>, tipo: Option<String>) -> String {
    match (nome, memo) {
        (Some(nome), Some(memo)) => {
            // a descricao entra na chave gravada da linha: a comparacao daqui nao muda (nao e' a `para_busca`)
            let (n, m) = (dobrar(&nome), dobrar(&memo));
            if m.contains(&n) {
                memo
            } else if n.contains(&m) {
                nome
            } else {
                format!("{nome} - {memo}")
            }
        }
        (Some(um), None) | (None, Some(um)) => um,
        // CALADO-OK: transacao sem NAME, MEMO e TRNTYPE entra com a descricao vazia, visivel na caixa a confirmar
        (None, None) => tipo.unwrap_or_default(),
    }
}

/// `AAAAMMDD[HHMMSS[.XXX]][[fuso]]` -> o dia escrito.
fn data_ofx(texto: &str) -> Option<Data> {
    let dia = texto.get(..8)?;
    if !dia.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let ano = dia[..4].parse().ok()?;
    let mes = dia[4..6].parse().ok()?;
    let d = dia[6..].parse().ok()?;
    Data::nova(ano, mes, d).ok()
}

/// As entidades do SGML/XML: `&lt;` `&gt;` `&amp;` `&quot;` `&apos;` `&#NN;` `&#xNN;`. A desconhecida fica como
/// veio.
fn entidades(texto: &str) -> String {
    let mut saida = String::with_capacity(texto.len());
    let mut resto = texto;
    while let Some(i) = resto.find('&') {
        saida.push_str(&resto[..i]);
        resto = &resto[i..];
        let fim = resto
            .bytes()
            .take(ENTIDADE_MAXIMA)
            .position(|letra| letra == b';');
        let troca = fim.and_then(|fim| {
            let nome = &resto[1..fim];
            let letra = match nome {
                "lt" => Some('<'),
                "gt" => Some('>'),
                "amp" => Some('&'),
                "quot" => Some('"'),
                "apos" => Some('\''),
                _ => nome
                    .strip_prefix("#x")
                    .or_else(|| nome.strip_prefix("#X"))
                    .map(|h| u32::from_str_radix(h, 16))
                    .or_else(|| nome.strip_prefix('#').map(str::parse))
                    .and_then(Result::ok)
                    .and_then(char::from_u32),
            };
            letra.map(|l| (l, fim))
        });
        match troca {
            Some((letra, fim)) => {
                saida.push(letra);
                resto = &resto[fim + 1..];
            }
            None => {
                saida.push('&');
                resto = &resto[1..];
            }
        }
    }
    saida.push_str(resto);
    saida
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn entidades_conhecidas_e_desconhecidas() {
        assert_eq!(
            entidades("A &amp; B &lt;x&gt; &quot;&apos;"),
            "A & B <x> \"'"
        );
        assert_eq!(entidades("&#231;&#xE3;&#XE7;"), "çãç");
        assert_eq!(
            entidades("&nbsp; & ;&#zz; &#1114112; fim&"),
            "&nbsp; & ;&#zz; &#1114112; fim&"
        );
    }

    #[test]
    fn data_do_ofx() {
        assert_eq!(data_ofx("20261201"), Data::nova(2026, 12, 1).ok());
        assert_eq!(
            data_ofx("20261201100000.000[-3:BRT]"),
            Data::nova(2026, 12, 1).ok()
        );
        for ruim in [
            "2026120",
            "2026-12-01",
            "20261332",
            "20260229",
            "18991231",
            "x0261201",
        ] {
            assert_eq!(data_ofx(ruim), None, "{ruim}");
        }
    }

    #[test]
    fn juntar_nome_e_memo() {
        let s = |t: &str| Some(t.to_string());
        assert_eq!(juntar(s("PIX"), s("PIX ENVIADO"), None), "PIX ENVIADO");
        assert_eq!(juntar(s("Pão Doce"), s("pao"), None), "Pão Doce");
        assert_eq!(juntar(s("A"), s("B"), s("DEBIT")), "A - B");
        assert_eq!(juntar(None, s("B"), s("DEBIT")), "B");
        assert_eq!(juntar(s("A"), None, s("DEBIT")), "A");
        assert_eq!(juntar(None, None, s("DEBIT")), "DEBIT");
        assert_eq!(juntar(None, None, None), "");
    }

    #[test]
    fn conhece_ofx_pelo_conteudo() {
        assert!(e_ofx(b"  OFXHEADER:100\n"));
        assert!(e_ofx(b"<?xml?><?OFX OFXHEADER=\"200\"?>"));
        assert!(e_ofx(b"lixo <ofx> mais"));
        assert!(!e_ofx(b"Data;Valor\n01/12/2026;1,00\n"));
        assert_eq!(ler_ofx(b"Data;Valor"), Err(ErroDeLeitura::NaoEOfx));
    }

    #[test]
    fn grande_demais_e_recusado() {
        let mut grande = b"<OFX>".to_vec();
        grande.resize(ARQUIVO_MAXIMO + 1, b' ');
        assert_eq!(ler_ofx(&grande), Err(ErroDeLeitura::Grande));
        grande.truncate(ARQUIVO_MAXIMO);
        assert_eq!(ler_ofx(&grande), Ok(Leitura::default()));
    }

    #[test]
    fn sem_conta_mas_com_transacao() {
        let ofx = b"<OFX><STMTTRN><DTPOSTED>20261201<TRNAMT>-1.00<MEMO>X</STMTTRN></OFX>";
        let leitura = ler_ofx(ofx).expect("le");
        assert_eq!(leitura.contas.len(), 1);
        assert_eq!(leitura.contas[0].tipo, TipoNoArquivo::Desconhecida);
        assert_eq!(leitura.contas[0].linhas.len(), 1);
        assert_eq!(leitura.contas[0].linhas[0].fitid, None);
    }

    /// O extrato de anos, e o de um banco que nao fecha nada: o tempo acompanha o tamanho. Antes, cada transacao
    /// procurava o seu fim ate' o fim do arquivo, e estas 40 mil passavam de um minuto.
    #[test]
    fn extrato_grande_e_lido_no_tempo_do_tamanho_dele() {
        for (fecha, avisos) in [("</STMTTRN>", 0), ("", 40_000)] {
            let mut ofx = String::from("<OFX><STMTRS><BANKTRANLIST>");
            for i in 0..40_000 {
                ofx.push_str(&format!(
                    "<STMTTRN><DTPOSTED>20261201<TRNAMT>-1.00<FITID>F{i}<MEMO>LOJA {i}{fecha}"
                ));
            }
            ofx.push_str("</BANKTRANLIST></STMTRS></OFX>");
            let comeco = std::time::Instant::now();
            let leitura = ler_ofx(ofx.as_bytes()).expect("le");
            let levou = comeco.elapsed();
            assert_eq!(leitura.contas[0].linhas.len(), 40_000);
            assert_eq!(leitura.avisos.len(), usize::from(avisos > 0));
            assert!(levou < std::time::Duration::from_secs(20), "{levou:?}");
        }
        // e' comercial sem ponto e virgula: cada um procurava o `;` ate' o fim da folha
        let folha = "&".repeat(200_000);
        let comeco = std::time::Instant::now();
        assert_eq!(entidades(&format!("{folha};")).len(), 200_001);
        assert_eq!(entidades(&folha).len(), 200_000);
        let levou = comeco.elapsed();
        assert!(levou < std::time::Duration::from_secs(5), "{levou:?}");
    }

    #[test]
    fn tipo_de_conta_e_refnum() {
        let ofx = b"<OFX><STMTRS><BANKACCTFROM><ACCTID>9<ACCTTYPE>CREDITLINE</BANKACCTFROM>\
<BANKTRANLIST><STMTTRN><DTPOSTED>20261201<TRNAMT>1<REFNUM>R7<FITID>F</STMTTRN></BANKTRANLIST>\
<LEDGERBAL><BALAMT>x<DTASOF>20261201</LEDGERBAL></STMTRS>\
<STMTRS><BANKACCTFROM><ACCTID>8</BANKACCTFROM></STMTRS></OFX>";
        let leitura = ler_ofx(ofx).expect("le");
        assert_eq!(leitura.contas[0].tipo, TipoNoArquivo::Outra);
        assert_eq!(leitura.contas[0].saldo, None);
        assert_eq!(leitura.contas[0].linhas[0].numero.as_deref(), Some("R7"));
        assert_eq!(leitura.contas[0].linhas[0].descricao, "");
        assert_eq!(leitura.contas[1].tipo, TipoNoArquivo::Desconhecida);
        assert_eq!(leitura.contas[1].conta.as_deref(), Some("8"));
    }

    #[test]
    fn saldo_ilegivel_avisa() {
        // achado da revisao: saldo ilegivel sumia calado (`saldo: None` igual a arquivo sem saldo)
        for saldo in [
            "<BALAMT>10.505<DTASOF>20261215",
            "<BALAMT>10.50<DTASOF>20261332",
            "<DTASOF>20261215",
        ] {
            let ofx = format!("<OFX><STMTRS><LEDGERBAL>{saldo}</LEDGERBAL></STMTRS></OFX>");
            let leitura = ler_ofx(ofx.as_bytes()).expect("le");
            assert_eq!(leitura.contas[0].saldo, None, "{saldo}");
            assert_eq!(leitura.avisos, vec![Aviso::SaldoIlegivel(1)], "{saldo}");
        }
        let sem = ler_ofx(b"<OFX><STMTRS></STMTRS></OFX>").expect("le");
        assert!(sem.avisos.is_empty());
    }

    #[test]
    fn descricao_longa_avisa() {
        let memo = "x".repeat(300);
        let ofx = format!("<OFX><STMTTRN><DTPOSTED>20261201<TRNAMT>1<MEMO>{memo}</STMTTRN></OFX>");
        let leitura = ler_ofx(ofx.as_bytes()).expect("le");
        assert_eq!(leitura.avisos, vec![Aviso::DescricaoCortada(1)]);
        assert_eq!(leitura.contas[0].linhas[0].descricao.len(), 200);
    }

    fn com_moeda(cabeca: &str, da_linha: &str) -> Leitura {
        let ofx = format!(
            "<OFX><STMTRS>{cabeca}<BANKTRANLIST><STMTTRN><DTPOSTED>20261201<TRNAMT>-100.00<MEMO>LOJA\
{da_linha}</STMTTRN></BANKTRANLIST></STMTRS></OFX>"
        );
        ler_ofx(ofx.as_bytes()).expect("le")
    }

    #[test]
    fn a_conta_diz_a_moeda_que_nao_e_o_real() {
        for real in [
            "",
            "<CURDEF>BRL",
            "<CURDEF>brl</CURDEF>",
            "<CURDEF>R$",
            "<CURDEF>986",
        ] {
            assert_eq!(com_moeda(real, "").contas[0].moeda, None, "{real}");
        }
        let dolar = com_moeda("<CURDEF>usd", "");
        assert_eq!(dolar.contas[0].moeda.as_deref(), Some("USD"));
        assert_eq!(dolar.contas[0].linhas.len(), 1);
        let longa = com_moeda("<CURDEF>dolar dos estados unidos", "");
        assert_eq!(longa.contas[0].moeda.as_deref(), Some("DOLAR DO"));
    }

    #[test]
    fn a_transacao_com_moeda_propria_nao_entra_como_se_fosse_a_da_conta() {
        let em = |sigla: &str| format!("<CURRENCY><CURRATE>5.5<CURSYM>{sigla}</CURRENCY>");
        let fora = com_moeda("<CURDEF>BRL", &em("USD"));
        assert!(fora.contas[0].linhas.is_empty());
        assert_eq!(fora.nao_lidas[0].motivo, Motivo::Moeda);
        for (cabeca, da_linha) in [
            ("<CURDEF>BRL", em("BRL")),
            ("", em("R$")),
            ("<CURDEF>USD", em("usd")),
            ("<CURDEF>BRL", "<CURRENCY><CURRATE>1</CURRENCY>".to_string()),
            (
                "<CURDEF>BRL",
                "<ORIGCURRENCY><CURRATE>5.5<CURSYM>USD</ORIGCURRENCY>".to_string(),
            ),
        ] {
            let lida = com_moeda(cabeca, &da_linha);
            assert_eq!(lida.contas[0].linhas.len(), 1, "{cabeca} {da_linha}");
        }
        let em_real = com_moeda("<CURDEF>USD", &em("BRL"));
        assert_eq!(em_real.nao_lidas[0].motivo, Motivo::Moeda);
    }
}
