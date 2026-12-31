// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! O erro do nucleo. Nunca leva caminho de arquivo, comando do banco nem dado de quem usa: so' o que aconteceu.

use fin_tipos::Invalido;

/// O que pode dar errado no nucleo.
#[derive(Debug, thiserror::Error, PartialEq, Eq)]
#[non_exhaustive]
pub enum Erro {
    /// A chave informada nao abre o arquivo.
    #[error("a chave nao abre este banco")]
    ChaveErrada,
    /// O arquivo e' um banco legivel por qualquer programa: o nucleo recusa trabalhar nele.
    #[error("o arquivo existe e nao esta cifrado")]
    NaoCifrado,
    /// O programa foi compilado sem a cifra: nada e' gravado.
    #[error("o programa foi compilado sem a cifra do banco")]
    SemCifra,
    /// O arquivo foi gravado por uma versao mais nova do programa.
    #[error("o banco e' de uma versao mais nova do programa")]
    VersaoMaisNova,
    /// A guarda da chave existe e o arquivo do banco nao (ou esta' vazio): os dados sumiram do lugar deles.
    #[error("o arquivo do banco nao esta' mais no lugar")]
    BancoSumiu,
    /// O banco recusou a operacao; o texto e' so' o nome do codigo de erro.
    #[error("falha no banco ({0})")]
    Banco(String),
    /// O sistema recusou ler ou gravar o arquivo.
    #[error("falha de arquivo ({0:?})")]
    Arquivo(std::io::ErrorKind),
    /// O sistema nao entregou numeros aleatorios.
    #[error("sem fonte de numeros aleatorios")]
    Sorteio,
    /// Um valor ou uma regra do proprio registro foi recusada.
    #[error(transparent)]
    Invalido(#[from] Invalido),
    /// O registro nao existe ou esta' excluido.
    #[error("o registro nao existe")]
    NaoEncontrado,
    /// Outro registro vivo depende deste: ele nao pode ser excluido.
    #[error("o registro ainda e' usado por outro")]
    EmUso,
    /// O espaco, a conta ou a categoria citados nao existem, estao excluidos ou sao de outro espaco.
    #[error("o espaco, a conta ou a categoria citados nao existem neste espaco")]
    Referencia,
    /// Categoria tem dois niveis: a mae nao pode ter mae, e quem tem filhas nao vira filha.
    #[error("categoria tem no maximo dois niveis")]
    CategoriaNivel,
    /// A categoria filha tem de ser da mesma natureza da mae.
    #[error("a categoria filha tem de ser da natureza da mae")]
    CategoriaNatureza,
    /// Uma operacao gravada no registro de operacoes nao pode ser lida.
    #[error("operacao ilegivel no registro de operacoes")]
    OperacaoIlegivel,
    /// A operacao recebida nao e' a seguinte do aparelho de origem, ou ha' outra mais nova do mesmo registro.
    #[error("operacao recebida fora de ordem")]
    ForaDeOrdem,
    /// A operacao recebida vem de um relogio mais de um dia adiante deste aparelho: aceita, ela prenderia o
    /// relogio das operacoes daqui no futuro.
    #[error("operacao recebida com o relogio adiante")]
    RelogioAdiante,
    /// O PIN ou a senha nao abre a guarda da chave.
    #[error("o segredo nao abre a guarda da chave")]
    SegredoErrado,
    /// A frase de recuperacao nao e' uma frase valida ou nao abre a guarda da chave.
    #[error("a frase de recuperacao nao abre a guarda da chave")]
    FraseErrada,
    /// Houve erros demais: a proxima tentativa so' e' aceita depois destes segundos.
    #[error("erros demais: aguarde {0} s")]
    Aguarde(u32),
    /// O PIN ou a senha escolhidos sao curtos ou faceis demais.
    #[error("o segredo escolhido e' curto ou facil demais")]
    SegredoFraco,
    /// O custo pedido para a guarda esta' fora do aceito.
    #[error("custo da guarda fora do aceito")]
    Custo,
    /// Ja' existe guarda ou banco no lugar: uma chave nova nao e' criada por cima.
    #[error("ja' existe guarda ou banco no lugar")]
    GuardaJaExiste,
    /// A guarda da chave ainda nao foi criada.
    #[error("a guarda da chave nao existe")]
    SemGuarda,
    /// O arquivo da guarda da chave nao pode ser lido.
    #[error("o arquivo da guarda da chave esta' ilegivel")]
    GuardaIlegivel,
    /// A conta guarda uma meta ou paga um cartao, e por isso nao pode virar cartao.
    #[error("a conta guarda uma meta ou paga um cartao: nao pode virar cartao")]
    TipoDaConta,
    /// Fatura em lancamento de conta que nao e' cartao, ou cartao sem os dias do fechamento e do vencimento.
    #[error("fatura so' em cartao com fechamento e vencimento")]
    Fatura,
    /// A competencia nao e' uma das ocorrencias da conta fixa.
    #[error("a conta fixa nao tem essa competencia")]
    Competencia,
    /// A competencia da conta fixa ja' foi confirmada ou pulada.
    #[error("essa competencia da conta fixa ja' foi confirmada ou pulada")]
    JaResolvida,
    /// A linha do extrato ja' e' de outro lancamento vivo da conta.
    #[error("a linha do extrato ja' e' de outro lancamento da conta")]
    JaImportada,
    /// O lancamento escolhido nao pode ser a linha do extrato: outra conta, outro valor ou ja' veio de extrato.
    #[error("o lancamento nao pode ser esta linha do extrato")]
    NaoCasa,
    /// Um item do lote parece ja' lancado, parece transferencia ou teve o valor mudado pelo banco: pede decisao.
    #[error("um item da caixa pede decisao")]
    TemDuvida,
    /// O registro foi alterado em outro lugar depois de lido: gravar por cima desfaria a outra mudanca.
    #[error("o registro mudou depois de lido")]
    MudouDepoisDeLido,
    /// O molde da planilha nao e' um molde que o leitor aceita, ou ja' ha' outro para o mesmo cabecalho.
    #[error("molde de planilha recusado")]
    MoldeInvalido,
    /// O arquivo nao e' um backup do gaiafin.
    #[error("o arquivo nao e' um backup")]
    NaoECopia,
    /// O backup esta' estragado ou foi mexido: o cabecalho nao se le, o conteudo nao confere ou o banco de dentro
    /// nao passa na conferencia.
    #[error("backup estragado")]
    CopiaIlegivel,
    /// O backup (ou o banco a copiar) passa do teto de tamanho.
    #[error("backup grande demais")]
    CopiaGrande,
    /// O backup nao tem senha propria: so' a frase o abre.
    #[error("backup sem senha")]
    CopiaSemSenha,
    /// A senha nao abre o backup.
    #[error("senha do backup errada")]
    CopiaSenhaErrada,
}

impl Erro {
    /// O codigo estavel do erro, para quem mostra escolher o texto.
    #[must_use]
    pub fn codigo(&self) -> &'static str {
        match self {
            Self::ChaveErrada => "banco.chave_errada",
            Self::NaoCifrado => "banco.nao_cifrado",
            Self::SemCifra => "banco.sem_cifra",
            Self::VersaoMaisNova => "banco.versao_mais_nova",
            Self::BancoSumiu => "banco.sumiu",
            Self::Banco(_) => "banco.falha",
            Self::Arquivo(_) => "arquivo.falha",
            Self::Sorteio => "sistema.sem_sorteio",
            Self::Invalido(invalido) => invalido.codigo(),
            Self::NaoEncontrado => "registro.nao_encontrado",
            Self::EmUso => "registro.em_uso",
            Self::Referencia => "registro.referencia",
            Self::CategoriaNivel => "categoria.nivel",
            Self::CategoriaNatureza => "categoria.natureza",
            Self::OperacaoIlegivel => "operacao.ilegivel",
            Self::ForaDeOrdem => "operacao.fora_de_ordem",
            Self::RelogioAdiante => "operacao.relogio_adiante",
            Self::SegredoErrado => "guarda.segredo_errado",
            Self::FraseErrada => "guarda.frase_errada",
            Self::Aguarde(_) => "guarda.aguarde",
            Self::SegredoFraco => "guarda.segredo_fraco",
            Self::Custo => "guarda.custo",
            Self::GuardaJaExiste => "guarda.ja_existe",
            Self::SemGuarda => "guarda.ausente",
            Self::GuardaIlegivel => "guarda.ilegivel",
            Self::TipoDaConta => "conta.tipo",
            Self::Fatura => "cartao.fatura",
            Self::Competencia => "recorrencia.competencia",
            Self::JaResolvida => "recorrencia.ja_resolvida",
            Self::JaImportada => "importar.ja_importada",
            Self::NaoCasa => "importar.nao_casa",
            Self::TemDuvida => "importar.tem_duvida",
            Self::MudouDepoisDeLido => "registro.mudou",
            Self::MoldeInvalido => "importar.molde",
            Self::NaoECopia => "backup.nao_e_backup",
            Self::CopiaIlegivel => "backup.ilegivel",
            Self::CopiaGrande => "backup.grande",
            Self::CopiaSemSenha => "backup.sem_senha",
            Self::CopiaSenhaErrada => "backup.senha_errada",
        }
    }
}

impl From<std::io::Error> for Erro {
    fn from(e: std::io::Error) -> Self {
        Self::Arquivo(e.kind())
    }
}

impl From<rusqlite::Error> for Erro {
    fn from(e: rusqlite::Error) -> Self {
        // So' o nome do codigo e o codigo estendido: a mensagem do banco pode trazer o caminho do arquivo ou o
        // comando. O estendido separa as falhas que o nome junta (`Unknown` cobre todo SQLITE_ERROR).
        match e.sqlite_error() {
            Some(falha) => Self::Banco(format!("{:?} {}", falha.code, falha.extended_code)),
            None => Self::Banco("Outro".to_string()),
        }
    }
}
