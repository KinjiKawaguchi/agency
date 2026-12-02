package agency.android.app.signing

import agency.android.inbox.InboxWords
import android.content.Context
import android.hardware.biometrics.BiometricManager.Authenticators.BIOMETRIC_STRONG
import android.hardware.biometrics.BiometricPrompt
import android.os.CancellationSignal
import java.security.Signature
import java.util.concurrent.atomic.AtomicBoolean
import kotlin.coroutines.resume
import kotlin.coroutines.resumeWithException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.suspendCancellableCoroutine
import kotlinx.coroutines.withContext

internal class AndroidDecisionAuthentication(
    private val context: Context,
    private val words: InboxWords = InboxWords.forLanguage(context.resources.configuration.locales[0].language),
) : DecisionAuthentication {
    override suspend fun authenticate(signature: Signature, confirmation: SigningConfirmation): Signature? = withContext(Dispatchers.Main.immediate) {
        suspendCancellableCoroutine { continuation ->
            val cancellation = CancellationSignal()
            val settled = AtomicBoolean(false)
            fun refuse(cancelled: Boolean = false) {
                if (settled.compareAndSet(false, true)) {
                    continuation.resumeWithException(if (cancelled) DecisionSigningCancelled() else DecisionSigningUnavailable())
                    cancellation.cancel()
                }
            }
            continuation.invokeOnCancellation { settled.set(true); cancellation.cancel() }
            val prompt = BiometricPrompt.Builder(context)
                .setTitle(words.text("confirm.title"))
                .setSubtitle(confirmation.title)
                .setDescription(listOfNotNull(
                    confirmation.choice?.let { words.text("confirm.chose", "choice" to it) } ?: words.text("confirm.commentOnly"),
                    confirmation.comment.takeIf(String::isNotEmpty)?.let { words.text("confirm.note", "text" to it) },
                ).joinToString("\n\n"))
                .setAllowedAuthenticators(BIOMETRIC_STRONG)
                .setConfirmationRequired(true)
                .setNegativeButton(words.text("confirm.cancel"), context.mainExecutor) { _, _ -> refuse(cancelled = true) }
                .build()
            val callback = object : BiometricPrompt.AuthenticationCallback() {
                override fun onAuthenticationError(code: Int, message: CharSequence) =
                    refuse(cancelled = code == BiometricPrompt.BIOMETRIC_ERROR_USER_CANCELED)
                override fun onAuthenticationSucceeded(result: BiometricPrompt.AuthenticationResult) {
                    if (result.authenticationType != BiometricPrompt.AUTHENTICATION_RESULT_TYPE_BIOMETRIC) {
                        refuse()
                    } else if (settled.compareAndSet(false, true)) {
                        continuation.resume(result.cryptoObject?.signature)
                    }
                }
            }
            if (continuation.isActive) {
                try { prompt.authenticate(BiometricPrompt.CryptoObject(signature), cancellation, context.mainExecutor, callback) }
                catch (_: Exception) { refuse() }
            }
        }
    }
}
