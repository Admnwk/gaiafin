// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

import 'ponte/api.dart'
    show
        DadosDaConta,
        Falha,
        Frequencia,
        NaturezaDaCategoria,
        SituacaoDaFatura,
        TipoDeConta,
        TipoDeSegredo;

/// O nucleo devolve so' o codigo do erro; o texto de tela mora aqui.
const Map<String, String> _erros = {
  'banco.chave_errada': 'A chave não abre este banco.',
  'banco.nao_cifrado': 'O arquivo do banco não está cifrado.',
  'banco.sem_cifra': 'Este programa foi montado sem a cifra do banco.',
  'banco.versao_mais_nova': 'Isto foi gravado por uma versão mais nova do gaiafin. Atualize o programa para abrir.',
  'banco.sumiu':
      'O arquivo com os seus dados não está mais no lugar dele neste aparelho.',
  'banco.falha': 'O banco recusou a operação.',
  'arquivo.falha': 'Não foi possível ler ou gravar o arquivo.',
  'arquivo.grande': 'Esse arquivo é grande demais.',
  'sistema.sem_sorteio': 'O aparelho não entregou números aleatórios.',
  'guarda.segredo_errado': 'Não é esse. Tente de novo.',
  'guarda.frase_errada': 'Essa não é a frase de recuperação deste aparelho.',
  'guarda.aguarde': 'Muitas tentativas. Aguarde para tentar de novo.',
  'guarda.segredo_fraco': 'Escolha um segredo mais difícil de adivinhar.',
  'guarda.custo': 'O aparelho não aceitou a proteção pedida.',
  'guarda.ja_existe': 'Já existe um banco neste aparelho.',
  'guarda.ausente': 'Ainda não há banco neste aparelho.',
  'guarda.ilegivel': 'O arquivo que guarda a chave está danificado.',
  'sessao.fechada': 'O aplicativo está bloqueado.',
  'sessao.demonstracao': 'Isto não existe nos dados de exemplo.',
  'registro.nao_encontrado': 'Esse registro não existe mais.',
  'registro.em_uso': 'Ainda há lançamentos ou linhas a confirmar usando isto. Arquive em vez de excluir.',
  'registro.referencia': 'A conta ou a categoria escolhida não existe mais.',
  'registro.incompleto': 'Falta preencher um campo.',
  'registro.mudou': 'Isso foi mudado em outra janela enquanto você editava. Feche e abra de novo para ver como ficou.',
  'conta.tipo': 'Esta conta guarda uma meta ou paga um cartão, e por isso não vira cartão. Troque antes a conta da meta ou a do pagamento.',
  'categoria.nivel':
      'Uma categoria que já é parte de outra não pode ter partes.',
  'categoria.natureza':
      'A parte precisa ser do mesmo lado (despesa ou receita) da categoria.',
  'texto.invalido': 'Esse texto não pode ser usado.',
  'valor.ilegivel': 'Não entendi esse valor.',
  'valor.estouro': 'Esse valor é grande demais.',
  'valor.fora_do_limite': 'Esse valor é grande demais.',
  'data.invalida': 'Esse dia não existe.',
  'id.invalido': 'Esse registro não existe mais.',
  'lancamento.valor_zero': 'Digite um valor diferente de zero.',
  'transferencia.valor': 'Digite um valor maior que zero.',
  'transferencia.mesma_conta': 'Escolha duas contas diferentes.',
  'cartao.ciclo': 'O fechamento e o vencimento precisam ser dias diferentes.',
  'cartao.campos': 'Limite e conta que paga só existem em cartão.',
  'cartao.fatura':
      'Informe o dia do fechamento e o do vencimento deste cartão.',
  'lancamento.parcela':
      'Escolha de 2 a 120 parcelas, cada uma de pelo menos R\$ 0,01.',
  'lancamento.competencia': 'Esse lançamento não pertence a essa conta fixa.',
  'recorrencia.regra':
      'Confira a repetição: a cada 1 a 12, e o fim depois do início.',
  'recorrencia.competencia': 'Essa conta fixa não cai nesse período.',
  'recorrencia.ja_resolvida': 'Essa já foi lançada ou pulada.',
  'teto.valor':
      'O teto precisa ser maior que zero e ficar numa categoria de despesa.',
  'meta.campos': 'Confira a meta: valor maior que zero, prazo depois do início e uma conta que não seja cartão nem de outra meta.',
  'importar.nao_e_extrato':
      'Não reconheci esse arquivo. Use o extrato em OFX ou em planilha (CSV).',
  'importar.grande': 'Esse arquivo é grande demais para um extrato.',
  'qr.imagem_tamanho': 'Não deu para ler essa imagem.',
  'qr.imagem_grande': 'Essa imagem é grande demais.',
  'qr.grande': 'Esse QR Code não é de um Pix nem de uma nota fiscal.',
  'qr.desconhecido': 'Esse QR Code não é de um Pix nem de uma nota fiscal.',
  'qr.pix_conferencia':
      'Esse QR Code de Pix está danificado ou foi alterado. Não pague por ele.',
  'qr.pix_formato': 'Esse QR Code de Pix está fora do padrão.',
  'qr.pix_sem_arranjo': 'Esse QR Code não é de um Pix.',
  'qr.pix_valor': 'O valor desse Pix não pode ser lido.',
  'qr.nota_endereco': 'O endereço desse QR Code não é de uma Secretaria da Fazenda: pode ser golpe.',
  'qr.nota_formato': 'Esse QR Code de nota fiscal está fora do padrão.',
  'qr.nota_chave': 'A chave dessa nota fiscal não confere.',
  'qr.nota_estado':
      'Essa nota não é do estado do endereço de consulta: pode ser golpe.',
  'qr.nota_teste': 'É uma nota fiscal de teste, sem valor.',
  'qr.nota_valor': 'O valor ou o dia dessa nota não pode ser lido.',
  'importar.molde': 'Confira as colunas: escolha a data, a descrição e o valor (ou débito e crédito).',
  'importar.destino': 'Escolha em que conta entra cada conta do arquivo.',
  'importar.ja_importada': 'Essa linha do extrato já foi lançada nesta conta.',
  'importar.nao_casa':
      'Esse lançamento não pode ser esta linha: confira a conta e o valor.',
  'importar.tem_duvida': 'Uma dessas linhas agora pede a sua decisão. Confira a lista e confirme de novo.',
  'importar.moeda': 'Esse extrato não está em reais. Toque na conta dele e diga se os valores entram como reais.',
  'cofre.cancelado': 'A biometria foi cancelada.',
  'cofre.indisponivel': 'Este aparelho não tem biometria pronta para usar.',
  'cofre.invalidado': 'A biometria do aparelho mudou. Entre com o PIN ou a senha e ligue de novo nos Ajustes.',
  'cofre.falha': 'A biometria não funcionou.',
  'avisos.falha': 'O aparelho não respondeu sobre os avisos do banco.',
  'avisos.sem_conta': 'Cadastre antes uma conta para os avisos caírem nela.',
  'backup.nao_e_backup': 'Esse arquivo não é um backup do gaiafin.',
  'backup.ilegivel':
      'O backup está danificado ou incompleto. Escolha outro arquivo.',
  'backup.grande': 'Esse backup é grande demais para este aparelho.',
  'backup.sem_senha':
      'Esse backup não tem senha própria. Use a frase de recuperação.',
  'backup.senha_errada': 'Essa não é a senha deste backup.',
  'backup.pasta_perdida': 'A pasta do backup sumiu ou não aceita mais gravar. Escolha a pasta de novo.',
  'backup.sem_resposta': 'A pasta do backup não respondeu. Confira se ela está ligada ou conectada e tente de novo.',
  'backup.preferencias': 'Os ajustes deste aparelho estavam danificados e voltaram ao padrão. Escolha de novo a pasta do backup.',
  'backup.sem_pasta': 'Escolha antes a pasta do backup.',
  'backup.sem_copia_do_atual':
      'Nada mudou: sem guardar antes os dados atuais, o backup não entra.',
  'backup.mudou_no_meio': 'Nada foi restaurado: os dados mudaram enquanto o backup deles era salvo. Tente de novo.',
};

String textoDoErro(String codigo) =>
    _erros[codigo] ?? 'Algo deu errado ($codigo).';

/// O texto para qualquer erro que uma tela recebe.
String textoDaFalha(Object erro) => switch (erro) {
  Falha(:final codigo, :final esperaS) when codigo == 'guarda.aguarde' =>
    'Muitas tentativas. Tente de novo em ${textoDaEspera(esperaS)}.',
  Falha(:final codigo) => textoDoErro(codigo),
  _ => 'Algo deu errado.',
};

/// `45 s`, `2 min`, `1 h`.
String textoDaEspera(int segundos) {
  if (segundos < 60) return '$segundos s';
  if (segundos < 3600) return '${(segundos / 60).ceil()} min';
  return '${(segundos / 3600).ceil()} h';
}

/// `o PIN`, `a senha`.
String oSegredo(TipoDeSegredo tipo) => switch (tipo) {
  TipoDeSegredo.pin => 'o PIN',
  TipoDeSegredo.senha => 'a senha',
};

/// A frase que comeca pelo segredo.
String comMaiuscula(String texto) =>
    texto.isEmpty ? texto : texto[0].toUpperCase() + texto.substring(1);

String nomeDoTipoDeConta(TipoDeConta tipo) => switch (tipo) {
  TipoDeConta.corrente => 'Conta corrente',
  TipoDeConta.poupanca => 'Poupança',
  TipoDeConta.dinheiro => 'Dinheiro',
  TipoDeConta.cartao => 'Cartão de crédito',
  TipoDeConta.investimento => 'Investimento',
};

String nomeDaNatureza(NaturezaDaCategoria natureza) => switch (natureza) {
  NaturezaDaCategoria.despesa => 'Despesa',
  NaturezaDaCategoria.receita => 'Receita',
};

/// Uma categoria que o aplicativo cria na primeira abertura.
class CategoriaPadrao {
  const CategoriaPadrao(
    this.nome,
    this.icone,
    this.cor, {
    this.receita = false,
    this.partes = const [],
  });

  final String nome;
  final String icone;
  final String cor;
  final bool receita;
  final List<String> partes;
}

/// As categorias com que o aplicativo comeca. Quem usa renomeia, arquiva e cria as suas.
const List<CategoriaPadrao> categoriasPadrao = [
  CategoriaPadrao(
    'Mercado',
    'cesta',
    'verde',
    partes: ['Feira', 'Padaria', 'Açougue'],
  ),
  CategoriaPadrao(
    'Moradia',
    'casa',
    'azul',
    partes: ['Aluguel', 'Condomínio', 'Luz', 'Água', 'Internet'],
  ),
  CategoriaPadrao(
    'Transporte',
    'carro',
    'laranja',
    partes: ['Combustível', 'Ônibus e metrô', 'Aplicativo'],
  ),
  CategoriaPadrao('Comer fora', 'talher', 'vermelho'),
  CategoriaPadrao('Saúde', 'saude', 'rosa', partes: ['Farmácia', 'Consulta']),
  CategoriaPadrao('Educação', 'livro', 'roxo'),
  CategoriaPadrao('Lazer', 'lazer', 'amarelo'),
  CategoriaPadrao('Compras', 'sacola', 'ciano'),
  CategoriaPadrao('Assinaturas', 'repetir', 'cinza'),
  CategoriaPadrao('Outras despesas', 'ponto', 'cinza'),
  CategoriaPadrao('Salário', 'trabalho', 'verde', receita: true),
  CategoriaPadrao('Renda extra', 'moeda', 'azul', receita: true),
  CategoriaPadrao('Outras receitas', 'ponto', 'cinza', receita: true),
];

/// O que a lista de contas mostra embaixo do nome: o tipo e, no cartao, os dias.
String subtituloDaConta(DadosDaConta conta) {
  final tipo = nomeDoTipoDeConta(conta.tipo);
  final fechamento = conta.diaFechamento;
  final vencimento = conta.diaVencimento;
  if (conta.tipo != TipoDeConta.cartao) return tipo;
  if (fechamento == null || vencimento == null) {
    return '$tipo · sem os dias da fatura';
  }
  return '$tipo · fecha dia $fechamento, vence dia $vencimento';
}

String nomeDaSituacao(SituacaoDaFatura situacao) => switch (situacao) {
  SituacaoDaFatura.aberta => 'Aberta',
  SituacaoDaFatura.fechada => 'Fechada',
  SituacaoDaFatura.paga => 'Paga',
  SituacaoDaFatura.vencida => 'Vencida',
};

/// `Todo mês, dia 5`, `A cada 2 semanas`, `Todo ano`.
String textoDaRepeticao(Frequencia frequencia, int intervalo, int? dia) {
  final (um, varios) = switch (frequencia) {
    Frequencia.semanal => ('Toda semana', 'semanas'),
    Frequencia.mensal => ('Todo mês', 'meses'),
    Frequencia.anual => ('Todo ano', 'anos'),
  };
  final base = intervalo == 1 ? um : 'A cada $intervalo $varios';
  return dia == null || frequencia == Frequencia.semanal
      ? base
      : '$base, dia $dia';
}
