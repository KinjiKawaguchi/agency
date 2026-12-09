package agency.android.client.pairing

import agency.android.client.node.*
import kotlinx.serialization.json.*

/** How many of the newest decisions are asked for: the most the node gives. */
internal const val MOST_LOGGED_DECISIONS = 200

private const val MOST_KIND = 20
private val KIND = Regex("[a-z]{1,$MOST_KIND}")

/**
 * The node's decision log (`GET /api/decisions?limit=200`) as the count of undelivered decisions needs it: each entry's `org` (an id), its `signer` (an id, or absent where the node recorded
 * none; `null` is not absent and refuses) and its state's kind, and nothing else. A state of another kind than `queued` is not held by the node. An entry that cannot be read refuses the
 * whole answer, so a count is never of some of them; so does more entries than were asked for. A log of exactly that many is [DecisionLog.isFull].
 */
internal fun readDecisionLog(body: String): DecisionLog {
    val entries = decode<JsonObject>(body).list("entries", MOST_LOGGED_DECISIONS).map { logged(it.obj()) }
    return DecisionLog(entries, isFull = entries.size == MOST_LOGGED_DECISIONS)
}

private fun logged(raw: JsonObject): LoggedDecision {
    val kind = raw["state"].let { (it as? JsonObject ?: throw NodeFailure(Failure.INVALID_RESPONSE)).text("kind") }
    requireNode(kind.matches(KIND))
    return LoggedDecision(
        org = raw.id("org"), signer = if ("signer" in raw) raw.id("signer") else null,
        isQueued = kind == "queued",
    )
}
