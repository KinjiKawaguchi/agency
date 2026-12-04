package agency.android.app.talk.signing

import agency.android.app.signing.DecisionKeys
import agency.android.app.signing.SigningOperation
import agency.android.client.text.shownLabel
import agency.android.client.text.shownText
import kotlinx.coroutines.CancellationException
import agency.android.app.signing.SigningContext
import agency.android.talk.composer.MessageSubmission
import java.security.Signature

internal data class MessageToSign(val context: SigningContext, val submission: MessageSubmission,
    val id: String, val at: String, val inReplyTo: String? = null) {
    override fun toString(): String = "MessageToSign"
}

internal data class MessageConfirmation(val recipient: String, val text: String, val org: String, val team: String) {
    override fun toString(): String = "MessageConfirmation"
}

internal fun interface MessageAuthentication {
    suspend fun authenticate(signature: Signature, confirmation: MessageConfirmation): Signature?
}

/** Returns a verified document; the host must retain it before sending. */
internal class MessageSigner(private val keys: DecisionKeys, private val authentication: MessageAuthentication,
    private val current: () -> SigningContext?) {
    suspend fun sign(message: MessageToSign): String = try {
        prepareSubmission(message).use { prepared ->
            val conversation = message.submission.scope.conversation
            val confirmation = MessageConfirmation(shownLabel(conversation.talkWith), shownText(message.submission.text),
                org = shownLabel(conversation.org), team = shownLabel(conversation.team))
            SigningOperation(keys, current).complete(message.context, prepared.signingText(),
                { authentication.authenticate(it, confirmation) }, prepared::completed)
        }
    } catch (cancelled: CancellationException) { throw cancelled }
    catch (cancelled: MessageSigningCancelled) { throw cancelled }
    catch (_: Exception) { throw MessageSigningUnavailable() }
    catch (_: LinkageError) { throw MessageSigningUnavailable() }
}

internal open class MessageSigningUnavailable : Exception("The message could not be signed. Nothing was sent.")
internal class MessageSigningCancelled : MessageSigningUnavailable()
