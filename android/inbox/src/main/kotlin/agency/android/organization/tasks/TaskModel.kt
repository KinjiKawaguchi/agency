package agency.android.organization.tasks

import agency.android.client.organization.OrganizationChart
import agency.android.client.organization.tasks.*

internal data class TaskKey(val team: String, val ref: String)
/** A task of the board: [team] is the first team of the unit that lists it and [teams] every team that does, in the unit's order. */
internal data class ListedTask(val team: String, val item: TaskItem, val project: TaskKey? = null, val projectTitle: String? = null,
    val teams: List<String> = listOf(team))
/** A project of the board, as the first of its [teams] answered it. */
internal data class ListedProject(val team: String, val project: TaskProject, val teams: List<String> = listOf(team))
internal data class MissingTasks(val team: String, val named: Boolean)
internal data class ScopedTasks(val hasTeams: Boolean, val teamIds: List<String>, val tasks: List<ListedTask>,
    val projects: List<ListedProject>, val missing: List<MissingTasks>)
internal data class TaskFilters(val priority: String = "all", val assignee: String = "all",
    val project: TaskKey? = null, val noProject: Boolean = false)
internal val taskStates = listOf("inProgress", "release", "next", "backlog", "done", "unknown")
internal fun scopeTasks(chart: OrganizationChart, unit: String, answer: OrgTasks): ScopedTasks {
    val ids = agency.android.organization.teamsUnder(chart, unit).map { it.id }
    val teams = ids.mapNotNull { id -> answer.teams.find { it.team == id } }
    val missing = ids.filter { id -> teams.none { it.team == id } }.map { MissingTasks(it, it in answer.unavailable) }
    val nodeOf: NodeOf = { team -> chart.units.find { it.id == team }?.team?.node }
    val board = boardOf(teams, nodeOf)
    return ScopedTasks(ids.isNotEmpty(), ids, board.tasks, board.projects, missing)
}

/** The node a team of the unit runs on (`ChartTeam.node`), or none when the chart does not say. */
internal typealias NodeOf = (team: String) -> String?

/**
 * What makes two references one board item. A reference is the runtime's own string (`app#12`, a repository without its owner), so the same string from teams
 * on two nodes can name two items; teams on one node read that node's boards, where a string names one item. So two references are one item when the strings
 * are equal and their teams run on the same node, and a team whose node is not known shares its items with no other team.
 */
private fun itemOf(team: String, ref: String, nodeOf: NodeOf): String =
    nodeOf(team)?.let { "node\u0000$it\u0000$ref" } ?: "team\u0000$team\u0000$ref"

private fun refsOf(team: TeamTasks): List<String> =
    team.projects.flatMap { listOf(it.item.ref) + it.children.map { child -> child.ref } } + team.withoutProject.map { it.ref }

/** The key of each team's reference: that of the first team, in the given order, that lists the same item, so that every team's copy of an item has one key. */
private fun keysOf(teams: List<TeamTasks>, nodeOf: NodeOf): (String, String) -> TaskKey {
    val first = HashMap<String, TaskKey>()
    teams.forEach { team -> refsOf(team).forEach { ref -> first.putIfAbsent(itemOf(team.team, ref, nodeOf), TaskKey(team.team, ref)) } }
    return { team, ref -> first[itemOf(team, ref, nodeOf)] ?: TaskKey(team, ref) }
}

private fun List<String>.with(team: String) = if (team in this) this else this + team

internal data class Board(val tasks: List<ListedTask>, val projects: List<ListedProject>)

/**
 * The tasks of the teams (the children of each project, then the tasks in no project) and the projects, each once and in the order the nodes first gave it:
 * an item that several teams list is one row that names them all and is drawn as the first team's answer.
 */
internal fun boardOf(teams: List<TeamTasks>, nodeOf: NodeOf): Board {
    val keyFor = keysOf(teams, nodeOf)
    val tasks = LinkedHashMap<TaskKey, ListedTask>()
    val projects = LinkedHashMap<TaskKey, ListedProject>()
    fun addTask(team: String, item: TaskItem, project: TaskKey?, projectTitle: String?) {
        val key = keyFor(team, item.ref)
        val known = tasks[key]
        tasks[key] = if (known == null) ListedTask(team, item, project, projectTitle) else known.copy(teams = known.teams.with(team))
    }
    for (team in teams) {
        for (project in team.projects) {
            val key = keyFor(team.team, project.item.ref)
            val known = projects[key]
            projects[key] = known?.copy(teams = known.teams.with(team.team))
                ?: ListedProject(team.team, project.copy(item = project.item.copy(title = shortTitle(project.item.title))))
            project.children.forEach { addTask(team.team, it, key, projects.getValue(key).project.item.title) }
        }
        team.withoutProject.forEach { addTask(team.team, it, null, null) }
    }
    return Board(tasks.values.toList(), projects.values.toList())
}
/** The tasks of one team's board, those of a project first in the order the node gave the projects, then those in no project. */
internal fun listedTasksOf(team: TeamTasks): List<ListedTask> = team.projects.flatMap { project ->
    project.children.map { ListedTask(team.team, it, TaskKey(team.team, project.item.ref), shortTitle(project.item.title)) }
} + team.withoutProject.map { ListedTask(team.team, it) }
private fun matches(item: TaskItem, f: TaskFilters): Boolean =
    (f.priority == "all" || (item.priority?.takeUnless { it == "unknown" } ?: "none") == f.priority) &&
        (f.assignee == "all" || (item.assignee ?: "none") == f.assignee)
internal fun filterTasks(tasks: List<ListedTask>, filter: TaskFilters): List<ListedTask> = tasks.filter {
    matches(it.item, filter) && (!filter.noProject || it.project == null) && (filter.project == null || it.project == filter.project)
}
internal fun taskGroups(tasks: List<ListedTask>): Map<String, List<ListedTask>> = taskStates.mapNotNull { state ->
    tasks.filter { it.item.status == state }.sortedByDescending { priorityLevel(it.item.priority) }
        .takeIf { it.isNotEmpty() }?.let { state to it }
}.toMap()
/**
 * Whether a project is in the projects list. A project whose tasks are all done (n of n, with at least one task) is not: it is finished, and the list is for the ones that are not. This is the one rule of
 * what the list leaves out: the list, its count, the names it offers and the bars all come from [listedProjects], so that no list of projects has a finished one by anyone's care.
 */
internal fun isListedProject(project: TaskProject): Boolean = project.children.isEmpty() || project.children.any { it.status != "done" }

/** The projects of the board that the projects list shows. */
internal fun listedProjects(projects: List<ListedProject>): List<ListedProject> = projects.filter { isListedProject(it.project) }

internal fun filterProjects(projects: List<ListedProject>, filter: TaskFilters): List<ListedProject> = listedProjects(projects).filter {
    matches(it.project.item, filter) && !filter.noProject && (filter.project == null || filter.project == TaskKey(it.team, it.project.item.ref))
}.sortedWith(compareBy<ListedProject> { taskStates.indexOf(it.project.item.status) }
    .thenByDescending { priorityLevel(it.project.item.priority) })
private fun priorityLevel(value: String?) = when (value) { "highest" -> 4; "high" -> 3; "medium" -> 2; "low" -> 1; "deferred" -> 0; else -> -1 }

/** Match the web's board prefixes without changing a task's authored title or wire identity. */
internal fun shortTitle(title: String): String {
    val space = "[\\t-\\r \\u00a0\\u1680\\u2000-\\u200a\\u2028\\u2029\\u202f\\u205f\\u3000\\ufeff]"
    return title.replace(Regex("^Epic:$space*", RegexOption.IGNORE_CASE), "")
        .replace(Regex("^[a-z]+(\\([^)]*\\))?!?:$space+"), "")
}
