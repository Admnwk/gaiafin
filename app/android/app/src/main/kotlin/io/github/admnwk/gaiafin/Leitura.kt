// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

package io.github.admnwk.gaiafin

import java.io.ByteArrayOutputStream
import java.io.IOException
import java.io.InputStream

/** O arquivo passa do que o aplicativo aceita ler. */
class ArquivoGrande : IOException("arquivo grande")

/**
 * Le [entrada] ate' o fim, sem passar de [teto] bytes: o arquivo enorme para no teto, em vez de entrar inteiro na memoria
 * para so' depois ser recusado.
 */
fun lerAte(entrada: InputStream, teto: Int): ByteArray {
    val saida = ByteArrayOutputStream()
    val pedaco = ByteArray(64 * 1024)
    while (true) {
        val lidos = entrada.read(pedaco)
        if (lidos < 0) return saida.toByteArray()
        if (lidos > teto - saida.size()) throw ArquivoGrande()
        saida.write(pedaco, 0, lidos)
    }
}
