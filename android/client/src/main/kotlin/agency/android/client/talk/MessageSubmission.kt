package agency.android.client.talk

import agency.android.client.node.*
import kotlinx.serialization.json.*

/** A retained, platform-verified document. This boundary does not verify a signature. */
class SignedMessageSubmission(document: String) {
    private val route = messageRoute(document)
    internal val account = route.account
    internal val path = "/api/orgs/${route.org}/teams/${route.team}/messages"
    // Preserve the verified document byte-for-byte, including its whitespace and escapes.
    internal val body = "{\"message\":" + document + "}"
    override fun toString(): String = "SignedMessageSubmission"
}

private data class MessageRoute(val org: String, val team: String, val account: String)

private fun messageRoute(document: String): MessageRoute {
    requireNode(document.length <= 64 * 1024 && document.toByteArray(Charsets.UTF_8).size <= 64 * 1024, Failure.INVALID_INPUT)
    val signed = try { decode<JsonObject>(document) }
        catch (_: NodeFailure) { throw NodeFailure(Failure.INVALID_INPUT) }
    requireNode(signed.keys == setOf("body", "signature", "signer"), Failure.INVALID_INPUT)
    requireNode(signed.string("signature").isNotEmpty(), Failure.INVALID_INPUT)
    pathId(signed.string("signer"))
    val body = signed["body"] as? JsonObject ?: throw NodeFailure(Failure.INVALID_INPUT)
    requireNode("kind" !in body, Failure.INVALID_INPUT)
    requireNode(body.string("to").matches(Regex("[A-Za-z0-9][A-Za-z0-9_-]{0,119}")), Failure.INVALID_INPUT)
    return MessageRoute(pathId(body.string("org")), pathId(body.string("team")), pathId(body.string("account")))
}

private fun JsonObject.string(name: String): String = (get(name) as? JsonPrimitive)
    ?.takeIf { it.isString }?.content ?: throw NodeFailure(Failure.INVALID_INPUT)

/** No authored text, response body or node reason belongs in a message outcome. */
sealed interface MessageSendResult {
    data object Accepted : MessageSendResult
    data object SignInRequired : MessageSendResult
    data class Retryable(val retryAfterSeconds: Long? = null) : MessageSendResult
    data class Refused(val status: Int) : MessageSendResult
    data class Unexpected(val status: Int? = null) : MessageSendResult
}
