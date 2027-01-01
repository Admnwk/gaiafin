// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Os textos que quem usa digita (nome e descricao), o simbolo que o aplicativo traduz em cor ou icone e o texto
//! dobrado, que serve para comparar sem ligar para maiuscula nem acento.

use crate::Invalido;

/// Quantos caracteres, no maximo, tem um nome (de espaco, de conta, de categoria).
pub const NOME_MAXIMO: usize = 60;

/// Quantos caracteres, no maximo, tem a descricao de um lancamento ou de uma transferencia.
pub const DESCRICAO_MAXIMA: usize = 200;

/// Quantos caracteres, no maximo, tem a identidade de uma linha de extrato (a do banco ou a chave da linha).
pub const IDENTIDADE_MAXIMA: usize = 300;

/// Quantos caracteres, no maximo, tem um simbolo (a cor ou o icone de uma conta ou de uma categoria).
pub const SIMBOLO_MAXIMO: usize = 24;

/// O nome pronto para gravar: sem espacos nas pontas nem caractere invisivel.
///
/// # Errors
/// [`Invalido::Incompleto`] se ficar vazio; [`Invalido::Texto`] se passar de [`NOME_MAXIMO`] caracteres ou tiver
/// caractere de controle.
pub fn nome(texto: &str) -> Result<String, Invalido> {
    let limpo = limpar(texto, NOME_MAXIMO)?;
    if limpo.is_empty() {
        return Err(Invalido::Incompleto);
    }
    Ok(limpo)
}

/// A descricao pronta para gravar: sem espacos nas pontas nem caractere invisivel. Pode ser vazia.
///
/// # Errors
/// [`Invalido::Texto`] se passar de [`DESCRICAO_MAXIMA`] caracteres ou tiver caractere de controle (quebra de
/// linha inclusive).
pub fn descricao(texto: &str) -> Result<String, Invalido> {
    limpar(texto, DESCRICAO_MAXIMA)
}

/// A identidade de uma linha de extrato pronta para gravar, como veio (ela e' comparada letra a letra).
///
/// # Errors
/// [`Invalido::Texto`] se estiver vazia, passar de [`IDENTIDADE_MAXIMA`] caracteres ou tiver caractere de controle.
pub fn identidade(texto: &str) -> Result<String, Invalido> {
    if texto.is_empty()
        || texto.chars().count() > IDENTIDADE_MAXIMA
        || texto.chars().any(char::is_control)
    {
        return Err(Invalido::Texto);
    }
    Ok(texto.to_string())
}

/// O caractere sem desenho que o texto colado traz sem ninguem ver: espaco de largura zero, marca e troca de
/// direcao, hifen opcional, marca do comeco do arquivo. Os que juntam as partes de um emoji ficam de fora.
const fn invisivel(letra: char) -> bool {
    matches!(
        letra,
        '\u{AD}'
            | '\u{200B}'
            | '\u{200E}'
            | '\u{200F}'
            | '\u{202A}'..='\u{202E}'
            | '\u{2060}'..='\u{2064}'
            | '\u{2066}'..='\u{2069}'
            | '\u{FEFF}'
    )
}

fn sem_invisivel(texto: &str) -> String {
    texto.chars().filter(|letra| !invisivel(*letra)).collect()
}

fn limpar(texto: &str, maximo: usize) -> Result<String, Invalido> {
    let visivel = sem_invisivel(texto);
    let limpo = visivel.trim();
    if limpo.chars().count() > maximo || limpo.chars().any(char::is_control) {
        return Err(Invalido::Texto);
    }
    Ok(limpo.to_string())
}

/// O simbolo pronto para gravar: um nome curto que o aplicativo traduz numa cor ou num icone. O nucleo nao sabe
/// o que ele mostra; so' confere a forma.
///
/// # Errors
/// [`Invalido::Texto`] se estiver vazio, passar de [`SIMBOLO_MAXIMO`] caracteres ou tiver algo alem de letra
/// minuscula sem acento, digito e `_`.
pub fn simbolo(texto: &str) -> Result<String, Invalido> {
    let aceito = |b: u8| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_';
    if texto.is_empty() || texto.len() > SIMBOLO_MAXIMO || !texto.bytes().all(aceito) {
        return Err(Invalido::Texto);
    }
    Ok(texto.to_string())
}

/// O texto dobrado: em minusculas e sem os acentos do portugues (e os vizinhos do alfabeto latino). Dois textos
/// que dobram no mesmo sao o mesmo para quem busca: `Açúcar` e `acucar`. O acento escrito separado da letra (a
/// forma decomposta, que alguns teclados e textos colados usam) tambem sai.
///
/// Este texto e' gravado (a chave da linha do extrato, o molde do arquivo): mudar a regra faria a linha ja' vista voltar
/// como nova. Para comparar na hora, sem gravar, use [`para_busca`].
#[must_use]
pub fn dobrar(texto: &str) -> String {
    dobrar_letras(texto.chars())
}

fn dobrar_letras(letras: impl Iterator<Item = char>) -> String {
    letras
        .flat_map(char::to_lowercase)
        .filter(|letra| !marca_de_acento(*letra))
        .map(sem_acento)
        .collect()
}

/// O texto dobrado para comparar na hora (a busca, a regra de categoria, a frase digitada): como [`dobrar`], sem os
/// caracteres invisiveis, que o texto colado, gravado antes ou lido de um extrato pode trazer. Nao serve para gravar.
#[must_use]
pub fn para_busca(texto: &str) -> String {
    dobrar_letras(texto.chars().filter(|letra| !invisivel(*letra)))
}

/// A marca de acento que se junta a letra anterior (bloco Unicode das marcas diacriticas combinantes).
const fn marca_de_acento(letra: char) -> bool {
    matches!(letra, '\u{300}'..='\u{36F}')
}

/// A letra minuscula sem o acento; o que nao for letra acentuada volta como veio.
const fn sem_acento(letra: char) -> char {
    match letra {
        'á' | 'à' | 'â' | 'ã' | 'ä' | 'å' => 'a',
        'é' | 'è' | 'ê' | 'ë' => 'e',
        'í' | 'ì' | 'î' | 'ï' => 'i',
        'ó' | 'ò' | 'ô' | 'õ' | 'ö' => 'o',
        'ú' | 'ù' | 'û' | 'ü' => 'u',
        'ç' => 'c',
        'ñ' => 'n',
        outra => outra,
    }
}
