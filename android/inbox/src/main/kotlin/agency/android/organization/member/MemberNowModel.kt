package agency.android.organization.member

import agency.android.client.organization.ChartMember
import agency.android.client.organization.state.AgentState
import agency.android.client.organization.state.UnitRead

/** What the member's team says of them: the agent the team names, or why there is none to show. */
internal sealed interface NowReading {
    /** The team has not answered yet: no state is not "no state". */
    data object Awaiting : NowReading
    /** The team's read failed, so what it would say is not known. */
    data object TeamFailed : NowReading
    /** The team answers, but gives the member no state (it does not report one, or does not name them). */
    data object NotReported : NowReading
    data class Known(val state: AgentState) : NowReading
}

/** The reading of one agent from the read of its team: the join is the node's (`AgentState.id`), never a match on a label. */
internal fun nowReadingOf(member: ChartMember, readings: Map<String, UnitRead<List<AgentState>>>): NowReading {
    val team = member.team ?: return NowReading.NotReported
    return when (val answer = readings[team]) {
        null -> NowReading.Awaiting
        is UnitRead.Ready -> answer.value.find { it.id == member.id }?.let(NowReading::Known) ?: NowReading.NotReported
        is UnitRead.Failed -> NowReading.TeamFailed
        UnitRead.Denied, UnitRead.Unavailable -> NowReading.NotReported
    }
}

/** The state a member's page says beside their kind: only one the team knows. */
internal fun headStateOf(reading: NowReading): AgentState? =
    (reading as? NowReading.Known)?.state?.takeIf { it.state in setOf("working", "idle", "away") }
