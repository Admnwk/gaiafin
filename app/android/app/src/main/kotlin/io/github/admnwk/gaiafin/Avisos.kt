// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

package io.github.admnwk.gaiafin

import android.content.ActivityNotFoundException
import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.content.SharedPreferences
import android.content.pm.PackageManager
import android.os.Build
import android.os.Handler
import android.os.Looper
import android.provider.Settings
import androidx.core.app.NotificationManagerCompat
import io.flutter.plugin.common.MethodCall
import io.flutter.plugin.common.MethodChannel
import org.json.JSONException
import org.json.JSONObject
import java.io.IOException

/**
 * O que o aplicativo sabe dos avisos do banco sem abrir o banco: quais aplicativos estao ligados (o banco e' a
 * fonte; a tela repete a lista aqui a cada mudanca e ao destrancar), quais ja' avisaram (so' o nome) e quantos avisos
 * se perderam sem chegar a' fila. E o canal da tela: acesso, ajuste do sistema, ler e apagar a fila.
 */
class Avisos private constructor(private val contexto: Context) {
    private val gaveta: SharedPreferences =
        contexto.getSharedPreferences(GAVETA, Context.MODE_PRIVATE)

    fun ligado(pacote: String): Boolean = gaveta.getStringSet(LIGADOS, emptySet())?.contains(pacote) == true

    /** Guarda o nome do aplicativo que avisou, para a tela oferecer. So' o nome: o conteudo nao fica. */
    fun anotarVisto(pacote: String) {
        synchronized(TRAVA) {
            val vistos = vistos()
            if (vistos.has(pacote)) return
            // os mais antigos saem quando a lista enche: e' so' a oferta da tela
            while (vistos.length() >= VISTOS_MAXIMO) vistos.remove(vistos.keys().next())
            vistos.put(pacote, rotulo(pacote))
            gaveta.edit().putString(VISTOS, vistos.toString()).apply()
        }
    }

    /**
     * Conta o aviso que nao chegou a' fila. Uma vez so' por aviso ([marca], sem o conteudo): o que segue na barra passa
     * pelo leitor de novo a cada vez que ele se liga. Grava na hora (`commit`): o processo pode morrer logo depois.
     */
    fun contarPerdido(marca: String) {
        synchronized(TRAVA) {
            val contados = contados()
            if (marca in contados || marca + MOSTRADO in contados) return
            val atual = gaveta.getInt(PERDIDOS, 0)
            val gravou = gaveta.edit()
                .putInt(PERDIDOS, if (atual == Int.MAX_VALUE) atual else atual + 1)
                .putString(CONTADOS, (contados + marca).takeLast(Fila.TETO).joinToString("\n"))
                .commit()
            if (!gravou) throw IOException("perdidos: gravar")
        }
    }

    /**
     * O aviso entrou na fila. Se ele estava contado como perdido e a tela ainda nao disse, a conta se desfaz; se ja'
     * disse, a tela conta que ele entrou.
     */
    fun chegou(marca: String) {
        synchronized(TRAVA) {
            val contados = contados()
            if (marca !in contados) return
            val gravou = gaveta.edit()
                .putInt(PERDIDOS, (gaveta.getInt(PERDIDOS, 0) - 1).coerceAtLeast(0))
                .putString(CONTADOS, (contados - marca).joinToString("\n"))
                .commit()
            if (!gravou) throw IOException("perdidos: gravar")
        }
    }

    /** As marcas dos perdidos, uma por linha (elas sao base64, sem quebra nem espaco); [MOSTRADO] = a tela ja' contou. */
    private fun contados(): List<String> =
        gaveta.getString(CONTADOS, null).orEmpty().lines().filter { it.isNotEmpty() }

    private fun vistos(): JSONObject = try {
        JSONObject(gaveta.getString(VISTOS, null) ?: "{}")
    } catch (e: JSONException) {
        // CALADO-OK: a lista de oferta estragada recomeca vazia; os ligados (outra chave) nao sao afetados
        JSONObject()
    }

    /** O nome do aplicativo como o aparelho mostra; sem acesso a ele (visibilidade de pacotes), o identificador. */
    private fun rotulo(pacote: String): String = try {
        val pm = contexto.packageManager
        pm.getApplicationLabel(pm.getApplicationInfo(pacote, 0)).toString().ifBlank { pacote }
    } catch (e: PackageManager.NameNotFoundException) {
        pacote
    }

    /**
     * O canal da tela. O que toca o disco ou a cifra roda na fila de trabalho da [Fila] (a mesma do leitor, uma coisa
     * de cada vez) e responde na thread da tela; qualquer falha volta como `avisos.falha`, nunca derruba o aplicativo.
     */
    fun atender(chamada: MethodCall, resposta: MethodChannel.Result) {
        when (chamada.method) {
            "acesso" -> responder(resposta) { acesso() }
            "abrirAjuste" -> responder(resposta) { abrirAjuste() }
            "ligar" -> naFila(resposta) {
                val pacotes = chamada.argument<List<String>>("pacotes") ?: throw IOException()
                if (!gaveta.edit().putStringSet(LIGADOS, pacotes.toSet()).commit()) throw IOException()
                null
            }
            "vistos" -> naFila(resposta) { listaDosVistos() }
            "ler" -> naFila(resposta) { ler() }
            "apagar" -> naFila(resposta) {
                apagar(chamada.argument<Map<String, Any?>>("recibo") ?: throw IOException())
                null
            }
            else -> resposta.notImplemented()
        }
    }

    private fun responder(resposta: MethodChannel.Result, passo: () -> Any?) {
        val resultado = try {
            passo()
        } catch (e: Exception) {
            resposta.error(FALHA, null, null)
            return
        }
        resposta.success(resultado)
    }

    private fun naFila(resposta: MethodChannel.Result, passo: () -> Any?) {
        Fila.TRABALHO.execute {
            val resultado: Result<Any?> = try {
                Result.success(passo())
            } catch (e: Exception) {
                Result.failure(e)
            }
            tela.post {
                resultado.fold(
                    onSuccess = { resposta.success(it) },
                    onFailure = { resposta.error(FALHA, null, null) },
                )
            }
        }
    }

    private fun acesso(): Boolean =
        NotificationManagerCompat.getEnabledListenerPackages(contexto).contains(contexto.packageName)

    /** Leva ao ajuste do sistema: o do proprio leitor (Android 11+), senao a lista dos leitores. */
    private fun abrirAjuste(): Boolean {
        val pedidos = buildList {
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
                add(
                    Intent(Settings.ACTION_NOTIFICATION_LISTENER_DETAIL_SETTINGS).putExtra(
                        Settings.EXTRA_NOTIFICATION_LISTENER_COMPONENT_NAME,
                        ComponentName(contexto, Leitor::class.java).flattenToString(),
                    ),
                )
            }
            add(Intent(Settings.ACTION_NOTIFICATION_LISTENER_SETTINGS))
        }
        for (pedido in pedidos) {
            try {
                contexto.startActivity(pedido.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
                return true
            } catch (e: ActivityNotFoundException) {
                // CALADO-OK: o aparelho sem essa tela tenta a seguinte; sem nenhuma, a tela explica o caminho
                continue
            }
        }
        return false
    }

    private fun listaDosVistos(): List<Map<String, String>> = synchronized(TRAVA) {
        val vistos = vistos()
        vistos.keys().asSequence().map { mapOf("pacote" to it, "rotulo" to vistos.optString(it, it)) }.toList()
    }

    /** A fila inteira e o recibo que o [apagar] usa: so' o que foi lido aqui sai depois. */
    private val tela = Handler(Looper.getMainLooper())

    private fun ler(): Map<String, Any?> {
        val estado = Fila.de(contexto).estado()
        val fora = gaveta.getInt(PERDIDOS, 0)
        return mapOf(
            "avisos" to estado.avisos.map {
                mapOf(
                    "pacote" to it.pacote,
                    "chave" to it.chave,
                    "quandoMs" to it.quandoMs,
                    "data" to it.data,
                    "titulo" to it.titulo,
                    "texto" to it.texto,
                )
            },
            "perdidos" to saturar(estado.perdidos.toLong() + fora),
            "recomecada" to estado.recomecada,
            "recibo" to mapOf(
                "epoca" to estado.epoca,
                "ate" to (estado.avisos.lastOrNull()?.numero ?: 0L),
                "perdidos" to estado.perdidos,
                "fora" to fora,
                "recomecada" to estado.recomecada,
            ),
        )
    }

    private fun apagar(recibo: Map<String, Any?>) {
        val epoca = (recibo["epoca"] as? Number)?.toLong() ?: throw IOException()
        val ate = (recibo["ate"] as? Number)?.toLong() ?: throw IOException()
        val perdidos = (recibo["perdidos"] as? Number)?.toInt() ?: throw IOException()
        val fora = (recibo["fora"] as? Number)?.toInt() ?: throw IOException()
        val recomecada = recibo["recomecada"] as? Boolean ?: throw IOException()
        Fila.de(contexto).apagarAte(epoca, ate, perdidos, recomecada)
        synchronized(TRAVA) {
            val atual = gaveta.getInt(PERDIDOS, 0)
            // a tela contou os `fora` mais antigos; o que se perdeu depois da leitura segue por contar
            var mostrados = 0
            val contados = contados().map {
                if (it.endsWith(MOSTRADO) || mostrados == fora) it else (it + MOSTRADO).also { mostrados++ }
            }
            val gravou = gaveta.edit()
                .putInt(PERDIDOS, (atual - fora).coerceAtLeast(0))
                .putString(CONTADOS, contados.joinToString("\n"))
                .commit()
            if (!gravou) throw IOException()
        }
    }

    companion object {
        const val CANAL = "gaiafin/avisos"
        private val TRAVA = Any()
        private const val GAVETA = "gaiafin.avisos"
        private const val LIGADOS = "ligados"
        private const val CONTADOS = "contados"
        private const val MOSTRADO = " mostrado"
        private const val VISTOS = "vistos"
        private const val PERDIDOS = "perdidos"
        private const val VISTOS_MAXIMO = 100
        private const val FALHA = "avisos.falha"

        private fun saturar(n: Long): Int = n.coerceAtMost(Int.MAX_VALUE.toLong()).toInt()

        @Volatile
        private var unico: Avisos? = null

        fun de(contexto: Context): Avisos = unico ?: synchronized(TRAVA) {
            unico ?: Avisos(contexto.applicationContext).also { unico = it }
        }
    }
}
