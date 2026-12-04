package agency.android.app.talk.signing

import agency.android.app.signing.DecisionKeys
import agency.android.app.signing.SigningContext
import agency.android.talk.composer.MessageSubmission
import java.security.Signature

internal data class MessageToSign(val context: SigningContext, val submission: MessageSubmission,
    val id: String, val at: String, val inReplyTo: String? = null) {
    override fun toString(): String = "MessageToSign"
}

internal data class MessageConfirmation(val label: String, val text: String) {
    override fun toString(): String = "MessageConfirmation"
}

internal fun interface MessageAuthentication {
    suspend fun authenticate(signature: Signature, confirmation: MessageConfirmation): Signature?
}

@Suppress("UNUSED_PARAMETER")
internal class MessageSigner(keys: DecisionKeys, authentication: MessageAuthentication, current: () -> SigningContext?) {
    suspend fun sign(message: MessageToSign): String = throw MessageSigningUnavailable()
}

internal open class MessageSigningUnavailable : Exception("The message could not be signed. Nothing was sent.")
internal class MessageSigningCancelled : MessageSigningUnavailable()
