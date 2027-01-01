// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A ponte chamada como o aplicativo chama: entra texto, sai o resultado ou o codigo do erro.

use fin_core::banco::{Banco, Chave};
use fin_core::tipos::{CamposConta, CamposLancamento, Dinheiro, Mudanca};
use fin_ffi::api::{
    abrir_com_chave, abrir_com_segredo, abrir_demonstracao, autoteste, cartao, categorias,
    chave_para_o_aparelho, comecar_vazio, completar_palavra, confirmar, contas, contas_fixas,
    criar_espaco, criar_guarda, definir_teto, espacos, estado_da_sessao, excluir, excluir_compra,
    fechar, habitos, interpretar, lancamentos_da_fatura, metas, movimentos, parcelar, plano,
    posicao, previstas, projecao, pular, recuperar_com_frase, restaurar, restaurar_compra,
    salvar_categoria, salvar_conta, salvar_conta_fixa, salvar_lancamento, salvar_meta,
    salvar_transferencia, segredo_aceito, situacao_da_guarda, sortear_frase, sugestoes_de_fixas,
    tetos, totais, trocar_frase, trocar_segredo, AjusteDaPrevista, Conta, DadosDaCategoria,
    DadosDaConta, DadosDaContaFixa, DadosDaMeta, DadosDaTransferencia, DadosDoLancamento,
    EstadoDaSessao, Falha, FiltroDeMovimentos, Frequencia, NaturezaDaCategoria, Origem,
    SentidoDoMovimento, SituacaoDaCategoria, SituacaoDaFatura, SituacaoDaGuarda, SituacaoDaMeta,
    TipoDeConta, TipoDeEspaco, TipoDeRegistro, TipoDeSegredo, ValorEmDuvida,
};
use std::path::Path;
use std::sync::{Mutex, MutexGuard, PoisonError};

const PIN: &str = "28041793";
const SENHA: &str = "cavalo azul 7";

/// A sessao da ponte e' uma so' no programa: os testes que a usam rodam um de cada vez.
static UM_DE_CADA_VEZ: Mutex<()> = Mutex::new(());

/// Uma pasta temporaria com a sessao fechada no comeco e no fim.
struct Bancada {
    pasta: tempfile::TempDir,
    _vez: MutexGuard<'static, ()>,
}

impl Bancada {
    fn pasta(&self) -> String {
        self.pasta.path().to_string_lossy().to_string()
    }

    fn arquivos(&self) -> Vec<String> {
        let mut nomes: Vec<String> = std::fs::read_dir(self.pasta.path())
            .expect("listar")
            .map(|e| {
                e.expect("entrada")
                    .file_name()
                    .to_string_lossy()
                    .to_string()
            })
            .collect();
        nomes.sort();
        nomes
    }
}

impl Drop for Bancada {
    fn drop(&mut self) {
        fechar();
    }
}

fn bancada() -> Bancada {
    let vez = UM_DE_CADA_VEZ
        .lock()
        .unwrap_or_else(PoisonError::into_inner);
    fechar();
    Bancada {
        pasta: tempfile::tempdir().expect("pasta temporaria"),
        _vez: vez,
    }
}

fn codigo<T: std::fmt::Debug>(resultado: Result<T, Falha>) -> String {
    resultado.expect_err("tem de falhar").codigo
}

fn conta_de(nome: &str, tipo: TipoDeConta, saldo_inicial: i64) -> DadosDaConta {
    DadosDaConta {
        nome: nome.to_string(),
        tipo,
        saldo_inicial,
        arquivada: false,
        cor: None,
        icone: None,
        dia_fechamento: None,
        dia_vencimento: None,
        limite: None,
        conta_pagamento: None,
    }
}

fn categoria_de(nome: &str, natureza: NaturezaDaCategoria, pai: Option<&str>) -> DadosDaCategoria {
    DadosDaCategoria {
        nome: nome.to_string(),
        natureza,
        pai: pai.map(str::to_string),
        arquivada: false,
        cor: None,
        icone: None,
    }
}

fn lancamento_de(
    conta: &str,
    categoria: Option<&str>,
    valor: i64,
    data: &str,
    descricao: &str,
) -> DadosDoLancamento {
    DadosDoLancamento {
        conta: conta.to_string(),
        categoria: categoria.map(str::to_string),
        valor,
        data: data.to_string(),
        descricao: descricao.to_string(),
    }
}

// ---------------------------------------------------------------- o diagnostico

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
    assert_eq!(falha.espera_s, 0);
}

// ---------------------------------------------------------------- a sessao e a guarda

#[test]
fn sem_sessao_aberta_nada_e_lido_nem_gravado() {
    let b = bancada();
    assert_eq!(estado_da_sessao(), EstadoDaSessao::Fechada);
    let id = "01890a5d-ac96-774b-bcce-b302099a8057".to_string();
    assert_eq!(codigo(espacos()), "sessao.fechada");
    assert_eq!(
        codigo(criar_espaco("Casa".to_string(), TipoDeEspaco::Casa)),
        "sessao.fechada"
    );
    assert_eq!(codigo(contas(id.clone())), "sessao.fechada");
    assert_eq!(codigo(categorias(id.clone())), "sessao.fechada");
    assert_eq!(
        codigo(salvar_conta(
            id.clone(),
            None,
            conta_de("Carteira", TipoDeConta::Dinheiro, 0)
        )),
        "sessao.fechada"
    );
    assert_eq!(
        codigo(movimentos(id.clone(), FiltroDeMovimentos::default())),
        "sessao.fechada"
    );
    assert_eq!(codigo(posicao(id.clone(), None)), "sessao.fechada");
    assert_eq!(codigo(habitos(id.clone())), "sessao.fechada");
    assert_eq!(
        codigo(interpretar(
            id.clone(),
            "mercado 10".to_string(),
            false,
            false
        )),
        "sessao.fechada"
    );
    assert_eq!(codigo(excluir(TipoDeRegistro::Conta, id)), "sessao.fechada");
    assert_eq!(codigo(chave_para_o_aparelho()), "sessao.fechada");
    // fechar sem sessao nao faz nada, e nada foi criado na pasta
    fechar();
    assert_eq!(situacao_da_guarda(b.pasta()), Ok(None));
    assert_eq!(b.arquivos(), [""; 0]);
}

#[test]
fn primeira_abertura_cria_a_guarda_e_o_banco_e_o_segredo_abre_de_novo() {
    let b = bancada();
    assert_eq!(situacao_da_guarda(b.pasta()), Ok(None));
    assert_eq!(
        codigo(abrir_com_segredo(b.pasta(), PIN.to_string())),
        "guarda.ausente"
    );
    assert_eq!(
        codigo(criar_guarda(
            b.pasta(),
            "12345678".to_string(),
            TipoDeSegredo::Pin
        )),
        "guarda.segredo_fraco"
    );
    assert_eq!(estado_da_sessao(), EstadoDaSessao::Fechada);

    let frase = criar_guarda(b.pasta(), PIN.to_string(), TipoDeSegredo::Pin).expect("criar");
    assert_eq!(frase.split(' ').count(), 24);
    assert_eq!(estado_da_sessao(), EstadoDaSessao::Aberta);
    assert_eq!(
        situacao_da_guarda(b.pasta()),
        Ok(Some(SituacaoDaGuarda {
            tipo: TipoDeSegredo::Pin,
            erros: 0,
            espera_s: 0,
            digitos: 8
        }))
    );
    let casa = criar_espaco("Casa".to_string(), TipoDeEspaco::Casa).expect("espaco");
    assert_eq!(
        (casa.nome.as_str(), casa.tipo),
        ("Casa", TipoDeEspaco::Casa)
    );
    assert_eq!(
        codigo(criar_guarda(b.pasta(), PIN.to_string(), TipoDeSegredo::Pin)),
        "guarda.ja_existe"
    );
    // a recusa nao derruba a sessao aberta
    assert_eq!(estado_da_sessao(), EstadoDaSessao::Aberta);

    fechar();
    assert_eq!(estado_da_sessao(), EstadoDaSessao::Fechada);
    assert_eq!(codigo(espacos()), "sessao.fechada");
    let recusa = abrir_com_segredo(b.pasta(), "90516284".to_string()).expect_err("errado");
    assert_eq!(
        (recusa.codigo.as_str(), recusa.espera_s),
        ("guarda.segredo_errado", 0)
    );
    assert_eq!(estado_da_sessao(), EstadoDaSessao::Fechada);
    assert_eq!(abrir_com_segredo(b.pasta(), PIN.to_string()), Ok(()));
    assert_eq!(estado_da_sessao(), EstadoDaSessao::Aberta);
    assert_eq!(espacos(), Ok(vec![casa]));
    // abrir de novo com a sessao aberta troca a sessao sem perder nada
    assert_eq!(abrir_com_segredo(b.pasta(), PIN.to_string()), Ok(()));
    assert_eq!(espacos().expect("espacos").len(), 1);
}

#[test]
fn depois_do_quinto_erro_a_falha_traz_a_espera() {
    let b = bancada();
    criar_guarda(b.pasta(), PIN.to_string(), TipoDeSegredo::Pin).expect("criar");
    fechar();
    for _ in 0..5 {
        assert_eq!(
            codigo(abrir_com_segredo(b.pasta(), "90516284".to_string())),
            "guarda.segredo_errado"
        );
    }
    let recusa = abrir_com_segredo(b.pasta(), PIN.to_string()).expect_err("tem de esperar");
    assert_eq!(recusa.codigo, "guarda.aguarde");
    assert!((1..=30).contains(&recusa.espera_s), "{recusa:?}");
    let situacao = situacao_da_guarda(b.pasta())
        .expect("situacao")
        .expect("existe");
    assert_eq!(situacao.erros, 5);
    assert!((1..=30).contains(&situacao.espera_s), "{situacao:?}");
    // trocar o segredo e pedir frase nova esperam do mesmo jeito
    assert_eq!(
        codigo(trocar_segredo(
            b.pasta(),
            PIN.to_string(),
            SENHA.to_string(),
            TipoDeSegredo::Senha
        )),
        "guarda.aguarde"
    );
    assert_eq!(
        codigo(sortear_frase(b.pasta(), PIN.to_string())),
        "guarda.aguarde"
    );
    assert_eq!(estado_da_sessao(), EstadoDaSessao::Fechada);
}

#[test]
fn a_frase_abre_e_troca_o_segredo_e_a_frase_nova_aposenta_a_antiga() {
    let b = bancada();
    let frase = criar_guarda(b.pasta(), PIN.to_string(), TipoDeSegredo::Pin).expect("criar");
    let casa = criar_espaco("Casa".to_string(), TipoDeEspaco::Pessoal).expect("espaco");
    fechar();

    assert_eq!(
        codigo(recuperar_com_frase(
            b.pasta(),
            "abacate abaixo".to_string(),
            SENHA.to_string(),
            TipoDeSegredo::Senha
        )),
        "guarda.frase_errada"
    );
    assert_eq!(
        codigo(recuperar_com_frase(
            b.pasta(),
            frase.clone(),
            "curta".to_string(),
            TipoDeSegredo::Senha
        )),
        "guarda.segredo_fraco"
    );
    assert_eq!(estado_da_sessao(), EstadoDaSessao::Fechada);
    assert_eq!(
        recuperar_com_frase(
            b.pasta(),
            frase.to_uppercase(),
            SENHA.to_string(),
            TipoDeSegredo::Senha
        ),
        Ok(())
    );
    assert_eq!(estado_da_sessao(), EstadoDaSessao::Aberta);
    assert_eq!(espacos(), Ok(vec![casa.clone()]));
    assert_eq!(
        situacao_da_guarda(b.pasta())
            .expect("situacao")
            .expect("existe")
            .tipo,
        TipoDeSegredo::Senha
    );
    fechar();
    assert_eq!(
        codigo(abrir_com_segredo(b.pasta(), PIN.to_string())),
        "guarda.segredo_errado"
    );

    // trocar o segredo: o atual errado e o novo fraco sao recusados
    assert_eq!(
        codigo(trocar_segredo(
            b.pasta(),
            PIN.to_string(),
            "73401582".to_string(),
            TipoDeSegredo::Pin
        )),
        "guarda.segredo_errado"
    );
    assert_eq!(
        codigo(trocar_segredo(
            b.pasta(),
            SENHA.to_string(),
            "11111111".to_string(),
            TipoDeSegredo::Pin
        )),
        "guarda.segredo_fraco"
    );
    assert_eq!(
        trocar_segredo(
            b.pasta(),
            SENHA.to_string(),
            "73401582".to_string(),
            TipoDeSegredo::Pin
        ),
        Ok(())
    );
    assert_eq!(
        codigo(abrir_com_segredo(b.pasta(), SENHA.to_string())),
        "guarda.segredo_errado"
    );
    assert_eq!(abrir_com_segredo(b.pasta(), "73401582".to_string()), Ok(()));
    assert_eq!(espacos(), Ok(vec![casa.clone()]));
    fechar();

    // a frase nova pede o segredo e aposenta a anterior
    assert_eq!(
        codigo(sortear_frase(b.pasta(), PIN.to_string())),
        "guarda.segredo_errado"
    );
    let segunda = sortear_frase(b.pasta(), "73401582".to_string()).expect("sortear");
    trocar_frase(b.pasta(), "73401582".to_string(), segunda.clone()).expect("trocar");
    assert_ne!(segunda, frase);
    assert_eq!(segunda.split(' ').count(), 24);
    assert_eq!(estado_da_sessao(), EstadoDaSessao::Fechada);
    assert_eq!(
        codigo(recuperar_com_frase(
            b.pasta(),
            frase,
            PIN.to_string(),
            TipoDeSegredo::Pin
        )),
        "guarda.frase_errada"
    );
    assert_eq!(
        recuperar_com_frase(b.pasta(), segunda, PIN.to_string(), TipoDeSegredo::Pin),
        Ok(())
    );
    assert_eq!(espacos(), Ok(vec![casa]));
}

#[test]
fn o_que_o_aplicativo_confere_antes_de_criar() {
    assert!(segredo_aceito(PIN.to_string(), TipoDeSegredo::Pin));
    assert!(segredo_aceito(SENHA.to_string(), TipoDeSegredo::Senha));
    assert!(!segredo_aceito("12345678".to_string(), TipoDeSegredo::Pin));
    assert!(!segredo_aceito(SENHA.to_string(), TipoDeSegredo::Pin));
    assert!(!segredo_aceito("curta".to_string(), TipoDeSegredo::Senha));
    assert_eq!(
        completar_palavra("aba".to_string(), 10),
        ["abacate", "abaixo", "abalar", "abater"]
    );
    assert_eq!(
        completar_palavra("ABA".to_string(), 2),
        ["abacate", "abaixo"]
    );
    assert_eq!(completar_palavra("zz".to_string(), 5), [""; 0]);
}

#[test]
fn a_chave_do_aparelho_abre_sem_o_segredo() {
    let b = bancada();
    assert_eq!(
        codigo(abrir_com_chave(b.pasta(), vec![7u8; 32])),
        "guarda.ausente"
    );
    assert_eq!(b.arquivos(), [""; 0]);

    criar_guarda(b.pasta(), PIN.to_string(), TipoDeSegredo::Pin).expect("criar");
    let casa = criar_espaco("Casa".to_string(), TipoDeEspaco::Pessoal).expect("espaco");
    let chave = chave_para_o_aparelho().expect("chave");
    assert_eq!(chave.len(), 32);
    assert_ne!(chave, vec![0u8; 32]);
    fechar();

    assert_eq!(
        codigo(abrir_com_chave(b.pasta(), vec![7u8; 32])),
        "banco.chave_errada"
    );
    assert_eq!(
        codigo(abrir_com_chave(b.pasta(), chave[..31].to_vec())),
        "banco.chave_errada"
    );
    assert_eq!(
        codigo(abrir_com_chave(b.pasta(), Vec::new())),
        "banco.chave_errada"
    );
    assert_eq!(estado_da_sessao(), EstadoDaSessao::Fechada);
    assert_eq!(abrir_com_chave(b.pasta(), chave.clone()), Ok(()));
    assert_eq!(estado_da_sessao(), EstadoDaSessao::Aberta);
    assert_eq!(espacos(), Ok(vec![casa]));
    // a chave devolvida e' a mesma a cada sessao, e abrir por ela nao conta erro na guarda
    assert_eq!(chave_para_o_aparelho(), Ok(chave));
    assert_eq!(
        situacao_da_guarda(b.pasta())
            .expect("situacao")
            .expect("existe")
            .erros,
        0
    );
}

#[test]
fn a_demonstracao_usa_um_banco_a_parte_que_some_ao_fechar() {
    let b = bancada();
    assert_eq!(abrir_demonstracao(b.pasta()), Ok(()));
    assert_eq!(estado_da_sessao(), EstadoDaSessao::Demonstracao);
    assert_eq!(codigo(chave_para_o_aparelho()), "sessao.demonstracao");
    let casa = criar_espaco("Casa de mentira".to_string(), TipoDeEspaco::Casa).expect("espaco");
    assert_eq!(espacos(), Ok(vec![casa]));
    assert!(b.arquivos().contains(&"demonstracao.db".to_string()));
    // a guarda de quem usa nao foi criada nem tocada
    assert_eq!(situacao_da_guarda(b.pasta()), Ok(None));

    // entrar de novo comeca vazio
    assert_eq!(abrir_demonstracao(b.pasta()), Ok(()));
    assert_eq!(espacos(), Ok(vec![]));
    fechar();
    assert_eq!(estado_da_sessao(), EstadoDaSessao::Fechada);
    assert_eq!(b.arquivos(), [""; 0]);

    // com o banco de quem usa criado, a demonstracao nao mexe nele
    criar_guarda(b.pasta(), PIN.to_string(), TipoDeSegredo::Pin).expect("criar");
    let de_verdade = criar_espaco("Casa".to_string(), TipoDeEspaco::Casa).expect("espaco");
    assert_eq!(abrir_demonstracao(b.pasta()), Ok(()));
    assert_eq!(estado_da_sessao(), EstadoDaSessao::Demonstracao);
    assert_eq!(espacos(), Ok(vec![]));
    criar_espaco("Outra".to_string(), TipoDeEspaco::Negocio).expect("espaco");
    assert_eq!(abrir_com_segredo(b.pasta(), PIN.to_string()), Ok(()));
    assert_eq!(espacos(), Ok(vec![de_verdade]));
    assert!(!b
        .arquivos()
        .iter()
        .any(|nome| nome.starts_with("demonstracao")));
}

// ---------------------------------------------------------------- os registros e as leituras

#[test]
fn a_jornada_de_lancar_e_achar_pela_ponte() {
    let b = bancada();
    criar_guarda(b.pasta(), PIN.to_string(), TipoDeSegredo::Pin).expect("criar");
    let casa = criar_espaco("Casa".to_string(), TipoDeEspaco::Pessoal)
        .expect("espaco")
        .id;

    let carteira = salvar_conta(
        casa.clone(),
        None,
        DadosDaConta {
            cor: Some("verde".to_string()),
            icone: Some("carteira".to_string()),
            ..conta_de("Carteira", TipoDeConta::Dinheiro, 5000)
        },
    )
    .expect("conta");
    assert_eq!(carteira.espaco, casa);
    assert_eq!(carteira.dados.saldo_inicial, 5000);
    assert_eq!(carteira.dados.cor.as_deref(), Some("verde"));
    let banco = salvar_conta(
        casa.clone(),
        None,
        conta_de("Banco", TipoDeConta::Corrente, 100_000),
    )
    .expect("conta");
    assert_eq!(
        contas(casa.clone()),
        Ok(vec![carteira.clone(), banco.clone()])
    );

    let mercado = salvar_categoria(
        casa.clone(),
        None,
        categoria_de("Mercado", NaturezaDaCategoria::Despesa, None),
    )
    .expect("categoria");
    let feira = salvar_categoria(
        casa.clone(),
        None,
        categoria_de("Feira", NaturezaDaCategoria::Despesa, Some(&mercado.id)),
    )
    .expect("categoria");
    assert_eq!(feira.dados.pai.as_deref(), Some(mercado.id.as_str()));
    let salario = salvar_categoria(
        casa.clone(),
        None,
        categoria_de("Salário", NaturezaDaCategoria::Receita, None),
    )
    .expect("categoria");
    assert_eq!(
        categorias(casa.clone()),
        Ok(vec![mercado.clone(), feira.clone(), salario.clone()])
    );
    // as regras do nucleo chegam como codigo
    assert_eq!(
        codigo(salvar_categoria(
            casa.clone(),
            None,
            categoria_de("Banana", NaturezaDaCategoria::Despesa, Some(&feira.id))
        )),
        "categoria.nivel"
    );
    assert_eq!(
        codigo(salvar_conta(
            casa.clone(),
            None,
            conta_de("  ", TipoDeConta::Corrente, 0)
        )),
        "registro.incompleto"
    );
    assert_eq!(
        codigo(salvar_conta(
            "nao e' identificador".to_string(),
            None,
            conta_de("Cofre", TipoDeConta::Dinheiro, 0)
        )),
        "id.invalido"
    );

    let pago = salvar_lancamento(
        casa.clone(),
        None,
        lancamento_de(
            &banco.id,
            Some(&salario.id),
            250_000,
            "2026-12-05",
            "Salário de dezembro",
        ),
    )
    .expect("lancamento");
    let compra = salvar_lancamento(
        casa.clone(),
        None,
        lancamento_de(
            &carteira.id,
            Some(&feira.id),
            -2350,
            "2026-12-06",
            "Feira de sábado",
        ),
    )
    .expect("lancamento");
    assert!(!compra.transferencia);
    assert_eq!(
        (compra.valor, compra.data.as_str(), compra.conta.as_str()),
        (-2350, "2026-12-06", carteira.id.as_str())
    );
    assert_eq!(compra.categoria.as_deref(), Some(feira.id.as_str()));
    assert_eq!(compra.destino, None);
    let saque = salvar_transferencia(
        casa.clone(),
        None,
        DadosDaTransferencia {
            origem: banco.id.clone(),
            destino: carteira.id.clone(),
            valor: 20_000,
            data: "2026-12-07".to_string(),
            descricao: "Saque".to_string(),
        },
    )
    .expect("transferencia");
    assert!(saque.transferencia);
    assert_eq!(
        (
            saque.conta.as_str(),
            saque.destino.as_deref(),
            saque.categoria.as_deref()
        ),
        (banco.id.as_str(), Some(carteira.id.as_str()), None)
    );
    assert_eq!(
        codigo(salvar_lancamento(
            casa.clone(),
            None,
            lancamento_de(&carteira.id, None, 0, "2026-12-06", "")
        )),
        "lancamento.valor_zero"
    );
    assert_eq!(
        codigo(salvar_lancamento(
            casa.clone(),
            None,
            lancamento_de(&carteira.id, None, -100, "2026-02-30", "")
        )),
        "data.invalida"
    );

    // a lista, do mais recente para o mais antigo, e os filtros
    let lista = |filtro: FiltroDeMovimentos| -> Vec<String> {
        movimentos(casa.clone(), filtro)
            .expect("movimentos")
            .into_iter()
            .map(|m| m.id)
            .collect()
    };
    assert_eq!(
        movimentos(casa.clone(), FiltroDeMovimentos::default()),
        Ok(vec![saque.clone(), compra.clone(), pago.clone()])
    );
    let busca = |texto: &str| {
        lista(FiltroDeMovimentos {
            texto: Some(texto.to_string()),
            ..Default::default()
        })
    };
    assert_eq!(busca("sabado"), [compra.id.as_str()]);
    assert_eq!(busca("mercado"), [compra.id.as_str()]);
    assert_eq!(busca("carteira"), [saque.id.as_str(), compra.id.as_str()]);
    assert_eq!(
        lista(FiltroDeMovimentos {
            sentido: Some(SentidoDoMovimento::Entrada),
            ..Default::default()
        }),
        [pago.id.as_str()]
    );
    assert_eq!(
        lista(FiltroDeMovimentos {
            sentido: Some(SentidoDoMovimento::Saida),
            conta: Some(carteira.id.clone()),
            categoria: Some(mercado.id.clone()),
            de: Some("2026-12-06".to_string()),
            ate: Some("2026-12-06".to_string()),
            ..Default::default()
        }),
        [compra.id.as_str()]
    );
    assert_eq!(
        lista(FiltroDeMovimentos {
            sentido: Some(SentidoDoMovimento::Transferencia),
            ..Default::default()
        }),
        [saque.id.as_str()]
    );
    assert_eq!(
        lista(FiltroDeMovimentos {
            limite: 1,
            ..Default::default()
        }),
        [saque.id.as_str()]
    );
    assert_eq!(
        lista(FiltroDeMovimentos {
            depois_da_data: Some(saque.data.clone()),
            depois_do_id: Some(saque.id.clone()),
            limite: 1,
            ..Default::default()
        }),
        [compra.id.as_str()]
    );
    // a continuacao so' vale com o dia e o identificador juntos
    assert_eq!(
        lista(FiltroDeMovimentos {
            depois_da_data: Some(saque.data.clone()),
            ..Default::default()
        })
        .len(),
        3
    );
    assert_eq!(
        codigo(movimentos(
            casa.clone(),
            FiltroDeMovimentos {
                de: Some("ontem".to_string()),
                ..Default::default()
            }
        )),
        "data.invalida"
    );

    // posicao: carteira 50,00 - 23,50 + 200,00; banco 1.000,00 + 2.500,00 - 200,00
    let onde = posicao(casa.clone(), None).expect("posicao");
    assert_eq!(onde.total, 352_650);
    assert_eq!(
        onde.contas
            .iter()
            .map(|s| (s.conta.id.as_str(), s.saldo))
            .collect::<Vec<_>>(),
        [(carteira.id.as_str(), 22_650), (banco.id.as_str(), 330_000)]
    );
    assert_eq!(
        posicao(casa.clone(), Some("2026-12-05".to_string()))
            .expect("posicao")
            .total,
        355_000
    );
    let do_mes = totais(
        casa.clone(),
        "2026-12-01".to_string(),
        "2026-12-31".to_string(),
    )
    .expect("totais");
    assert_eq!((do_mes.entradas, do_mes.saidas), (250_000, -2350));

    let costume = habitos(casa.clone()).expect("habitos");
    assert_eq!(costume.conta.as_deref(), Some(carteira.id.as_str()));
    assert_eq!(costume.despesas, [feira.id.as_str()]);
    assert_eq!(costume.receitas, [salario.id.as_str()]);

    let rascunho =
        interpretar(casa.clone(), "feira 12,50 banco".to_string(), false, false).expect("rascunho");
    assert_eq!(rascunho.valor, Some(-1250));
    assert_eq!(rascunho.conta.as_deref(), Some(banco.id.as_str()));
    assert_eq!(rascunho.categoria.as_deref(), Some(feira.id.as_str()));
    assert_eq!(rascunho.descricao, "feira");
    let vazio = interpretar(casa.clone(), String::new(), false, false).expect("rascunho");
    assert_eq!((vazio.valor, vazio.categoria), (None, None));
    // o numero que pode ser do nome volta como duvida; o que ja' foi escolhido fora da linha nao se procura nela
    let loja =
        interpretar(casa.clone(), "loja 24 horas".to_string(), false, false).expect("rascunho");
    assert_eq!(
        (loja.valor, loja.descricao.as_str()),
        (None, "loja 24 horas")
    );
    assert_eq!(
        loja.duvida,
        Some(ValorEmDuvida {
            valor: -2400,
            linha: "loja 24,00 horas".to_string()
        })
    );
    let escolhido =
        interpretar(casa.clone(), "feira 12,50 banco".to_string(), true, true).expect("rascunho");
    assert_eq!(
        (escolhido.valor, escolhido.conta),
        (None, Some(carteira.id.clone()))
    );
    assert_eq!(escolhido.descricao, "feira 12,50 banco");

    // excluir e restaurar
    assert_eq!(
        codigo(excluir(TipoDeRegistro::Conta, carteira.id.clone())),
        "registro.em_uso"
    );
    assert_eq!(
        excluir(TipoDeRegistro::Lancamento, compra.id.clone()),
        Ok(())
    );
    assert_eq!(
        lista(FiltroDeMovimentos::default()),
        [saque.id.as_str(), pago.id.as_str()]
    );
    assert_eq!(
        codigo(excluir(TipoDeRegistro::Lancamento, compra.id.clone())),
        "registro.nao_encontrado"
    );
    assert_eq!(
        restaurar(TipoDeRegistro::Lancamento, compra.id.clone()),
        Ok(())
    );
    assert_eq!(
        excluir(TipoDeRegistro::Transferencia, saque.id.clone()),
        Ok(())
    );
    assert_eq!(
        lista(FiltroDeMovimentos::default()),
        [compra.id.as_str(), pago.id.as_str()]
    );
    assert_eq!(
        restaurar(TipoDeRegistro::Transferencia, saque.id.clone()),
        Ok(())
    );
    // o tipo errado para o identificador nao acha o registro
    assert_eq!(
        codigo(excluir(TipoDeRegistro::Transferencia, compra.id.clone())),
        "registro.nao_encontrado"
    );
    let lazer = salvar_categoria(
        casa.clone(),
        None,
        categoria_de("Lazer", NaturezaDaCategoria::Despesa, None),
    )
    .expect("categoria");
    let cofre = salvar_conta(
        casa.clone(),
        None,
        conta_de("Cofre", TipoDeConta::Dinheiro, 0),
    )
    .expect("conta");
    assert_eq!(excluir(TipoDeRegistro::Categoria, lazer.id.clone()), Ok(()));
    assert_eq!(excluir(TipoDeRegistro::Conta, cofre.id.clone()), Ok(()));
    assert_eq!(categorias(casa.clone()).expect("categorias").len(), 3);
    assert_eq!(contas(casa.clone()).expect("contas").len(), 2);
    assert_eq!(restaurar(TipoDeRegistro::Categoria, lazer.id), Ok(()));
    assert_eq!(restaurar(TipoDeRegistro::Conta, cofre.id), Ok(()));
    assert_eq!(categorias(casa.clone()).expect("categorias").len(), 4);
    assert_eq!(contas(casa).expect("contas").len(), 3);
}

#[test]
fn alterar_grava_so_o_que_mudou_e_nada_quando_nada_mudou() {
    let b = bancada();
    criar_guarda(b.pasta(), PIN.to_string(), TipoDeSegredo::Pin).expect("criar");
    let casa = criar_espaco("Casa".to_string(), TipoDeEspaco::Pessoal)
        .expect("espaco")
        .id;
    let carteira = salvar_conta(
        casa.clone(),
        None,
        DadosDaConta {
            cor: Some("verde".to_string()),
            ..conta_de("Carteira", TipoDeConta::Dinheiro, 5000)
        },
    )
    .expect("conta");
    let banco = salvar_conta(
        casa.clone(),
        None,
        conta_de("Banco", TipoDeConta::Corrente, 0),
    )
    .expect("conta");
    let mercado = salvar_categoria(
        casa.clone(),
        None,
        categoria_de("Mercado", NaturezaDaCategoria::Despesa, None),
    )
    .expect("categoria");
    let feira = salvar_categoria(
        casa.clone(),
        None,
        categoria_de("Feira", NaturezaDaCategoria::Despesa, None),
    )
    .expect("categoria");
    let compra = salvar_lancamento(
        casa.clone(),
        None,
        lancamento_de(&carteira.id, Some(&feira.id), -2350, "2026-12-06", "Feira"),
    )
    .expect("lancamento");
    let saque = salvar_transferencia(
        casa.clone(),
        None,
        DadosDaTransferencia {
            origem: banco.id.clone(),
            destino: carteira.id.clone(),
            valor: 20_000,
            data: "2026-12-07".to_string(),
            descricao: "Saque".to_string(),
        },
    )
    .expect("transferencia");

    // gravar de novo o que ja' esta' gravado devolve o registro e nao anota operacao
    assert_eq!(
        salvar_conta(casa.clone(), Some(carteira.clone()), carteira.dados.clone()),
        Ok(carteira.clone())
    );
    assert_eq!(
        salvar_categoria(casa.clone(), Some(feira.clone()), feira.dados.clone()),
        Ok(feira.clone())
    );
    assert_eq!(
        salvar_lancamento(
            casa.clone(),
            Some(compra.clone()),
            lancamento_de(&carteira.id, Some(&feira.id), -2350, "2026-12-06", "Feira")
        ),
        Ok(compra.clone())
    );
    assert_eq!(
        salvar_transferencia(
            casa.clone(),
            Some(saque.clone()),
            DadosDaTransferencia {
                origem: banco.id.clone(),
                destino: carteira.id.clone(),
                valor: 20_000,
                data: "2026-12-07".to_string(),
                descricao: "Saque".to_string(),
            }
        ),
        Ok(saque.clone())
    );

    // cada campo mudado, um de cada vez e todos juntos
    let renomeada = salvar_conta(
        casa.clone(),
        Some(carteira.clone()),
        DadosDaConta {
            nome: "Bolso".to_string(),
            ..carteira.dados.clone()
        },
    )
    .expect("alterar");
    assert_eq!(renomeada.dados.nome, "Bolso");
    assert_eq!(renomeada.dados.cor.as_deref(), Some("verde"));
    let sem_cor = salvar_conta(
        casa.clone(),
        Some(renomeada.clone()),
        DadosDaConta {
            cor: None,
            ..renomeada.dados.clone()
        },
    )
    .expect("alterar");
    assert_eq!(sem_cor.dados.cor, None);
    let toda = DadosDaConta {
        nome: "Guardado".to_string(),
        tipo: TipoDeConta::Poupanca,
        saldo_inicial: 7000,
        arquivada: true,
        cor: Some("azul".to_string()),
        icone: Some("cofre".to_string()),
        dia_fechamento: None,
        dia_vencimento: None,
        limite: None,
        conta_pagamento: None,
    };
    let mudada = salvar_conta(casa.clone(), Some(sem_cor), toda.clone()).expect("alterar");
    assert_eq!(mudada.dados, toda);
    assert_eq!(mudada.id, carteira.id);

    let filha = salvar_categoria(
        casa.clone(),
        Some(feira.clone()),
        DadosDaCategoria {
            pai: Some(mercado.id.clone()),
            ..feira.dados.clone()
        },
    )
    .expect("alterar");
    assert_eq!(filha.dados.pai.as_deref(), Some(mercado.id.as_str()));
    let outra = DadosDaCategoria {
        nome: "Renda".to_string(),
        natureza: NaturezaDaCategoria::Receita,
        pai: None,
        arquivada: true,
        cor: Some("verde".to_string()),
        icone: Some("moeda".to_string()),
    };
    let solta = salvar_categoria(
        casa.clone(),
        Some(mercado.clone()),
        DadosDaCategoria {
            nome: "Compras".to_string(),
            ..mercado.dados.clone()
        },
    )
    .expect("alterar");
    assert_eq!(solta.dados.nome, "Compras");
    let lazer = salvar_categoria(
        casa.clone(),
        None,
        categoria_de("Lazer", NaturezaDaCategoria::Despesa, None),
    )
    .expect("categoria");
    let virada = salvar_categoria(casa.clone(), Some(lazer), outra.clone()).expect("alterar");
    assert_eq!(virada.dados, outra);

    let movido = salvar_lancamento(
        casa.clone(),
        Some(compra.clone()),
        lancamento_de(&banco.id, None, -9900, "2026-12-08", "Outra coisa"),
    )
    .expect("alterar");
    assert_eq!(
        (
            movido.conta.as_str(),
            movido.categoria.as_deref(),
            movido.valor,
            movido.data.as_str(),
            movido.descricao.as_str()
        ),
        (banco.id.as_str(), None, -9900, "2026-12-08", "Outra coisa")
    );
    let so_o_valor = salvar_lancamento(
        casa.clone(),
        Some(movido.clone()),
        lancamento_de(&banco.id, None, -100, "2026-12-08", "Outra coisa"),
    )
    .expect("alterar");
    assert_eq!(so_o_valor.valor, -100);
    let devolvida = salvar_transferencia(
        casa.clone(),
        Some(saque.clone()),
        DadosDaTransferencia {
            origem: carteira.id.clone(),
            destino: banco.id.clone(),
            valor: 1000,
            data: "2026-12-09".to_string(),
            descricao: "Troco".to_string(),
        },
    )
    .expect("alterar");
    assert_eq!(
        (
            devolvida.conta.as_str(),
            devolvida.destino.as_deref(),
            devolvida.valor,
            devolvida.data.as_str(),
            devolvida.descricao.as_str()
        ),
        (
            carteira.id.as_str(),
            Some(banco.id.as_str()),
            1000,
            "2026-12-09",
            "Troco"
        )
    );
    assert_eq!(
        codigo(salvar_conta(
            casa.clone(),
            Some(Conta {
                id: casa.clone(),
                ..carteira.clone()
            }),
            conta_de("Cofre", TipoDeConta::Dinheiro, 0)
        )),
        "registro.nao_encontrado"
    );

    // o registro de operacoes, lido direto do banco: uma operacao por gravacao que mudou algo
    let chave: [u8; 32] = chave_para_o_aparelho()
        .expect("chave")
        .try_into()
        .expect("32 bytes");
    fechar();
    let direto = Banco::abrir(
        &Path::new(&b.pasta()).join("gaiafin.db"),
        &Chave::de_bytes(chave),
    )
    .expect("abrir direto");
    let operacoes = direto.operacoes().expect("operacoes");
    // 1 espaco + 2 contas + 2 categorias + 1 lancamento + 1 transferencia = 7 criacoes;
    // 3 alteracoes da conta + 2 de categoria + 1 categoria nova + 1 alteracao dela + 2 do lancamento + 1 da
    // transferencia = 10; as quatro gravacoes sem mudanca e a recusada nao anotaram nada
    assert_eq!(operacoes.len(), 17);
    let da_conta: Vec<&Mudanca> = operacoes
        .iter()
        .filter(|o| o.alvo.to_string() == carteira.id)
        .map(|o| &o.mudanca)
        .collect();
    assert_eq!(da_conta.len(), 4);
    assert_eq!(
        *da_conta[1],
        Mudanca::Conta(CamposConta {
            nome: Some("Bolso".to_string()),
            ..Default::default()
        })
    );
    assert_eq!(
        *da_conta[2],
        Mudanca::Conta(CamposConta {
            cor: Some(None),
            ..Default::default()
        })
    );
    let do_lancamento: Vec<&Mudanca> = operacoes
        .iter()
        .filter(|o| o.alvo.to_string() == compra.id)
        .map(|o| &o.mudanca)
        .collect();
    assert_eq!(do_lancamento.len(), 3);
    assert_eq!(
        *do_lancamento[2],
        Mudanca::Lancamento(CamposLancamento {
            valor: Some(Dinheiro::de_centavos(-100)),
            ..Default::default()
        })
    );
}

// ---------------------------------------------------------------- o cartao e o futuro

#[test]
fn o_cartao_e_a_compra_parcelada_pela_ponte() {
    let b = bancada();
    criar_guarda(b.pasta(), PIN.to_string(), TipoDeSegredo::Pin).expect("criar");
    let casa = criar_espaco("Casa".to_string(), TipoDeEspaco::Pessoal)
        .expect("espaco")
        .id;
    let carteira = salvar_conta(
        casa.clone(),
        None,
        conta_de("Carteira", TipoDeConta::Dinheiro, 100_000),
    )
    .expect("conta");
    let dados_do_cartao = DadosDaConta {
        dia_fechamento: Some(3),
        dia_vencimento: Some(10),
        limite: Some(500_000),
        conta_pagamento: Some(carteira.id.clone()),
        ..conta_de("Visa", TipoDeConta::Cartao, 0)
    };
    let visa = salvar_conta(casa.clone(), None, dados_do_cartao.clone()).expect("cartao");
    assert_eq!(visa.dados, dados_do_cartao);

    // limite em conta que nao e' cartao, e conta que nao e' cartao pedindo fatura
    let corrente_com_limite = DadosDaConta {
        limite: Some(1),
        ..conta_de("Banco", TipoDeConta::Corrente, 0)
    };
    assert_eq!(
        codigo(salvar_conta(casa.clone(), None, corrente_com_limite)),
        "cartao.campos"
    );
    assert_eq!(
        codigo(cartao(carteira.id.clone(), "2026-12-14".to_string())),
        "cartao.fatura"
    );

    // 300,00 em 3x no dia 14/12, depois do fechamento do dia 3: a primeira parcela vence em 10/01
    let compra = lancamento_de(&visa.id, None, -30_000, "2026-12-14", "Fone");
    assert_eq!(
        codigo(parcelar(casa.clone(), compra.clone(), 1)),
        "lancamento.parcela"
    );
    let parcelas = parcelar(casa.clone(), compra, 3).expect("parcelar");
    let grupo = parcelas[0].grupo.clone().expect("grupo");
    assert_eq!(
        parcelas
            .iter()
            .map(|p| (
                p.data.as_str(),
                p.valor,
                p.fatura.as_deref(),
                p.parcela,
                p.parcelas
            ))
            .collect::<Vec<_>>(),
        [
            ("2026-12-14", -10_000, Some("2027-01"), Some(1), Some(3)),
            ("2027-01-14", -10_000, Some("2027-02"), Some(2), Some(3)),
            ("2027-02-14", -10_000, Some("2027-03"), Some(3), Some(3)),
        ]
    );
    assert!(parcelas.iter().all(|p| p.grupo.as_deref() == Some(&*grupo)));

    let hoje = cartao(visa.id.clone(), "2026-12-14".to_string()).expect("cartao");
    assert_eq!(hoje.conta, visa);
    assert_eq!((hoje.dia_fechamento, hoje.dia_vencimento), (3, 10));
    assert_eq!(hoje.disponivel, Some(470_000));
    assert_eq!(
        hoje.faturas
            .iter()
            .map(|f| (f.mes.as_str(), f.valor, f.restante, f.situacao))
            .collect::<Vec<_>>(),
        [
            ("2027-01", 10_000, 10_000, SituacaoDaFatura::Aberta),
            ("2027-02", 10_000, 10_000, SituacaoDaFatura::Aberta),
            ("2027-03", 10_000, 10_000, SituacaoDaFatura::Aberta),
        ]
    );
    assert_eq!(
        (
            hoje.faturas[0].fechamento.as_str(),
            hoje.faturas[0].vencimento.as_str()
        ),
        ("2027-01-03", "2027-01-10")
    );
    let de_fevereiro =
        lancamentos_da_fatura(visa.id.clone(), "2027-02".to_string()).expect("fatura");
    assert_eq!(
        de_fevereiro.iter().map(|m| &m.id).collect::<Vec<_>>(),
        [&parcelas[1].id]
    );

    // pagar a de janeiro: transferencia para o cartao; depois do fechamento ela fica paga
    salvar_transferencia(
        casa.clone(),
        None,
        DadosDaTransferencia {
            origem: carteira.id.clone(),
            destino: visa.id.clone(),
            valor: 10_000,
            data: "2026-12-20".to_string(),
            descricao: "Fatura de janeiro".to_string(),
        },
    )
    .expect("pagar");
    let em_janeiro = cartao(visa.id.clone(), "2027-01-05".to_string()).expect("cartao");
    let janeiro = &em_janeiro.faturas[0];
    assert_eq!(
        (janeiro.pago, janeiro.restante, janeiro.situacao),
        (10_000, 0, SituacaoDaFatura::Paga)
    );
    let depois_do_vencimento = cartao(visa.id.clone(), "2027-02-11".to_string()).expect("cartao");
    let fevereiro = depois_do_vencimento
        .faturas
        .iter()
        .find(|f| f.mes == "2027-02")
        .expect("fevereiro");
    assert_eq!(fevereiro.situacao, SituacaoDaFatura::Vencida);

    // excluir a compra tira as 3, uma vez so'; restaurar traz cada uma
    let excluidas = excluir_compra(grupo.clone()).expect("excluir");
    assert_eq!(excluidas.len(), 3);
    assert_eq!(
        lancamentos_da_fatura(visa.id.clone(), "2027-02".to_string()),
        Ok(vec![])
    );
    assert_eq!(codigo(excluir_compra(grupo)), "registro.nao_encontrado");
    // com um identificador que nao e' parcela, nenhuma volta; com as 3, todas
    assert_eq!(
        codigo(restaurar_compra(vec![
            excluidas[0].clone(),
            visa.id.clone()
        ])),
        "registro.nao_encontrado"
    );
    assert_eq!(
        lancamentos_da_fatura(visa.id.clone(), "2027-01".to_string()),
        Ok(vec![])
    );
    restaurar_compra(excluidas).expect("restaurar a compra");
    assert_eq!(
        lancamentos_da_fatura(visa.id, "2027-02".to_string()).map(|l| l.len()),
        Ok(1)
    );
}

#[test]
fn fixas_previstas_e_projecao_pela_ponte() {
    let b = bancada();
    criar_guarda(b.pasta(), PIN.to_string(), TipoDeSegredo::Pin).expect("criar");
    let casa = criar_espaco("Casa".to_string(), TipoDeEspaco::Pessoal)
        .expect("espaco")
        .id;
    let carteira = salvar_conta(
        casa.clone(),
        None,
        conta_de("Carteira", TipoDeConta::Dinheiro, 200_000),
    )
    .expect("conta");

    // dia 31 cai no ultimo dia do mes que nao tem 31
    let aluguel = DadosDaContaFixa {
        conta: carteira.id.clone(),
        categoria: None,
        valor: -150_000,
        descricao: "Aluguel".to_string(),
        frequencia: Frequencia::Mensal,
        intervalo: 1,
        dia: Some(31),
        inicio: "2027-01-31".to_string(),
        fim: None,
    };
    assert_eq!(
        codigo(salvar_conta_fixa(
            casa.clone(),
            None,
            DadosDaContaFixa {
                intervalo: 0,
                ..aluguel.clone()
            }
        )),
        "recorrencia.regra"
    );
    let fixa = salvar_conta_fixa(casa.clone(), None, aluguel.clone()).expect("fixa");
    assert_eq!(fixa.dados, aluguel);
    assert_eq!(contas_fixas(casa.clone()), Ok(vec![fixa.clone()]));

    let ate_marco = || {
        previstas(
            casa.clone(),
            "2027-01-01".to_string(),
            "2027-03-31".to_string(),
            "2027-02-15".to_string(),
        )
        .expect("previstas")
        .into_iter()
        .map(|p| (p.competencia, p.data, p.atrasada))
        .collect::<Vec<_>>()
    };
    let par = |c: &str, d: &str, a: bool| (c.to_string(), d.to_string(), a);
    assert_eq!(
        ate_marco(),
        [
            par("2027-01", "2027-01-31", true),
            par("2027-02", "2027-02-28", false),
            par("2027-03", "2027-03-31", false),
        ]
    );

    // confirmar com o valor de verdade; a mesma competencia nao entra 2 vezes
    let pago = confirmar(
        fixa.id.clone(),
        "2027-01".to_string(),
        AjusteDaPrevista {
            valor: Some(-155_000),
            data: None,
            conta: None,
        },
    )
    .expect("confirmar");
    assert_eq!(
        (pago.valor, pago.data.as_str(), pago.recorrencia.as_deref()),
        (-155_000, "2027-01-31", Some(&*fixa.id))
    );
    let sem_ajuste = || AjusteDaPrevista {
        valor: None,
        data: None,
        conta: None,
    };
    assert_eq!(
        codigo(confirmar(
            fixa.id.clone(),
            "2027-01".to_string(),
            sem_ajuste()
        )),
        "recorrencia.ja_resolvida"
    );
    assert_eq!(
        codigo(confirmar(
            fixa.id.clone(),
            "2027-01-15".to_string(),
            sem_ajuste()
        )),
        "recorrencia.competencia"
    );

    // pular tira das previstas; excluir o pulo traz de volta
    let pulo = pular(fixa.id.clone(), "2027-02".to_string()).expect("pular");
    assert_eq!(ate_marco(), [par("2027-03", "2027-03-31", false)]);
    excluir(TipoDeRegistro::Pulo, pulo).expect("desfazer o pulo");
    assert_eq!(
        ate_marco(),
        [
            par("2027-02", "2027-02-28", false),
            par("2027-03", "2027-03-31", false),
        ]
    );

    // 2.000,00 - 1.550,00 = 450,00 hoje; o aluguel de fevereiro e o de marco saem no dia
    let dias = projecao(
        casa.clone(),
        "2027-02-15".to_string(),
        "2027-03-31".to_string(),
    )
    .expect("projecao");
    assert_eq!(dias.len(), 45);
    assert_eq!(
        (dias[0].data.as_str(), dias[0].saldo),
        ("2027-02-15", 45_000)
    );
    let fim_de_fevereiro = dias.iter().find(|d| d.data == "2027-02-28").expect("dia");
    assert_eq!(
        (fim_de_fevereiro.saidas, fim_de_fevereiro.saldo),
        (-150_000, -105_000)
    );
    assert_eq!(dias.last().map(|d| d.saldo), Some(-255_000));
    assert_eq!(
        projecao(
            casa.clone(),
            "2027-02-15".to_string(),
            "2027-02-14".to_string()
        ),
        Ok(vec![])
    );

    // o mesmo gasto em 3 dos ultimos 4 meses vira sugestao, ate' ter conta fixa
    for data in ["2026-10-10", "2026-11-10", "2026-12-10"] {
        salvar_lancamento(
            casa.clone(),
            None,
            lancamento_de(&carteira.id, None, -9_990, data, "Internet"),
        )
        .expect("lancar");
    }
    let sugestoes = sugestoes_de_fixas(casa.clone(), "2026-12-20".to_string()).expect("sugestoes");
    let internet = sugestoes
        .iter()
        .find(|s| s.descricao == "Internet")
        .expect("sugerida");
    assert_eq!(
        (
            internet.conta.as_str(),
            internet.valor,
            internet.dia,
            internet.meses
        ),
        (&*carteira.id, -9_990, 10, 3)
    );
    salvar_conta_fixa(
        casa.clone(),
        None,
        DadosDaContaFixa {
            valor: -9_990,
            descricao: "Internet".to_string(),
            dia: Some(10),
            inicio: "2027-01-10".to_string(),
            ..aluguel
        },
    )
    .expect("fixa");
    assert!(sugestoes_de_fixas(casa, "2026-12-20".to_string())
        .expect("sugestoes")
        .iter()
        .all(|s| s.descricao != "Internet"));
}

/// Quatro aberturas ao mesmo tempo (o toque duplo, a biometria que responde duas vezes), primeiro criando o banco que
/// sumiu, por escolha de quem usa, e depois pela chave do aparelho no banco que existe: todas abrem, uma de cada vez,
/// e a sessao que fica usa o banco.
#[test]
fn aberturas_ao_mesmo_tempo_abrem_todas_e_a_sessao_funciona() {
    let b = bancada();
    criar_guarda(b.pasta(), PIN.to_string(), TipoDeSegredo::Pin).expect("criar");
    let chave = chave_para_o_aparelho().expect("chave");
    for _ in 0..3 {
        fechar();
        // o banco sai e a guarda fica: comecar vazio cria e migra o arquivo de novo
        for sufixo in ["", "-wal", "-shm"] {
            match std::fs::remove_file(b.pasta.path().join(format!("gaiafin.db{sufixo}"))) {
                Err(e) if e.kind() != std::io::ErrorKind::NotFound => panic!("apagar: {e}"),
                _ => {}
            }
        }
        for criando in [true, false] {
            let barreira = std::sync::Arc::new(std::sync::Barrier::new(4));
            let filhas: Vec<_> = (0..4)
                .map(|_| {
                    let barreira = std::sync::Arc::clone(&barreira);
                    let pasta = b.pasta();
                    let chave = chave.clone();
                    std::thread::spawn(move || {
                        barreira.wait();
                        if criando {
                            comecar_vazio(pasta, PIN.to_string())
                        } else {
                            abrir_com_chave(pasta, chave)
                        }
                    })
                })
                .collect();
            for filha in filhas {
                assert_eq!(filha.join().expect("linha de execucao"), Ok(()));
            }
            assert_eq!(estado_da_sessao(), EstadoDaSessao::Aberta);
        }
        criar_espaco("Casa".to_string(), TipoDeEspaco::Pessoal).expect("o banco da sessao grava");
    }
}

// ---------------------------------------------------------------- plano do mes e metas

#[test]
fn plano_tetos_e_metas_pela_ponte() {
    let b = bancada();
    criar_guarda(b.pasta(), PIN.to_string(), TipoDeSegredo::Pin).expect("criar");
    let casa = criar_espaco("Casa".to_string(), TipoDeEspaco::Pessoal)
        .expect("espaco")
        .id;
    let corrente = salvar_conta(
        casa.clone(),
        None,
        conta_de("Corrente", TipoDeConta::Corrente, 0),
    )
    .expect("conta");
    let reserva = salvar_conta(
        casa.clone(),
        None,
        conta_de("Reserva", TipoDeConta::Poupanca, 0),
    )
    .expect("reserva");
    let mercado = salvar_categoria(
        casa.clone(),
        None,
        categoria_de("Mercado", NaturezaDaCategoria::Despesa, None),
    )
    .expect("categoria");
    salvar_lancamento(
        casa.clone(),
        None,
        lancamento_de(
            &corrente.id,
            Some(&mercado.id),
            -90_000,
            "2026-12-02",
            "feira",
        ),
    )
    .expect("lancamento");

    // teto no mesmo mes troca o valor; recusado em valor zero
    let global =
        definir_teto(casa.clone(), None, Some(300_000), "2026-12".to_string()).expect("teto");
    let trocado =
        definir_teto(casa.clone(), None, Some(400_000), "2026-12".to_string()).expect("trocar");
    assert_eq!(trocado.id, global.id);
    assert_eq!(trocado.valor, Some(400_000));
    assert_eq!(
        codigo(definir_teto(
            casa.clone(),
            Some(mercado.id.clone()),
            Some(0),
            "2026-12".to_string()
        )),
        "teto.valor"
    );
    definir_teto(
        casa.clone(),
        Some(mercado.id.clone()),
        Some(100_000),
        "2026-12".to_string(),
    )
    .expect("teto do mercado");
    assert_eq!(tetos(casa.clone()).expect("tetos").len(), 2);

    let dados = DadosDaMeta {
        nome: "Viagem".to_string(),
        alvo: 120_000,
        inicio: "2026-12".to_string(),
        prazo: "2027-11".to_string(),
        conta: reserva.id.clone(),
        cor: None,
        icone: None,
    };
    assert_eq!(
        codigo(salvar_meta(
            casa.clone(),
            None,
            DadosDaMeta {
                prazo: "2026-11".to_string(),
                ..dados.clone()
            }
        )),
        "meta.campos"
    );
    let viagem = salvar_meta(casa.clone(), None, dados.clone()).expect("meta");
    assert_eq!(
        codigo(salvar_meta(casa.clone(), None, dados.clone())),
        "registro.em_uso"
    );
    let renomeada = salvar_meta(
        casa.clone(),
        Some(viagem.clone()),
        DadosDaMeta {
            nome: "Ferias".to_string(),
            ..dados.clone()
        },
    )
    .expect("alterar");
    assert_eq!(renomeada.id, viagem.id);
    assert_eq!(metas(casa.clone()).expect("metas"), vec![renomeada.clone()]);

    let p = plano(casa.clone(), "2026-12-17".to_string()).expect("plano");
    assert_eq!(p.origem, Some(Origem::Teto));
    assert_eq!(p.base, Some(400_000));
    assert_eq!(p.dias, 15);
    let mercado_no_plano = &p.categorias[0];
    assert_eq!(mercado_no_plano.categoria, Some(mercado.id.clone()));
    assert_eq!(mercado_no_plano.gasto, 90_000);
    assert_eq!(mercado_no_plano.situacao, SituacaoDaCategoria::Perto);
    // 1200,00 em 12 meses: 100,00 neste
    assert_eq!(p.metas[0].sugerido, 10_000);
    assert_eq!(p.metas[0].situacao, SituacaoDaMeta::EmDia);
    // 4000 - 900 - 100 = 3000,00 em 15 dias
    assert_eq!(p.sobra, Some(300_000));
    assert_eq!(p.por_dia, Some(20_000));

    excluir(TipoDeRegistro::Meta, viagem.id.clone()).expect("excluir meta");
    assert!(metas(casa.clone()).expect("metas").is_empty());
    restaurar(TipoDeRegistro::Meta, viagem.id.clone()).expect("restaurar meta");
    excluir(TipoDeRegistro::Teto, global.id.clone()).expect("excluir teto");
    let p = plano(casa, "2026-12-17".to_string()).expect("plano");
    assert_eq!(p.origem, None);
    assert_eq!(p.metas.len(), 1);
}
