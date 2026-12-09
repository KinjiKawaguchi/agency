package agency.android.organization.member

import agency.android.client.organization.state.UnitRead

/** The requests that wait for the viewer in one team. */
internal data class WaitingIn(val team: String, val count: Int)

/** What the viewer's page can say of the requests that wait for them in one org. */
internal sealed interface WaitingReading {
    /** A team of the org has not answered yet: nothing is said, and no count is a total. */
    data object Awaiting : WaitingReading
    /** `perTeam`: the teams read that have any, in the chart's order; `unread`: the teams that could not be read, so that what waits there is not known. */
    data class Known(val perTeam: List<WaitingIn>, val unread: List<String>) : WaitingReading
}

/** The reading of `teams` (the org's teams, in order) from the answers so far: a team that could not be read is named and never counted as having none. */
internal fun waitingOf(teams: List<String>, answers: Map<String, UnitRead<Int>>): WaitingReading {
    if (teams.any { it !in answers }) return WaitingReading.Awaiting
    val perTeam = teams.mapNotNull { team -> (answers.getValue(team) as? UnitRead.Ready)?.value?.takeIf { it > 0 }?.let { WaitingIn(team, it) } }
    val unread = teams.filter { answers.getValue(it) !is UnitRead.Ready }
    return WaitingReading.Known(perTeam, unread)
}
