// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

package io.github.admnwk.gaiafin

import java.io.ByteArrayInputStream
import java.io.InputStream
import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertThrows
import org.junit.Assert.assertTrue
import org.junit.Test

/** A leitura com teto e a resposta unica. */
class LeituraTest {
    @Test
    fun oIgualAoTetoPassaEOMaiorNao() {
        val bytes = ByteArray(200_000) { it.toByte() }
        assertArrayEquals(bytes, lerAte(ByteArrayInputStream(bytes), bytes.size))
        assertThrows(ArquivoGrande::class.java) { lerAte(ByteArrayInputStream(bytes), bytes.size - 1) }
        assertEquals(0, lerAte(ByteArrayInputStream(ByteArray(0)), 0).size)
    }

    @Test
    fun oEnormeParaNoTetoSemSerLidoInteiro() {
        var lidos = 0L
        val semFim = object : InputStream() {
            override fun read() = 0

            override fun read(para: ByteArray, de: Int, quantos: Int): Int {
                lidos += quantos
                return quantos
            }
        }
        assertThrows(ArquivoGrande::class.java) { lerAte(semFim, 1_000_000) }
        assertTrue("leu $lidos", lidos < 1_200_000)
    }

    @Test
    fun aSegundaRespostaNaoChegaAoCanal() {
        val quem = Resposta()
        val unica = RespostaUnica(quem)
        unica.error("primeira", null, null)
        unica.success(1)
        unica.notImplemented()
        assertEquals("primeira", quem.codigo)
        assertEquals(null, quem.valor)
    }
}
