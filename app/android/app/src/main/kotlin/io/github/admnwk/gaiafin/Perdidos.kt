// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

package io.github.admnwk.gaiafin

/**
 * A conta dos avisos que nao chegaram a' fila, uma vez so' por aviso: o que segue na barra passa pelo leitor de novo a
 * cada vez que ele se liga. Cada um e' uma marca sem o conteudo (base64: sem espaco nem quebra de linha).
 *
 * [total]: quantos a tela ainda tem por dizer. [marcas]: os ultimos contados, os que a tela ja' disse com [MOSTRADO].
 */
data class Perdidos(val total: Int, val marcas: List<String>) {
    /** O que a tela leu: o numero e as marcas que ela vai dizer. */
    data class Recibo(val total: Int, val marcas: List<String>)

    /** Conta mais um; o ja' contado nao muda nada. */
    fun contar(marca: String): Perdidos {
        if (marca in marcas || marca + MOSTRADO in marcas) return this
        return Perdidos(if (total == Int.MAX_VALUE) total else total + 1, (marcas + marca).takeLast(MARCAS_MAXIMO))
    }

    /** O aviso entrou na fila depois de contado: a conta se desfaz, a nao ser que a tela ja' tenha dito. */
    fun chegou(marca: String): Perdidos =
        if (marca in marcas) Perdidos((total - 1).coerceAtLeast(0), marcas - marca) else this

    fun recibo(): Recibo = Recibo(total, marcas.filterNot { it.endsWith(MOSTRADO) })

    /**
     * A tela disse o que estava no recibo. So' sai da conta o que ainda estava nela: o que entrou na fila depois da
     * leitura ja' saiu, e o que se perdeu depois espera a proxima. O contado sem marca (por uma versao anterior, ou
     * antes dos ultimos [MARCAS_MAXIMO]) sai pelo numero.
     */
    fun mostrados(recibo: Recibo): Perdidos {
        val ditas = recibo.marcas.toSet()
        val semMarca = (recibo.total - ditas.size).coerceAtLeast(0)
        return Perdidos(
            (total - marcas.count { it in ditas } - semMarca).coerceAtLeast(0),
            marcas.map { if (it in ditas) it + MOSTRADO else it },
        )
    }

    companion object {
        const val MARCAS_MAXIMO = 500
        private const val MOSTRADO = " mostrado"
    }
}
