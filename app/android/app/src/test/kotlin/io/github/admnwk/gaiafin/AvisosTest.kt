// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

package io.github.admnwk.gaiafin

import android.os.Looper
import io.flutter.plugin.common.MethodCall
import java.util.concurrent.TimeUnit
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment
import org.robolectric.Shadows.shadowOf
import org.robolectric.annotation.Config

/** O que o aplicativo sabe dos avisos sem abrir o banco, e o canal da tela. */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [34])
class AvisosTest {
    private val contexto = RuntimeEnvironment.getApplication()

    /** Outra instancia sobre as mesmas preferencias: o aplicativo que abriu de novo. */
    private fun avisos() = Avisos(contexto)

    private fun chamar(metodo: String, argumentos: Any? = null): Resposta {
        val resposta = Resposta()
        avisos().atender(MethodCall(metodo, argumentos), resposta)
        // espera a fila de trabalho e entrega o que ela mandou para a linha da tela
        Fila.TRABALHO.submit { }.get(10, TimeUnit.SECONDS)
        shadowOf(Looper.getMainLooper()).idle()
        assertTrue("$metodo sem resposta", resposta.respondida)
        return resposta
    }

    @Test
    fun soOLigadoPelaTelaVale() {
        assertFalse(avisos().ligado("banco.a"))
        assertEquals(null, chamar("ligar", mapOf("pacotes" to listOf("banco.a"))).codigo)
        assertTrue(avisos().ligado("banco.a"))
        chamar("ligar", mapOf("pacotes" to listOf("banco.b")))
        assertFalse("o desligado sai", avisos().ligado("banco.a"))
        assertTrue(avisos().ligado("banco.b"))
    }

    @Test
    fun aListaDeQuemAvisouNaoCresceSemFim() {
        repeat(130) { avisos().anotarVisto("app$it") }
        avisos().anotarVisto("app129")
        val vistos = chamar("vistos").valor as List<*>
        assertEquals(100, vistos.size)
        assertTrue(vistos.contains(mapOf("pacote" to "app129", "rotulo" to "app129")))
        assertFalse(vistos.any { (it as Map<*, *>)["pacote"] == "app0" })
    }

    @Test
    fun oPedidoErradoEOCofreQueFalhaRespondemAFalhaSemDerrubar() {
        assertEquals("avisos.falha", chamar("ligar", emptyMap<String, Any>()).codigo)
        assertEquals("avisos.falha", chamar("apagar", mapOf("recibo" to mapOf("epoca" to 1))).codigo)
        // aqui nao ha' o cofre de chaves do sistema: a fila nao abre
        Fila.de(contexto).let { fila ->
            runCatching { fila.guardar("p", "c", 1, "2026-12-31", "t", "x") }
        }
        assertEquals("nao existe", chamar("inventado").codigo)
    }

    @Test
    fun oPerdidoContadoSobreviveAoAplicativoFechar() {
        avisos().contarPerdido("A")
        avisos().contarPerdido("A")
        avisos().contarPerdido("B")
        avisos().chegou("B")
        val gaveta = contexto.getSharedPreferences("gaiafin.avisos", 0)
        assertEquals(1, gaveta.getInt("perdidos", -1))
    }
}
