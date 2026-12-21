// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

package io.github.admnwk.gaiafin

import android.content.Context
import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyProperties
import org.json.JSONArray
import org.json.JSONException
import org.json.JSONObject
import java.io.File
import java.io.IOException
import java.security.GeneralSecurityException
import java.security.KeyStore
import javax.crypto.Cipher
import javax.crypto.KeyGenerator
import javax.crypto.SecretKey
import javax.crypto.spec.GCMParameterSpec

/**
 * A fila dos avisos do banco que chegaram com o aplicativo trancado.
 *
 * O banco do aplicativo so' abre com o PIN, a senha ou a biometria; o aviso chega a qualquer hora. Ele espera aqui,
 * num arquivo cifrado por uma chave do cofre de chaves do sistema que NAO pede autenticacao (o leitor usa com o
 * aplicativo trancado): protege o arquivo fora do aplicativo, nao e' a protecao do PIN. Por isso a fila guarda so'
 * o que o leitor do nucleo precisa e se apaga quando o aplicativo entrega os avisos ao banco.
 *
 * O arquivo fica na pasta que o sistema nunca leva para backup. Cheia, a fila nao aceita mais e conta os que se
 * perderam: quem usa e' avisado, nada some calado.
 */
class Fila private constructor(private val arquivo: File) {
    /** Um aviso guardado. */
    data class Aviso(
        val numero: Long,
        val pacote: String,
        val chave: String,
        val quandoMs: Long,
        val data: String,
        val titulo: String,
        val texto: String,
    )

    /** O conteudo da fila. [recomecada]: o arquivo anterior nao abriu (chave do cofre perdida) e foi trocado. */
    data class Estado(
        val proximo: Long,
        val perdidos: Int,
        val recomecada: Boolean,
        val avisos: List<Aviso>,
    )

    /** Guarda um aviso. Cheia, so' conta o perdido. */
    fun guardar(pacote: String, chave: String, quandoMs: Long, data: String, titulo: String, texto: String) =
        synchronized(TRAVA) {
            val atual = ler()
            val novo = if (atual.avisos.size >= TETO) {
                atual.copy(perdidos = atual.perdidos.saturatingInc())
            } else {
                val aviso = Aviso(
                    atual.proximo,
                    pacote,
                    chave,
                    quandoMs,
                    data,
                    titulo.take(TEXTO_MAXIMO),
                    texto.take(TEXTO_MAXIMO),
                )
                atual.copy(proximo = atual.proximo + 1, avisos = atual.avisos + aviso)
            }
            gravar(novo)
        }

    /** O que esta' na fila agora. */
    fun estado(): Estado = synchronized(TRAVA) { ler() }

    /**
     * Apaga o que o aplicativo ja' entregou ao banco: os avisos de numero ate' [ate], e desconta os [perdidos] e o
     * aviso de "recomecada" que ele ja' mostrou. O que chegou depois da leitura fica.
     */
    fun apagarAte(ate: Long, perdidos: Int, recomecada: Boolean) = synchronized(TRAVA) {
        val atual = ler()
        gravar(
            atual.copy(
                perdidos = (atual.perdidos - perdidos).coerceAtLeast(0),
                recomecada = atual.recomecada && !recomecada,
                avisos = atual.avisos.filter { it.numero > ate },
            ),
        )
    }

    private fun ler(): Estado {
        if (!arquivo.exists()) return VAZIA
        return try {
            val bytes = arquivo.readBytes()
            if (bytes.size <= VETOR) throw IOException()
            val cifra = Cipher.getInstance(TRANSFORMACAO).apply {
                init(Cipher.DECRYPT_MODE, chave(), GCMParameterSpec(128, bytes.copyOfRange(0, VETOR)))
            }
            deJson(JSONObject(String(cifra.doFinal(bytes, VETOR, bytes.size - VETOR), Charsets.UTF_8)))
        } catch (e: GeneralSecurityException) {
            recomecar()
        } catch (e: JSONException) {
            recomecar()
        } catch (e: IOException) {
            recomecar()
        }
    }

    /** O arquivo nao abre (chave perdida, arquivo cortado): recomeca vazia, marcada, para a tela avisar. */
    private fun recomecar(): Estado {
        val nova = VAZIA.copy(recomecada = true)
        gravar(nova)
        return nova
    }

    private fun gravar(estado: Estado) {
        val cifra = Cipher.getInstance(TRANSFORMACAO).apply { init(Cipher.ENCRYPT_MODE, chave()) }
        val cifrado = cifra.doFinal(paraJson(estado).toString().toByteArray(Charsets.UTF_8))
        // grava ao lado e troca: o aviso que chega com a gravacao no meio nunca le o arquivo pela metade
        val temporario = File(arquivo.parentFile, arquivo.name + ".parcial")
        temporario.outputStream().use { saida ->
            saida.write(cifra.iv)
            saida.write(cifrado)
            saida.fd.sync()
        }
        if (!temporario.renameTo(arquivo)) {
            temporario.delete()
            throw IOException("fila: troca do arquivo")
        }
    }

    companion object {
        private val TRAVA = Any()

        /** Quantos avisos a fila guarda antes de comecar a so' contar os perdidos. */
        const val TETO = 500
        private const val TEXTO_MAXIMO = 8192
        private const val VETOR = 12
        private const val TRANSFORMACAO = "AES/GCM/NoPadding"
        private const val COFRE_DO_SISTEMA = "AndroidKeyStore"
        private const val APELIDO = "gaiafin.fila"
        private val VAZIA = Estado(1, 0, false, emptyList())

        private fun Int.saturatingInc(): Int = if (this == Int.MAX_VALUE) this else this + 1

        /** A chave da fila: criada na primeira vez, sem pedir autenticacao. */
        private fun chave(): SecretKey {
            val cofre = KeyStore.getInstance(COFRE_DO_SISTEMA).apply { load(null) }
            (cofre.getKey(APELIDO, null) as? SecretKey)?.let { return it }
            val pedido = KeyGenParameterSpec.Builder(
                APELIDO,
                KeyProperties.PURPOSE_ENCRYPT or KeyProperties.PURPOSE_DECRYPT,
            )
                .setBlockModes(KeyProperties.BLOCK_MODE_GCM)
                .setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE)
                .setKeySize(256)
                .build()
            return KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES, COFRE_DO_SISTEMA)
                .apply { init(pedido) }
                .generateKey()
        }

        private fun paraJson(estado: Estado): JSONObject = JSONObject()
            .put("proximo", estado.proximo)
            .put("perdidos", estado.perdidos)
            .put("recomecada", estado.recomecada)
            .put(
                "avisos",
                JSONArray().apply {
                    estado.avisos.forEach { a ->
                        put(
                            JSONObject()
                                .put("numero", a.numero)
                                .put("pacote", a.pacote)
                                .put("chave", a.chave)
                                .put("quandoMs", a.quandoMs)
                                .put("data", a.data)
                                .put("titulo", a.titulo)
                                .put("texto", a.texto),
                        )
                    }
                },
            )

        private fun deJson(json: JSONObject): Estado {
            val lista = json.getJSONArray("avisos")
            val avisos = (0 until lista.length()).map { i ->
                val a = lista.getJSONObject(i)
                Aviso(
                    a.getLong("numero"),
                    a.getString("pacote"),
                    a.getString("chave"),
                    a.getLong("quandoMs"),
                    a.getString("data"),
                    a.getString("titulo"),
                    a.getString("texto"),
                )
            }
            return Estado(json.getLong("proximo"), json.getInt("perdidos"), json.getBoolean("recomecada"), avisos)
        }

        @Volatile
        private var unica: Fila? = null

        /** A fila do aplicativo (uma so' para o leitor e a tela, que rodam no mesmo processo). */
        fun de(contexto: Context): Fila = unica ?: synchronized(TRAVA) {
            unica ?: Fila(File(contexto.applicationContext.noBackupFilesDir, "avisos.fila")).also { unica = it }
        }
    }
}
