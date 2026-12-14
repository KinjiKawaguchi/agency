package agency.android.organization.convergence

import agency.android.client.inbox.ReasonCode
import agency.android.client.organization.convergence.*
import agency.android.client.organization.state.wireInstant
import agency.android.organization.OrganizationWords
import agency.android.settings.members.relativeTime
import java.time.Instant
import java.util.Locale

/** What the section says, as the web's words say it: every sentence is made here, and the node's own text is drawn only for a reason code this app does not know. */
internal data class ConvergenceView(val newest: String, val nodes: List<NodeView>)

/** A node: `version` and `tookAt` for one that answered, `late` when the node says it is late, `body` for one that did not answer, and its teams. */
internal data class NodeView(val key: String, val label: String, val isHome: Boolean, val origin: String, val isLate: Boolean,
    val version: String?, val tookAt: String?, val late: String?, val body: String?, val teams: List<TeamView>)

internal data class TeamView(val id: String, val state: String)

internal fun convergenceView(answer: OrgConvergence, now: Instant, locale: Locale, words: OrganizationWords): ConvergenceView {
    fun since(time: String?): String? = time?.let(::wireInstant)?.let { relativeTime(it, now, locale, words.text("time.justNow")) }
    val newest = answer.newest.version
    val held = since(answer.newest.since)
    return ConvergenceView(
        if (held == null) words.text("convergence.newest", "version" to newest) else words.text("convergence.newestSince", "version" to newest, "when" to held),
        answer.nodes.map { node(it, newest, ::since, words) })
}

private fun node(node: ConvergenceNode, newest: Long, since: (String?) -> String?, words: OrganizationWords): NodeView {
    val none = NodeView(node.origin, node.label, node.isHome, node.origin, false, null, null, null, null, emptyList())
    return when (val state = node.state) {
        is NodeConvergenceState.Read -> none.copy(isLate = state.isLate,
            version = if (state.version == newest) words.text("convergence.upToDate", "version" to state.version)
                else words.text("convergence.behind", "version" to state.version, "newest" to newest),
            tookAt = since(state.tookAt)?.let { words.text("convergence.tookAt", "when" to it) },
            late = if (state.isLate) words.text("convergence.late") else null,
            teams = state.teams.mapNotNull { team(it, words) })
        is NodeConvergenceState.Unreachable -> none.copy(body = reasonWords(state, words))
        is NodeConvergenceState.NotOffered -> none.copy(body = words.text("convergence.notOffered", "release" to state.release))
    }
}

/** A code this app knows is said in its own words; for one it does not (a newer node's), the sentence the node wrote, already made one printable line. */
private fun reasonWords(state: NodeConvergenceState.Unreachable, words: OrganizationWords): String = when (state.code) {
    ReasonCode.COULD_NOT_REACH -> words.text("convergence.reasons.couldNotReach")
    ReasonCode.REFUSED -> words.text("convergence.reasons.refused")
    ReasonCode.NOT_SERVED -> words.text("convergence.reasons.notServed")
    ReasonCode.BAD_ANSWER -> words.text("convergence.reasons.badAnswer")
    ReasonCode.NOT_ASKED -> words.text("convergence.reasons.notAsked")
    ReasonCode.UNKNOWN -> state.reason
}

/** A team's state in words; one a newer node writes is not drawn. */
private fun team(team: TeamConvergence, words: OrganizationWords): TeamView? = when (val state = team.state) {
    is TeamState.Running -> TeamView(team.team, state.applied?.let { words.text("convergence.team.applied", "version" to it) } ?: words.text("convergence.team.notSaid"))
    TeamState.NotStarted -> TeamView(team.team, words.text("convergence.team.notStarted"))
    TeamState.NotConfigured -> TeamView(team.team, words.text("convergence.team.notConfigured"))
    TeamState.Unknown -> null
}
