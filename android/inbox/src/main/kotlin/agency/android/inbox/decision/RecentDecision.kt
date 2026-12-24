package agency.android.inbox.decision

import agency.android.client.inbox.Request
import agency.android.client.inbox.RequestKey
import agency.android.client.inbox.isComment
import agency.android.client.text.*
import agency.android.inbox.InboxConditions
import agency.android.inbox.item.*

/** Stable UI identity, not an envelope id. The host owns the mapping to its retained signed envelope. */
data class DecisionCommand(
    val scope: DecisionScope, val session: String, val id: String, val response: ItemResponse, val notes: DecisionNotes,
)

/**
 * What the node keeps in its decision log beside the signed envelope, and never signs: the request's title and, for a
 * choice, the text of the option, as the node gave them (not the display copy), trimmed and cut at the node's 200
 * characters. A request leaves the team's view once answered, so these are what the log has to show it by.
 */
data class DecisionNotes(val title: String?, val choiceLabel: String?)

private const val MAX_NOTE = 200

private fun note(text: String?): String? = text?.let(::trimNodeWhitespace)?.let { trimmed ->
    val end = if (trimmed.codePointCount(0, trimmed.length) > MAX_NOTE) trimmed.offsetByCodePoints(0, MAX_NOTE) else trimmed.length
    trimNodeWhitespace(trimmed.substring(0, end))
}?.takeIf(String::isNotEmpty)

internal fun RequestItem.notes(response: ItemResponse): DecisionNotes = DecisionNotes(note(request.title),
    response.choice?.let { key -> note(request.options.firstOrNull { it.key == key }?.text) })
data class DecisionAttempt(val command: DecisionCommand, val number: Int)
enum class DecisionPhase { PENDING, ACCEPTED, QUEUED, REFUSED, UNEXPECTED, EXPIRED }

data class RecentDecision(
    val command: DecisionCommand, val item: RequestItem, val draft: ItemDraft,
    val result: DecisionResult? = null, val tries: Int = 1,
    val signedAt: java.time.Instant? = null,
    val createdAt: String = java.time.Instant.now().toString(),
    /** When a decision that did not reach the node is sent again by itself; none while it is on its way or waits for anything else. */
    val nextTryAt: java.time.Instant? = null,
) {
    val phase: DecisionPhase get() = when (result) {
        null -> DecisionPhase.PENDING
        DecisionResult.Accepted -> DecisionPhase.ACCEPTED
        is DecisionResult.Retryable -> DecisionPhase.QUEUED
        is DecisionResult.Refused -> DecisionPhase.REFUSED
        is DecisionResult.Unexpected -> DecisionPhase.UNEXPECTED
        DecisionResult.Expired -> DecisionPhase.EXPIRED
    }
    val needsAttention: Boolean get() = result != null && result != DecisionResult.Accepted
    val retryExpiresAt: java.time.Instant? get() = signedAt?.takeIf { result is DecisionResult.Retryable }
        ?.plusSeconds(DECISION_MAX_AGE_SECONDS + 1)
    val response: ItemResponse get() = command.response
    val attempt: DecisionAttempt get() = DecisionAttempt(command, tries)
    val choiceLabel: String? get() = item.request.options.firstOrNull { it.key == response.choice }?.text?.let(::shownLabel)

    /** How long the thread was when it was decided: the node's answer to the decision is a post after that. */
    val threadSize: Int get() = item.request.thread.orEmpty().size

    /** Words alone on a request with options decide nothing. */
    val isComment: Boolean get() = item.request.isComment(response.choice)

    /**
     * Whether this decision keeps `request` out of the owner's way. A comment never does. One the node has not taken does. One it has taken
     * does until the node lists the request again with a post after the decision: an answer gives the turn to the
     * team, and the author's reply gives it back (a request the owner answers more than once is one request).
     */
    fun stands(key: RequestKey, request: Request): Boolean =
        !isComment && response.key == key && (phase != DecisionPhase.ACCEPTED || request.thread.orEmpty().size <= threadSize)

    /** Match the web's recent group: failures stay visible; kind/author filters exclude decisions. */
    fun matches(conditions: InboxConditions): Boolean {
        if (needsAttention) return true
        if (conditions.kind != null || conditions.authors.isNotEmpty()) return false
        val key = response.key
        if (conditions.places.isNotEmpty() && key.org !in conditions.places && "${key.org}/${key.team}" !in conditions.places) return false
        return conditions.needle.isEmpty() || listOf(shownLabel(item.request.title), choiceLabel.orEmpty(),
            shownText(response.text), shownLabel(item.orgLabel), shownLabel(item.teamLabel))
            .any { it.contains(conditions.needle, ignoreCase = true) }
    }
}

/** Whether any of these decisions keeps `request` out of the owner's list and out of a second decision. */
fun List<RecentDecision>.hides(key: RequestKey, request: Request): Boolean = any { it.stands(key, request) }
