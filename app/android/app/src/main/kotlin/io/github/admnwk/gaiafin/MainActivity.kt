// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

package io.github.admnwk.gaiafin

import android.content.Context
import android.content.SharedPreferences
import android.content.pm.ApplicationInfo
import android.os.Build
import android.os.Bundle
import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyPermanentlyInvalidatedException
import android.security.keystore.KeyProperties
import android.util.Base64
import android.view.WindowManager
import androidx.biometric.BiometricManager
import androidx.biometric.BiometricManager.Authenticators.BIOMETRIC_STRONG
import androidx.biometric.BiometricPrompt
import androidx.core.content.ContextCompat
import io.flutter.embedding.android.FlutterFragmentActivity
import io.flutter.embedding.engine.FlutterEngine
import io.flutter.plugin.common.MethodCall
import io.flutter.plugin.common.MethodChannel
import java.security.GeneralSecurityException
import java.security.KeyStore
import javax.crypto.Cipher
import javax.crypto.KeyGenerator
import javax.crypto.SecretKey
import javax.crypto.spec.GCMParameterSpec

/**
 * A tela do aplicativo e o cofre do aparelho.
 *
 * O cofre guarda a chave do banco cifrada por uma chave do cofre de chaves do sistema que so' funciona depois da
 * biometria de quem usa. Cadastrar uma digital nova no aparelho inutiliza essa chave: o aplicativo volta a pedir
 * o PIN ou a senha.
 */
class MainActivity : FlutterFragmentActivity() {
    /** A pasta dos backups e o arquivo exportado (os seletores se registram aqui, antes de a tela abrir). */
    private val arquivos = Arquivos(this)

    /** Quem espera a biometria: o sistema pode trocar um pedido por outro sem responder ao primeiro. */
    private var esperandoBiometria: RespostaUnica? = null

    /** O pedido de biometria na tela, para poder tira-lo. */
    private var pedidoAberto: BiometricPrompt? = null

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        // Fora da versao de depuracao a tela nao sai em captura nem na lista de aplicativos recentes.
        val depuravel = (applicationInfo.flags and ApplicationInfo.FLAG_DEBUGGABLE) != 0
        if (!depuravel) {
            window.setFlags(
                WindowManager.LayoutParams.FLAG_SECURE,
                WindowManager.LayoutParams.FLAG_SECURE,
            )
        }
    }

    override fun configureFlutterEngine(flutterEngine: FlutterEngine) {
        super.configureFlutterEngine(flutterEngine)
        MethodChannel(flutterEngine.dartExecutor.binaryMessenger, CANAL)
            .setMethodCallHandler(::atender)
        MethodChannel(flutterEngine.dartExecutor.binaryMessenger, Arquivos.CANAL)
            .setMethodCallHandler(arquivos::atender)
        MethodChannel(flutterEngine.dartExecutor.binaryMessenger, Avisos.CANAL)
            .setMethodCallHandler(Avisos.de(this)::atender)
    }

    private fun atender(chamada: MethodCall, resposta: MethodChannel.Result) {
        try {
            when (chamada.method) {
                "disponivel" -> resposta.success(disponivel())
                "temChave" -> resposta.success(temChave())
                "apagar" -> {
                    apagar()
                    resposta.success(null)
                }
                "guardar" -> {
                    val chave = chamada.arguments as? ByteArray
                    if (chave == null) resposta.error(FALHA, null, null) else guardar(chave, resposta)
                }
                "ler" -> ler(resposta)
                "cancelar" -> {
                    desistirDaBiometria()
                    resposta.success(null)
                }
                else -> resposta.notImplemented()
            }
        } catch (e: KeyPermanentlyInvalidatedException) {
            apagar()
            resposta.error(INVALIDADO, null, null)
        } catch (e: GeneralSecurityException) {
            resposta.error(FALHA, null, null)
        }
    }

    private fun gavetas(): SharedPreferences = getSharedPreferences(GAVETA, Context.MODE_PRIVATE)

    private fun cofreDeChaves(): KeyStore = KeyStore.getInstance(COFRE_DO_SISTEMA).apply { load(null) }

    private fun disponivel(): Boolean =
        Build.VERSION.SDK_INT >= Build.VERSION_CODES.P &&
            BiometricManager.from(this).canAuthenticate(BIOMETRIC_STRONG) ==
            BiometricManager.BIOMETRIC_SUCCESS

    private fun temChave(): Boolean =
        gavetas().contains(DADO) && cofreDeChaves().containsAlias(APELIDO)

    private fun apagar() {
        gavetas().edit().clear().apply()
        val cofre = cofreDeChaves()
        if (cofre.containsAlias(APELIDO)) cofre.deleteEntry(APELIDO)
    }

    /** Cria no cofre de chaves do sistema a chave que so' funciona depois da biometria. */
    private fun novaChave(): SecretKey {
        val pedido = KeyGenParameterSpec.Builder(
            APELIDO,
            KeyProperties.PURPOSE_ENCRYPT or KeyProperties.PURPOSE_DECRYPT,
        )
            .setBlockModes(KeyProperties.BLOCK_MODE_GCM)
            .setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE)
            .setKeySize(256)
            .setUserAuthenticationRequired(true)
            .setInvalidatedByBiometricEnrollment(true)
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
            pedido.setUserAuthenticationParameters(0, KeyProperties.AUTH_BIOMETRIC_STRONG)
        }
        return KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES, COFRE_DO_SISTEMA)
            .apply { init(pedido.build()) }
            .generateKey()
    }

    private fun guardar(chave: ByteArray, resposta: MethodChannel.Result) {
        if (!disponivel()) {
            resposta.error(INDISPONIVEL, null, null)
            return
        }
        apagar()
        val cifra = Cipher.getInstance(TRANSFORMACAO).apply { init(Cipher.ENCRYPT_MODE, novaChave()) }
        pedirBiometria("Ligar a biometria", cifra, resposta) { responder, liberada ->
            val cifrado = liberada.doFinal(chave)
            gavetas().edit()
                .putString(VETOR, Base64.encodeToString(liberada.iv, Base64.NO_WRAP))
                .putString(DADO, Base64.encodeToString(cifrado, Base64.NO_WRAP))
                .apply()
            responder.success(null)
        }
    }

    private fun ler(resposta: MethodChannel.Result) {
        val vetor = deBase64(gavetas().getString(VETOR, null))
        val dado = deBase64(gavetas().getString(DADO, null))
        val segredo = cofreDeChaves().getKey(APELIDO, null) as? SecretKey
        if (vetor == null || dado == null || segredo == null) {
            apagar()
            resposta.error(INVALIDADO, null, null)
            return
        }
        val cifra = Cipher.getInstance(TRANSFORMACAO).apply {
            init(
                Cipher.DECRYPT_MODE,
                segredo,
                GCMParameterSpec(128, vetor),
            )
        }
        pedirBiometria("Abrir o gaiafin", cifra, resposta) { responder, liberada ->
            responder.success(liberada.doFinal(dado))
        }
    }

    /** Os bytes guardados; `null` tambem quando o texto se estragou (a biometria e' desligada, como na chave perdida). */
    private fun deBase64(texto: String?): ByteArray? =
        try {
            texto?.let { Base64.decode(it, Base64.NO_WRAP) }
        } catch (e: IllegalArgumentException) {
            null // CALADO-OK: quem usa ve que a biometria foi desligada e entra pelo PIN ou pela senha
        }

    /** Ninguem mais espera o pedido aberto: ele sai da tela, e o dedo que chegar depois nao grava nem entrega nada. */
    private fun desistirDaBiometria() {
        esperandoBiometria?.error(CANCELADO, null, null)
        esperandoBiometria = null
        pedidoAberto?.cancelAuthentication()
        pedidoAberto = null
    }

    /** Pede a biometria e, se ela for aceita, entrega a cifra liberada. Responde o erro pelo codigo. */
    private fun pedirBiometria(
        titulo: String,
        cifra: Cipher,
        quemPediu: MethodChannel.Result,
        aoLiberar: (MethodChannel.Result, Cipher) -> Unit,
    ) {
        desistirDaBiometria()
        val resposta = RespostaUnica(quemPediu)
        esperandoBiometria = resposta
        // com o estado da tela ja' salvo (ela esta' indo embora), o pedido do sistema nao abre nem responde, e quem
        // pediu esperaria para sempre com o teclado do PIN apagado
        if (supportFragmentManager.isStateSaved) {
            resposta.error(CANCELADO, null, null)
            return
        }
        val retorno = object : BiometricPrompt.AuthenticationCallback() {
            override fun onAuthenticationSucceeded(resultado: BiometricPrompt.AuthenticationResult) {
                if (resposta.respondida) return
                val liberada = resultado.cryptoObject?.cipher
                if (liberada == null) {
                    resposta.error(FALHA, null, null)
                    return
                }
                try {
                    aoLiberar(resposta, liberada)
                } catch (e: GeneralSecurityException) {
                    resposta.error(FALHA, null, null)
                }
            }

            override fun onAuthenticationError(codigo: Int, mensagem: CharSequence) {
                resposta.error(
                    when (codigo) {
                        BiometricPrompt.ERROR_USER_CANCELED,
                        BiometricPrompt.ERROR_NEGATIVE_BUTTON,
                        BiometricPrompt.ERROR_CANCELED,
                        -> CANCELADO

                        BiometricPrompt.ERROR_NO_BIOMETRICS,
                        BiometricPrompt.ERROR_HW_NOT_PRESENT,
                        BiometricPrompt.ERROR_HW_UNAVAILABLE,
                        -> INDISPONIVEL

                        else -> FALHA
                    },
                    null,
                    null,
                )
            }
        }
        val pedido = BiometricPrompt.PromptInfo.Builder()
            .setTitle(titulo)
            .setNegativeButtonText("Cancelar")
            .setAllowedAuthenticators(BIOMETRIC_STRONG)
            .build()
        pedidoAberto = BiometricPrompt(this, ContextCompat.getMainExecutor(this), retorno)
            .apply { authenticate(pedido, BiometricPrompt.CryptoObject(cifra)) }
    }

    private companion object {
        const val CANAL = "gaiafin/cofre"
        const val COFRE_DO_SISTEMA = "AndroidKeyStore"
        const val APELIDO = "gaiafin.cofre"
        const val GAVETA = "gaiafin.cofre"
        const val VETOR = "vetor"
        const val DADO = "dado"
        const val TRANSFORMACAO = "AES/GCM/NoPadding"
        const val CANCELADO = "cofre.cancelado"
        const val INDISPONIVEL = "cofre.indisponivel"
        const val INVALIDADO = "cofre.invalidado"
        const val FALHA = "cofre.falha"
    }
}
