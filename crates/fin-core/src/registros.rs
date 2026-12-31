// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Criar, alterar, excluir e restaurar um registro.
//!
//! As quatro coisas sao a mesma: uma mudanca de campos conferida e gravada como uma operacao. Excluir poe a marca
//! de exclusao (nada e' apagado) e restaurar tira; por isso toda exclusao pode ser desfeita.

use crate::banco::{novo_id, Banco};
use crate::operacoes::{proximo_relogio, registrar};
use crate::tabelas::{ler, Guardado, Tabela};
use crate::Erro;
use fin_tipos::{Campos, CamposEspaco, Espaco, Id, Instante, Registro};
use rusqlite::{Connection, TransactionBehavior};

impl Banco {
    /// Cria um espaco.
    ///
    /// # Errors
    /// [`Erro::Invalido`] se faltar campo ou o nome nao puder ser gravado; [`Erro::Banco`] se a gravacao falhar.
    pub fn criar_espaco(&mut self, campos: CamposEspaco) -> Result<Espaco, Erro> {
        self.mudar(None, None, campos)
    }

    /// Cria uma conta, uma categoria, um lancamento ou uma transferencia no espaco.
    ///
    /// # Errors
    /// [`Erro::Invalido`] se faltar campo ou um valor for recusado; [`Erro::Referencia`] se o espaco, a conta ou a
    /// categoria citados nao existirem neste espaco; [`Erro::CategoriaNivel`] e [`Erro::CategoriaNatureza`] nas
    /// regras de categoria; [`Erro::Banco`] se a gravacao falhar.
    pub fn criar<C>(&mut self, espaco: Id, campos: C) -> Result<C::Registro, Erro>
    where
        C: Campos,
        C::Registro: Guardado,
    {
        self.mudar(None, Some(espaco), campos)
    }

    /// Altera o registro: os campos preenchidos sao gravados, os outros ficam como estavam.
    ///
    /// # Errors
    /// [`Erro::NaoEncontrado`] se o registro nao existir ou estiver excluido; os mesmos erros de [`Banco::criar`]
    /// para o que a mudanca traz.
    pub fn alterar<C>(&mut self, id: Id, campos: C) -> Result<C::Registro, Erro>
    where
        C: Campos,
        C::Registro: Guardado,
    {
        self.mudar(Some(id), None, campos)
    }

    /// Altera o registro com os campos que `decidir` tira dele como esta' agora. A leitura e a gravacao ficam na mesma
    /// transacao: outro programa no mesmo banco nao grava no meio. `None` nao grava nada e devolve o registro.
    ///
    /// # Errors
    /// Os de [`Banco::alterar`] e os de `decidir`.
    pub fn alterar_com<T: Guardado>(
        &mut self,
        id: Id,
        decidir: impl FnOnce(&T) -> Result<Option<T::Campos>, Erro>,
    ) -> Result<T, Erro> {
        let agora = (self.relogio)();
        let tx = self
            .con
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let atual = ler::<T>(&tx, id)?
            .filter(|registro| !registro.excluido())
            .ok_or(Erro::NaoEncontrado)?;
        let Some(campos) = decidir(&atual)? else {
            return Ok(atual);
        };
        let gravado = mudar_na(&tx, agora, Some(id), None, campos)?;
        tx.commit()?;
        Ok(gravado)
    }

    /// Exclui o registro: ele ganha a marca de exclusao e some das listas e das somas.
    ///
    /// # Errors
    /// [`Erro::NaoEncontrado`] se o registro nao existir ou ja' estiver excluido; [`Erro::EmUso`] se outro registro
    /// vivo depender dele (espaco com conta, conta com lancamento ou transferencia, categoria com filha ou com
    /// lancamento).
    pub fn excluir<T: Guardado>(&mut self, id: Id) -> Result<T, Erro> {
        self.mudar(Some(id), None, T::Campos::so_a_marca(true))
    }

    /// Desfaz a exclusao do registro.
    ///
    /// # Errors
    /// [`Erro::NaoEncontrado`] se o registro nao existir; [`Erro::Referencia`] se o espaco, a conta ou a categoria
    /// de que ele depende nao existirem mais.
    pub fn restaurar<T: Guardado>(&mut self, id: Id) -> Result<T, Erro> {
        self.mudar(Some(id), None, T::Campos::so_a_marca(false))
    }

    /// O registro vivo com este identificador.
    ///
    /// # Errors
    /// [`Erro::NaoEncontrado`] se ele nao existir ou estiver excluido.
    pub fn obter<T: Guardado>(&self, id: Id) -> Result<T, Erro> {
        ler::<T>(&self.con, id)?
            .filter(|registro| !registro.excluido())
            .ok_or(Erro::NaoEncontrado)
    }

    /// A mudanca de um registro, do pedido a operacao gravada, numa transacao so'.
    fn mudar<T: Tabela>(
        &mut self,
        alvo: Option<Id>,
        espaco: Option<Id>,
        campos: T::Campos,
    ) -> Result<T, Erro> {
        let agora = (self.relogio)();
        let tx = self
            .con
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let gravado = mudar_na(&tx, agora, alvo, espaco, campos)?;
        tx.commit()?;
        Ok(gravado)
    }
}

/// A mudanca de um registro dentro de uma transacao aberta: conferida, completada e gravada como operacao. Varias
/// mudancas na mesma transacao entram todas ou nenhuma.
pub(crate) fn mudar_na<T: Tabela>(
    con: &Connection,
    agora: i64,
    alvo: Option<Id>,
    espaco: Option<Id>,
    campos: T::Campos,
) -> Result<T, Erro> {
    let mut campos = campos.normalizar()?;
    if alvo.is_none() {
        campos = campos.ao_nascer(Instante::de_ms(agora));
    }
    let relogio = proximo_relogio(con, agora)?;
    let (alvo, antes) = match alvo {
        Some(id) => (id, Some(ler::<T>(con, id)?.ok_or(Erro::NaoEncontrado)?)),
        None => (novo_id(relogio)?, None),
    };
    // registro excluido nao se altera: so' se restaura
    let excluido = antes.as_ref().is_some_and(Registro::excluido);
    if excluido && campos.marca() != Some(false) {
        return Err(Erro::NaoEncontrado);
    }
    let espaco = if T::RAIZ {
        alvo
    } else {
        antes
            .as_ref()
            .map(Registro::espaco)
            .or(espaco)
            .ok_or(Erro::Referencia)?
    };
    let campos = T::completar(campos, antes.as_ref(), espaco, con, Instante::de_ms(agora))?;
    let depois = campos.sobre(antes.as_ref(), alvo, espaco, relogio.instante())?;
    let mudanca = campos.mudanca();
    let exclusao = depois.excluido() && antes.is_some();
    if exclusao && depois.em_uso(con)? {
        return Err(Erro::EmUso);
    }
    // excluir e' so' por a marca, e por isso o registro nao e' conferido de novo: o que ficou fora da regra
    // ainda pode ser excluido. Qualquer outro campo que venha junto e' conferido como numa alteracao.
    if !exclusao || mudanca != T::Campos::so_a_marca(true).mudanca() {
        depois.conferir()?;
        depois.validar(con)?;
    }
    registrar(con, relogio, espaco, alvo, mudanca)?;
    ler::<T>(con, alvo)?.ok_or(Erro::NaoEncontrado)
}
