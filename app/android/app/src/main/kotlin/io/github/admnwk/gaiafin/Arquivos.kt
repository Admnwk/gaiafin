// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

package io.github.admnwk.gaiafin

import android.content.Intent
import android.net.Uri
import android.os.Handler
import android.os.Looper
import android.provider.DocumentsContract
import android.provider.DocumentsContract.Document
import androidx.activity.ComponentActivity
import androidx.activity.result.ActivityResultLauncher
import androidx.activity.result.contract.ActivityResultContracts
import io.flutter.plugin.common.MethodCall
import io.flutter.plugin.common.MethodChannel
import java.io.FileNotFoundException
import java.io.IOException
import kotlin.concurrent.thread

/**
 * A pasta dos backups e o arquivo exportado, pelo seletor do sistema: sem pedir acesso aos arquivos do aparelho.
 *
 * A pasta escolhida fica com permissao guardada (sobrevive a reiniciar o aparelho; cai se a pasta for movida ou
 * apagada). A "pasta" que o aplicativo guarda e' o endereco dela no seletor.
 *
 * Criado junto com a tela: os seletores sao registrados antes de ela abrir, como o sistema exige.
 */
class Arquivos(private val tela: ComponentActivity) {
    private var esperandoPasta: MethodChannel.Result? = null
    private var esperandoExportar: Pair<MethodChannel.Result, ByteArray>? = null

    private val seletorDePasta: ActivityResultLauncher<Uri?> =
        tela.registerForActivityResult(ActivityResultContracts.OpenDocumentTree(), ::pastaEscolhida)

    private val seletorDeDestino: ActivityResultLauncher<String> =
        tela.registerForActivityResult(
            ActivityResultContracts.CreateDocument(TIPO),
            ::destinoEscolhido,
        )

    fun atender(chamada: MethodCall, resposta: MethodChannel.Result) {
        when (chamada.method) {
            "escolherPasta" -> escolherPasta(resposta)
            "pastaValida" -> foraDaTela(resposta) { pastaValida(pasta(chamada)) }
            "gravar" -> {
                var novo: Uri? = null
                // pelo endereco do que se criou, nao pelo nome: outro backup pode ter o mesmo
                foraDaTela(resposta, { novo?.let { apagarSemFalhar(it) } }) {
                    gravar(pasta(chamada), nome(chamada), bytes(chamada)) { novo = it }
                }
            }
            "ler" -> foraDaTela(resposta) { ler(pasta(chamada), nome(chamada)) }
            "listar" -> foraDaTela(resposta) { listar(pasta(chamada)) }
            "apagar" -> foraDaTela(resposta) {
                apagar(pasta(chamada), nome(chamada))
                null
            }
            "exportar" -> try {
                exportar(nome(chamada), bytes(chamada), resposta)
            } catch (e: IOException) {
                resposta.error(FALHA, null, null)
            }
            else -> resposta.notImplemented()
        }
    }

    /**
     * Faz [trabalho] fora da linha da tela e responde nela: a pasta pode ser de um servico na nuvem que demora. O que nao
     * responde em [PRAZO_MS] vira falha, para o aplicativo nao esperar para sempre. O que terminar depois disso ja' foi dito
     * como falha: [desfazer] tira o que ele deixou.
     */
    private fun <T> foraDaTela(resposta: MethodChannel.Result, desfazer: (T) -> Unit = {}, trabalho: () -> T) {
        val linhaDaTela = Handler(Looper.getMainLooper())
        // so' a linha da tela mexe nisto
        var respondido = false
        fun responder(entregar: () -> Unit): Boolean {
            if (respondido) return false
            respondido = true
            entregar()
            return true
        }
        linhaDaTela.postDelayed({ responder { resposta.error(FALHA, null, null) } }, PRAZO_MS)
        thread(name = "arquivos") {
            var valor: Result<T>? = null
            val codigo = try {
                valor = Result.success(trabalho())
                null
            } catch (e: IOException) {
                // FileNotFoundException: a pasta ou o arquivo sumiu
                if (e is FileNotFoundException) PASTA_PERDIDA else FALHA
            } catch (e: SecurityException) {
                PASTA_PERDIDA
            } catch (e: IllegalArgumentException) {
                // pasta que o provedor nao reconhece mais (apagada, cartao removido)
                PASTA_PERDIDA
            } catch (e: RuntimeException) {
                // o servico caiu no meio: sem isto a falha derrubaria o aplicativo
                FALHA
            }
            val feito = valor
            linhaDaTela.post {
                val aTempo = responder {
                    if (feito != null) resposta.success(feito.getOrNull()) else resposta.error(codigo ?: FALHA, null, null)
                }
                if (!aTempo && feito != null) thread(name = "desfazer") { feito.onSuccess { semFalhar { desfazer(it) } } }
            }
        }
    }

    private fun pasta(chamada: MethodCall): Uri =
        Uri.parse(chamada.argument<String>("pasta") ?: throw IllegalArgumentException())

    private fun nome(chamada: MethodCall): String =
        chamada.argument<String>("nome") ?: throw IOException()

    private fun bytes(chamada: MethodCall): ByteArray =
        chamada.argument<ByteArray>("bytes") ?: throw IOException()

    private fun escolherPasta(resposta: MethodChannel.Result) {
        // um seletor por vez: o pedido anterior que ficou sem resposta recebe "desistiu"
        esperandoPasta?.success(null)
        esperandoPasta = resposta
        seletorDePasta.launch(null)
    }

    private fun pastaEscolhida(pasta: Uri?) {
        val resposta = esperandoPasta ?: return
        esperandoPasta = null
        if (pasta == null) {
            resposta.success(null)
            return
        }
        try {
            val leituraEEscrita =
                Intent.FLAG_GRANT_READ_URI_PERMISSION or Intent.FLAG_GRANT_WRITE_URI_PERMISSION
            tela.contentResolver.takePersistableUriPermission(pasta, leituraEEscrita)
            // so' a pasta em uso fica com permissao: a anterior e' devolvida ao sistema
            for (antiga in tela.contentResolver.persistedUriPermissions) {
                if (antiga.uri != pasta) {
                    tela.contentResolver.releasePersistableUriPermission(antiga.uri, leituraEEscrita)
                }
            }
            resposta.success(pasta.toString())
        } catch (e: SecurityException) {
            resposta.error(PASTA_PERDIDA, null, null)
        }
    }

    private fun pastaValida(pasta: Uri): Boolean {
        val guardada = tela.contentResolver.persistedUriPermissions.any {
            it.uri == pasta && it.isReadPermission && it.isWritePermission
        }
        if (!guardada) return false
        return try {
            consultar(pasta) { _, _, _ -> }
            true
        } catch (e: SecurityException) {
            false
        } catch (e: IllegalArgumentException) {
            false
        } catch (e: FileNotFoundException) {
            false
        }
    }

    private fun documentoDaPasta(pasta: Uri): Uri =
        DocumentsContract.buildDocumentUriUsingTree(pasta, DocumentsContract.getTreeDocumentId(pasta))

    /** Percorre os arquivos da pasta: identificador, nome e quando foi gravado. */
    private fun consultar(pasta: Uri, cada: (String, String, Long) -> Unit) {
        val filhos = DocumentsContract.buildChildDocumentsUriUsingTree(
            pasta,
            DocumentsContract.getTreeDocumentId(pasta),
        )
        val colunas = arrayOf(Document.COLUMN_DOCUMENT_ID, Document.COLUMN_DISPLAY_NAME, Document.COLUMN_LAST_MODIFIED)
        val cursor = tela.contentResolver.query(filhos, colunas, null, null, null)
            ?: throw FileNotFoundException()
        cursor.use {
            while (it.moveToNext()) {
                val id = it.getString(0) ?: continue
                val nome = it.getString(1) ?: continue
                cada(id, nome, if (it.isNull(2)) 0L else it.getLong(2))
            }
        }
    }

    private fun achar(pasta: Uri, nome: String): Uri? {
        var achado: Uri? = null
        consultar(pasta) { id, nomeDele, _ ->
            if (achado == null && nomeDele == nome) {
                achado = DocumentsContract.buildDocumentUriUsingTree(pasta, id)
            }
        }
        return achado
    }

    /** Cria o arquivo (o sistema acrescenta " (1)" se o nome ja' existir) e devolve o nome com que ficou. */
    private fun gravar(pasta: Uri, nome: String, bytes: ByteArray, criado: (Uri) -> Unit): String {
        val novo = DocumentsContract.createDocument(tela.contentResolver, documentoDaPasta(pasta), TIPO, nome)
            ?: throw IOException()
        criado(novo)
        var inteiro = false
        try {
            escrever(novo, bytes)
            inteiro = true
        } finally {
            // o pedaco gravado sai, qualquer que seja a falha do servico; ela volta para o aplicativo
            if (!inteiro) apagarSemFalhar(novo)
        }
        return nomeDe(novo) ?: nome
    }

    private fun escrever(destino: Uri, bytes: ByteArray) {
        val saida = tela.contentResolver.openOutputStream(destino, "wt") ?: throw IOException()
        saida.use { it.write(bytes) }
    }

    private fun apagarSemFalhar(documento: Uri) =
        semFalhar { DocumentsContract.deleteDocument(tela.contentResolver, documento) }

    private fun semFalhar(apagar: () -> Unit) {
        try {
            apagar()
        } catch (e: Exception) {
            // CALADO-OK: o aplicativo ve a falha da gravacao; o arquivo incompleto nao e' lido (o conteudo nao confere)
        }
    }

    private fun nomeDe(documento: Uri): String? {
        val cursor = tela.contentResolver.query(
            documento,
            arrayOf(Document.COLUMN_DISPLAY_NAME),
            null,
            null,
            null,
        ) ?: return null
        return cursor.use { if (it.moveToFirst()) it.getString(0) else null }
    }

    private fun ler(pasta: Uri, nome: String): ByteArray {
        val documento = achar(pasta, nome) ?: throw FileNotFoundException()
        return lerTudo(documento)
    }

    private fun lerTudo(documento: Uri): ByteArray {
        val entrada = tela.contentResolver.openInputStream(documento) ?: throw IOException()
        return entrada.use { it.readBytes() }
    }

    private fun listar(pasta: Uri): List<Map<String, Any>> {
        val achados = mutableListOf<Map<String, Any>>()
        consultar(pasta) { _, nome, ms -> achados.add(mapOf("nome" to nome, "ms" to ms)) }
        return achados
    }

    private fun apagar(pasta: Uri, nome: String) {
        val documento = achar(pasta, nome) ?: return
        DocumentsContract.deleteDocument(tela.contentResolver, documento)
    }

    private fun exportar(nome: String, bytes: ByteArray, resposta: MethodChannel.Result) {
        esperandoExportar?.first?.success(false)
        esperandoExportar = resposta to bytes
        seletorDeDestino.launch(nome)
    }

    private fun destinoEscolhido(destino: Uri?) {
        val (resposta, bytes) = esperandoExportar ?: return
        esperandoExportar = null
        if (destino == null) {
            resposta.success(false)
            return
        }
        foraDaTela(resposta, { apagarSemFalhar(destino) }) {
            salvar(destino, bytes)
            true
        }
    }

    /** Escreve no destino escolhido, rele e compara; o que nao ficou inteiro sai. */
    private fun salvar(destino: Uri, bytes: ByteArray) {
        try {
            escrever(destino, bytes)
            // o destino pode aceitar a escrita e guardar so' um pedaco
            if (!lerTudo(destino).contentEquals(bytes)) throw IOException()
        } catch (e: IOException) {
            apagarSemFalhar(destino)
            throw IOException(e.message)
        } catch (e: RuntimeException) {
            // o servico recusou ou caiu no meio. Nao ha' "pasta perdida" aqui: o lugar foi escolhido agora
            apagarSemFalhar(destino)
            throw IOException(e.message)
        }
    }

    companion object {
        const val CANAL = "gaiafin/arquivos"
        private const val TIPO = "application/octet-stream"
        private const val PASTA_PERDIDA = "backup.pasta_perdida"
        private const val FALHA = "arquivo.falha"

        /** Quanto se espera pela pasta ou pelo destino escolhido. */
        private const val PRAZO_MS = 120_000L
    }
}
