package agency.android.client.node

import agency.android.client.text.shownLabel
import kotlinx.serialization.json.*

/**
 * One write of the account's session, as every plain write of it is made: the write token is read first (nothing is sent if that fails), the write is sent with it, and it is sent again once for
 * the node's refusal of a stale token, and for no other 403. A failure before the write is thrown as it is; one of the write itself, once it may have gone out, is not thrown: it comes back as
 * status 0, a write whose answer did not come.
 */
internal class AccountWrite(private val channel: WriteChannel) {
    fun send(method: HttpMethod, path: String, body: String?): NodeResponse {
        val first = attempt(method, path, body)
        return if (isStaleToken(first)) attempt(method, path, body) else first
    }

    private fun attempt(method: HttpMethod, path: String, body: String?): NodeResponse {
        val session = channel.session()
        if (session.status in 300..399 || session.status == 401) throw NodeFailure(Failure.NOT_ADMITTED)
        requireNode(session.status in 200..299, Failure.REJECTED)
        val token = (decode<JsonObject>(session.body)["writeToken"] as? JsonPrimitive)?.takeIf { it.isString }?.content ?: throw NodeFailure(Failure.INVALID_RESPONSE)
        requireNode(token.isNotEmpty() && token.length <= 4096 && token.all { it in '!'..'~' })
        return try { channel.send(method, path, token, body) }
        catch (failure: NodeFailure) {
            if (failure.reason == Failure.INVALID_INPUT || failure.reason == Failure.REJECTED) throw failure
            NodeResponse(0, "")
        }
    }

    private fun isStaleToken(response: NodeResponse): Boolean = response.status == 403 && refusalReason(response.body) == STALE_WRITE_TOKEN
}

private const val MOST_REASON = 200

/** The words the node gave for a refusal, made printable and cut; none when the answer has none. */
internal fun refusalReason(body: String): String = try {
    val text = ((decode<JsonObject>(body)["error"] as? JsonPrimitive)?.takeIf { it.isString }?.content).orEmpty()
    shownLabel(text).let { if (it.codePointCount(0, it.length) <= MOST_REASON) it else it.substring(0, it.offsetByCodePoints(0, MOST_REASON - 1)).trimEnd() + "…" }
} catch (_: NodeFailure) { "" }
