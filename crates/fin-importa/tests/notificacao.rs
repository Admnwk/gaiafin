// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Avisos de banco no celular: todas as frases sao FICTICIAS, uma por forma de escrever (titulo + texto), com
//! lojas e pessoas inventadas.

use fin_importa::{ler_notificacao, AVISO_MAXIMO};

/// (centavos com sinal, descricao, final do cartao).
fn le(titulo: &str, texto: &str) -> Option<(i64, String, Option<String>)> {
    ler_notificacao(titulo, texto).map(|c| (c.valor.centavos(), c.descricao, c.cartao_final))
}

fn saida(titulo: &str, texto: &str, centavos: i64, descricao: &str) {
    let lido = le(titulo, texto).unwrap_or_else(|| panic!("nao leu: {titulo} | {texto}"));
    assert_eq!(
        (lido.0, lido.1.as_str()),
        (-centavos, descricao),
        "{titulo} | {texto}"
    );
}

fn entrada(titulo: &str, texto: &str, centavos: i64, descricao: &str) {
    let lido = le(titulo, texto).unwrap_or_else(|| panic!("nao leu: {titulo} | {texto}"));
    assert_eq!(
        (lido.0, lido.1.as_str()),
        (centavos, descricao),
        "{titulo} | {texto}"
    );
}

#[test]
fn compras_no_cartao() {
    saida(
        "Compra aprovada",
        "Compra de R$ 12,90 aprovada em PADARIA BOM PAO para o cartão final 1234.",
        1290,
        "PADARIA BOM PAO",
    );
    saida(
        "Compra aprovada",
        "R$ 1.234,56 em LOJA EXEMPLO LTDA",
        123_456,
        "LOJA EXEMPLO LTDA",
    );
    saida(
        "Cartão de crédito",
        "Você fez uma compra de R$ 45,00 em Mercado Central no cartão final 9876",
        4500,
        "Mercado Central",
    );
    saida(
        "Compra no débito",
        "Compra no débito de R$\u{a0}30,00 em FARMACIA SAUDE aprovada",
        3000,
        "FARMACIA SAUDE",
    );
    saida(
        "Compra aprovada",
        "Compra aprovada em POSTO ESTRELA no valor de R$ 200,00",
        20_000,
        "POSTO ESTRELA",
    );
    let (_, _, cartao) = le(
        "Compra aprovada",
        "Compra de R$ 12,90 em PADARIA. Cartão final 1234",
    )
    .unwrap();
    assert_eq!(cartao.as_deref(), Some("1234"));
    let (_, _, cartao) = le("Compra", "R$ 9,99 em APP DE MUSICA com o cartão **** 4321").unwrap();
    assert_eq!(cartao.as_deref(), Some("4321"));
}

#[test]
fn pix_enviado_e_recebido() {
    saida(
        "Pix enviado",
        "Você enviou R$ 50,00 para Fulana de Tal.",
        5000,
        "Fulana de Tal",
    );
    saida(
        "Transferência realizada",
        "Pix de R$ 80,00 para JOAO EXEMPLO realizado com sucesso",
        8000,
        "JOAO EXEMPLO",
    );
    entrada(
        "Pix recebido",
        "Você recebeu um Pix de R$ 100,00 de Beltrano Exemplo.",
        10_000,
        "Beltrano Exemplo",
    );
    entrada(
        "Transferência recebida",
        "Você recebeu uma transferência de R$ 1.500,00 de EMPRESA FICTICIA SA",
        150_000,
        "EMPRESA FICTICIA SA",
    );
    entrada(
        "Depósito",
        "Depósito de R$ 300,00 na sua conta",
        30_000,
        "Depósito",
    );
    // Quem aparece primeiro decide: enviado antes de "recebeu".
    saida(
        "Pix enviado!",
        "Fulano recebeu R$ 20,00",
        2000,
        "Pix enviado!",
    );
}

#[test]
fn estorno_e_entrada_mesmo_com_palavra_de_compra() {
    entrada(
        "Compra estornada",
        "O estorno de R$ 59,90 em LOJA EXEMPLO foi feito",
        5990,
        "LOJA EXEMPLO",
    );
    entrada(
        "Pagamento recebido",
        "Pagamento de R$ 70,00 recebido de Cliente Exemplo",
        7000,
        "Cliente Exemplo",
    );
    entrada(
        "Cashback",
        "Caiu R$ 3,21 de cashback na sua conta",
        321,
        "cashback",
    );
}

#[test]
fn pagamentos_e_debitos() {
    saida(
        "Boleto pago",
        "Pagamento de R$ 150,00 para CONCESSIONARIA DE AGUA efetuado",
        15_000,
        "CONCESSIONARIA DE AGUA",
    );
    saida(
        "Débito automático",
        "Débito de R$ 89,90 em ESCOLA DE IDIOMAS",
        8990,
        "ESCOLA DE IDIOMAS",
    );
    saida("Saque", "Saque de R$ 200,00 realizado", 20_000, "Saque");
    saida("Tarifa", "Tarifa de R$ 12,50 debitada", 1250, "Tarifa");
}

#[test]
fn o_que_nao_e_movimento() {
    for (t, x) in [
        ("Compra recusada", "Compra de R$ 12,90 em PADARIA recusada"),
        ("Compra negada", "Sua compra de R$ 30,00 foi negada"),
        ("Pix agendado", "Pix de R$ 50,00 agendado para 25/12"),
        ("Pix não concluído", "Seu Pix de R$ 10,00 não foi concluído"),
        ("Fatura fechada", "Sua fatura fechou em R$ 1.234,56"),
        ("Conta vence amanhã", "Sua conta de R$ 99,00 vence amanhã"),
        ("Oferta", "Empréstimo de até R$ 10.000,00 pré-aprovado"),
        ("Oferta", "Promoção: R$ 20,00 de desconto"),
        ("Pix pendente", "Pix de R$ 10,00 pendente"),
        ("Compra cancelada", "Compra de R$ 15,00 cancelada"),
        ("Limite", "Seu novo limite é R$ 5.000,00"),
        // Sem valor, valor zero, sem sentido.
        ("Pix enviado", "Seu Pix foi enviado"),
        ("Compra aprovada", "Compra de R$ 0,00 em LOJA"),
        ("Saldo", "Seu saldo é R$ 1.000,00"),
        ("", ""),
    ] {
        assert_eq!(le(t, x), None, "{t} | {x}");
    }
}

#[test]
fn sinal_sem_palavra_e_valor_com_ponto() {
    saida("Movimentação", "-R$ 25,00 LOJA", 2500, "Movimentação");
    saida("Compra", "R$ 12.90 em LOJA PONTO", 1290, "LOJA PONTO");
    // O primeiro valor e' o da compra; o limite vem depois.
    saida(
        "Compra aprovada",
        "R$ 40,00 em LOJA A. Limite disponível R$ 900,00",
        4000,
        "LOJA A",
    );
    // Data no lugar da loja: fica o titulo.
    saida(
        "Compra aprovada",
        "Compra de R$ 40,00 em 12/03 as 10:00",
        4000,
        "Compra aprovada",
    );
}

#[test]
fn descricao_longa_demais_fica_o_titulo_e_debug_nao_mostra() {
    let longa = "X".repeat(80);
    saida(
        "Compra aprovada",
        &format!("Compra de R$ 5,00 em {longa}"),
        500,
        "Compra aprovada",
    );
    let c = ler_notificacao("Pix enviado", "Você enviou R$ 50,00 para Fulana de Tal.").unwrap();
    let d = format!("{c:?}");
    assert!(!d.contains("Fulana"), "{d}");
    // o que nao identifica aparece (o Debug vazio esconderia o defeito no registro; mutacao E6a 21/12)
    assert!(
        d.contains("valor") && d.contains("5000") && d.contains("cartao_final"),
        "{d}"
    );
}

#[test]
fn aviso_enorme_e_acento_decomposto() {
    let enorme = format!(
        "Compra de R$ 7,00 em LOJA GRANDE. {}",
        "é".repeat(AVISO_MAXIMO)
    );
    saida("Compra", &enorme, 700, "LOJA GRANDE");
    // "débito" com o acento separado da letra.
    saida(
        "De\u{301}bito",
        "De\u{301}bito de R$ 1,00 em CAFE\u{301} DA ESQUINA",
        100,
        "CAFE\u{301} DA ESQUINA",
    );
}

// ------------------------------------------------------------------- achados da revisao de 20/12

#[test]
fn cashback_no_rodape_nao_vira_entrada() {
    saida(
        "Compra aprovada",
        "Compra de R$ 50,00 aprovada em LOJA. Ganhe cashback de 5%",
        5000,
        "LOJA",
    );
}

#[test]
fn palavra_de_propaganda_no_nome_da_loja_ou_no_rodape_nao_apaga_a_compra() {
    saida(
        "Compra aprovada",
        "Compra de R$ 80,00 aprovada em OFERTAS LTDA",
        8000,
        "OFERTAS LTDA",
    );
    saida(
        "Compra aprovada",
        "Compra de R$ 80,00 aprovada em LOJA. Veja as ofertas do mes",
        8000,
        "LOJA",
    );
    saida(
        "Compra aprovada",
        "Compra de R$ 15,00 em PENDENTE BAR",
        1500,
        "PENDENTE BAR",
    );
}

#[test]
fn saldo_e_limite_antes_do_valor_nao_sao_o_valor() {
    saida(
        "Compra aprovada",
        "Limite disponível R$ 5.000,00. Compra de R$ 50,00 aprovada em LOJA",
        5000,
        "LOJA",
    );
    saida(
        "Pix",
        "Saldo R$ 1.000,00. Pix enviado R$ 50,00 para Fulana",
        5000,
        "Fulana",
    );
}

#[test]
fn final_seguido_de_valor_nao_e_cartao() {
    let (_, _, cartao) = le(
        "Compra",
        "Compra de R$ 1.500,00 aprovada. Valor final 1500,00",
    )
    .unwrap();
    assert_eq!(cartao, None);
    let (_, _, cartao) = le("Compra", "Compra de R$ 10,00 no cartão final 12345").unwrap();
    assert_eq!(cartao, None);
}

// ------------------------------------------------------------------- 2a revisao de 20/12

#[test]
fn sinal_de_menos_vence_cashback_depois_do_valor() {
    saida(
        "Banco",
        "-R$ 50,00 no cartão. Ganhe cashback",
        5000,
        "Banco",
    );
}

#[test]
fn saldo_ou_limite_no_nome_da_loja_nao_e_rotulo() {
    saida(
        "Compra aprovada",
        "Compra em SALDO MODAS R$ 50,00",
        5000,
        "SALDO MODAS",
    );
    saida(
        "Compra aprovada",
        "Compra no limite do cartão R$ 50,00",
        5000,
        "Compra aprovada",
    );
    saida(
        "Compra aprovada",
        "Limite disponível R$ 5.000. Compra de R$ 30 em LOJA",
        3000,
        "LOJA",
    );
    assert_eq!(le("Saldo", "Saldo disponível: R$ 1.000,00"), None);
}

/// A palavra so' conta comecando palavra: "deposit" no meio do nome da loja nao vira entrada (mutacao E6a 21/12).
#[test]
fn palavra_no_meio_de_outra_nao_conta() {
    saida(
        "Compra aprovada",
        "Compra de R$ 10,00 em MEGADEPOSITO.",
        1000,
        "MEGADEPOSITO",
    );
}

/// O aviso e' cortado em AVISO_MAXIMO bytes, sem partir a letra: o valor depois do corte nao e' lido, e a letra
/// partida no corte fica de fora inteira (mutacao E6a 21/12).
#[test]
fn corte_do_aviso_grande() {
    // o valor so' depois do corte: nada a ler
    let longe = format!(
        "{} Compra de R$ 5,00 em LOJA X.",
        "z ".repeat(AVISO_MAXIMO / 2)
    );
    assert_eq!(le("Aviso", &longe), None);
    // "pendent" + "ê" com o "ê" (2 bytes) partido no corte: a letra sai e "pendente" (situacao) nao se forma
    let cabeca = "Compra de R$ 5,00 em LOJA X.\n";
    let junto_ate = "Compra ".len() + cabeca.len() + "pendent".len();
    let enchimento = AVISO_MAXIMO - 1 - junto_ate;
    let texto = format!("{cabeca}{} pendentê", "y".repeat(enchimento - 1));
    assert_eq!("Compra ".len() + texto.find('ê').unwrap(), AVISO_MAXIMO - 1);
    assert_eq!(le("Compra", &texto).map(|l| l.0), Some(-500));
    // o mesmo texto um pouco antes do corte: "pendente" inteiro tira o aviso
    let curto = format!("{cabeca}{} pendentê", "y".repeat(enchimento - 11));
    assert_eq!(le("Compra", &curto), None);
}

/// Sem verbo nem nome de saida: a palavra forte depois do valor ainda diz entrada; sem palavra nenhuma, o aviso nao
/// e' lido (mutacao E6a 21/12).
#[test]
fn sentido_so_pela_palavra_forte_ou_por_nenhuma() {
    entrada(
        "Cashback",
        "Você ganhou R$ 5,00 de cashback.",
        500,
        "cashback",
    );
    assert_eq!(le("Aviso", "Valor de R$ 5,00 hoje."), None);
}

/// O rotulo de saldo separado do valor por pontuacao solta ("Saldo : R$") continua rotulo (mutacao E6a 21/12).
#[test]
fn rotulo_de_saldo_com_pontuacao_solta() {
    saida(
        "Compra aprovada",
        "Saldo : R$ 500,00. Compra de R$ 10,00 em LOJA X.",
        1000,
        "LOJA X",
    );
}

/// O fim do nome da loja (mutacao E6a 21/12): o ponto dentro do nome fica, o ponto seguido de espaco encerra; a
/// situacao logo depois da loja tira o aviso; a palavra de parada colada no "em" nao encerra o nome.
#[test]
fn fim_do_nome_da_loja() {
    saida(
        "Compra aprovada",
        "Compra de R$ 10,00 em CASA DO P.A. Obrigado",
        1000,
        "CASA DO P.A",
    );
    assert_eq!(le("Compra", "Compra de R$ 10,00 em PADARIA recusada"), None);
    let lido = le("Compra", "Compra de R$ 10,00 em realizada.").expect("leu");
    assert_eq!(lido.1, "realizada");
}

/// Tracos e pontos em volta do nome da loja saem (mutacao E6a 21/12).
#[test]
fn tracos_e_pontos_em_volta_da_loja() {
    saida(
        "Compra",
        "Compra de R$ 10,00 em -- LOJA X --",
        1000,
        "LOJA X",
    );
    saida("Compra", "Compra de R$ 10,00 em ..LOJA X..", 1000, "LOJA X");
}
