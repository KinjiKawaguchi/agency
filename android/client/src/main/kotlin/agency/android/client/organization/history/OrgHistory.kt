package agency.android.client.organization.history

import agency.android.client.node.Failure
import java.time.Instant

/** What the node says its check of a version's signature showed. A word this client does not know is never one of these: the answer is refused. */
enum class SignatureCheck { VALID, INVALID, NOT_CHECKED }

/**
 * One version of the org as the history shows it. A version the node does not keep ([isKept] false) has no time, no signature, no key, no fork flag and no changes: a gap is listed,
 * never silent. [signedBy] is the node's own line naming the key that signed it (the root's or the recovery key by fingerprint, a unit's key with the person and the unit, an agent's key with the agent and
 * its unit), given only for a valid signature; [unit] and [agent] are the unit whose key signed it and the agent that holds that key, as the node gave them and only beside a valid signature, and are
 * `null` for a version the root's or the recovery key signed. [follows] is `null` when the node does not say.
 */
data class HistoryEntry(
    val version: Long, val isKept: Boolean, val at: Instant?, val signature: SignatureCheck?, val signedBy: String?, val follows: Boolean?,
    val comparedWith: Long?, val changes: List<String>, val unit: String? = null, val agent: String? = null,
)

/** One page of an org's history, oldest first, and whether the node left later versions out. */
data class HistoryPage(val org: String, val entries: List<HistoryEntry>, val more: Boolean)

fun interface OrgHistorySource {
    /** The page after the version [after] (none: from the first). */
    fun read(org: String, after: Long?): HistoryRead
}

sealed interface HistoryRead {
    data class Ready(val page: HistoryPage) : HistoryRead
    /** The node says it is not the viewer's to read (403), or the org is not theirs (404): the org is left out. */
    data object Denied : HistoryRead
    data class Failed(val reason: Failure) : HistoryRead
}
