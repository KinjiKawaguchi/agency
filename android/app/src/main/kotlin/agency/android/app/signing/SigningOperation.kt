package agency.android.app.signing

import java.security.Signature
import java.util.Base64
import kotlinx.coroutines.currentCoroutineContext
import kotlinx.coroutines.ensureActive

/** One frozen signing operation. Delivery belongs after durable retention by the host. */
internal class SigningOperation(private val keys: DecisionKeys, private val current: () -> SigningContext?) {
    suspend fun complete(context: SigningContext, bytes: ByteArray,
        authenticate: suspend (Signature) -> Signature?, completed: (String) -> String): String {
        requireCurrent(context)
        val signature = keys.authorize(context)
        val authenticated = authenticate(signature)
        requireCurrent(context)
        keys.check(context)
        require(authenticated === signature)
        signature.update(bytes)
        val raw = derToRaw(signature.sign())
        val document = completed(Base64.getEncoder().encodeToString(raw))
        requireCurrent(context)
        keys.check(context)
        requireCurrent(context)
        return document
    }

    private suspend fun requireCurrent(expected: SigningContext) {
        currentCoroutineContext().ensureActive()
        require(current() == expected)
    }
}
