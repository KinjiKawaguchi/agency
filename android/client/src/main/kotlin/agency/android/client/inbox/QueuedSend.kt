package agency.android.client.inbox

/**
 * Words sent back with no option picked, on a request that has options and is answered with an `answer`, are a comment: they decide nothing (the node's own rule).
 * A `judge` is a judgement, in words too.
 */
fun Request.isComment(choice: String?): Boolean = answerWith.kind == "answer" && choice == null && options.isNotEmpty()

/** A decision the home node took and holds as `queued`: the team has not applied it yet, so the request it answers is not to be decided again. */
data class QueuedSend(val org: String, val team: String, val kind: String, val target: String, val choice: String?) {
    /** Whether this decides [request] of the team: it answers what the request is answered with, and is no comment on it. */
    fun decides(org: String, team: String, request: Request): Boolean = this.org == org && this.team == team &&
        request.answerWith == AnswerWith(kind, target) && !request.isComment(choice)
}

internal fun queuedSends(log: DecisionLogWire): List<QueuedSend> =
    log.entries.filter { it.state.kind == "queued" }.map { QueuedSend(it.org, it.team, it.kind, it.target, it.choice) }
