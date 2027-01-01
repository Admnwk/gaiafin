// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

package io.github.admnwk.gaiafin

import android.content.Context
import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyProperties
import android.util.Base64
import org.json.JSONArray
import org.json.JSONException
import org.json.JSONObject
import java.io.File
import java.io.IOException
import java.nio.ByteBuffer
import java.security.KeyStore
import java.security.MessageDigest
import java.security.SecureRandom
import java.security.UnrecoverableKeyException
import java.util.concurrent.ExecutorService
import java.util.concurrent.Executors
import javax.crypto.AEADBadTagException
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
 * O arquivo fica na pasta que o sistema nunca leva para backup. Cheia, a fila nao aceita mais, e o leitor conta os que
 * se perderam: quem usa e' avisado, nada some calado.
 */
class Fila internal constructor(
    private val arquivo: File,
    private val chave: () -> SecretKey = ::chaveDoAparelho,
    private val trocar: (File, File) -> Boolean = File::renameTo,
) {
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

    /**
     * O conteudo da fila. [recomecada]: o arquivo anterior nao abriu (chave do cofre perdida, arquivo estragado) e foi
     * posto de lado. [perdidos]: os que uma versao anterior contou aqui (hoje quem conta e' [Avisos.contarPerdido]). [epoca] muda a cada recomeco: o recibo lido antes nao apaga o que chegou depois dele.
     * [conhecidos]: a identidade dos ultimos avisos que passaram por aqui, entregues ou nao, para o que ainda esta' na
     * barra do sistema nao entrar de novo a cada vez que o leitor se liga.
     */
    data class Estado(
        val epoca: Long,
        val proximo: Long,
        val perdidos: Int,
        val recomecada: Boolean,
        val avisos: List<Aviso>,
        val conhecidos: List<String>,
    )

    /**
     * Guarda um aviso; o que ja' passou por aqui (a mesma chave, o mesmo momento e o mesmo texto) fica de fora. `false` se
     * a fila esta' cheia: o aviso nao fica conhecido, e entra se ainda estiver na barra quando ela esvaziar.
     */
    fun guardar(
        pacote: String,
        chave: String,
        quandoMs: Long,
        data: String,
        titulo: String,
        texto: String,
    ): Boolean = synchronized(TRAVA) {
        val atual = ler()
        val identidade = identidade(pacote, chave, quandoMs.toString(), titulo, texto)
        if (identidade in atual.conhecidos) return@synchronized true
        if (atual.avisos.size >= TETO) return@synchronized false
        val aviso = Aviso(
            atual.proximo,
            pacote,
            chave,
            quandoMs,
            data,
            titulo.take(TEXTO_MAXIMO),
            texto.take(TEXTO_MAXIMO),
        )
        gravar(
            atual.copy(
                proximo = atual.proximo + 1,
                avisos = atual.avisos + aviso,
                conhecidos = (atual.conhecidos + identidade).takeLast(TETO),
            ),
        )
        true
    }

    /** O que esta' na fila agora. */
    fun estado(): Estado = synchronized(TRAVA) { ler() }

    /**
     * Apaga o que o aplicativo ja' entregou ao banco: os avisos de numero ate' [ate], e desconta os [perdidos] e o
     * aviso de "recomecada" que ele ja' mostrou. O que chegou depois da leitura fica.
     */
    fun apagarAte(epoca: Long, ate: Long, perdidos: Int, recomecada: Boolean) = synchronized(TRAVA) {
        val atual = ler()
        // a fila recomecou depois da leitura: o recibo e' de outra fila, nada dela se apaga
        if (atual.epoca != epoca) return@synchronized
        gravar(
            atual.copy(
                perdidos = (atual.perdidos - perdidos).coerceAtLeast(0),
                recomecada = atual.recomecada && !recomecada,
                avisos = atual.avisos.filter { it.numero > ate },
            ),
        )
    }

    /**
     * Le a fila. So' o defeito DEFINITIVO recomeca (arquivo cortado, cifra que nao confere, chave que nao volta, conteudo
     * que nao e' a fila); a falha passageira do cofre de chaves ou do disco sobe e o arquivo fica intacto para a
     * proxima tentativa.
     */
    private fun ler(): Estado {
        if (!arquivo.exists()) return nova(recomecada = false)
        val bytes = arquivo.readBytes()
        if (bytes.size <= VETOR) return recomecar()
        val claro = try {
            val cifra = Cipher.getInstance(TRANSFORMACAO).apply {
                init(Cipher.DECRYPT_MODE, chave(), GCMParameterSpec(128, bytes.copyOfRange(0, VETOR)))
            }
            cifra.doFinal(bytes, VETOR, bytes.size - VETOR)
        } catch (e: AEADBadTagException) {
            return recomecar()
        } catch (e: UnrecoverableKeyException) {
            return recomecar()
        }
        return try {
            deJson(JSONObject(String(claro, Charsets.UTF_8)))
        } catch (e: JSONException) {
            recomecar()
        }
    }

    /** A fila nao abre de vez: o arquivo vai para o lado (nao e' apagado) e a fila recomeca marcada, para a tela avisar. */
    private fun recomecar(): Estado {
        val deLado = File(arquivo.parentFile, arquivo.name + ".estragada")
        deLado.delete()
        if (!arquivo.renameTo(deLado)) throw IOException("fila: por de lado")
        val nova = nova(recomecada = true)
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
        if (!trocar(temporario, arquivo)) {
            temporario.delete()
            throw IOException("fila: troca do arquivo")
        }
    }

    companion object {
        private val TRAVA = Any()

        /** Quantos avisos a fila guarda antes de recusar os seguintes. */
        const val TETO = 500
        private const val TEXTO_MAXIMO = 8192
        private const val VETOR = 12
        private const val TRANSFORMACAO = "AES/GCM/NoPadding"
        private const val COFRE_DO_SISTEMA = "AndroidKeyStore"
        private const val APELIDO = "gaiafin.fila"
        private val SORTE = SecureRandom()

        /** Uma fila vazia, de epoca nova. */
        private fun nova(recomecada: Boolean) = Estado(SORTE.nextLong(), 1, 0, recomecada, emptyList(), emptyList())

        /** Toda leitura e gravacao da fila, uma de cada vez e fora da thread da tela (o leitor e o canal rodam nela). */
        val TRABALHO: ExecutorService = Executors.newSingleThreadExecutor()

        /** SHA-256 de cada parte com o tamanho dela na frente: partes diferentes nunca dao a mesma soma. */
        fun identidade(vararg partes: String): String {
            val soma = MessageDigest.getInstance("SHA-256")
            for (parte in partes) {
                val bytes = parte.toByteArray(Charsets.UTF_8)
                soma.update(ByteBuffer.allocate(Int.SIZE_BYTES).putInt(bytes.size).array())
                soma.update(bytes)
            }
            return Base64.encodeToString(soma.digest(), Base64.NO_WRAP)
        }

        /** A chave da fila: criada na primeira vez, sem pedir autenticacao. */
        private fun chaveDoAparelho(): SecretKey {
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
            .put("epoca", estado.epoca)
            .put("proximo", estado.proximo)
            .put("perdidos", estado.perdidos)
            .put("recomecada", estado.recomecada)
            .put("conhecidos", JSONArray(estado.conhecidos))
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
            // a fila gravada por uma versao anterior nao tem os conhecidos
            val conhecidos = json.optJSONArray("conhecidos") ?: JSONArray()
            return Estado(
                json.getLong("epoca"),
                json.getLong("proximo"),
                json.getInt("perdidos"),
                json.getBoolean("recomecada"),
                avisos,
                (0 until conhecidos.length()).map { conhecidos.getString(it) },
            )
        }

        @Volatile
        private var unica: Fila? = null

        /** A fila do aplicativo (uma so' para o leitor e a tela, que rodam no mesmo processo). */
        fun de(contexto: Context): Fila = unica ?: synchronized(TRAVA) {
            unica ?: Fila(File(contexto.applicationContext.noBackupFilesDir, "avisos.fila")).also { unica = it }
        }
    }
}
