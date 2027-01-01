// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

package io.github.admnwk.gaiafin

import io.flutter.plugin.common.MethodChannel

/** Responde uma vez so': o canal derruba o aplicativo na segunda resposta. So' a linha da tela a usa. */
class RespostaUnica(private val resposta: MethodChannel.Result) : MethodChannel.Result {
    var respondida = false
        private set

    private fun umaVez(entregar: () -> Unit) {
        if (respondida) return
        respondida = true
        entregar()
    }

    override fun success(valor: Any?) = umaVez { resposta.success(valor) }

    override fun error(codigo: String, mensagem: String?, detalhes: Any?) =
        umaVez { resposta.error(codigo, mensagem, detalhes) }

    override fun notImplemented() = umaVez { resposta.notImplemented() }
}
