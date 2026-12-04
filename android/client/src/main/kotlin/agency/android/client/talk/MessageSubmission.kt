package agency.android.client.talk

/** A retained, platform-verified document. This boundary does not verify a signature. */
class SignedMessageSubmission(document: String) {
    internal val document = document
    override fun toString(): String = "SignedMessageSubmission"
}

/** No authored text, response body or node reason belongs in a message outcome. */
sealed interface MessageSendResult {
    data object Accepted : MessageSendResult
    data object SignInRequired : MessageSendResult
    data class Retryable(val retryAfterSeconds: Long? = null) : MessageSendResult
    data class Refused(val status: Int) : MessageSendResult
    data class Unexpected(val status: Int? = null) : MessageSendResult
}
