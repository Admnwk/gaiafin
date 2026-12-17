// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! O plano do mes contra os vetores de `tests/vetores/plano.json`, contas feitas a mao. O aplicativo confere o
//! nucleo de mentira contra o mesmo arquivo.

use fin_tipos::{
    Data, Dinheiro, EntradaDoPlano, GastoDaCategoria, Id, Mes, MetaDoPlano, Origem, PlanoDoMes,
    SituacaoDaCategoria, SituacaoDaMeta,
};
use serde_json::Value;
use std::collections::HashMap;

/// Os nomes dos vetores viram identificadores, sempre os mesmos para o mesmo nome.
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
}

fn dinheiro(v: &Value) -> Dinheiro {
    Dinheiro::de_centavos(v.as_i64().expect("centavos"))
}

fn talvez(v: &Value) -> Option<Dinheiro> {
    (!v.is_null()).then(|| dinheiro(v))
}

fn mes(v: &Value) -> Mes {
    Mes::de_iso(v.as_str().expect("mes")).expect("mes")
}

fn entrada(v: &Value, nomes: &mut Nomes) -> EntradaDoPlano {
    EntradaDoPlano {
        hoje: Data::de_iso(v["hoje"].as_str().expect("hoje")).expect("hoje"),
        teto: talvez(&v["teto"]),
        entradas_lancadas: dinheiro(&v["entradas_lancadas"]),
        entradas_previstas: dinheiro(&v["entradas_previstas"]),
        categorias: v["categorias"]
            .as_array()
            .expect("categorias")
            .iter()
            .map(|c| GastoDaCategoria {
                categoria: c["categoria"].as_str().map(|n| nomes.id(n)),
                teto: talvez(&c["teto"]),
                lancado: dinheiro(&c["lancado"]),
                previsto: dinheiro(&c["previsto"]),
            })
            .collect(),
        metas: v["metas"]
            .as_array()
            .expect("metas")
            .iter()
            .map(|m| MetaDoPlano {
                meta: nomes.id(m["meta"].as_str().expect("meta")),
                alvo: dinheiro(&m["alvo"]),
                inicio: mes(&m["inicio"]),
                prazo: mes(&m["prazo"]),
                saldo_anterior: dinheiro(&m["saldo_anterior"]),
                saldo_hoje: dinheiro(&m["saldo_hoje"]),
            })
            .collect(),
    }
}

fn origem(o: Option<Origem>) -> Value {
    match o {
        None => Value::Null,
        Some(Origem::Teto) => "teto".into(),
        Some(Origem::Renda) => "renda".into(),
    }
}

fn de_categoria(s: SituacaoDaCategoria) -> &'static str {
    match s {
        SituacaoDaCategoria::SemTeto => "sem_teto",
        SituacaoDaCategoria::Folga => "folga",
        SituacaoDaCategoria::Perto => "perto",
        SituacaoDaCategoria::Estourou => "estourou",
    }
}

fn de_meta(s: SituacaoDaMeta) -> &'static str {
    match s {
        SituacaoDaMeta::Concluida => "concluida",
        SituacaoDaMeta::Adiantada => "adiantada",
        SituacaoDaMeta::EmDia => "em_dia",
        SituacaoDaMeta::Atrasada => "atrasada",
    }
}

fn centavos(d: Option<Dinheiro>) -> Value {
    d.map_or(Value::Null, |d| d.centavos().into())
}

/// O plano no mesmo formato do `espera` do vetor, com os nomes de volta no lugar dos identificadores.
fn como_no_vetor(p: &PlanoDoMes, nomes: &Nomes) -> Value {
    let nome = |id: Option<Id>| -> Value {
        id.and_then(|id| nomes.0.iter().find(|(_, v)| **v == id))
            .map_or(Value::Null, |(n, _)| n.clone().into())
    };
    serde_json::json!({
        "base": centavos(p.base),
        "origem": origem(p.origem),
        "sobra": centavos(p.sobra),
        "dias": p.dias,
        "por_dia": centavos(p.por_dia),
        "teto_acima_da_renda": p.teto_acima_da_renda,
        "categorias": p.categorias.iter().map(|c| serde_json::json!({
            "categoria": nome(c.categoria),
            "gasto": c.gasto.centavos(),
            "situacao": de_categoria(c.situacao),
        })).collect::<Vec<_>>(),
        "metas": p.metas.iter().map(|m| serde_json::json!({
            "meta": nome(Some(m.meta)),
            "sugerido": m.sugerido.centavos(),
            "feito": m.feito.centavos(),
            "falta": m.falta.centavos(),
            "situacao": de_meta(m.situacao),
        })).collect::<Vec<_>>(),
    })
}

#[test]
fn o_plano_bate_com_todos_os_vetores() {
    let texto = include_str!("vetores/plano.json");
    let vetores: Vec<Value> = serde_json::from_str(texto).expect("json");
    assert!(vetores.len() >= 11);
    for v in &vetores {
        let mut nomes = Nomes::default();
        let plano = PlanoDoMes::calcular(&entrada(v, &mut nomes)).expect("calcular");
        assert_eq!(como_no_vetor(&plano, &nomes), v["espera"], "{}", v["nome"]);
    }
}

#[test]
fn guardado_e_renda_prevista_saem_como_entraram() {
    let mut nomes = Nomes::default();
    let vetores: Vec<Value> =
        serde_json::from_str(include_str!("vetores/plano.json")).expect("json");
    let meta_em_dia = &vetores[7];
    let plano = PlanoDoMes::calcular(&entrada(meta_em_dia, &mut nomes)).expect("calcular");
    assert_eq!(plano.metas[0].guardado, Dinheiro::de_centavos(280_000));
    let renda = &vetores[1];
    let plano = PlanoDoMes::calcular(&entrada(renda, &mut nomes)).expect("calcular");
    assert_eq!(plano.renda_prevista, Dinheiro::de_centavos(450_000));
}

#[test]
fn soma_que_nao_cabe_e_recusada() {
    let entrada = EntradaDoPlano {
        hoje: Data::de_iso("2026-12-17").expect("hoje"),
        teto: None,
        entradas_lancadas: Dinheiro::de_centavos(i64::MAX),
        entradas_previstas: Dinheiro::de_centavos(1),
        categorias: vec![],
        metas: vec![],
    };
    assert!(PlanoDoMes::calcular(&entrada).is_err());
}
