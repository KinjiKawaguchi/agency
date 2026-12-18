package agency.android.organization.plugins

import agency.android.client.node.Failure
import agency.android.organization.OrganizationWords

/** The most of the node's reason a line shows, counting the ellipsis, by code point. */
private const val MAX_REASON = 200

// The quotation marks, but for the two apostrophes (which are in words): a reason that held one would end the quotation early, and the rest would read as ours.
private val QUOTATION_MARKS = Regex("[\"«»‘‚‛“”„‟‹›″ˮ「-』〝-〟﹁-﹄＂＇｢｣]")

/** The node's reason as it is quoted: the quotation marks taken out, the spaces around it too, and cut with an ellipsis when it is longer than a line should be. */
internal fun quotableReason(reason: String): String {
    val unquoted = reason.replace(QUOTATION_MARKS, "").trim()
    return if (unquoted.codePointCount(0, unquoted.length) <= MAX_REASON) unquoted
    else unquoted.substring(0, unquoted.offsetByCodePoints(0, MAX_REASON - 1)).trimEnd() + "…"
}

/**
 * What a write says of what happened, in the web's words: nothing for one that is done (and for one that was never started because another is under way); for one the app did not
 * send, or whose answer did not come, its own sentence; and for a failure the screen's sentence of what it was doing (`head`) and then what the node answered, by its status.
 */
internal fun outcomeText(outcome: PluginOutcome?, head: String, words: OrganizationWords): String? = when (outcome) {
    null, PluginOutcome.Done, PluginOutcome.Busy -> null
    PluginOutcome.AlreadyAttached -> words.text("plugins.write.alreadyAttached")
    PluginOutcome.Changed -> words.text("plugins.write.changed")
    PluginOutcome.NotRead -> words.text("plugins.write.notRead")
    PluginOutcome.NotKnown -> words.text("plugins.write.notKnown")
    is PluginOutcome.Refused -> failure(head, refusalTail(outcome.status, outcome.reason, words), words)
    is PluginOutcome.Failed -> if (outcome.reason == Failure.NOT_ADMITTED) words.text("app.write.signInExpired") else failure(head, failureTail(outcome.reason, words), words)
}

private fun failure(head: String, tail: String, words: OrganizationWords) = words.text("app.write.failure", "head" to head, "tail" to tail)

/** What the node's refusal of a write says, by its status: its reason for a 400 and a 409 (made printable), and the web's sentence for every other status. */
internal fun refusalTail(status: Int, reason: String, words: OrganizationWords): String = when (status) {
    400, 409 -> quotableReason(reason).takeIf { it.isNotEmpty() }?.let { words.text("app.write.refused", "reason" to it) } ?: words.text("app.write.notAccepted")
    403 -> words.text("app.write.forbidden")
    404 -> words.text("app.write.gone")
    413 -> words.text("app.write.tooLarge")
    429 -> words.text("app.write.busy")
    else -> words.text("app.write.notAccepted")
}

/** What a write that did not take says: that the node could not be reached, or that it could not answer. A sign-in that ended has its own sentence. */
internal fun failureTail(reason: Failure, words: OrganizationWords): String =
    words.text(if (reason == Failure.TRANSPORT) "app.write.unreachable" else "app.write.couldNotAnswer")
