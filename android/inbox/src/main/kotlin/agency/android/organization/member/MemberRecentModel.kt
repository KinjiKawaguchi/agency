package agency.android.organization.member

import agency.android.client.organization.ChartMember
import agency.android.client.organization.ChartMemberKind
import agency.android.client.organization.OrganizationChart
import agency.android.client.organization.state.AgentState
import agency.android.client.organization.state.UnitEvent
import agency.android.client.organization.state.UnitRead
import agency.android.client.organization.state.wireInstant
import agency.android.organization.state.FlowReading
import agency.android.organization.tasks.TasksReading
import agency.android.organization.teamsUnder
import java.time.Duration
import java.time.Instant

/** How many of a member's latest events show, and how far back they go. */
internal const val RECENT_SHOWN = 8
internal val RECENT_WINDOW: Duration = Duration.ofHours(6)

/** A team the recent activity is read in: its unit's id, which is how the node names the team, and the label it is told by. */
internal data class RecentTeam(val id: String, val label: String)

/** An event with the team that reported it: a name is only the member's within the team that gives it. */
internal data class TeamEvent(val team: String, val event: UnitEvent)

/**
 * The teams whose agents or people are read to find which ones name the member: every team of the org, and the one the chart gives the member (a team the node may refuse). Each once, in
 * the chart's order.
 */
internal fun nameTeamsOf(chart: OrganizationChart, member: ChartMember): List<String> =
    (chart.units.filter { it.team != null }.map { it.id } + listOfNotNull(member.team)).distinct()

/** The names are still awaited: a team that may name the member has not answered about its agents or people. */
internal fun areNamesAwaited(nameTeams: List<String>, readings: Map<String, UnitRead<List<AgentState>>>): Boolean = nameTeams.any { it !in readings }

/**
 * How each team that names the member calls them (team to name), from the reads of the teams' agents or people: the node's join (`AgentState.id`), never a match on a label. A team whose read
 * is not ready, or does not name them, has no entry.
 */
internal fun namesOf(member: ChartMember, readings: Map<String, UnitRead<List<AgentState>>>): Map<String, String> =
    readings.mapNotNull { (team, read) -> (read as? UnitRead.Ready)?.value?.find { it.id == member.id }?.let { team to it.name } }.toMap()

/**
 * The teams the recent activity is read in: those of the unit the member sits in and of the units under it, then the ones that name them (`naming`) and are not among those. A person
 * in a unit with no team of its own is read in the teams that give them a name.
 */
internal fun recentTeamsOf(chart: OrganizationChart, member: ChartMember, naming: Collection<String>): List<RecentTeam> {
    val sitsIn = if (member.kind == ChartMemberKind.AGENT) member.unit else member.team
    val own = sitsIn?.let { teamsUnder(chart, it) }.orEmpty().map { RecentTeam(it.id, it.label) }
    val known = own.map { it.id }.toSet()
    val extra = naming.toSortedSet().filter { it !in known }.map { id -> RecentTeam(id, chart.units.find { it.id == id }?.label ?: id) }
    return own + extra
}

/**
 * The events that are the member's: the messages they sent or were sent, what was added for them, and the pull requests they opened or merged, by the name the team the event came from
 * gives them (`nameIn`, by team); the moves of their tasks come with the refs of the tasks they hold (`refs`), whichever team reports them. The names are the node's, never worked out
 * from a label. Newest first, within the window and at most [RECENT_SHOWN].
 */
internal fun recentOf(events: List<TeamEvent>, nameIn: Map<String, String>, refs: Set<String>, now: Instant): List<TeamEvent> {
    val since = now.minus(RECENT_WINDOW)
    val isTheirs = { tagged: TeamEvent ->
        val name = nameIn[tagged.team]
        when (val event = tagged.event) {
            is UnitEvent.Message -> event.from == name || event.to == name
            is UnitEvent.Item -> when (event.kind) {
                "statusChanged" -> event.ref in refs
                "itemAdded" -> name != null && event.assignee == name
                "prOpened", "prMerged" -> name != null && event.by == name
                else -> false
            }
        }
    }
    return events.filter { isTheirs(it) && (wireInstant(it.event.at)?.let { at -> at >= since } ?: false) }
        .sortedByDescending { wireInstant(it.event.at) }.take(RECENT_SHOWN)
}

/** One row of the list: the team's label where several teams are read, and the event. */
internal data class RecentRow(val team: String?, val event: UnitEvent)

/** What the list of recent events says (`Recent` of the web's `PersonPage.tsx`). */
internal sealed interface RecentSection {
    /** No team of the member's unit, and none that names them, reports activity. */
    data object NoTeam : RecentSection
    /** Nothing has been listed, and a team (or the names that say which events are theirs) is still being read: an empty list is not yet "nothing happened". */
    data object Awaiting : RecentSection
    /**
     * `unread` are the labels of the teams that could not be read (a failed read, or a refusal); `isEmpty` is that nothing is listed and every team was read and reports activity, so that
     * nothing is known to have happened. A node that reports no activity is neither unread nor an empty list: with no row, nothing is said.
     */
    data class Known(val rows: List<RecentRow>, val unread: List<String>, val isEmpty: Boolean) : RecentSection
}

/**
 * The section from what is read: the teams, the names they give the member, and each team's feed. `areNamesAwaited` is that a team that may name the member has not answered about its
 * agents or people yet, so that an event that would be theirs is not yet known to be; the same holds while the tickets are asked, which say which moves are of their tasks.
 */
internal fun recentSectionOf(teams: List<RecentTeam>, nameIn: Map<String, String>, flows: Map<String, FlowReading>, areNamesAwaited: Boolean, held: HeldRefs, now: Instant): RecentSection {
    if (teams.isEmpty()) return RecentSection.NoTeam
    val tagged = teams.flatMap { team -> flows[team.id]?.events.orEmpty().map { TeamEvent(team.id, it) } }
    val recent = recentOf(tagged, nameIn, held.refs, now)
    val answers = teams.associate { it.id to flows[it.id]?.answer }
    if (recent.isEmpty() && (areNamesAwaited || held.isAwaited || answers.values.any { it == null })) return RecentSection.Awaiting
    val labels = teams.associate { it.id to it.label }
    val rows = recent.map { RecentRow(if (teams.size > 1) labels[it.team] ?: it.team else null, it.event) }
    val unread = teams.filter { answers[it.id].let { answer -> answer is UnitRead.Failed || answer == UnitRead.Denied } }.map { it.label }
    val isUnreported = answers.values.any { it == UnitRead.Unavailable }
    return RecentSection.Known(rows, unread, rows.isEmpty() && unread.isEmpty() && !isUnreported)
}

/**
 * The recent list of a member's page, from what the teams said: none for a person no team names (the web's `hasEvents`), and for the others the section over the teams it is read in.
 * `Instant.now(clock)` is the end of the window.
 */
internal fun recentSectionFor(chart: OrganizationChart, member: ChartMember, now: NowReads, tasks: TasksReading, clock: java.time.Clock): RecentSection? {
    val names = namesOf(member, now.agents)
    if (member.kind != ChartMemberKind.AGENT && names.isEmpty()) return null
    return recentSectionOf(recentTeamsOf(chart, member, names.keys), names, now.flows, areNamesAwaited(nameTeamsOf(chart, member), now.agents), heldRefsOf(tasks, names), Instant.now(clock))
}
