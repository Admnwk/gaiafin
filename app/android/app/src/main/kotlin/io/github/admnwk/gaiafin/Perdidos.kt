// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

package io.github.admnwk.gaiafin

/**
 * A conta dos avisos que nao chegaram a' fila, uma vez so' por aviso: o que segue na barra passa pelo leitor de novo a
 * cada vez que ele se liga. Cada um e' uma marca sem o conteudo (base64: sem espaco nem quebra de linha).
 *
 * [total]: quantos a tela ainda tem por dizer. [marcas]: a de cada um por dizer, todas (tirar uma faria a conta dela nao
 * fechar com o recibo), e as dos ultimos [DITAS_MAXIMO] que a tela ja' disse, com [MOSTRADO].
 */
data class Perdidos(val total: Int, val marcas: List<String>) {
    /** O que a tela leu: o numero e as marcas que ela vai dizer. */
    data class Recibo(val total: Int, val marcas: List<String>)

    /** Conta mais um; o ja' contado nao muda nada. */
    fun contar(marca: String): Perdidos {
        if (marca in marcas || marca + MOSTRADO in marcas) return this
        return Perdidos(if (total == Int.MAX_VALUE) total else total + 1, marcas + marca)
    }

    /** O aviso entrou na fila depois de contado: a conta se desfaz, a nao ser que a tela ja' tenha dito. */
    fun chegou(marca: String): Perdidos =
        if (marca in marcas) Perdidos((total - 1).coerceAtLeast(0), marcas - marca) else this

    fun recibo(): Recibo = Recibo(total, marcas.filterNot { it.endsWith(MOSTRADO) })

    /**
     * A tela disse o que estava no recibo. So' sai da conta o que ainda estava nela: o que entrou na fila depois da
     * leitura ja' saiu, e o que se perdeu depois espera a proxima. O contado sem marca (por uma versao anterior) sai
     * pelo numero.
     */
    fun mostrados(recibo: Recibo): Perdidos {
        val ditas = recibo.marcas.toSet()
        val semMarca = (recibo.total - ditas.size).coerceAtLeast(0)
        val (agora, porDizer) = marcas.filterNot { it.endsWith(MOSTRADO) }.partition { it in ditas }
        val jaDitas = marcas.filter { it.endsWith(MOSTRADO) } + agora.map { it + MOSTRADO }
        return Perdidos(
            (total - agora.size - semMarca).coerceAtLeast(0),
            jaDitas.takeLast(DITAS_MAXIMO) + porDizer,
        )
    }

    companion object {
        const val DITAS_MAXIMO = 500
        private const val MOSTRADO = " mostrado"
    }
}
