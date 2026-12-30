// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

package io.github.admnwk.gaiafin

import org.junit.Assert.assertEquals
import org.junit.Test

/** A conta dos avisos perdidos: o que a tela diz, e quando. */
class PerdidosTest {
    private val nenhum = Perdidos(0, emptyList())

    @Test
    fun oMesmoAvisoContaUmaVezSo() {
        val um = nenhum.contar("A").contar("A")
        assertEquals(1, um.total)
        // nem depois de a tela ja' ter dito
        val dito = um.mostrados(um.recibo())
        assertEquals(0, dito.total)
        assertEquals(dito, dito.contar("A"))
    }

    @Test
    fun oResgatadoAntesDeATelaDizerSaiDaConta() {
        assertEquals(nenhum, nenhum.contar("A").chegou("A"))
        // o que nunca se perdeu nao mexe na conta
        assertEquals(1, nenhum.contar("A").chegou("B").total)
        // o ja' dito tambem nao: a conta e' do que falta dizer
        val dito = nenhum.contar("A").let { it.mostrados(it.recibo()) }
        assertEquals(1, dito.contar("B").chegou("A").total)
    }

    @Test
    fun oQueSePerdeEntreALeituraEOReciboNaoSomeDaConta() {
        val lido = nenhum.contar("A")
        val depois = lido.chegou("A").contar("B").mostrados(lido.recibo())
        assertEquals(1, depois.total)
        assertEquals(listOf("B"), depois.recibo().marcas)
        assertEquals(1, lido.contar("B").mostrados(lido.recibo()).total)
    }

    @Test
    fun oContadoPelaVersaoAnteriorSaiPeloNumero() {
        val antigo = Perdidos(3, emptyList()).contar("A")
        assertEquals(4, antigo.recibo().total)
        assertEquals(0, antigo.mostrados(antigo.recibo()).total)
        assertEquals(1, antigo.contar("B").mostrados(antigo.recibo()).total)
    }

    @Test
    fun soAsMarcasJaDitasTemTeto() {
        val muitos = (1..Perdidos.DITAS_MAXIMO + 5).fold(nenhum) { conta, n -> conta.contar("m$n") }
        assertEquals(Perdidos.DITAS_MAXIMO + 5, muitos.marcas.size)
        // o que se perde depois da leitura nao tira da conta o que o recibo leva
        val dito = muitos.contar("novo").mostrados(muitos.recibo())
        assertEquals(1, dito.total)
        assertEquals(listOf("novo"), dito.recibo().marcas)
        assertEquals(Perdidos.DITAS_MAXIMO + 1, dito.marcas.size)
        // as que saem sao as mais antigas
        assertEquals(dito, dito.contar("m6"))
        assertEquals(2, dito.contar("m5").total)
    }

    @Test
    fun oTotalNaoPassaDoLimiteDoNumero() {
        assertEquals(Int.MAX_VALUE, Perdidos(Int.MAX_VALUE, emptyList()).contar("A").total)
    }
}
