// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A conta da importacao contra os vetores de `tests/vetores/importar.json`, feitos a mao. O aplicativo confere o
//! nucleo de mentira contra o mesmo arquivo.

use fin_tipos::importar::{
    categoria_sugerida, chave, ja_lancados, mais_perto, mesma_base, partes_da_chave, planejar,
    Destino, JaVista, LinhaDoExtrato, Opcao,
};
use fin_tipos::{Data, Dinheiro, Id, Instante, RegraDeCategoria};
use serde_json::Value;
use std::collections::HashMap;

/// Os nomes dos vetores viram identificadores, sempre os mesmos para o mesmo nome e crescentes na ordem em que
/// aparecem.
#[derive(Default)]
struct Nomes(HashMap<String, Id>);

impl Nomes {
    fn id(&mut self, nome: &str) -> Id {
        let proximo = u8::try_from(self.0.len() + 1).expect("poucos nomes");
        *self
            .0
            .entry(nome.to_string())
            .or_insert_with(|| Id::v7(1, [proximo; 10]))
    }

    fn nome(&self, id: Id) -> Value {
        self.0
            .iter()
            .find(|(_, v)| **v == id)
            .map_or(Value::Null, |(n, _)| n.clone().into())
    }
}

fn data(v: &Value) -> Data {
    Data::de_iso(v.as_str().expect("data")).expect("data")
}

fn dinheiro(v: &Value) -> Dinheiro {
    Dinheiro::de_centavos(v.as_i64().expect("centavos"))
}

fn texto(v: &Value) -> Option<String> {
    v.as_str().map(str::to_string)
}

fn lista<'a>(v: &'a Value, campo: &str) -> &'a [Value] {
    v[campo].as_array().expect(campo)
}

fn destino(d: Destino) -> &'static str {
    match d {
        Destino::Nova => "nova",
        Destino::Repetida => "repetida",
        Destino::Instavel => "instavel",
    }
}

#[test]
fn o_planejamento_bate_com_todos_os_vetores() {
    let vetores: Value = serde_json::from_str(include_str!("vetores/importar.json")).expect("json");
    let casos = lista(&vetores, "planejar");
    assert!(casos.len() >= 12);
    for v in casos {
        let mut nomes = Nomes::default();
        let linhas: Vec<LinhaDoExtrato> = lista(v, "linhas")
            .iter()
            .map(|l| LinhaDoExtrato {
                data: data(&l["data"]),
                valor: dinheiro(&l["valor"]),
                descricao: texto(&l["descricao"]).expect("descricao"),
                fitid: texto(&l["fitid"]),
            })
            .collect();
        let vistas: Vec<JaVista> = lista(v, "vistas")
            .iter()
            .map(|j| JaVista {
                fitid: texto(&j["fitid"]),
                chave: texto(&j["chave"]).expect("chave"),
            })
            .collect();
        let manuais: Vec<Opcao> = lista(v, "manuais")
            .iter()
            .map(|m| Opcao {
                id: nomes.id(m["id"].as_str().expect("id")),
                data: data(&m["data"]),
                valor: dinheiro(&m["valor"]),
            })
            .collect();
        let plano = planejar(&linhas, &vistas);
        // so' a linha nova pergunta se ja' foi lancada, como na caixa
        let novas: Vec<(Data, Dinheiro)> = linhas
            .iter()
            .zip(&plano)
            .filter(|(_, p)| p.destino == Destino::Nova)
            .map(|(l, _)| (l.data, l.valor))
            .collect();
        let mut oferecidos = ja_lancados(&novas, &manuais).into_iter();
        let obtido: Vec<Value> = plano
            .iter()
            .map(|p| {
                let candidatos = if p.destino == Destino::Nova {
                    oferecidos.next().expect("uma lista por linha nova")
                } else {
                    Vec::new()
                };
                serde_json::json!({
                    "fitid": p.fitid,
                    "chave": p.chave,
                    "destino": destino(p.destino),
                    "candidatos": candidatos.iter().map(|c| nomes.nome(*c)).collect::<Vec<_>>(),
                })
            })
            .collect();
        assert_eq!(Value::from(obtido), v["espera"], "{}", v["nome"]);
    }
}

#[test]
fn o_mais_perto_bate_com_todos_os_vetores() {
    let vetores: Value = serde_json::from_str(include_str!("vetores/importar.json")).expect("json");
    let casos = lista(&vetores, "perto");
    assert!(casos.len() >= 4);
    for v in casos {
        let mut nomes = Nomes::default();
        let opcoes: Vec<Opcao> = lista(v, "opcoes")
            .iter()
            .map(|o| Opcao {
                id: nomes.id(o["id"].as_str().expect("id")),
                data: data(&o["data"]),
                valor: dinheiro(&o["valor"]),
            })
            .collect();
        // a ordem de entrada nao muda a saida
        let mut invertidas = opcoes.clone();
        invertidas.reverse();
        for entrada in [&opcoes, &invertidas] {
            let obtido: Vec<Value> = mais_perto(data(&v["data"]), dinheiro(&v["valor"]), entrada)
                .into_iter()
                .map(|id| nomes.nome(id))
                .collect();
            assert_eq!(Value::from(obtido), v["espera"], "{}", v["nome"]);
        }
    }
}

#[test]
fn a_categoria_sugerida_bate_com_todos_os_vetores() {
    let vetores: Value = serde_json::from_str(include_str!("vetores/importar.json")).expect("json");
    let casos = lista(&vetores, "regras");
    assert!(casos.len() >= 6);
    let espaco = Id::v7(1, [0; 10]);
    for v in casos {
        let mut nomes = Nomes::default();
        let regras: Vec<RegraDeCategoria> = lista(v, "regras")
            .iter()
            .map(|r| {
                let alterado = Instante::de_ms(r["alterado_em"].as_i64().expect("alterado_em"));
                RegraDeCategoria {
                    id: nomes.id(r["id"].as_str().expect("id")),
                    espaco,
                    contem: texto(&r["contem"]).expect("contem"),
                    categoria: nomes.id(r["categoria"].as_str().expect("categoria")),
                    criado_em: alterado,
                    alterado_em: alterado,
                    excluido: false,
                }
            })
            .collect();
        let descricao = v["descricao"].as_str().expect("descricao");
        let obtido = categoria_sugerida(descricao, &regras).map_or(Value::Null, |c| nomes.nome(c));
        assert_eq!(obtido, v["espera"], "{}", v["nome"]);
    }
}

#[test]
fn regra_excluida_nao_sugere() {
    let espaco = Id::v7(1, [0; 10]);
    let regra = RegraDeCategoria {
        id: Id::v7(1, [1; 10]),
        espaco,
        contem: "cafe".to_string(),
        categoria: Id::v7(1, [2; 10]),
        criado_em: Instante::de_ms(1),
        alterado_em: Instante::de_ms(1),
        excluido: true,
    };
    assert_eq!(categoria_sugerida("CAFE", &[regra]), None);
}

/// O texto colado ou lido do extrato pode trazer caractere invisivel: a chave gravada continua com ele (a linha ja'
/// vista por uma versao anterior tem de ser reconhecida), e a regra de categoria nao liga para ele.
#[test]
fn caractere_invisivel_fica_na_chave_gravada_e_nao_atrapalha_a_regra() {
    let dia = Data::de_iso("2026-12-10").expect("data");
    assert_eq!(
        chave(dia, Dinheiro::de_centavos(-4290), "Pag\u{200B}to CAFÉ"),
        "2026-12-10|-4290|pag\u{200B}to cafe"
    );
    let categoria = Id::v7(1, [2; 10]);
    let regra = RegraDeCategoria {
        id: Id::v7(1, [1; 10]),
        espaco: Id::v7(1, [0; 10]),
        contem: "cafe".to_string(),
        categoria,
        criado_em: Instante::de_ms(1),
        alterado_em: Instante::de_ms(1),
        excluido: false,
    };
    assert_eq!(
        categoria_sugerida("CA\u{200B}FÉ", &[regra]),
        Some(categoria)
    );
}

#[test]
fn a_chave_gravada_se_abre_nas_partes_e_o_numero_do_fim_nao_muda_a_base() {
    let dia = Data::de_iso("2026-12-10").expect("data");
    assert_eq!(
        partes_da_chave("2026-12-10|-4290|a|b#2"),
        Some((dia, -4290, "a|b#2"))
    );
    for ruim in ["", "2026-12-10|1", "2026-13-10|1|a", "2026-12-10|x|a"] {
        assert_eq!(partes_da_chave(ruim), None, "{ruim}");
    }
    for igual in ["F1", "F1#2", "F1#31"] {
        assert!(mesma_base(igual, "F1"), "{igual}");
    }
    for outra in ["F1#", "F1#x", "F1#2#3", "F10", "F1 #2"] {
        assert!(!mesma_base(outra, "F1"), "{outra}");
    }
    assert!(mesma_base("LOJA #2", "LOJA #2"));
    assert!(mesma_base("LOJA #2#3", "LOJA #2"));
}
