// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

package io.github.admnwk.gaiafin

import java.io.File
import java.io.IOException
import java.nio.file.Files
import java.nio.file.StandardCopyOption
import java.security.KeyStoreException
import java.security.UnrecoverableKeyException
import javax.crypto.KeyGenerator
import javax.crypto.SecretKey
import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertThrows
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

/** A fila dos avisos: nada entra duas vezes, nada some calado, e a falha passageira nao a recomeca. */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [34])
class FilaTest {
    @get:Rule
    val pasta = TemporaryFolder()

    private lateinit var arquivo: File
    private val chave = novaChave()

    private fun novaChave(): SecretKey = KeyGenerator.getInstance("AES").apply { init(256) }.generateKey()

    /** Outra instancia sobre o mesmo arquivo: o aplicativo que abriu de novo. */
    private fun fila(chave: () -> SecretKey = { this.chave }) = Fila(arquivo, chave) { novo, velho ->
        // no Windows, onde o teste tambem roda, o rename do Java nao troca por cima como o do Android
        Files.move(novo.toPath(), velho.toPath(), StandardCopyOption.REPLACE_EXISTING)
        true
    }

    private fun Fila.aviso(n: Int, texto: String = "Compra $n") =
        guardar("banco.exemplo", "chave$n", n.toLong(), "2026-12-31", "Banco", texto)

    @Before
    fun preparar() {
        arquivo = File(pasta.root, "avisos.fila")
    }

    @Test
    fun oAvisoGuardadoVoltaInteiroEOMesmoNaoEntraDuasVezes() {
        assertTrue(fila().aviso(1, "Compra de R$ 12,90 na Padaria São João"))
        assertTrue(fila().aviso(1, "Compra de R$ 12,90 na Padaria São João"))
        // a mesma chave com outro texto e' outro aviso (o banco atualiza o que esta' na barra)
        assertTrue(fila().aviso(1, "Compra de R$ 13,00"))
        val estado = fila().estado()
        assertEquals(listOf(1L, 2L), estado.avisos.map { it.numero })
        assertEquals("Compra de R$ 12,90 na Padaria São João", estado.avisos.first().texto)
        assertFalse(estado.recomecada)
        assertFalse("em claro no disco", String(arquivo.readBytes(), Charsets.ISO_8859_1).contains("Padaria"))
    }

    @Test
    fun oEntregueSaiOQueChegouDepoisFicaEOEntregueNaoVolta() {
        fila().aviso(1)
        val lido = fila().estado()
        fila().aviso(2)
        fila().apagarAte(lido.epoca, lido.avisos.last().numero, 0, false)
        assertEquals(listOf("chave2"), fila().estado().avisos.map { it.chave })
        // ainda esta' na barra do sistema, e o leitor se religou
        assertTrue(fila().aviso(1))
        assertEquals(listOf("chave2"), fila().estado().avisos.map { it.chave })
    }

    @Test
    fun cheiaElaRecusaEORecusadoEntraQuandoEsvazia() {
        val cheia = fila()
        repeat(Fila.TETO) { assertTrue(cheia.aviso(it)) }
        assertFalse(cheia.aviso(9999))
        val estado = cheia.estado()
        assertEquals(Fila.TETO, estado.avisos.size)
        cheia.apagarAte(estado.epoca, estado.avisos.last().numero, 0, false)
        assertTrue(cheia.aviso(9999))
        assertEquals(listOf("chave9999"), cheia.estado().avisos.map { it.chave })
    }

    @Test
    fun oReciboDeOutraFilaNaoApagaNada() {
        fila().aviso(1)
        fila().apagarAte(fila().estado().epoca + 1, 99, 0, true)
        assertEquals(1, fila().estado().avisos.size)
    }

    @Test
    fun oArquivoQueNaoAbreDeVezVaiParaOLadoEATelaFicaSabendo() {
        val casos = listOf<Pair<String, () -> Fila>>(
            "cortado" to { arquivo.writeBytes(ByteArray(5)); fila() },
            "mexido" to {
                arquivo.writeBytes(arquivo.readBytes().also { it[it.size - 1] = (it.last() + 1).toByte() })
                fila()
            },
            "outra chave" to { val outra = novaChave(); fila { outra } },
        )
        for ((caso, estragar) in casos) {
            arquivo.delete()
            fila().aviso(1)
            val estragada = estragar()
            val estado = estragada.estado()
            assertTrue(caso, estado.recomecada)
            assertEquals(caso, 0, estado.avisos.size)
            assertTrue(caso, File(pasta.root, "avisos.fila.estragada").exists())
            // dito pela tela, nao se repete
            estragada.apagarAte(estado.epoca, 0, 0, true)
            assertFalse(caso, estragada.estado().recomecada)
        }
    }

    @Test
    fun aChaveQueNaoVoltaRecomecaEAQueFalhouAgoraNao() {
        fila().aviso(1)
        val antes = arquivo.readBytes()
        val semCofre = fila { throw KeyStoreException("ocupado") }
        assertThrows(KeyStoreException::class.java) { semCofre.estado() }
        assertThrows(KeyStoreException::class.java) { semCofre.aviso(2) }
        assertArrayEquals("o arquivo ficou como estava", antes, arquivo.readBytes())
        assertEquals(1, fila().estado().avisos.size)
        var perdida = true
        val recomeca = fila {
            if (perdida) {
                perdida = false
                throw UnrecoverableKeyException()
            }
            chave
        }
        assertTrue(recomeca.estado().recomecada)
    }

    @Test
    fun aTrocaDoArquivoQueFalhaSobeENaoDeixaPedaco() {
        val recusa = Fila(arquivo, { chave }) { _, _ -> false }
        assertThrows(IOException::class.java) { recusa.aviso(1) }
        assertFalse(File(pasta.root, "avisos.fila.parcial").exists())
    }
}
