package agency.android.app.signing

import android.content.Context
import android.hardware.biometrics.BiometricManager.Authenticators.BIOMETRIC_STRONG
import android.hardware.biometrics.BiometricPrompt
import android.os.CancellationSignal
import java.security.Signature
import java.util.concurrent.atomic.AtomicBoolean
import kotlin.coroutines.resume
import kotlin.coroutines.resumeWithException
import kotlinx.coroutines.CancellableContinuation
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.suspendCancellableCoroutine
import kotlinx.coroutines.withContext

internal data class AuthenticationWords(val title: String, val subtitle: String?, val description: String, val cancel: String) {
    override fun toString(): String = "AuthenticationWords"
}
internal class AuthenticationUnavailable(val cancelled: Boolean) : Exception("Authentication unavailable")

/** Android callbacks settle once; cancellation also stops the platform operation. */
internal class BiometricAuthentication(private val context: Context) {
    suspend fun authenticate(signature: Signature, words: AuthenticationWords): Signature? = withContext(Dispatchers.Main.immediate) {
        suspendCancellableCoroutine { continuation ->
            val result = PromptResult(continuation)
            continuation.invokeOnCancellation { result.cancel() }
            val prompt = BiometricPrompt.Builder(context)
                .setTitle(words.title).setDescription(words.description)
                .apply { words.subtitle?.let { setSubtitle(it) } }
                .setAllowedAuthenticators(BIOMETRIC_STRONG).setConfirmationRequired(true)
                .setNegativeButton(words.cancel, context.mainExecutor) { _, _ -> result.refuse(true) }
                .build()
            if (continuation.isActive) {
                try { prompt.authenticate(BiometricPrompt.CryptoObject(signature), result.cancellation, context.mainExecutor, result) }
                catch (_: Exception) { result.refuse() }
            }
        }
    }
}

private class PromptResult(private val continuation: CancellableContinuation<Signature?>) : BiometricPrompt.AuthenticationCallback() {
    val cancellation = CancellationSignal()
    private val settled = AtomicBoolean(false)
    fun cancel() { settled.set(true); cancellation.cancel() }
    fun refuse(cancelled: Boolean = false) {
        if (settled.compareAndSet(false, true)) {
            continuation.resumeWithException(AuthenticationUnavailable(cancelled))
            cancellation.cancel()
        }
    }
    override fun onAuthenticationError(code: Int, message: CharSequence) =
        refuse(code == BiometricPrompt.BIOMETRIC_ERROR_USER_CANCELED)
    override fun onAuthenticationSucceeded(result: BiometricPrompt.AuthenticationResult) {
        if (result.authenticationType != BiometricPrompt.AUTHENTICATION_RESULT_TYPE_BIOMETRIC) refuse()
        else if (settled.compareAndSet(false, true)) continuation.resume(result.cryptoObject?.signature)
    }
}
