// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

package io.github.admnwk.gaiafin

import android.app.Notification
import android.service.notification.NotificationListenerService
import android.service.notification.StatusBarNotification
import android.util.Log
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale

/**
 * Le os avisos do aplicativo do banco, quando quem usa deu o acesso nos ajustes do sistema.
 *
 * So' os aplicativos LIGADOS na tela "Ler notificacoes do banco" sao guardados, e so' o que o leitor do nucleo
 * precisa (aplicativo, chave, momento, dia, titulo e texto). Dos outros, so' o nome do aplicativo fica, para a tela
 * mostrar quem ja' avisou e quem usa escolher; o conteudo nunca sai daqui.
 */
class Leitor : NotificationListenerService() {
    /**
     * O sistema se ligou ao leitor: depois de reiniciar o aparelho, ou de derrubar o aplicativo por falta de memoria.
     * O que avisou enquanto ele estava fora nao e' entregue de novo, entao os avisos que ainda estao na barra passam
     * por aqui; o que a fila ja' guardou ela reconhece. O aviso dispensado antes disso nao tem como voltar.
     */
    override fun onListenerConnected() {
        Fila.TRABALHO.execute {
            val naBarra = try {
                activeNotifications.orEmpty()
            } catch (e: Exception) {
                // CALADO-OK: o sistema se desligou de novo antes da resposta; a proxima ligacao le a barra outra vez
                Log.w(ETIQUETA, "barra nao lida: ${e.javaClass.simpleName}")
                return@execute
            }
            naBarra.sortedBy { it.postTime }.forEach(::receber)
        }
    }

    override fun onNotificationPosted(aviso: StatusBarNotification) = receber(aviso)

    private fun receber(aviso: StatusBarNotification) {
        val pacote = aviso.packageName ?: return
        if (pacote == packageName) return
        val notificacao = aviso.notification ?: return
        // a notificacao que resume um grupo repete o que as do grupo ja' trazem; a fixa (musica, download) nao e'
        // aviso de dinheiro
        if (notificacao.flags and Notification.FLAG_GROUP_SUMMARY != 0 || aviso.isOngoing) return
        val avisos = Avisos.de(this)
        val fila = Fila.de(this)
        // o aviso novo chega na thread da tela: aqui so' se tira dele o que a fila guarda; disco e cifra vao para a fila
        // de trabalho
        val guardar: (() -> Boolean)? = try {
            if (!avisos.ligado(pacote)) {
                null
            } else {
                val extras = notificacao.extras
                val titulo = extras?.getCharSequence(Notification.EXTRA_TITLE)?.toString().orEmpty()
                val texto = (
                    extras?.getCharSequence(Notification.EXTRA_BIG_TEXT)
                        ?: extras?.getCharSequence(Notification.EXTRA_TEXT)
                    )?.toString().orEmpty()
                val quando = aviso.postTime
                // o dia LOCAL do momento do aviso: o nucleo nao sabe o fuso do aparelho
                val data = SimpleDateFormat("yyyy-MM-dd", Locale.ROOT).format(Date(quando))
                val chave = aviso.key
                if (titulo.isBlank() && texto.isBlank()) null else ({
                    fila.guardar(pacote, chave, quando, data, titulo, texto)
                })
            }
        } catch (e: Exception) {
            // o aviso de outro aplicativo que nao se deixa ler (extras estragados) nao derruba o aplicativo
            perdido(avisos, aviso, e.javaClass.simpleName)
            null
        }
        Fila.TRABALHO.execute {
            try {
                avisos.anotarVisto(pacote)
                when (guardar?.invoke()) {
                    true -> avisos.chegou(marca(aviso))
                    false -> perdido(avisos, aviso, "fila cheia")
                    null -> Unit
                }
            } catch (e: Exception) {
                // cofre de chaves, disco cheio, falha interna do sistema: conta, nunca derruba o aplicativo
                perdido(avisos, aviso, e.javaClass.simpleName)
            }
        }
    }

    /** O aviso nao foi guardado (fila cheia, cofre de chaves, disco cheio): conta como perdido, e a tela avisa quantos. */
    private fun perdido(avisos: Avisos, aviso: StatusBarNotification, motivo: String) {
        // so' o nome da falha vai ao registro, nunca o texto do aviso
        Log.w(ETIQUETA, "aviso nao guardado: $motivo")
        try {
            avisos.contarPerdido(marca(aviso))
        } catch (e: Exception) {
            // CALADO-OK: nem a contagem grava (disco cheio); o registro do sistema e' o ultimo lugar que sabe
            Log.w(ETIQUETA, "perdido nao contado: ${e.javaClass.simpleName}")
        }
    }

    /** Diz qual e' o aviso sem levar nada do conteudo dele. */
    private fun marca(aviso: StatusBarNotification): String =
        Fila.identidade(aviso.packageName, aviso.key, aviso.postTime.toString())

    private companion object {
        const val ETIQUETA = "gaiafin.leitor"
    }
}
