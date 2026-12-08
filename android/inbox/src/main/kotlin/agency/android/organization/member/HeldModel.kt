package agency.android.organization.member

import agency.android.client.organization.ChartMember
import agency.android.client.organization.OrganizationChart
import agency.android.client.organization.tasks.TaskItem
import agency.android.client.organization.tasks.TasksRead
import agency.android.client.reading.Reading
import agency.android.organization.tasks.ListedTask
import agency.android.organization.tasks.TasksReading
import agency.android.organization.tasks.scopeTasks

/** The states a member's tasks are listed in, in this order. The backlog is only counted, and a task done is not held. */
private val HELD_STATES = listOf("inProgress", "release", "next")

/** The tasks of one project, or of no project (`projectTitle` is null), in the order the node gave them. */
internal data class HeldGroup(val projectTitle: String?, val tasks: List<TaskItem>)

internal data class Held(val groups: List<HeldGroup>, val backlog: Int)

/**
 * The tasks a member holds in their team: a task is theirs when its assignee is exactly the name the team's runtime gives them (`name`, the node's
 * `AgentState.name`), in that team's board and no other. A name that differs in case or in a space is another name, and the same name in another team
 * is another member. The projects come in the order the node gave them, the tasks in no project last, and inside a project the tasks by state.
 */
internal fun heldOf(tasks: List<ListedTask>, team: String, name: String): Held {
    val mine = tasks.filter { it.team == team && it.item.assignee == name }
    val groups = mine.filter { it.item.status in HELD_STATES }.groupBy { it.project }.map { (project, listed) ->
        HeldGroup(listed.first().projectTitle.takeIf { project != null }, listed.sortedBy { HELD_STATES.indexOf(it.item.status) }.map { it.item })
    }.sortedBy { it.projectTitle == null }
    return Held(groups, mine.count { it.item.status == "backlog" })
}

/** What the page says of the tasks a member holds, or `null` where the page has no such section: the tickets are the owner's alone. */
internal sealed interface HeldReading {
    /** The team's name for the member, or the tickets, are still being read. */
    data object Awaiting : HeldReading
    /** The tickets could not be read. */
    data object Failed : HeldReading
    /** The member's team did not answer, or the tickets lack its board: what they hold there is not known. */
    data class Unread(val team: String) : HeldReading
    /** No team names the member, so no task can be found as theirs. */
    data object Unnamed : HeldReading
    data class Known(val team: String, val name: String, val held: Held) : HeldReading
}

/**
 * Until the tickets are read nothing is said, and where the node does not give them to the viewer there is no section. After that a member no team names is
 * unnamed, a team that could not be read is unread, and only a member the team names has their tasks looked for in its board.
 */
internal fun heldReadingOf(chart: OrganizationChart, member: ChartMember, now: NowReading, tasks: TasksReading): HeldReading? {
    if (tasks == Reading.Loading) return HeldReading.Awaiting
    val result = (tasks as? Reading.Complete)?.value
    if (result == TasksRead.Denied) return null
    val team = member.team
    if (team == null || now == NowReading.NotReported) return HeldReading.Unnamed
    if (now == NowReading.TeamFailed) return HeldReading.Unread(team)
    if (now == NowReading.Awaiting) return HeldReading.Awaiting
    val ready = result as? TasksRead.Ready
    val name = (now as? NowReading.Known)?.state?.name
    if (ready == null || name == null) return HeldReading.Failed
    val scoped = scopeTasks(chart, team, ready.answer)
    return if (scoped.missing.any { it.team == team }) HeldReading.Unread(team) else HeldReading.Known(team, name, heldOf(scoped.tasks, team, name))
}
