// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

package io.github.admnwk.gaiafin

import io.flutter.plugin.common.MethodChannel

/** Quem espera a resposta do canal: guarda o que chegou, e reprova a segunda (o canal derrubaria o aplicativo). */
class Resposta : MethodChannel.Result {
    var respondida = false
        private set
    var valor: Any? = null
        private set
    var codigo: String? = null
        private set

    private fun uma() {
        check(!respondida) { "respondeu duas vezes" }
        respondida = true
    }

    override fun success(resultado: Any?) {
        uma()
        valor = resultado
    }

    override fun error(erro: String, mensagem: String?, detalhes: Any?) {
        uma()
        codigo = erro
    }

    override fun notImplemented() {
        uma()
        codigo = "nao existe"
    }
}
