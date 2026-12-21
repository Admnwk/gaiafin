// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

package io.github.admnwk.gaiafin

import android.app.Notification
import android.service.notification.NotificationListenerService
import android.service.notification.StatusBarNotification
import android.util.Log
import java.io.IOException
import java.security.GeneralSecurityException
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
    override fun onNotificationPosted(aviso: StatusBarNotification) {
        val pacote = aviso.packageName ?: return
        if (pacote == packageName) return
        val notificacao = aviso.notification ?: return
        // a notificacao que resume um grupo repete o que as do grupo ja' trazem; a fixa (musica, download) nao e'
        // aviso de dinheiro
        if (notificacao.flags and Notification.FLAG_GROUP_SUMMARY != 0 || aviso.isOngoing) return
        val avisos = Avisos.de(this)
        try {
            avisos.anotarVisto(pacote)
            if (!avisos.ligado(pacote)) return
            val extras = notificacao.extras ?: return
            val titulo = extras.getCharSequence(Notification.EXTRA_TITLE)?.toString().orEmpty()
            val texto = (
                extras.getCharSequence(Notification.EXTRA_BIG_TEXT)
                    ?: extras.getCharSequence(Notification.EXTRA_TEXT)
                )?.toString().orEmpty()
            if (titulo.isBlank() && texto.isBlank()) return
            val quando = aviso.postTime
            // o dia LOCAL do momento do aviso: o nucleo nao sabe o fuso do aparelho
            val data = SimpleDateFormat("yyyy-MM-dd", Locale.ROOT).format(Date(quando))
            Fila.de(this).guardar(pacote, aviso.key, quando, data, titulo, texto)
        } catch (e: GeneralSecurityException) {
            perdido(avisos, e)
        } catch (e: IOException) {
            perdido(avisos, e)
        }
    }

    /** O aviso nao foi guardado (cofre de chaves, disco cheio): conta como perdido, e a tela avisa quantos. */
    private fun perdido(avisos: Avisos, falha: Exception) {
        // so' o nome da falha vai ao registro, nunca o texto do aviso
        Log.w(ETIQUETA, "aviso nao guardado: ${falha.javaClass.simpleName}")
        avisos.contarPerdido()
    }

    private companion object {
        const val ETIQUETA = "gaiafin.leitor"
    }
}
