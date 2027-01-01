// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

package io.github.admnwk.gaiafin

import android.app.Activity
import android.content.ActivityNotFoundException
import android.content.Intent
import android.net.Uri
import android.os.Looper
import androidx.activity.ComponentActivity
import io.flutter.plugin.common.MethodCall
import java.io.ByteArrayInputStream
import java.io.ByteArrayOutputStream
import java.io.InputStream
import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.Robolectric
import org.robolectric.RobolectricTestRunner
import org.robolectric.Shadows.shadowOf
import org.robolectric.annotation.Config

/** A tela que pede os seletores: eles se registram antes de ela abrir. */
class TelaDeTeste : ComponentActivity() {
    val arquivos = Arquivos(this)
    var semSeletor = false

    @Deprecated("o sistema ainda chama esta")
    override fun startActivityForResult(pedido: Intent, codigo: Int, opcoes: android.os.Bundle?) {
        if (semSeletor) throw ActivityNotFoundException()
        @Suppress("DEPRECATION")
        super.startActivityForResult(pedido, codigo, opcoes)
    }
}

/** O arquivo que se escolhe para ler e o destino do backup: teto, desistencia, falha e a tela que renasceu no meio. */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [34])
class ArquivosTest {
    private lateinit var tela: TelaDeTeste
    private val escolhido = Uri.parse("content://provedor/document/1")

    @Before
    fun preparar() {
        tela = Robolectric.buildActivity(TelaDeTeste::class.java).setup().get()
    }

    private fun pedir(metodo: String, vararg argumentos: Pair<String, Any>) =
        Resposta().also { tela.arquivos.atender(MethodCall(metodo, mapOf(*argumentos)), it) }

    private fun escolher(uri: Uri?) {
        val pedido = shadowOf(tela).nextStartedActivityForResult
        shadowOf(tela).receiveResult(
            pedido.intent,
            if (uri == null) Activity.RESULT_CANCELED else Activity.RESULT_OK,
            uri?.let { Intent().setData(it) },
        )
    }

    private fun existe(bytes: ByteArray) = entrega { ByteArrayInputStream(bytes) }

    private fun entrega(abrir: () -> InputStream) =
        shadowOf(tela.contentResolver).registerInputStreamSupplier(escolhido, abrir)

    /** O trabalho roda noutra linha e responde na da tela. */
    private fun esperar(pronto: () -> Boolean) {
        val limite = System.nanoTime() + 10_000_000_000
        while (!pronto()) {
            check(System.nanoTime() < limite) { "sem resposta" }
            shadowOf(Looper.getMainLooper()).idle()
            Thread.sleep(5)
        }
    }

    @Test
    fun oEscolhidoVoltaInteiroESemCopiaNaPastaTemporaria() {
        existe(byteArrayOf(1, 2, 3))
        val resposta = pedir("escolherArquivo", "teto" to 3)
        escolher(escolhido)
        esperar { resposta.respondida }
        assertArrayEquals(byteArrayOf(1, 2, 3), resposta.valor as ByteArray)
        assertEquals(emptyList<String>(), tela.cacheDir.list().orEmpty().toList())
    }

    @Test
    fun oMaiorQueOTetoDizQueEGrande() {
        existe(ByteArray(4))
        val resposta = pedir("escolherImagem", "teto" to 3)
        escolher(escolhido)
        esperar { resposta.respondida }
        assertEquals("arquivo.grande", resposta.codigo)
    }

    @Test
    fun oQueNaoSeLeEFalhaDoArquivoENaoDaPasta() {
        for (erro in listOf(java.io.FileNotFoundException(), SecurityException(), IllegalStateException())) {
            entrega { throw erro }
            val resposta = pedir("escolherArquivo", "teto" to 3)
            escolher(escolhido)
            esperar { resposta.respondida }
            assertEquals(erro.javaClass.simpleName, "arquivo.falha", resposta.codigo)
        }
    }

    @Test
    fun desistirRespondeVazioEOPedidoNovoSoltaOVelho() {
        val velho = pedir("escolherArquivo", "teto" to 3)
        val novo = pedir("escolherArquivo", "teto" to 3)
        assertTrue(velho.respondida)
        assertFalse(novo.respondida)
        escolher(null)
        assertTrue(novo.respondida)
        assertNull(novo.valor)
        assertNull(novo.codigo)
    }

    @Test
    fun semOSeletorNoAparelhoQuemPediuRecebeAFalhaUmaVezSo() {
        tela.semSeletor = true
        for (metodo in listOf("escolherPasta", "escolherArquivo", "escolherImagem")) {
            val primeiro = pedir(metodo, "teto" to 3)
            assertEquals(metodo, "arquivo.falha", primeiro.codigo)
            // o pedido seguinte nao responde de novo ao primeiro
            pedir(metodo, "teto" to 3)
        }
        val exportar = pedir("exportar", "nome" to "a.gfbak", "bytes" to ByteArray(1))
        assertEquals("arquivo.falha", exportar.codigo)
    }

    @Test
    fun oExportadoSeReleEOQueFicouPelaMetadeFalha() {
        val saida = ByteArrayOutputStream()
        shadowOf(tela.contentResolver).registerOutputStreamSupplier(escolhido) { saida }
        entrega { ByteArrayInputStream(saida.toByteArray()) }
        val inteiro = pedir("exportar", "nome" to "a.gfbak", "bytes" to byteArrayOf(1, 2, 3))
        escolher(escolhido)
        esperar { inteiro.respondida }
        assertEquals(true, inteiro.valor)
        entrega { ByteArrayInputStream(byteArrayOf(1, 2)) }
        val cortado = pedir("exportar", "nome" to "a.gfbak", "bytes" to byteArrayOf(1, 2, 3))
        escolher(escolhido)
        esperar { cortado.respondida }
        assertEquals("arquivo.falha", cortado.codigo)
    }
}
