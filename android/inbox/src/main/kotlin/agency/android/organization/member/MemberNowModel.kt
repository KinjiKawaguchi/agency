package agency.android.organization.member

import agency.android.client.organization.ChartMember
import agency.android.client.organization.state.AgentState
import agency.android.client.organization.state.UnitEvent
import agency.android.client.organization.state.UnitRead
import agency.android.client.organization.state.wireInstant
import agency.android.organization.state.FlowReading
import java.time.Duration
import java.time.Instant

/** How many of a member's latest events show, and how far back they go. */
internal const val RECENT_SHOWN = 8
internal val RECENT_WINDOW: Duration = Duration.ofHours(6)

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

/**
 * The events that are the member's: the messages they sent or were sent, what was added for them, and the pull requests they opened or merged, by the team's name for them
 * (a name is only theirs in the team that gives it). The name is the node's (`AgentState.name`), never worked out from a label. Newest first, within the window and at
 * most [RECENT_SHOWN].
 */
internal fun recentOf(events: List<UnitEvent>, name: String?, now: Instant): List<UnitEvent> {
    if (name == null) return emptyList()
    val since = now.minus(RECENT_WINDOW)
    val isTheirs = { event: UnitEvent ->
        when (event) {
            is UnitEvent.Message -> event.from == name || event.to == name
            is UnitEvent.Item -> when (event.kind) {
                "itemAdded" -> event.assignee == name
                "prOpened", "prMerged" -> event.by == name
                else -> false
            }
        }
    }
    return events.filter { isTheirs(it) && (wireInstant(it.at)?.let { at -> at >= since } ?: false) }
        .sortedByDescending { wireInstant(it.at) }.take(RECENT_SHOWN)
}

/** What the list of recent events says: the events, or why there are none to show. */
internal sealed interface RecentSection {
    /** The team has not answered, or has not said which name is the member's: an empty list is not yet "nothing happened". */
    data object Awaiting : RecentSection
    data class Events(val events: List<UnitEvent>) : RecentSection
    /** The team was read and reports activity, and nothing of the member's moved in the window. */
    data object Empty : RecentSection
    /** The team's read failed, so what moved is not known. */
    data object Unread : RecentSection
    /** Nothing to say: the node reports no activity (which is not a failed read), refuses it, or the team does not name the member. */
    data object Silent : RecentSection
}

internal fun recentSectionOf(reading: NowReading, flow: FlowReading, now: Instant): RecentSection {
    val name = (reading as? NowReading.Known)?.state?.name
    val recent = recentOf(flow.events, name, now)
    val answer = flow.answer
    return when {
        recent.isNotEmpty() -> RecentSection.Events(recent)
        answer == null || reading == NowReading.Awaiting -> RecentSection.Awaiting
        answer is UnitRead.Ready -> if (name != null) RecentSection.Empty else RecentSection.Silent
        answer is UnitRead.Failed -> RecentSection.Unread
        else -> RecentSection.Silent
    }
}
