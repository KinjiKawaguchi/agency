package agency.android.client.node

import kotlinx.serialization.json.*

/** A frozen POST body from the platform's verified signed document. This is not a signature verifier. */
class SignedDecisionSubmission(document: String, title: String? = null, choiceLabel: String? = null) {
    internal val path: String
    internal val body: String

    init {
        requireNode(document.length <= 64 * 1024, Failure.INVALID_INPUT)
        val envelope = decode<JsonObject>(document)
        val payload = envelope["body"] as? JsonObject ?: throw NodeFailure(Failure.INVALID_INPUT)
        requireNode(payload.string("kind") in setOf("answer", "judge"), Failure.INVALID_INPUT)
        path = "/api/orgs/${pathId(payload.string("org"))}/teams/${pathId(payload.string("team"))}/envelopes"
        val notes = listOfNotNull(note("title", title), note("choiceLabel", choiceLabel))
        // Preserve the verified document verbatim. Only the unsigned log notes are encoded here.
        body = "{\"envelope\":" + document + notes.joinToString("") + "}"
    }

    override fun toString(): String = "SignedDecisionSubmission"
}

/** Preserve the status and only the node's error sentence, never an entire response body. */
/** `retryAfterSeconds`: how long the node asked to wait before trying again (`Retry-After`), when it said so in whole seconds. */
class DecisionReply(val status: Int, val reason: String?, val retryAfterSeconds: Long? = null) {
    override fun toString(): String = "DecisionReply(status=$status)"
}

/** A `Retry-After` of whole seconds, as the web reads it; a date or anything else is no wait the node gave. */
internal fun retryAfterSeconds(raw: String?): Long? =
    raw?.trim()?.takeIf { it.length in 1..9 && it.all { char -> char in '0'..'9' } }?.toLong()

internal fun nodeError(body: String): String? = runCatching {
    val value = decode<JsonObject>(body)["error"] as? JsonPrimitive
    value?.takeIf { it.isString }?.content?.takeIf { it.length <= 4096 }
}.getOrNull()

private fun JsonObject.string(name: String): String = (get(name) as? JsonPrimitive)
    ?.takeIf { it.isString }?.content ?: throw NodeFailure(Failure.INVALID_INPUT)

private fun note(name: String, value: String?): String? = value?.let {
    requireNode(it.codePointCount(0, it.length) <= 200, Failure.INVALID_INPUT)
    ",\"$name\":" + JsonPrimitive(it).toString()
}
